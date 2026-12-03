//! The in-game overlay, drawn like Afterburner's: no box, outlined text, a colored name per line,
//! values in aligned columns with small units, a clock and a frame-time graph.
//! One painter routine draws it both in the overlay window and in the editor's preview.

use crate::fps::Live;
use crate::history::History;
use crate::sensors::{Snapshot, Stat};
use crate::theme::{Appearance, Level, OverlayStyle, color};
use eframe::egui::{self, Color32, Context, FontFamily, FontId, Painter, Pos2, Rect, Stroke, Vec2, ViewportBuilder, ViewportCommand, ViewportId};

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
        Stat::Fps => "FPS",
        Stat::FrameTime => "Frame time",
        Stat::Fps1Low => "1% low",
    }
}

/// Everything the overlay shows besides its style.
pub struct Content<'a> {
    pub snap: &'a Snapshot,
    pub live: Option<Live>,
    /// Recent frame times in ms, oldest first.
    pub frame_times: &'a [f32],
    /// Seconds recorded so far while Ctrl+Alt+B recording runs.
    pub recording_secs: Option<f32>,
    pub clock: Option<String>,
    pub alerts: &'a [String],
}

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
}

/// One overlay line: a name and the stats shown after it.
#[derive(Debug, PartialEq)]
pub struct Row {
    pub label: String,
    pub stats: Vec<Stat>,
}

/// Lines to draw. Grouped: all stats of a group share one line, placed where the group first
/// appears and named after it (or after its first stat's custom name, if the user gave one).
pub fn rows(o: &OverlayStyle) -> Vec<Row> {
    let mut out: Vec<Row> = Vec::new();
    for &stat in &o.stats {
        if o.grouped {
            if let Some(row) = out.iter_mut().find(|r| r.stats[0].group() == stat.group()) {
                row.stats.push(stat);
                continue;
            }
            let custom = o.labels.get(stat.index()).map(|l| l.trim()).filter(|l| !l.is_empty());
            out.push(Row { label: custom.unwrap_or(stat.group()).to_string(), stats: vec![stat] });
        } else {
            out.push(Row { label: o.label(stat).to_string(), stats: vec![stat] });
        }
    }
    out
}

fn unit(stat: Stat, grouped: bool) -> &'static str {
    match stat {
        Stat::Fps1Low if grouped => "1% low",
        _ => stat.unit().trim(),
    }
}

