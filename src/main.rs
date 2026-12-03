mod alerts;
mod benchmark;
mod customize;
mod dashboard;
mod history;
mod overlay;
mod sensors;
mod store;
mod theme;
mod words;

use eframe::egui;
use serde::{Deserialize, Serialize};
use std::sync::mpsc::Receiver;

#[derive(Default, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Settings {
    appearance: theme::Appearance,
    alerts: alerts::Alerts,
}

#[derive(PartialEq)]
enum Tab {
    Dashboard,
    Overlay,
    Benchmark,
    History,
    Alerts,
    Appearance,
}

struct App {
    rx: Receiver<sensors::Snapshot>,
    gpu_name: String,
    history: history::History,
    tab: Tab,
    selected: sensors::Stat,
    settings: Settings,
    /// What is on disk / applied, to notice changes.
    saved: Settings,
    scale_edit: f32,
    overlay_on: bool,
    bench: benchmark::Benchmark,
    /// Window size before a benchmark enlarged it.
    size_before_bench: Option<egui::Vec2>,
    runs: Vec<benchmark::Run>,
    note: String,
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let (tx, rx) = std::sync::mpsc::channel();
        let ctx = cc.egui_ctx.clone();
        let gpu_name = sensors::spawn(tx, move || ctx.request_repaint()).unwrap_or_else(|| "No NVIDIA GPU found".into());
        let mut settings: Settings = store::load("settings.json");
        settings.appearance.repair();
        theme::apply(&cc.egui_ctx, &settings.appearance);
        Self {
            rx,
            gpu_name,
            history: Default::default(),
            tab: Tab::Dashboard,
            selected: sensors::Stat::GpuTemp,
            scale_edit: settings.appearance.ui_scale,
            saved: settings.clone(),
            settings,
            overlay_on: false,
            bench: Default::default(),
            size_before_bench: None,
            runs: store::load("benchmarks.json"),
            note: String::new(),
        }
    }

    fn drain_samples(&mut self) {
        while let Ok(s) = self.rx.try_recv() {
            self.bench.on_sample(&s);
            self.history.push(s);
        }
    }

    fn tab_button(&mut self, ui: &mut egui::Ui, tab: Tab, name: &str) {
        if ui.selectable_label(self.tab == tab, name).clicked() {
            self.tab = tab;
        }
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.drain_samples();
        let ctx = ui.ctx().clone();
        let firing = self.history.latest().map(|s| self.settings.alerts.firing(s)).unwrap_or_default();

        egui::Panel::top("tabs").show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.heading("Petrolium");
                ui.label(&self.gpu_name);
            });
            // Own row + scroll: at a large UI scale the tabs must never become unreachable.
            egui::ScrollArea::horizontal().id_salt("tab-scroll").show(ui, |ui| {
                ui.horizontal(|ui| {
                    self.tab_button(ui, Tab::Dashboard, "Dashboard");
                    self.tab_button(ui, Tab::Overlay, "Overlay");
                    self.tab_button(ui, Tab::Benchmark, "Benchmark");
                    self.tab_button(ui, Tab::History, "History");
                    self.tab_button(ui, Tab::Alerts, "Alerts");
                    self.tab_button(ui, Tab::Appearance, "Appearance");
                });
            });
            for msg in &firing {
                ui.colored_label(self.settings.appearance.level(theme::Level::Bad), format!("⚠ {msg}"));
            }
        });

        egui::CentralPanel::default().show(ui, |ui| match self.tab {
            Tab::Dashboard => dashboard::show(ui, &mut self.settings.appearance, &self.history, &mut self.selected),
            Tab::Overlay => customize::overlay_tab(ui, &mut self.settings.appearance, &mut self.overlay_on),
            Tab::Benchmark => {
                if self.bench.running() {
                    ui.add(egui::ProgressBar::new(self.bench.progress()).text("Running… keep this window visible"));
                    let mut finished = false;
                    if ui.button("Cancel").clicked() {
                        self.bench.cancel();
                        finished = true;
                    } else if let Some(run) = self.bench.frame(ui, &self.gpu_name) {
                        self.runs.push(run);
                        store::save("benchmarks.json", &self.runs);
                        finished = true;
                    }
                    if finished {
                        if let Some(size) = self.size_before_bench.take() {
                            ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(size));
                        }
                    }
                } else {
                    ui.label(format!("Draws a fixed scene for {} s and records FPS, temperature, power and throttling.", benchmark::DURATION.as_secs()));
                    if ui.button("Start benchmark").clicked() {
                        self.size_before_bench = ctx.input(|i| i.viewport().inner_rect).map(|r| r.size());
                        ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(benchmark::SCENE + egui::vec2(40.0, 160.0)));
                        self.bench.start();
                    }
                    ui.add_space(8.0);
                    egui::ScrollArea::both().show(ui, |ui| benchmark::show_runs(ui, &self.runs));
                }
            }
            Tab::History => {
                ui.label("Recorded while the app is open (last hour, 1 sample per second).");
                ui.horizontal_wrapped(|ui| {
                    for stat in sensors::Stat::ALL {
                        ui.selectable_value(&mut self.selected, stat, stat.label());
                    }
                });
                if self.history.latest().is_some_and(|s| self.selected.value(s).is_some()) {
                    dashboard::graph(ui, &self.settings.appearance, &self.history, self.selected, 260.0, self.history.latest().map_or(60.0, |s| s.t as f32).max(60.0));
                } else {
                    ui.label("No data for this stat on this system.");
                }
                if ui.button("Export CSV").clicked() {
                    let secs = self.history.latest().map_or(0.0, |s| s.t);
                    let path = store::path(&format!("history-{secs:.0}s.csv"));
                    self.note = match std::fs::write(&path, self.history.to_csv()) {
                        Ok(()) => format!("Saved {}", path.display()),
                        Err(e) => format!("Could not save: {e}"),
                    };
                }
                ui.label(&self.note);
            }
            Tab::Appearance => customize::appearance_tab(ui, &mut self.settings.appearance, &mut self.scale_edit),
            Tab::Alerts => {
                let a = &mut self.settings.alerts;
                ui.checkbox(&mut a.enabled, "Tell me when something goes over its limit");
                ui.add(egui::Slider::new(&mut a.gpu_temp_c, 50.0..=100.0).text("GPU temp °C"));
                ui.add(egui::Slider::new(&mut a.vram_pct, 50.0..=100.0).text("VRAM %"));
            }
        });

        if self.settings != self.saved {
            if self.settings.appearance != self.saved.appearance {
                theme::apply(&ctx, &self.settings.appearance);
            }
            store::save("settings.json", &self.settings);
            self.saved = self.settings.clone();
        }

        if self.overlay_on {
            overlay::show(&ctx, &self.history, &self.settings.appearance, &firing);
        }
    }

    fn on_exit(&mut self) {
        store::save("settings.json", &self.settings);
    }
}

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([1000.0, 640.0]).with_title("Petrolium"),
        // benchmark must not be capped at the monitor refresh rate
        wgpu_options: {
            let mut w = eframe::egui_wgpu::WgpuConfiguration::default();
            w.surface.present_mode = eframe::wgpu::PresentMode::AutoNoVsync;
            w
        },
        ..Default::default()
    };
    eframe::run_native("Petrolium", options, Box::new(|cc| Ok(Box::new(App::new(cc)))))
}
