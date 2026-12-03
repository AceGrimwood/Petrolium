//! Always-on-top, click-through stats window. Works over windowed/borderless games.

use crate::history::History;
use crate::sensors::Stat;
use eframe::egui::{self, Color32, Context, RichText, ViewportBuilder, ViewportId};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Preset {
    Minimal,
    #[default]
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

/// Draws the overlay for one frame. Call only while the overlay is switched on.
pub fn show(ctx: &Context, history: &History, preset: Preset, alerts: &[String]) {
    let Some(s) = history.latest() else { return };
    let stats = preset.stats();
    let height = 14.0 + 20.0 * (stats.len() + alerts.len()) as f32;
    let builder = ViewportBuilder::default()
        .with_title("Petrolium overlay")
        .with_decorations(false)
        .with_transparent(true)
        .with_always_on_top()
        .with_mouse_passthrough(true)
        .with_taskbar(false)
        .with_position([20.0, 20.0])
        .with_inner_size([210.0, height]);
    ctx.show_viewport_immediate(ViewportId::from_hash_of("overlay"), builder, |ctx, _| {
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(Color32::from_black_alpha(150)).inner_margin(6.0))
            .show(ctx, |ui| {
                ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
                for stat in stats {
                    let v = crate::words::fmt(stat.value(s), stat.unit());
                    ui.label(RichText::new(format!("{:<10}{v:>9}", short(*stat))).monospace().color(Color32::WHITE));
                }
                for a in alerts {
                    ui.label(RichText::new(a).small().color(crate::words::BAD));
                }
            });
    });
}

fn short(s: Stat) -> &'static str {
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
