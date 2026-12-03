//! The in-game overlay, drawn like Afterburner's: no box, outlined text, a colored name per line,
//! values in aligned columns with small units, a clock and a frame-time graph.
//! One painter routine draws it both in the overlay window and in the editor's preview.

use crate::fps::Live;
use crate::history::History;
use crate::sensors::{Snapshot, Stat};
use crate::theme::{Appearance, Level, OverlayStyle, color};
use eframe::egui::{self, Color32, Context, FontId, Painter, Pos2, Rect, Stroke, Vec2, ViewportBuilder, ViewportCommand, ViewportId};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Preset {
    Minimal,
    Detailed,
    Esports,
}

impl Preset {
    pub const ALL: [Preset; 3] = [Preset::Minimal, Preset::Detailed, Preset::Esports];

    pub fn name(self) -> &'static str {
        match self {
            Preset::Minimal => "Minimal",
            Preset::Detailed => "Afterburner",
            Preset::Esports => "Esports",
        }
    }

    pub fn stats(self) -> &'static [Stat] {
        match self {
            Preset::Minimal => &[Stat::Fps, Stat::GpuTemp, Stat::GpuUsage],
            Preset::Detailed => &[
                Stat::GpuTemp, Stat::GpuUsage, Stat::Power, Stat::VramMb, Stat::CpuUsage, Stat::RamMb, Stat::FrameTime, Stat::Fps,
            ],
            Preset::Esports => &[Stat::Fps, Stat::FrameTime, Stat::Fps1Low, Stat::GpuUsage, Stat::CpuUsage],
        }
    }
}

pub fn short(s: Stat) -> &'static str {
    match s {
        Stat::GpuTemp => "GPU temp",
        Stat::GpuUsage => "GPU use",
        Stat::CoreClock => "Core",
        Stat::MemClock => "Mem clock",
        Stat::Vram => "VRAM",
        Stat::VramMb => "VRAM",
        Stat::Fan => "Fan",
        Stat::Power => "Power",
        Stat::PowerLimit => "Power cap",
        Stat::CpuUsage => "CPU use",
        Stat::CpuClock => "CPU clock",
        Stat::Ram | Stat::RamMb => "RAM",
        Stat::CpuCores => "CPU",
        Stat::Fps => "FPS",
        Stat::FrameTime => "Frame time",
        Stat::Fps1Low => "1% low",
        Stat::GameCpu => "Game CPU",
        Stat::GameRam => "Game RAM",
        Stat::GameGpu => "Game GPU",
        Stat::GameVram => "Game VRAM",
    }
}

/// The overlay window shows nothing where it is exactly this color (see-through and click-through).
/// Black, the one value the clear color reaches exactly; the soft edges of text blend toward it,
/// which reads as part of the dark outline. Anything meant to be seen is drawn in `SHADOW` instead.
pub const KEY: [u8; 3] = [0, 0, 0];
/// Darkest drawable color: outlines, and a black background, use it so they are not keyed out.
const SHADOW: Color32 = Color32::from_rgb(12, 12, 12);
const TITLE: &str = "Petrolium overlay";

/// Everything the overlay shows besides its style.
pub struct Content<'a> {
    pub snap: &'a Snapshot,
    /// Past samples, for stats shown as a graph.
    pub history: Option<&'a History>,
    pub live: Option<Live>,
    /// Recent frame times in ms, oldest first.
    pub frame_times: &'a [f32],
    /// Seconds recorded so far while Ctrl+Alt+B recording runs.
    pub recording_secs: Option<f32>,
    pub clock: Option<String>,
    pub alerts: &'a [String],
}

/// How far back a stat's graph reaches.
const GRAPH_SECS: f64 = 60.0;

