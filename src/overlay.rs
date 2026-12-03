//! Always-on-top, click-through stats window in the game's corner. Works over windowed/borderless games.

use crate::fps::Live;
use crate::history::History;
use crate::sensors::Stat;
use crate::theme::{Appearance, Level, OverlayStyle, color};
use eframe::egui::{self, Align2, Context, FontId, RichText, ViewportBuilder, ViewportCommand, ViewportId};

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
            Preset::Detailed => "Detailed",
            Preset::Esports => "Esports",
        }
    }

    pub fn stats(self) -> &'static [Stat] {
        match self {
            Preset::Minimal => &[Stat::Fps, Stat::GpuTemp, Stat::GpuUsage],
            Preset::Detailed => &[
                Stat::Fps, Stat::FrameTime, Stat::Fps1Low, Stat::GpuUsage, Stat::GpuTemp, Stat::CoreClock, Stat::Power,
                Stat::MemClock, Stat::Vram, Stat::CpuUsage, Stat::CpuClock, Stat::Ram,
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
        Stat::MemClock => "Mem",
        Stat::Vram => "VRAM",
        Stat::Fan => "Fan",
        Stat::Power => "Power",
        Stat::PowerLimit => "Power cap",
        Stat::CpuUsage => "CPU use",
        Stat::CpuClock => "CPU clock",
        Stat::Ram => "RAM",
        Stat::Fps => "FPS",
        Stat::FrameTime => "Frame time",
        Stat::Fps1Low => "1% low",
    }
}

const MARGIN: f32 = 6.0;

/// What the overlay knows about the game in front.
pub struct Game {
    /// Game window in physical screen pixels (left, top, right, bottom); `None` = no game in front.
    pub rect: Option<[i32; 4]>,
    pub live: Option<Live>,
    /// Recent frame times in ms, oldest first.
    pub frame_times: Vec<f32>,
    /// Seconds recorded so far while Ctrl+Alt+B recording runs.
    pub recording_secs: Option<f32>,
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
        Stat::Fps1Low if grouped => " 1% low",
        _ => stat.unit(),
    }
}

/// Draws the overlay for one frame. Call only while it should be on screen.
pub fn show(ctx: &Context, history: &History, a: &Appearance, o: &OverlayStyle, alerts: &[String], game: &Game) {
    let Some(snap) = history.latest() else { return };
    // Sizes are meant in screen pixels: undo the app's UI scale, which the overlay shares.
    let z = ctx.zoom_factor();
    let (font, margin) = (o.font_size / z, MARGIN / z);
    let ppp = ctx.pixels_per_point();
    let pos = match game.rect {
        Some(r) => [r[0] as f32 / ppp + o.pos[0] / z, r[1] as f32 / ppp + o.pos[1] / z],
        None => [o.pos[0] / z, o.pos[1] / z],
    };
    let height_key = egui::Id::new("overlay-height");
    let height = ctx.data(|d| d.get_temp::<f32>(height_key)).unwrap_or(200.0 / z);
    let size = [o.width / z, height];
    let id = ViewportId::from_hash_of("overlay");
    let builder = ViewportBuilder::default()
        .with_title("Petrolium overlay")
        .with_decorations(false)
        .with_transparent(true)
        .with_always_on_top()
        .with_mouse_passthrough(true)
        .with_taskbar(false)
        .with_position(pos)
        .with_inner_size(size);
    let value = |stat: Stat| match (stat, game.live) {
        (Stat::Fps, Some(l)) => Some(l.fps),
        (Stat::FrameTime, Some(l)) => Some(l.frametime_ms),
        (Stat::Fps1Low, Some(l)) => Some(l.low_1pct),
        (Stat::Fps | Stat::FrameTime | Stat::Fps1Low, None) => None,
        _ => stat.value(snap),
    };
    ctx.show_viewport_immediate(id, builder, |ctx, _| {
        // The builder only applies when the window is created; push later changes.
        let want = [size[0], size[1], pos[0], pos[1]];
        let key = egui::Id::new("overlay-geometry");
        if ctx.data(|d| d.get_temp::<[f32; 4]>(key)) != Some(want) {
            ctx.data_mut(|d| d.insert_temp(key, want));
            ctx.send_viewport_cmd(ViewportCommand::InnerSize(size.into()));
            ctx.send_viewport_cmd(ViewportCommand::OuterPosition(pos.into()));
        }
        egui::CentralPanel::default().frame(egui::Frame::new().fill(color(o.bg)).inner_margin(margin)).show(ctx, |ui| {
            ui.spacing_mut().item_spacing = egui::vec2(font * 0.4, 1.0);
            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
            let (label_c, value_c) = (color(o.label), color(o.value));
            let top = ui.max_rect().top();
            if let Some(secs) = game.recording_secs {
                ui.label(RichText::new(format!("REC {secs:.0} s  (Ctrl+Alt+B stops)")).size(font).strong().color(a.level(Level::Bad)));
            }
            egui::Grid::new("overlay-rows").num_columns(2).spacing([font * 0.8, 1.0]).show(ui, |ui| {
                for row in rows(o) {
                    ui.label(RichText::new(&row.label).size(font).strong().color(label_c));
                    ui.horizontal(|ui| {
                        for stat in row.stats {
                            ui.spacing_mut().item_spacing.x = 0.0;
                            let v = value(stat);
                            ui.label(RichText::new(stat.fmt(v, false)).size(font).strong().color(value_c));
                            if o.show_units && v.is_some() {
                                ui.label(RichText::new(unit(stat, o.grouped)).size(font * 0.7).color(value_c));
                            }
                            ui.add_space(font * 0.7);
                        }
                    });
                    ui.end_row();
                }
            });
            if o.frametime_graph && game.frame_times.len() > 2 {
                frametime_graph(ui, &game.frame_times, font, label_c, value_c);
            }
            for msg in alerts {
                ui.label(RichText::new(msg).size(font * 0.8).color(a.level(Level::Bad)));
            }
            let used = ui.cursor().top() - top + 2.0 * margin;
            if (used - height).abs() > 0.5 {
                ui.ctx().data_mut(|d| d.insert_temp(height_key, used));
                ui.ctx().request_repaint();
            }
        });
    });
}

/// Afterburner-style frame-time line: flat means smooth, spikes are stutters.
fn frametime_graph(ui: &mut egui::Ui, ms: &[f32], font: f32, label: egui::Color32, line: egui::Color32) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), font * 3.0), egui::Sense::hover());
    let p = ui.painter_at(rect);
    p.rect_filled(rect, 0.0, egui::Color32::from_black_alpha(90));
    let avg = ms.iter().sum::<f32>() / ms.len() as f32;
    let top = ms.iter().copied().fold(avg * 2.0, f32::max);
    let step = rect.width() / (ms.len() - 1) as f32;
    let pts: Vec<egui::Pos2> = ms.iter().enumerate().map(|(i, t)| egui::pos2(rect.left() + i as f32 * step, rect.bottom() - t / top * rect.height())).collect();
    p.add(egui::Shape::line(pts, egui::Stroke::new(1.2, line)));
    p.text(rect.left_top() + egui::vec2(2.0, 1.0), Align2::LEFT_TOP, format!("Frametime {top:.0} ms"), FontId::proportional(font * 0.65), label);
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
