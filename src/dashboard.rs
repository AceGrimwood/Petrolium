//! Big cards in plain words, and a history graph for the tapped one.

use crate::history::History;
use crate::sensors::{Snapshot, Stat};
use crate::words;
use eframe::egui::{self, Color32, RichText, Sense, Stroke, Ui, Vec2};
use egui_plot::{Line, Plot};

fn word_for(stat: Stat, v: f32, s: &Snapshot) -> (&'static str, Color32) {
    match stat {
        Stat::GpuTemp => words::gpu_temp(v, s.throttle.is_some()),
        Stat::GpuUsage | Stat::CpuUsage | Stat::Vram | Stat::Ram | Stat::PowerLimit => words::load(v),
        _ => ("", words::DIM),
    }
}

fn card(ui: &mut Ui, stat: Stat, s: &Snapshot, selected: bool) -> egui::Response {
    let value = stat.value(s);
    let (word, color) = value.map(|v| word_for(stat, v, s)).unwrap_or(("n/a", words::DIM));
    let stroke = if selected { Stroke::new(2.0, color) } else { Stroke::new(1.0, Color32::from_gray(60)) };
    egui::Frame::group(ui.style())
        .stroke(stroke)
        .inner_margin(12.0)
        .show(ui, |ui| {
            ui.set_min_size(Vec2::new(190.0, 96.0));
            ui.set_max_width(190.0);
            ui.vertical(|ui| {
                ui.label(RichText::new(stat.label()).color(words::DIM));
                ui.label(RichText::new(crate::words::fmt(value, stat.unit())).size(32.0).strong());
                if value.is_some() {
                    ui.label(RichText::new(word).color(color));
                } else {
                    ui.label(RichText::new(stat.missing_why()).small().color(words::DIM));
                }
            });
        })
        .response
        .interact(Sense::click())
}

pub fn show(ui: &mut Ui, history: &History, selected: &mut Stat) {
    let Some(s) = history.latest() else {
        ui.label("Waiting for first reading…");
        return;
    };
    if let Some(why) = &s.throttle {
        ui.colored_label(words::BAD, format!("GPU is throttling: {why}"));
    }
    ui.horizontal_wrapped(|ui| {
        for stat in Stat::ALL {
            if card(ui, stat, s, *selected == stat).clicked() {
                *selected = stat;
            }
        }
    });
    ui.add_space(8.0);
    ui.label(RichText::new("Not available through the safe read-only API: GPU hotspot temp, GPU voltage, CPU temp, FPS (benchmark has its own).").small().color(words::DIM));
    ui.add_space(8.0);

    let stat = *selected;
    ui.heading(format!("{} — history", stat.label()));
    let pts = history.series(|s| stat.value(s));
    Plot::new("history")
        .height(220.0)
        .allow_scroll(false)
        .x_axis_label("seconds since start")
        .y_axis_label(stat.unit().trim())
        .show(ui, |p| p.line(Line::new(stat.label(), pts)));
}