impl Content<'_> {
    pub fn value(&self, stat: Stat) -> Option<f32> {
        match (stat, self.live) {
            (Stat::Fps, Some(l)) => Some(l.fps),
            (Stat::FrameTime, Some(l)) => Some(l.frametime_ms),
            (Stat::Fps1Low, Some(l)) => Some(l.low_1pct),
            (Stat::Fps | Stat::FrameTime | Stat::Fps1Low, None) => None,
            _ => stat.value(self.snap),
        }
    }

    /// Points for a stat's graph, oldest first. Frame time uses every frame, the rest one sample a second.
    fn series(&self, stat: Stat) -> Vec<f32> {
        if stat == Stat::FrameTime && self.frame_times.len() > 2 {
            return self.frame_times.to_vec();
        }
        self.history.map_or_else(Vec::new, |h| h.window(GRAPH_SECS).filter_map(|s| stat.value(s)).collect())
    }
}

/// One overlay line: a name and the stats shown after it.
#[derive(Debug, PartialEq)]
pub struct Row {
    pub label: String,
    pub stats: Vec<Stat>,
}

/// Text lines to draw (stats shown only as a graph, and per-core usage, are left out).
/// Grouped: stats with the same label (their group's name unless the user typed one) share one
/// line, placed where that label first appears.
pub fn rows(o: &OverlayStyle) -> Vec<Row> {
    let mut out: Vec<Row> = Vec::new();
    for &stat in o.stats.iter().filter(|s| **s != Stat::CpuCores && o.mode(**s).text()) {
        if o.grouped {
            let line = o.line(stat);
            if let Some(row) = out.iter_mut().find(|r| r.label == line) {
                row.stats.push(stat);
                continue;
            }
            out.push(Row { label: line.to_string(), stats: vec![stat] });
        } else {
            out.push(Row { label: o.label(stat).to_string(), stats: vec![stat] });
        }
    }
    out
}

/// Names for per-core cells: the stat's name plus a number, e.g. "CPU1", "CPU2".
pub fn core_labels(o: &OverlayStyle, cores: usize) -> Vec<String> {
    let prefix = o.label(Stat::CpuCores).trim().to_string();
    (1..=cores).map(|i| format!("{prefix}{i}")).collect()
}

fn unit(stat: Stat, grouped: bool) -> &'static str {
    match stat {
        Stat::Fps1Low if grouped => "1% low",
        _ => stat.unit().trim(),
    }
}

type Galley = std::sync::Arc<egui::Galley>;

