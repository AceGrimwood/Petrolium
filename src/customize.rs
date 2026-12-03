//! Settings screens: everything about how Petrolium and its overlay look.

use crate::overlay::Preset;
use crate::sensors::Stat;
use crate::fps::Status;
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
        ui.horizontal(|ui| {
            ui.label("Font:");
            crate::fonts::picker(ui, "ui-font", &mut a.font);
        });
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
            for stat in Stat::by_group() {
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
    pub enabled: &'a mut bool,
    pub always_show: &'a mut bool,
    pub busy_windows: &'a mut bool,
    /// Programs with a window open right now.
    pub open_programs: &'a [String],
    pub autostart: &'a mut bool,
    /// Programs the overlay appears over.
    pub games: &'a mut Vec<String>,
    /// Games RivaTuner draws the overlay into, instead of Petrolium's window.
    pub rtss_games: &'a mut Vec<String>,
    /// RivaTuner's state, for display.
    pub rtss_state: crate::rtss::State,
    pub profiles: &'a mut Vec<Profile>,
    /// 0 = default style, i + 1 = profile i.
    pub editing: &'a mut usize,
    /// Which style is on screen right now, for display.
    pub active: &'a str,
    pub hotkey_error: &'a str,
    pub fps_status: &'a Status,
    /// Programs drawing frames right now: pid, program, FPS.
    pub rendering: &'a [(u32, String, f32)],
    /// Set when the user asks to try FPS capture again.
    pub restart_fps: &'a mut bool,
    pub open_editor: &'a mut bool,
    pub note: &'a mut String,
}

fn fps_section(ui: &mut Ui, a: &Appearance, e: &mut OverlayEdit) {
    ui.heading("FPS capture");
    match e.fps_status {
        Status::Starting => {
            ui.label("Started. Waiting for a program to draw frames…");
        }
        Status::Running => {
            ui.colored_label(a.level(Level::Good), "Running.");
        }
        Status::NoPermission => {
            ui.colored_label(a.level(Level::Warn), "Windows only lets administrators and members of \"Performance Log Users\" read frame events.");
            ui.label("Either run Petrolium as administrator, or add yourself to that group once (one admin prompt), then sign out and back in.");
            ui.horizontal(|ui| {
                if ui.button("Add me to Performance Log Users").clicked() {
                    *e.note = match crate::winapi::request_fps_permission() {
                        Ok(()) => "Done once you confirm the prompt. Sign out of Windows and back in, then FPS works.".into(),
                        Err(err) => err,
                    };
                }
                if ui.button("Try again").clicked() {
                    *e.restart_fps = true;
                }
            });
        }
        Status::Failed(why) => {
            ui.colored_label(a.level(Level::Bad), format!("FPS capture stopped: {why}"));
            if ui.button("Try again").clicked() {
                *e.restart_fps = true;
            }
        }
    }
    ui.label(crate::fps::source_help());
    if let Some(opt) = crate::fps::launch_option() {
        ui.horizontal(|ui| {
            ui.monospace(opt);
            if ui.button("Copy").clicked() {
                ui.ctx().copy_text(opt.to_string());
            }
        });
    }
    if let Some(missing) = crate::fps::setup_missing() {
        ui.colored_label(a.level(Level::Warn), missing);
    }
    if !e.note.is_empty() {
        ui.label(e.note.as_str());
    }
    ui.label("Programs drawing frames now (fullscreen ones count as games automatically; add windowed games):");
    // Fixed height, so the tab does not jump as programs come and go.
    egui::Frame::group(ui.style()).show(ui, |ui| {
        egui::ScrollArea::vertical().id_salt("rendering").auto_shrink([false, false]).max_height(120.0).show(ui, |ui| {
            if e.rendering.is_empty() {
                ui.weak("None right now.");
            }
            egui::Grid::new("rendering").striped(true).show(ui, |ui| {
                for (_, exe, fps) in e.rendering {
                    ui.label(exe);
                    ui.label(format!("{fps:.0} FPS"));
                    if !crate::profiles::is_game(e.games, e.profiles, Some(exe)) && ui.button("Add as game").clicked() {
                        e.games.push(exe.clone());
                    }
                    rtss_toggle(ui, e.games, e.rtss_games, exe);
                    ui.end_row();
                }
            });
        });
    });
}

/// "Inject RTSS" for one program: RivaTuner draws its overlay inside the game (works in
/// exclusive fullscreen). Turning it on also puts the program on the games list.
fn rtss_toggle(ui: &mut Ui, games: &mut Vec<String>, rtss_games: &mut Vec<String>, exe: &str) {
    if !cfg!(windows) {
        return;
    }
    let on = rtss_games.iter().any(|g| g.eq_ignore_ascii_case(exe));
    let tip = "RivaTuner Statistics Server draws the overlay inside this game, also in exclusive fullscreen. Needs RivaTuner (free, guru3d.com); Petrolium starts it (admin prompt) when the game comes up.";
    if ui.selectable_label(on, "Inject RTSS").on_hover_text(tip).clicked() {
        if on {
            rtss_games.retain(|g| !g.eq_ignore_ascii_case(exe));
        } else {
            rtss_games.push(exe.to_string());
            if !games.iter().any(|g| g.eq_ignore_ascii_case(exe)) {
                games.push(exe.to_string());
            }
            // Running before the game starts drawing is what lets RivaTuner hook it.
            if crate::rtss::installed() && !crate::rtss::running() {
                std::thread::spawn(|| crate::rtss::start(true));
            }
        }
    }
}

