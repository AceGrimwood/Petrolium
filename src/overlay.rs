//! Always-on-top, click-through stats window. Works over windowed/borderless games.

use crate::history::History;
use crate::sensors::Stat;
use crate::theme::{Appearance, Level, OverlayStyle, color};
use eframe::egui::{self, Align, Context, Layout, RichText, ViewportBuilder, ViewportCommand, ViewportId};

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
            Preset::Minimal => &[Stat::GpuTemp, Stat::GpuUsage],
            Preset::Detailed => &[
                Stat::GpuTemp, Stat::GpuUsage, Stat::CoreClock, Stat::MemClock, Stat::Vram, Stat::Power,
                Stat::CpuUsage, Stat::Ram,
            ],
            Preset::Esports => &[Stat::GpuUsage, Stat::GpuTemp, Stat::CpuUsage],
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
    }
}

const MARGIN: f32 = 6.0;

/// Draws the overlay for one frame. Call only while the overlay is switched on.
pub fn show(ctx: &Context, history: &History, a: &Appearance, o: &OverlayStyle, alerts: &[String]) {
    let Some(s) = history.latest() else { return };
    let rows = (o.stats.len() + alerts.len()) as f32;
    let size = [o.width, rows * (o.font_size * 1.3 + 1.0) + 2.0 * MARGIN];
    let id = ViewportId::from_hash_of("overlay");
    let builder = ViewportBuilder::default()
        .with_title("Petrolium overlay")
        .with_decorations(false)
        .with_transparent(true)
        .with_always_on_top()
        .with_mouse_passthrough(true)
        .with_taskbar(false)
        .with_position(o.pos)
        .with_inner_size(size);
    ctx.show_viewport_immediate(id, builder, |ctx, _| {
        // The builder only applies when the window is created; push later changes.
        let want = [size[0], size[1], o.pos[0], o.pos[1]];
        let key = egui::Id::new("overlay-geometry");
        if ctx.data(|d| d.get_temp::<[f32; 4]>(key)) != Some(want) {
            ctx.data_mut(|d| d.insert_temp(key, want));
            ctx.send_viewport_cmd(ViewportCommand::InnerSize(size.into()));
            ctx.send_viewport_cmd(ViewportCommand::OuterPosition(o.pos.into()));
        }
        egui::CentralPanel::default().frame(egui::Frame::new().fill(color(o.bg)).inner_margin(MARGIN)).show(ctx, |ui| {
            ui.spacing_mut().item_spacing.y = 1.0;
            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
            for stat in &o.stats {
                let unit = if o.show_units { stat.unit() } else { "" };
                let v = crate::words::fmt(stat.value(s), unit);
                ui.horizontal(|ui| {
                    ui.label(RichText::new(o.label(*stat)).size(o.font_size).color(color(o.label)));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(RichText::new(v).size(o.font_size).strong().color(color(o.value)));
                    });
                });
            }
            for msg in alerts {
                ui.label(RichText::new(msg).size(o.font_size * 0.8).color(a.level(Level::Bad)));
            }
        });
    });
}