/// Draws the overlay with its top-left at `origin`. `scale` = points per screen pixel.
/// Returns the size it covers.
/// `draw_bg: false` leaves the background to the overlay window's backdrop (see `winapi::overlay_backdrop`).
pub fn paint(painter: &Painter, origin: Pos2, o: &OverlayStyle, c: &Content, scale: f32, bad: Color32, draw_bg: bool) -> Vec2 {
    let f = o.font_size * scale;
    let family = crate::fonts::family(&o.font, o.mono);
    let big = FontId::new(f, family.clone());
    let small = FontId::new(f * 0.5, family.clone());
    let caption = FontId::new(f * 0.6, family);
    let pad = 4.0 * scale;
    let line_h = f * 1.12;
    let gap = f * 0.6;
    let value_c = color(o.value);
    let lay = |t: &str, font: &FontId, col: Color32| painter.layout_no_wrap(t.to_string(), font.clone(), col);

    // Text pieces and graphs placed relative to the content's top-left.
    let mut texts: Vec<(Pos2, Galley)> = Vec::new();
    let mut graphs: Vec<(Rect, Vec<f32>, f32, Color32)> = Vec::new();
    let mut y = 0.0;
    let mut width: f32 = 0.0;
    if let Some(t) = &c.clock {
        let g = lay(t, &big, value_c);
        width = width.max(g.size().x);
        texts.push((Pos2::new(0.0, y), g));
        y += line_h;
    }
    if let Some(secs) = c.recording_secs {
        let g = lay(&format!("REC {secs:.0} s"), &big, bad);
        width = width.max(g.size().x);
        texts.push((Pos2::new(0.0, y), g));
        y += line_h;
    }

    // Table: label column, then value columns aligned across lines.
    let cell = |s: Stat| {
        let v = c.value(s);
        let u = (o.show_units && v.is_some()).then(|| lay(unit(s, o.grouped), &small, value_c));
        (lay(&s.fmt(v, false), &big, value_c), u)
    };
    let mut table: Vec<(Galley, Vec<(Galley, Option<Galley>)>)> =
        rows(o).into_iter().map(|r| (lay(&r.label, &big, color(o.label_color(r.stats[0]))), r.stats.iter().map(|s| cell(*s)).collect())).collect();
    let label_w = table.iter().map(|r| r.0.size().x).fold(0.0, f32::max);
    let cols = table.iter().map(|r| r.1.len()).max().unwrap_or(0);
    let col_w = |t: &[(Galley, Vec<(Galley, Option<Galley>)>)], j: usize, unit: bool| {
        t.iter().filter_map(|r| r.1.get(j)).map(|c| if unit { c.1.as_ref().map_or(0.0, |u| u.size().x) } else { c.0.size().x }).fold(0.0, f32::max)
    };
    let value_w: Vec<f32> = (0..cols).map(|j| col_w(&table, j, false)).collect();
    let unit_w: Vec<f32> = (0..cols).map(|j| col_w(&table, j, true)).collect();
    for (label, cells) in table.drain(..) {
        let mut x = label_w + gap;
        texts.push((Pos2::new(0.0, y), label));
        for (j, (v, u)) in cells.into_iter().enumerate() {
            let right = x + value_w[j];
            texts.push((Pos2::new(right - v.size().x, y), v));
            if let Some(u) = u {
                texts.push((Pos2::new(right + scale, y + f * 0.12), u));
            }
            x = right + unit_w[j] + gap;
        }
        width = width.max(x - gap);
        y += line_h;
    }

    // Per-core usage: "CPU1 12%  CPU2 40% ..." in aligned cells.
    if o.stats.contains(&Stat::CpuCores) && o.mode(Stat::CpuCores).text() && !c.snap.cpu_cores.is_empty() {
        let label_c = color(o.label_color(Stat::CpuCores));
        let cells: Vec<(Galley, Galley, Option<Galley>)> = core_labels(o, c.snap.cpu_cores.len())
            .iter()
            .zip(&c.snap.cpu_cores)
            .map(|(l, v)| (lay(l, &big, label_c), lay(&format!("{v:.0}"), &big, value_c), o.show_units.then(|| lay("%", &small, value_c))))
            .collect();
        let lw = cells.iter().map(|c| c.0.size().x).fold(0.0, f32::max);
        let vw = cells.iter().map(|c| c.1.size().x).fold(0.0, f32::max);
        let uw = cells.iter().filter_map(|c| c.2.as_ref()).map(|u| u.size().x).fold(0.0, f32::max);
        let cell_w = lw + gap * 0.5 + vw + uw + gap;
        for (i, (l, v, u)) in cells.into_iter().enumerate() {
            let col = i % o.cores_per_line;
            if i > 0 && col == 0 {
                y += line_h;
            }
            let x = col as f32 * cell_w;
            let right = x + lw + gap * 0.5 + vw;
            texts.push((Pos2::new(x, y), l));
            texts.push((Pos2::new(right - v.size().x, y), v));
            if let Some(u) = u {
                texts.push((Pos2::new(right + scale, y + f * 0.12), u));
            }
            width = width.max(x + cell_w - gap);
        }
        y += line_h;
    }

    // Graphs, each with its name and current value above it.
    let graph_w = width.max(f * 8.0);
    for &s in o.stats.iter().filter(|s| **s != Stat::CpuCores && o.mode(**s).graph()) {
        let col = color(o.label_color(s));
        let name = lay(o.label(s), &caption, col);
        let now = lay(&s.fmt(c.value(s), true), &caption, value_c);
        texts.push((Pos2::new(0.0, y), name.clone()));
        texts.push((Pos2::new(graph_w - now.size().x, y), now));
        y += name.size().y;
        let data = c.series(s);
        let avg = if data.is_empty() { 0.0 } else { data.iter().sum::<f32>() / data.len() as f32 };
        let top = s.fixed_max().unwrap_or_else(|| data.iter().copied().fold(avg * 2.0, f32::max).max(1.0));
        graphs.push((Rect::from_min_size(Pos2::new(0.0, y), Vec2::new(graph_w, f * 1.5)), data, top, col));
        y += f * 1.5 + f * 0.25;
        width = width.max(graph_w);
    }

    for msg in c.alerts {
        let g = lay(msg, &small, bad);
        width = width.max(g.size().x);
        texts.push((Pos2::new(0.0, y), g));
        y += f * 0.6;
    }

    let size = Vec2::new(width + 2.0 * pad, y + 2.0 * pad);
    let at = origin + Vec2::splat(pad);
    if draw_bg && o.bg[3] > 0 {
        painter.rect_filled(Rect::from_min_size(origin, size), 3.0 * scale, Color32::from_rgba_unmultiplied(o.bg[0], o.bg[1], o.bg[2], o.bg[3]));
    }
    if o.border_width > 0.0 && o.border[3] > 0 {
        // The overlay window has no per-pixel alpha, so opacity fades the color toward dark.
        let a = o.border[3] as f32 / 255.0;
        let mix = |c: u8, s: u8| (c as f32 * a + s as f32 * (1.0 - a)) as u8;
        let col = Color32::from_rgb(mix(o.border[0], SHADOW.r()).max(SHADOW.r()), mix(o.border[1], SHADOW.g()).max(SHADOW.g()), mix(o.border[2], SHADOW.b()).max(SHADOW.b()));
        let w = o.border_width * scale;
        painter.rect_stroke(Rect::from_min_size(origin, size).shrink(w / 2.0), 3.0 * scale, Stroke::new(w, col), egui::StrokeKind::Inside);
    }
    for (r, data, top, col) in graphs {
        let r = r.translate(at.to_vec2());
        if data.len() < 2 {
            painter.hline(r.x_range(), r.bottom(), Stroke::new(1.0 * scale, col));
            continue;
        }
        let step = r.width() / (data.len() - 1) as f32;
        let pts: Vec<Pos2> = data.iter().enumerate().map(|(i, v)| Pos2::new(r.left() + i as f32 * step, r.bottom() - (v / top).clamp(0.0, 1.0) * r.height())).collect();
        if o.outline {
            painter.add(egui::Shape::line(pts.clone(), Stroke::new(3.0 * scale, SHADOW)));
        }
        painter.add(egui::Shape::line(pts, Stroke::new(1.3 * scale, col)));
    }
    let edge = (f * 0.07).max(1.0 * scale);
    for (p, g) in texts {
        let p = at + p.to_vec2();
        if o.outline {
            for d in [Vec2::new(edge, 0.0), Vec2::new(-edge, 0.0), Vec2::new(0.0, edge), Vec2::new(0.0, -edge), Vec2::splat(edge)] {
                painter.galley_with_override_text_color(p + d, g.clone(), SHADOW);
            }
        }
        painter.galley(p, g, Color32::WHITE);
    }
    size
}

