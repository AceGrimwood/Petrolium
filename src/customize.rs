//! Settings screens: everything about how Petrolium and its overlay look.

use crate::overlay::Preset;
use crate::sensors::Stat;
use crate::theme::{Appearance, Rgba, Theme};
use eframe::egui::{self, Ui};

fn pick(ui: &mut Ui, label: &str, c: &mut Rgba) {
    ui.horizontal(|ui| {
        ui.color_edit_button_srgba_unmultiplied(c);
        ui.label(label);
    });
}

/// `scale_edit` holds the slider value; the zoom is applied on release so the slider doesn't move under the mouse.
pub fn appearance_tab(ui: &mut Ui, a: &mut Appearance, scale_edit: &mut f32) {
    egui::ScrollArea::vertical().show(ui, |ui| {
        ui.heading("Theme");
        ui.horizontal_wrapped(|ui| {
            for t in Theme::ALL {
                if ui.button(t.name()).clicked() {
                    a.set_theme(t);
                }
            }
            if ui.button("Reset everything").clicked() {
                *a = Appearance::default();
                *scale_edit = a.ui_scale;
            }
        });
        ui.label("Themes replace colors only. Edit any color below afterwards.");

        ui.add_space(8.0);
        ui.heading("Interface");
        let r = ui.add(egui::Slider::new(scale_edit, 0.75..=2.0).text("UI scale"));
        if r.drag_stopped() || (r.lost_focus() && !r.dragged()) {
            a.ui_scale = *scale_edit;
        }
        ui.add(egui::Slider::new(&mut a.font_size, 10.0..=24.0).text("Font size"));
        ui.add(egui::Slider::new(&mut a.rounding, 0.0..=12.0).text("Corner rounding"));

        ui.add_space(8.0);
        ui.heading("Colors");
        egui::Grid::new("colors").num_columns(2).show(ui, |ui| {
            pick(ui, "Window background", &mut a.window_bg);
            pick(ui, "Panels / buttons", &mut a.panel_bg);
            ui.end_row();
            pick(ui, "Accent / hover", &mut a.accent);
            pick(ui, "Text", &mut a.text);
            ui.end_row();
            pick(ui, "Dim text", &mut a.dim);
            pick(ui, "Good (cool, light)", &mut a.good);
            ui.end_row();
            pick(ui, "Warning (warm, busy)", &mut a.warn);
            pick(ui, "Bad (hot, throttling)", &mut a.bad);
            ui.end_row();
        });

        ui.add_space(8.0);
        ui.heading("Graphs");
        ui.add(egui::Slider::new(&mut a.graph_height, 40.0..=240.0).text("Height (px)"));
        ui.add(egui::Slider::new(&mut a.graph_seconds, 30.0..=3600.0).logarithmic(true).text("Time window (s)"));
        ui.add(egui::Slider::new(&mut a.graph_line_width, 0.5..=5.0).text("Line width"));
        ui.checkbox(&mut a.graph_fill, "Fill under the line");
        egui::Grid::new("gcolors").num_columns(2).show(ui, |ui| {
            pick(ui, "Graph background", &mut a.graph_bg);
            pick(ui, "Grid lines", &mut a.grid);
            ui.end_row();
        });
        ui.label("Line color per stat:");
        a.repair();
        ui.horizontal_wrapped(|ui| {
            for stat in Stat::ALL {
                ui.color_edit_button_srgba_unmultiplied(&mut a.graph_colors[stat.index()]);
                ui.label(stat.label());
                ui.add_space(8.0);
            }
        });
        if ui.button("Use the accent color for every line").clicked() {
            let accent = a.accent;
            a.graph_colors.iter_mut().for_each(|c| *c = accent);
        }
    });
}

pub fn overlay_tab(ui: &mut Ui, a: &mut Appearance, on: &mut bool) {
    let o = &mut a.overlay;
    ui.checkbox(on, "Show overlay on screen");
    ui.label("Click-through and always on top. Works over windowed and borderless games, not exclusive fullscreen.");
    ui.add_space(8.0);
    ui.heading("Stats shown");
    ui.horizontal(|ui| {
        ui.label("Presets:");
        for p in Preset::ALL {
            if ui.button(p.name()).clicked() {
                o.stats = p.stats().to_vec();
            }
        }
    });
    ui.horizontal_wrapped(|ui| {
        for stat in Stat::ALL {
            let mut shown = o.stats.contains(&stat);
            if ui.checkbox(&mut shown, stat.label()).changed() {
                if shown {
                    o.stats.push(stat);
                } else {
                    o.stats.retain(|s| *s != stat);
                }
            }
        }
    });
    ui.label("Order = the order you ticked them. Untick and re-tick to move a stat to the bottom.");

    ui.add_space(8.0);
    ui.heading("Look");
    ui.add(egui::Slider::new(&mut o.font_size, 8.0..=40.0).text("Text size"));
    ui.add(egui::Slider::new(&mut o.width, 120.0..=500.0).text("Width"));
    ui.horizontal(|ui| {
        ui.label("Position (px from top-left):");
        ui.add(egui::DragValue::new(&mut o.pos[0]).range(0.0..=7680.0).prefix("x "));
        ui.add(egui::DragValue::new(&mut o.pos[1]).range(0.0..=4320.0).prefix("y "));
    });
    ui.checkbox(&mut o.show_units, "Show units (°C, %, MHz…)");
    egui::Grid::new("ocolors").num_columns(3).show(ui, |ui| {
        pick(ui, "Label color", &mut o.label);
        pick(ui, "Value color", &mut o.value);
        pick(ui, "Background (alpha = see-through)", &mut o.bg);
        ui.end_row();
    });
}