pub fn overlay_tab(ui: &mut Ui, a: &mut Appearance, mut e: OverlayEdit) {
    egui::ScrollArea::vertical().show(ui, |ui| {
        ui.checkbox(e.enabled, "Show the overlay over games (Ctrl+Alt+O)");
        ui.checkbox(e.always_show, "Always show it, also when no game is in front");
        ui.checkbox(e.busy_windows, "Guess windowed games too: any program drawing 24+ FPS, except browsers and media apps (off: only fullscreen games and your list)");
        ui.checkbox(e.autostart, if cfg!(windows) { "Start Petrolium with Windows (hidden in the tray)" } else { "Start Petrolium when you sign in" });
        ui.label("A game is a program drawing frames that fills its screen, or one on your Games list below. The overlay sits in its top-left corner.");
        ui.label("Works over windowed and borderless games, not exclusive fullscreen.");
        ui.label("Hotkeys: Ctrl+Alt+O on/off. Ctrl+Alt+P cycles Auto, Default, then each profile. Ctrl+Alt+B records a benchmark of the game.");
        if !e.hotkey_error.is_empty() {
            ui.colored_label(a.level(Level::Bad), e.hotkey_error);
        }
        ui.label(format!("In use now: {}", e.active));
        ui.add_space(8.0);
        ui.heading("Polling");
        ui.add(egui::Slider::new(&mut a.poll_ms, 200..=5000).logarithmic(true).suffix(" ms").text("Sensor polling interval"));
        ui.label("How often sensors (and the overlay's numbers) update. Lower is smoother, at a little more CPU.");
        ui.add_space(8.0);
        fps_section(ui, a, &mut e);
        ui.add_space(8.0);

        ui.heading("Games");
        ui.label("The overlay always shows over these when they are in front, windowed or not.");
        ui.horizontal(|ui| {
            ui.label("Add an open window:");
            egui::ComboBox::from_id_salt("add-open").selected_text("Choose a program").show_ui(ui, |ui| {
                let fresh: Vec<String> = e.open_programs.iter().filter(|x| !crate::profiles::is_game(e.games, e.profiles, Some(x))).cloned().collect();
                for exe in fresh {
                    if ui.selectable_label(false, &exe).clicked() {
                        e.games.push(exe);
                    }
                }
            });
        });
        let mut remove = None;
        let games = e.games.clone();
        egui::Grid::new("games").striped(true).show(ui, |ui| {
            for (i, g) in games.iter().enumerate() {
                ui.label(g);
                rtss_toggle(ui, e.games, e.rtss_games, g);
                if ui.small_button("Remove").clicked() {
                    remove = Some(i);
                }
                ui.end_row();
            }
        });
        if let Some(i) = remove {
            let g = e.games.remove(i);
            e.rtss_games.retain(|r| !r.eq_ignore_ascii_case(&g));
        }
        if !e.rtss_games.is_empty() {
            use crate::rtss::State;
            ui.horizontal_wrapped(|ui| match e.rtss_state {
                State::NotInstalled => {
                    ui.colored_label(a.level(Level::Warn), "Inject RTSS needs RivaTuner Statistics Server (free). Until it is installed, Petrolium's own overlay is used.");
                    if ui.button("Get RivaTuner").clicked() {
                        ui.ctx().open_url(egui::OpenUrl::new_tab(crate::rtss::DOWNLOAD));
                    }
                }
                State::NeedsSetup => {
                    ui.colored_label(a.level(Level::Warn), "RivaTuner needs admin rights to start. Set up once, then Petrolium starts it with no prompts, like Afterburner.");
                    if ui.button("Set up RivaTuner").clicked() {
                        std::thread::spawn(|| crate::rtss::start(true));
                    }
                }
                State::Ready => _ = ui.label("RivaTuner starts with Petrolium (no prompt). Start it before the game, or restart the game once."),
                State::Running => _ = ui.label("RivaTuner is running. Games started before it need one restart to get the overlay."),
            });
        }
        ui.add_space(8.0);

        ui.heading("Look");
        ui.label("Every game uses the Default look. Optional: a profile gives one program its own look (Auto picks it while that program is in front).");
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
        overlay_style(ui, o, e.open_editor);
    });
}

fn overlay_style(ui: &mut Ui, o: &mut OverlayStyle, open_editor: &mut bool) {
    if ui.add(egui::Button::new(egui::RichText::new("Open overlay editor (fullscreen)").heading())).clicked() {
        *open_editor = true;
    }
    ui.label("Drag the overlay into place, drag stats into order, rename and recolor them, change font and size. Live preview.");
    ui.horizontal(|ui| {
        ui.label("Quick presets:");
        for p in Preset::ALL {
            if ui.button(p.name()).clicked() {
                o.stats = p.stats().to_vec();
            }
        }
    });
}