pub fn clock() -> String {
    let (h, m, s) = crate::winapi::local_time();
    format!("{h:02}:{m:02}:{s:02}")
}

/// What the overlay window needs each frame besides its style.
pub struct Frame<'a> {
    /// False hides the window (kept alive, so showing it again is instant).
    pub visible: bool,
    /// Game window in physical screen pixels (left, top, right, bottom), or `None` for the screen corner.
    pub game_rect: Option<[i32; 4]>,
    pub live: Option<Live>,
    pub frame_times: &'a [f32],
    pub recording_secs: Option<f32>,
    pub alerts: &'a [String],
}

/// Set while the overlay window may fail to be created, so the crash log skips that panic.
pub static CREATING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Shows or hides the click-through overlay window. The window is created hidden at start and
/// kept (only hidden), and Windows' show/hide animation is off: it appears the moment a game
/// comes to the front.
pub fn show(ctx: &Context, history: &History, a: &Appearance, o: &OverlayStyle, fr: Frame) {
    let created_key = egui::Id::new("overlay-created");
    let created = ctx.data(|d| d.get_temp::<bool>(created_key)).unwrap_or(false);
    let empty = Snapshot::default();
    let snap = history.latest().unwrap_or(&empty);
    let z = ctx.zoom_factor();
    let ppp = ctx.pixels_per_point();
    let pos = match fr.game_rect {
        Some(r) => [r[0] as f32 / ppp + o.pos[0] / z, r[1] as f32 / ppp + o.pos[1] / z],
        None => [o.pos[0] / z, o.pos[1] / z],
    };
    let size_key = egui::Id::new("overlay-size");
    let size: Vec2 = ctx.data(|d| d.get_temp(size_key)).unwrap_or(Vec2::new(300.0, 200.0) / z);
    let builder = ViewportBuilder::default()
        .with_title(TITLE)
        .with_decorations(false)
        .with_always_on_top()
        .with_mouse_passthrough(true)
        .with_taskbar(false)
        // Windows uses a color key instead (see `winapi::prepare_overlay`).
        .with_transparent(!cfg!(windows))
        .with_visible(false)
        .with_position(pos)
        .with_inner_size(size);
    let content = Content { snap, history: Some(history), live: fr.live, frame_times: fr.frame_times, recording_secs: fr.recording_secs, clock: o.show_clock.then(clock), alerts: fr.alerts };
    let bad = a.level(Level::Bad);
    // eframe can create a window only inside its event handlers. While Petrolium's own window is
    // hidden or minimized it runs frames outside them, and creating the overlay then panics
    // ("the user callback was never called"). Catch that and try again next frame; created once
    // at start, the window is kept and this does not recur.
    CREATING.store(!created, std::sync::atomic::Ordering::Relaxed);
    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| ctx.show_viewport_immediate(ViewportId::from_hash_of("overlay"), builder, |ctx, _| {
        // Created hidden; shown only once the key color and no-animation are set on it.
        let ready_key = egui::Id::new("overlay-ready");
        let ready = ctx.data(|d| d.get_temp::<bool>(ready_key)).unwrap_or(false) || crate::winapi::prepare_overlay(TITLE, KEY);
        ctx.data_mut(|d| {
            d.insert_temp(ready_key, ready);
            d.insert_temp(created_key, true);
        });
        let shown_key = egui::Id::new("overlay-shown");
        let want_shown = fr.visible && ready;
        // The real window state wins: the foreground hook may have hidden it behind our back.
        let shown = crate::winapi::window_visible(TITLE).or(ctx.data(|d| d.get_temp::<bool>(shown_key)));
        if shown != Some(want_shown) {
            ctx.data_mut(|d| d.insert_temp(shown_key, want_shown));
            if !crate::winapi::show_window(TITLE, want_shown) {
                ctx.send_viewport_cmd(ViewportCommand::Visible(want_shown));
            }
        }
        crate::winapi::overlay_backdrop(TITLE, want_shown.then_some(o.bg));
        if !fr.visible {
            return;
        }
        // The builder only applies when the window is created; push later changes.
        let want = [size.x, size.y, pos[0], pos[1]];
        let key = egui::Id::new("overlay-geometry");
        if ctx.data(|d| d.get_temp::<[f32; 4]>(key)) != Some(want) {
            ctx.data_mut(|d| d.insert_temp(key, want));
            ctx.send_viewport_cmd(ViewportCommand::InnerSize(size));
            ctx.send_viewport_cmd(ViewportCommand::OuterPosition(pos.into()));
        }
        egui::CentralPanel::default().frame(egui::Frame::NONE).show(ctx, |ui| {
            let used = paint(ui.painter(), ui.max_rect().min, o, &content, 1.0 / z, bad, !cfg!(windows));
            if (used - size).length() > 0.5 {
                ui.ctx().data_mut(|d| d.insert_temp(size_key, used));
                ui.ctx().request_repaint();
            }
        });
    })));
    CREATING.store(false, std::sync::atomic::Ordering::Relaxed);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grouped_rows_merge_neighbours_of_one_group() {
        let o = OverlayStyle { stats: vec![Stat::Fps, Stat::FrameTime, Stat::GpuTemp, Stat::GpuUsage, Stat::Ram, Stat::Power], ..Default::default() };
        let r = rows(&o);
        let labels: Vec<&str> = r.iter().map(|r| r.label.as_str()).collect();
        // Power joins the GPU line even though RAM was ticked in between.
        assert_eq!(labels, ["FPS", "GPU", "RAM"]);
        assert_eq!(r[1].stats, [Stat::GpuTemp, Stat::GpuUsage, Stat::Power]);
    }

    #[test]
    fn ungrouped_is_one_row_per_stat_with_custom_names() {
        let mut o = OverlayStyle { stats: vec![Stat::GpuTemp, Stat::Fan], grouped: false, ..Default::default() };
        o.labels = vec![String::new(); Stat::ALL.len()];
        o.labels[Stat::Fan.index()] = "Case fan".into();
        let r = rows(&o);
        assert_eq!(r.len(), 2);
        assert_eq!(r[1].label, "Case fan");
        o.grouped = true;
        o.labels[Stat::GpuTemp.index()] = "RTX".into();
        assert_eq!(rows(&o)[0].label, "RTX");
    }

    #[test]
    fn grouped_lines_follow_the_labels() {
        let mut o = OverlayStyle { stats: vec![Stat::GpuTemp, Stat::GameVram, Stat::MemClock, Stat::VramMb], ..Default::default() };
        o.repair();
        // Game VRAM sits in GPU by default; labelled MEM it joins the MEM line.
        assert_eq!(rows(&o).iter().map(|r| r.label.as_str()).collect::<Vec<_>>(), ["GPU", "MEM"]);
        o.labels[Stat::GameVram.index()] = "MEM".into();
        let r = rows(&o);
        assert_eq!(r[1].stats, [Stat::GameVram, Stat::MemClock, Stat::VramMb]);
        // A new label makes a new line.
        o.labels[Stat::GameVram.index()] = " VRAM ".into();
        o.labels[Stat::VramMb.index()] = "VRAM".into();
        let r = rows(&o);
        assert_eq!(r.iter().map(|r| r.label.as_str()).collect::<Vec<_>>(), ["GPU", "VRAM", "MEM"]);
        assert_eq!(r[1].stats, [Stat::GameVram, Stat::VramMb]);
    }
}

#[cfg(test)]
mod more_tests {
    use super::*;
    use crate::theme::Show;

    #[test]
    fn graph_only_stats_and_cores_leave_the_text_lines() {
        let mut o = OverlayStyle { stats: vec![Stat::GpuTemp, Stat::FrameTime, Stat::Fps, Stat::CpuCores], ..Default::default() };
        o.repair();
        o.modes[Stat::FrameTime.index()] = Show::Graph;
        let r = rows(&o);
        assert_eq!(r.len(), 2); // GPU, FPS
        assert_eq!(r[1].stats, [Stat::Fps]);
        o.modes[Stat::FrameTime.index()] = Show::Both;
        assert_eq!(rows(&o)[1].stats, [Stat::FrameTime, Stat::Fps]);
    }

    #[test]
    fn core_labels_use_the_editable_name() {
        let mut o = OverlayStyle::default();
        o.repair();
        assert_eq!(core_labels(&o, 3), ["CPU1", "CPU2", "CPU3"]);
        o.labels[Stat::CpuCores.index()] = "C".into();
        assert_eq!(core_labels(&o, 2), ["C1", "C2"]);
    }
}
