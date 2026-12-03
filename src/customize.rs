//! Settings screens: everything about how Petrolium and its overlay look.

use crate::overlay::Preset;
use crate::sensors::Stat;
use crate::profiles::Profile;
use crate::theme::{Appearance, Level, OverlayStyle, Rgba, Theme};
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

/// What the overlay tab edits besides the default style.
pub struct OverlayEdit<'a> {
    pub on: &'a mut bool,
    pub auto_show: &'a mut bool,
    pub autostart: &'a mut bool,
    pub profiles: &'a mut Vec<Profile>,
    /// 0 = default style, i + 1 = profile i.
    pub editing: &'a mut usize,
    /// Which style is on screen right now, for display.
    pub active: &'a str,
    pub hotkey_error: &'a str,
}

pub fn overlay_tab(ui: &mut Ui, a: &mut Appearance, e: OverlayEdit) {
    egui::ScrollArea::vertical().show(ui, |ui| {
        ui.checkbox(e.on, "Show overlay on screen");
        ui.checkbox(e.auto_show, "Show it automatically while a profile's game is in front");
        ui.checkbox(e.autostart, "Start Petrolium with Windows (hidden in the tray)");
        ui.label("Click-through and always on top. Works over windowed and borderless games, not exclusive fullscreen.");
        ui.label("Hotkeys: Ctrl+Alt+O shows/hides it. Ctrl+Alt+P cycles Auto, Default, then each profile.");
        if !e.hotkey_error.is_empty() {
            ui.colored_label(a.level(Level::Bad), e.hotkey_error);
        }
        ui.label(format!("In use now: {}", e.active));
        ui.add_space(8.0);

        ui.heading("Profiles");
        ui.label("Auto uses a profile while its program is the foreground window; otherwise the Default style.");
        ui.horizontal_wrapped(|ui| {
            ui.selectable_value(e.editing, 0, "Default");
            for (i, p) in e.profiles.iter().enumerate() {
                ui.selectable_value(e.editing, i + 1, &p.name);
            }
            if ui.button("+ New profile").clicked() {
                e.profiles.push(Profile { name: format!("Profile {}", e.profiles.len() + 1), style: a.overlay.clone(), ..Default::default() });
                *e.editing = e.profiles.len();
            }
        });
        *e.editing = (*e.editing).min(e.profiles.len());
        let o = match e.editing.checked_sub(1) {
            None => &mut a.overlay,
            Some(i) => {
                let mut delete = false;
                let p = &mut e.profiles[i];
                ui.horizontal(|ui| {
                    ui.label("Name");
                    ui.text_edit_singleline(&mut p.name);
                    ui.label("Program");
                    ui.add(egui::TextEdit::singleline(&mut p.exe).hint_text("game.exe"));
                    delete = ui.button("Delete").clicked();
                });
                if delete {
                    e.profiles.remove(i);
                    *e.editing = 0;
                    return;
                }
                &mut e.profiles[i].style
            }
        };
        overlay_style(ui, o);
    });
}

fn overlay_style(ui: &mut Ui, o: &mut OverlayStyle) {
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
    ui.collapsing("Rename rows", |ui| {
        o.labels.resize(Stat::ALL.len(), String::new());
        for stat in o.stats.clone() {
            ui.horizontal(|ui| {
                ui.add(egui::TextEdit::singleline(&mut o.labels[stat.index()]).hint_text(crate::overlay::short(stat)).desired_width(160.0));
                ui.label(stat.label());
            });
        }
    });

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