/// Draws the overlay with its top-left at `origin`. `scale` = points per screen pixel.
/// Returns the size it covers.
pub fn paint(painter: &Painter, origin: Pos2, o: &OverlayStyle, c: &Content, scale: f32, bad: Color32) -> Vec2 {
    let f = o.font_size * scale;
    let family = if o.mono { FontFamily::Monospace } else { FontFamily::Proportional };
    let big = FontId::new(f, family.clone());
    let small = FontId::new(f * 0.5, family);
    let pad = 4.0 * scale;
    let line_h = f * 1.12;
    let gap = f * 0.6;
    let value_c = color(o.value);
    let lay = |t: &str, font: &FontId, col: Color32| painter.layout_no_wrap(t.to_string(), font.clone(), col);

    // Text pieces placed relative to the content's top-left.
    let mut texts: Vec<(Pos2, std::sync::Arc<egui::Galley>)> = Vec::new();
    let mut y = 0.0;
    let mut width: f32 = 0.0;
    let mut line = |g: std::sync::Arc<egui::Galley>, y: &mut f32, h: f32| {
        width = width.max(g.size().x);
        texts.push((Pos2::new(0.0, *y), g));
        *y += h;
    };
    if let Some(t) = &c.clock {
        line(lay(t, &big, value_c), &mut y, line_h);
    }
    if let Some(secs) = c.recording_secs {
        line(lay(&format!("REC {secs:.0} s"), &big, bad), &mut y, line_h);
    }

    // Table: label column, then value columns aligned across lines.
    let table: Vec<_> = rows(o)
        .into_iter()
        .map(|r| {
            let label = lay(&r.label, &big, color(o.label_color(r.stats[0])));
            let cells: Vec<_> = r
                .stats
                .iter()
                .map(|s| {
                    let v = c.value(*s);
                    let unit = (o.show_units && v.is_some()).then(|| lay(unit(*s, o.grouped), &small, value_c));
                    (lay(&s.fmt(v, false), &big, value_c), unit)
                })
                .collect();
            (label, cells)
        })
        .collect();
    let label_w = table.iter().map(|r| r.0.size().x).fold(0.0, f32::max);
    let cols = table.iter().map(|r| r.1.len()).max().unwrap_or(0);
    let value_w: Vec<f32> = (0..cols).map(|j| table.iter().filter_map(|r| r.1.get(j)).map(|c| c.0.size().x).fold(0.0, f32::max)).collect();
    let unit_w: Vec<f32> = (0..cols).map(|j| table.iter().filter_map(|r| r.1.get(j)).filter_map(|c| c.1.as_ref()).map(|u| u.size().x).fold(0.0, f32::max)).collect();
    for (label, cells) in table {
        let mut x = label_w + gap;
        texts.push((Pos2::new(0.0, y), label));
        for (j, (v, u)) in cells.into_iter().enumerate() {
            let right = x + value_w[j];
            texts.push((Pos2::new(right - v.size().x, y), v));
            if let Some(u) = u {
                texts.push((Pos2::new(right + 1.0 * scale, y + f * 0.12), u));
            }
            x = right + unit_w[j] + gap;
        }
        width = width.max(x - gap);
        y += line_h;
    }

    let graph = (o.frametime_graph && c.frame_times.len() > 2).then(|| {
        let r = Rect::from_min_size(Pos2::new(0.0, y + f * 0.15), Vec2::new(width.max(f * 8.0), f * 1.6));
        let caption = lay("Frametime", &small, color(o.label_color(Stat::FrameTime)));
        y = r.bottom() + f * 0.05;
        texts.push((Pos2::new(0.0, y), caption));
        y += f * 0.6;
        width = width.max(r.width());
        r
    });
    for msg in c.alerts {
        let g = lay(msg, &small, bad);
        width = width.max(g.size().x);
        texts.push((Pos2::new(0.0, y), g));
        y += f * 0.6;
    }

    let size = Vec2::new(width + 2.0 * pad, y + 2.0 * pad);
    let at = origin + Vec2::splat(pad);
    if o.bg[3] > 0 {
        painter.rect_filled(Rect::from_min_size(origin, size), 3.0 * scale, color(o.bg));
    }
    if let Some(r) = graph {
        let r = r.translate(at.to_vec2());
        let ms = c.frame_times;
        let avg = ms.iter().sum::<f32>() / ms.len() as f32;
        let top = ms.iter().copied().fold(avg * 2.0, f32::max);
        let step = r.width() / (ms.len() - 1) as f32;
        let pts: Vec<Pos2> = ms.iter().enumerate().map(|(i, t)| Pos2::new(r.left() + i as f32 * step, r.bottom() - t / top * r.height())).collect();
        let col = color(o.label_color(Stat::FrameTime));
        if o.outline {
            painter.add(egui::Shape::line(pts.clone(), Stroke::new(3.0 * scale, Color32::from_black_alpha(160))));
        }
        painter.add(egui::Shape::line(pts, Stroke::new(1.3 * scale, col)));
    }
    let edge = (f * 0.07).max(1.0 * scale);
    for (p, g) in texts {
        let p = at + p.to_vec2();
        if o.outline {
            for d in [Vec2::new(edge, 0.0), Vec2::new(-edge, 0.0), Vec2::new(0.0, edge), Vec2::new(0.0, -edge), Vec2::splat(edge)] {
                painter.galley_with_override_text_color(p + d, g.clone(), Color32::BLACK);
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

/// Shows the click-through overlay window for one frame. `game_rect` is the game window in
/// physical screen pixels (left, top, right, bottom), or `None` to use the screen corner.
pub fn show(ctx: &Context, history: &History, a: &Appearance, o: &OverlayStyle, c_alerts: &[String], game_rect: Option<[i32; 4]>, live: Option<Live>, frame_times: &[f32], recording_secs: Option<f32>) {
    let Some(snap) = history.latest() else { return };
    let z = ctx.zoom_factor();
    let ppp = ctx.pixels_per_point();
    let pos = match game_rect {
        Some(r) => [r[0] as f32 / ppp + o.pos[0] / z, r[1] as f32 / ppp + o.pos[1] / z],
        None => [o.pos[0] / z, o.pos[1] / z],
    };
    let size_key = egui::Id::new("overlay-size");
    let size: Vec2 = ctx.data(|d| d.get_temp(size_key)).unwrap_or(Vec2::new(300.0, 200.0) / z);
    let builder = ViewportBuilder::default()
        .with_title("Petrolium overlay")
        .with_decorations(false)
        .with_transparent(true)
        .with_always_on_top()
        .with_mouse_passthrough(true)
        .with_taskbar(false)
        .with_position(pos)
        .with_inner_size(size);
    let content = Content { snap, live, frame_times, recording_secs, clock: o.show_clock.then(clock), alerts: c_alerts };
    let bad = a.level(Level::Bad);
    ctx.show_viewport_immediate(ViewportId::from_hash_of("overlay"), builder, |ctx, _| {
        // The builder only applies when the window is created; push later changes.
        let want = [size.x, size.y, pos[0], pos[1]];
        let key = egui::Id::new("overlay-geometry");
        if ctx.data(|d| d.get_temp::<[f32; 4]>(key)) != Some(want) {
            ctx.data_mut(|d| d.insert_temp(key, want));
            ctx.send_viewport_cmd(ViewportCommand::InnerSize(size));
            ctx.send_viewport_cmd(ViewportCommand::OuterPosition(pos.into()));
        }
        egui::CentralPanel::default().frame(egui::Frame::NONE).show(ctx, |ui| {
            let used = paint(ui.painter(), ui.max_rect().min, o, &content, 1.0 / z, bad);
            if (used - size).length() > 0.5 {
                ui.ctx().data_mut(|d| d.insert_temp(size_key, used));
                ui.ctx().request_repaint();
            }
        });
    });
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
}
