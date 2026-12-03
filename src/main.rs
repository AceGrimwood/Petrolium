mod alerts;
mod benchmark;
mod dashboard;
mod history;
mod overlay;
mod sensors;
mod store;
mod words;

use eframe::egui;
use serde::{Deserialize, Serialize};
use std::sync::mpsc::Receiver;

#[derive(Default, Serialize, Deserialize)]
struct Settings {
    preset: overlay::Preset,
    alerts: alerts::Alerts,
}

#[derive(PartialEq)]
enum Tab {
    Dashboard,
    Overlay,
    Benchmark,
    History,
    Alerts,
}

struct App {
    rx: Receiver<sensors::Snapshot>,
    gpu_name: String,
    history: history::History,
    tab: Tab,
    selected: sensors::Stat,
    settings: Settings,
    overlay_on: bool,
    bench: benchmark::Benchmark,
    runs: Vec<benchmark::Run>,
    note: String,
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let (tx, rx) = std::sync::mpsc::channel();
        let ctx = cc.egui_ctx.clone();
        let gpu_name = sensors::spawn(tx, move || ctx.request_repaint()).unwrap_or_else(|| "No NVIDIA GPU found".into());
        Self {
            rx,
            gpu_name,
            history: Default::default(),
            tab: Tab::Dashboard,
            selected: sensors::Stat::GpuTemp,
            settings: store::load("settings.json"),
            overlay_on: false,
            bench: Default::default(),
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
                ui.separator();
                self.tab_button(ui, Tab::Dashboard, "Dashboard");
                self.tab_button(ui, Tab::Overlay, "Overlay");
                self.tab_button(ui, Tab::Benchmark, "Benchmark");
                self.tab_button(ui, Tab::History, "History");
                self.tab_button(ui, Tab::Alerts, "Alerts");
            });
            for msg in &firing {
                ui.colored_label(words::BAD, format!("⚠ {msg}"));
            }
        });

        egui::CentralPanel::default().show(ui, |ui| match self.tab {
            Tab::Dashboard => dashboard::show(ui, &self.history, &mut self.selected),
            Tab::Overlay => {
                ui.checkbox(&mut self.overlay_on, "Show overlay on screen");
                ui.label("Click-through and always on top. Works over windowed and borderless games, not exclusive fullscreen.");
                ui.add_space(8.0);
                for p in overlay::Preset::ALL {
                    ui.radio_value(&mut self.settings.preset, p, p.name());
                }
            }
            Tab::Benchmark => {
                if self.bench.running() {
                    ui.add(egui::ProgressBar::new(self.bench.progress()).text("Running… keep this window visible"));
                    if ui.button("Cancel").clicked() {
                        self.bench.cancel();
                    } else if let Some(run) = self.bench.frame(ui, &self.gpu_name) {
                        self.runs.push(run);
                        store::save("benchmarks.json", &self.runs);
                    }
                } else {
                    ui.label(format!("Draws a fixed scene for {} s and records FPS, temperature, power and throttling.", benchmark::DURATION.as_secs()));
                    if ui.button("Start benchmark").clicked() {
                        ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(benchmark::SCENE + egui::vec2(40.0, 160.0)));
                        self.bench.start();
                    }
                    ui.add_space(8.0);
                    egui::ScrollArea::both().show(ui, |ui| benchmark::show_runs(ui, &self.runs));
                }
            }
            Tab::History => {
                ui.label("Recorded while the app is open (last hour, 1 sample per second).");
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
            Tab::Alerts => {
                let a = &mut self.settings.alerts;
                ui.checkbox(&mut a.enabled, "Tell me when something goes over its limit");
                ui.add(egui::Slider::new(&mut a.gpu_temp_c, 50.0..=100.0).text("GPU temp °C"));
                ui.add(egui::Slider::new(&mut a.vram_pct, 50.0..=100.0).text("VRAM %"));
            }
        });

        if self.overlay_on {
            overlay::show(&ctx, &self.history, self.settings.preset, &firing);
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
