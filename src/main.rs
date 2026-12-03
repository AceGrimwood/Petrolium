#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")] // release builds: no console window
mod alerts;
mod benchmark;
mod customize;
mod dashboard;
mod editor;
mod fonts;
mod fps;
#[cfg(windows)]
mod gpu_pdh;
mod gpu_sysfs;
mod history;
mod overlay;
mod profiles;
mod rtss;
mod sensors;
mod store;
mod theme;
#[cfg(any(windows, target_os = "macos"))]
mod tray;
#[cfg(not(any(windows, target_os = "macos")))]
#[path = "tray_none.rs"]
mod tray;
mod update;
#[cfg(windows)]
mod winapi;
#[cfg(not(windows))]
#[path = "winapi_other.rs"]
mod winapi;
mod words;

use eframe::egui;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};

#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Settings {
    appearance: theme::Appearance,
    alerts: alerts::Alerts,
    /// Programs the overlay appears over, by file name (e.g. `javaw.exe`), in the default style.
    games: Vec<String>,
    /// Games RivaTuner draws the overlay into ("Inject RTSS").
    rtss_games: Vec<String>,
    /// Programs with their own overlay style.
    profiles: Vec<profiles::Profile>,
    /// Master switch (Ctrl+Alt+O): the overlay appears over games.
    overlay_enabled: bool,
    /// Also show it when no game is in front.
    always_show: bool,
    /// Windowed games and emulators count too: any program drawing frames at a game-like rate.
    busy_windows: bool,
    /// Settings layout version; older files get their overlay brought up to date once.
    #[serde(default)]
    overlay_version: u32,
}

/// A windowed program has to draw at least this many frames a second to count as a game.
const MIN_GAME_FPS: f32 = 24.0;

/// 2 = Afterburner-style overlay (outlined text, colored names, MB, clock).
const OVERLAY_VERSION: u32 = 2;

impl Settings {
    fn upgrade(&mut self) {
        if self.overlay_version < OVERLAY_VERSION {
            // The overlay was redesigned: start from the new default, keeping where it sat and the user's names.
            let styles = std::iter::once(&mut self.appearance.overlay).chain(self.profiles.iter_mut().map(|p| &mut p.style));
            for o in styles {
                let labels = std::mem::take(&mut o.labels);
                *o = theme::OverlayStyle { labels, ..Default::default() };
            }
            self.overlay_version = OVERLAY_VERSION;
        }
        for p in &mut self.profiles {
            p.style.repair();
        }
        self.appearance.overlay.repair();
        // "Add as a game" used to make a profile copying the default style: those are plain games.
        let default = self.appearance.overlay.clone();
        let (plain, own): (Vec<_>, Vec<_>) = std::mem::take(&mut self.profiles).into_iter().partition(|p| !p.exe.trim().is_empty() && p.style == default);
        self.profiles = own;
        for p in plain {
            if !self.games.iter().any(|g| g.eq_ignore_ascii_case(&p.exe)) {
                self.games.push(p.exe);
            }
        }
    }
}

impl Default for Settings {
    fn default() -> Self {
        Self { appearance: Default::default(), alerts: Default::default(), games: Vec::new(), rtss_games: Vec::new(), profiles: Vec::new(), overlay_enabled: true, always_show: false, busy_windows: false, overlay_version: OVERLAY_VERSION }
    }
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
    fps: fps::Fps,
    /// The window in front (never Petrolium's own), refreshed a few times a second.
    fg: Option<winapi::Foreground>,
    /// Last game found, and when it was last confirmed while in front.
    game_seen: Option<(u32, Instant)>,
    /// When the program in front last changed.
    front_since: Instant,
    /// Programs with a window open, and when that list was read.
    open_programs: (Instant, Vec<String>),
    fg_checked: Instant,
    /// Program names by pid, for the list of programs drawing frames.
    names: HashMap<u32, Option<String>>,
    /// Mirrors the Windows startup list.
    autostart: bool,
    /// What the Windows startup list holds; differs from `autostart` until applied.
    autostart_applied: bool,
    /// Started with --background: hide the window eframe shows after its first frame.
    hide_on_start: bool,
    /// The user asked to try FPS capture again.
    restart_fps: bool,
    /// When FPS capture was last (re)started.
    fps_started: Instant,
    /// Alert messages for the current sample.
    firing: Vec<String>,
    tray: Option<tray::Tray>,
    quitting: bool,
    hotkeys: Receiver<winapi::Hotkey>,
    hotkey_error: String,
    /// Last program seen in the foreground other than Petrolium itself.
    game: Option<String>,
    style_choice: profiles::Choice,
    /// The fullscreen overlay editor is open, editing `editing_style`.
    editor_open: bool,
    /// Screenshot shown behind the editor; taken when it opens.
    editor_backdrop: Option<egui::TextureHandle>,
    /// Overlay tab: 0 = default style, i + 1 = profile i.
    editing_style: usize,
    bench: benchmark::Benchmark,
    /// Window size before a benchmark enlarged it.
    size_before_bench: Option<egui::Vec2>,
    runs: Vec<benchmark::Run>,
    note: String,
    updater: update::Updater,
    /// Sensor polling interval, shared with the sampler thread.
    poll: std::sync::Arc<std::sync::atomic::AtomicU32>,
    /// Process the sampler reads the game's own usage from; 0 = no game.
    game_proc: std::sync::Arc<std::sync::atomic::AtomicU32>,
    /// RivaTuner: text last written, whether RTSS took it, when, and whether we tried starting it.
    rtss: (String, bool, Instant, bool),
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let tray_ctx = cc.egui_ctx.clone();
        let tray = tray::Tray::new(move || tray_ctx.request_repaint()).map_err(|e| eprintln!("tray: {e}")).ok();
        let (tx, rx) = std::sync::mpsc::channel();
        let ctx = cc.egui_ctx.clone();
        let mut settings: Settings = store::load("settings.json");
        // Kept as loaded: if upgrading changes anything, the first frame saves it.
        let loaded = settings.clone();
        settings.appearance.repair();
        if settings.overlay_version < OVERLAY_VERSION {
            // upgrade() restyles the overlay: keep the file as it was, so nothing is lost for good.
            store::keep_copy("settings.json", &format!("settings.before-overlay-v{OVERLAY_VERSION}.json"));
        }
        settings.upgrade();
        let poll = std::sync::Arc::new(std::sync::atomic::AtomicU32::new(settings.appearance.poll_ms));
        let game_proc = std::sync::Arc::new(std::sync::atomic::AtomicU32::new(0));
        let gpu_name = sensors::spawn(tx, poll.clone(), game_proc.clone(), move || ctx.request_repaint()).unwrap_or_else(|| "No supported GPU found".into());
        theme::apply(&cc.egui_ctx, &settings.appearance);
        let (htx, hotkeys) = std::sync::mpsc::channel();
        let hctx = cc.egui_ctx.clone();
        let fctx = cc.egui_ctx.clone();
        let fps = fps::Fps::start(move || fctx.request_repaint());
        let hotkey_error = winapi::spawn_hotkeys(htx, move || hctx.request_repaint()).err().unwrap_or_default();
        let wctx = cc.egui_ctx.clone();
        winapi::watch_foreground(move || wctx.request_repaint());
        Self {
            rx,
            gpu_name,
            history: Default::default(),
            tab: Tab::Dashboard,
            selected: sensors::Stat::GpuTemp,
            scale_edit: settings.appearance.ui_scale,
            saved: loaded,
            settings,
            fps,
            fg: None,
            game_seen: None,
            front_since: Instant::now(),
            open_programs: (Instant::now() - Duration::from_secs(10), Vec::new()),
            fg_checked: Instant::now() - Duration::from_secs(1),
            names: HashMap::new(),
            autostart: winapi::autostart_enabled(),
            autostart_applied: winapi::autostart_enabled(),
            hide_on_start: std::env::args().any(|a| a == "--background"),
            restart_fps: false,
            fps_started: Instant::now(),
            firing: Vec::new(),
            tray,
            quitting: false,
            hotkeys,
            hotkey_error,
            game: None,
            style_choice: Default::default(),
            editing_style: 0,
            editor_open: std::env::args().any(|a| a == "--overlay-editor"),
            editor_backdrop: None,
            bench: Default::default(),
            size_before_bench: None,
            runs: store::load("benchmarks.json"),
            note: String::new(),
            updater: Default::default(),
            poll,
            game_proc,
            rtss: (String::new(), false, Instant::now(), false),
        }
    }

    fn drain_samples(&mut self) {
        let live = self.game_in_front().and_then(|pid| self.fps.live(pid));
        while let Ok(mut s) = self.rx.try_recv() {
            if let Some(l) = live {
                (s.fps, s.frametime_ms, s.fps_1pct_low) = (Some(l.fps), Some(l.frametime_ms), Some(l.low_1pct));
            }
            self.bench.on_sample(&s);
            self.history.push(s);
        }
        while let Ok(h) = self.hotkeys.try_recv() {
            match h {
                winapi::Hotkey::ToggleOverlay => self.settings.overlay_enabled = !self.settings.overlay_enabled,
                winapi::Hotkey::CycleProfile => self.style_choice = self.style_choice.next(self.settings.profiles.len()),
                winapi::Hotkey::ToggleRecording => self.toggle_recording(),
            }
        }
    }

    /// Looks at the foreground window at most 4 times a second.
    fn refresh_foreground(&mut self) {
        if !winapi::foreground_changed() && self.fg_checked.elapsed() < Duration::from_millis(250) {
            return;
        }
        self.fg_checked = Instant::now();
        let fg = winapi::foreground().filter(|f| f.pid != std::process::id());
        if fg.as_ref().map(|f| f.pid) != self.fg.as_ref().map(|f| f.pid) {
            self.front_since = self.fg_checked;
        }
        if let Some(exe) = fg.as_ref().and_then(|f| f.exe.clone()) {
            self.game = Some(exe);
        }
        self.fg = fg;
    }

    /// The process of the game in front, if a game is in front.
    fn game_pid(&self) -> Option<u32> {
        let f = self.fg.as_ref()?;
        // A stalled trace says nothing about the game: then judge it as if capture were off.
        let capturing = self.fps.status() == fps::Status::Running && !self.fps.stalled();
        let rendering = capturing.then(|| self.fps.rendering().contains(&f.pid));
        let busy = capturing && self.settings.busy_windows && self.fps.live(f.pid).is_some_and(|l| l.fps >= MIN_GAME_FPS);
        profiles::game_in_front(&self.settings.games, &self.settings.profiles, f.exe.as_deref(), f.covers_monitor, rendering, busy).then_some(f.pid)
    }

    /// The last game found stays the game: switched back to, it shows at once, before it draws
    /// frames again. It hands over only when another game is found.
    fn overlay_visible(&mut self) -> bool {
        if let Some(pid) = self.game_pid() {
            self.game_seen = Some((pid, Instant::now()));
            // Found on its own (fullscreen): remember it, so it stays a game windowed too.
            if let Some(exe) = self.fg.as_ref().and_then(|f| f.exe.clone()) {
                if !profiles::ordinary(&exe) && !profiles::is_game(&self.settings.games, &self.settings.profiles, Some(&exe)) {
                    self.settings.games.push(exe);
                }
            }
        }
        // A game stays one for a few seconds after it was last confirmed while in front.
        let in_front = self.game_seen.filter(|(pid, seen)| {
            self.fg.as_ref().is_some_and(|f| f.pid == *pid) && (seen.elapsed() < Duration::from_secs(4) || self.front_since.elapsed() < Duration::from_secs(4))
        });
        self.settings.overlay_enabled && (self.settings.always_show || in_front.is_some())
    }

    /// The game in front now, if it is the last one found.
    fn game_in_front(&self) -> Option<u32> {
        self.game_seen.map(|(p, _)| p).filter(|p| self.fg.as_ref().is_some_and(|f| f.pid == *p))
    }

    /// Ctrl+Alt+B: start recording the game in front, or stop and save the result.
    fn toggle_recording(&mut self) {
        if let Some((pid, frames)) = self.fps.stop_recording() {
            let secs = frames.iter().sum::<f32>() as f64 / 1000.0;
            let samples: Vec<sensors::Snapshot> = self.history.window(secs).cloned().collect();
            let name = self.exe(pid).unwrap_or_else(|| format!("process {pid}"));
            self.note = match benchmark::make_run(&self.gpu_name, Some(name.clone()), &frames, &samples, 1.0) {
                Some(run) => {
                    let msg = format!("Recorded {name}: {:.0} FPS average, {:.0} 1% low. See the Benchmark tab.", run.fps_avg, run.fps_1pct_low);
                    self.runs.push(run);
                    store::save("benchmarks.json", &self.runs);
                    msg
                }
                None => format!("Recording of {name} caught no frames."),
            };
        } else if let Some(pid) = self.game_pid() {
            self.fps.start_recording(pid);
        } else {
            self.note = "Ctrl+Alt+B records the game in front, but no game is in front (or FPS capture is off).".into();
        }
    }

    fn exe(&mut self, pid: u32) -> Option<String> {
        self.names.entry(pid).or_insert_with(|| winapi::exe_name(pid)).clone()
    }

    fn handle_tray(&mut self, ctx: &egui::Context) {
        let Some(tray) = &self.tray else { return };
        let actions: Vec<_> = tray.actions.try_iter().collect();
        for a in actions {
            match a {
                tray::Action::Open => {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                }
                tray::Action::OverlayEditor => self.editor_open = true,
                tray::Action::ToggleOverlay => self.settings.overlay_enabled = !self.settings.overlay_enabled,
                tray::Action::ToggleAlwaysShow => self.settings.always_show = !self.settings.always_show,
                tray::Action::ToggleAutostart => self.autostart = !self.autostart,
                tray::Action::Quit => {
                    // Closing through the window waits on the window system (seconds while it is
                    // hidden in the tray). Nothing else needs ending: save and leave; PresentMon
                    // ends with us (kill_with_us).
                    store::save("settings.json", &self.settings);
                    rtss::release();
                    std::process::exit(0);
                }
            }
        }
    }

    fn overlay_and_editor(&mut self, ctx: &egui::Context) {
        let (style, _) = profiles::resolve(&self.settings.appearance.overlay, &self.settings.profiles, self.style_choice, self.game.as_deref());
        let style = style.clone();
        // The game the overlay is shown for, also in the moments before its frames are confirmed.
        let pid = self.game_in_front();
        let live = pid.and_then(|p| self.fps.live(p));
        let frame_times = pid.map_or_else(Vec::new, |p| self.fps.frame_times(p, 180));
        if !self.editor_open {
            self.editor_backdrop = None;
        }
        if self.editor_open {
            // Sample numbers so the preview is never empty.
            let demo_frames: Vec<f32> = (0..180).map(|i| 6.9 + (i as f32 * 0.37).sin() * 0.8 + if i % 47 == 0 { 9.0 } else { 0.0 }).collect();
            let snap = self.history.latest().cloned().unwrap_or_default();
            let content = overlay::Content {
                snap: &snap,
                history: Some(&self.history),
                live: live.or(Some(fps::Live { fps: 144.0, frametime_ms: 6.9, low_1pct: 118.0 })),
                frame_times: if frame_times.len() > 2 { &frame_times } else { &demo_frames },
                recording_secs: None,
                clock: Some(overlay::clock()),
                alerts: &[],
            };
            let bad = self.settings.appearance.level(theme::Level::Bad);
            if self.editor_backdrop.is_none() {
                // Taken before the editor window exists, so it shows the game, not the editor.
                self.editor_backdrop = winapi::capture_screen().map(|(w, h, px)| {
                    ctx.load_texture("editor-backdrop", egui::ColorImage::from_rgba_unmultiplied([w, h], &px), egui::TextureOptions::LINEAR)
                });
            }
            let i = self.editing_style.min(self.settings.profiles.len());
            let (o, title) = match i.checked_sub(1) {
                None => (&mut self.settings.appearance.overlay, "Default".to_string()),
                Some(i) => {
                    let p = &mut self.settings.profiles[i];
                    (&mut p.style, p.name.clone())
                }
            };
            self.editor_open = editor::show(ctx, o, bad, &content, &title, self.editor_backdrop.as_ref());
            ctx.request_repaint_after(Duration::from_millis(250));
        }
        let visible = !self.editor_open && self.overlay_visible();
        // A game set to "Inject RTSS" gets the overlay from RivaTuner, not our window.
        let seen = self.game_seen.map(|(p, _)| p);
        let rtss_game = seen.and_then(|p| self.exe(p)).is_some_and(|e| self.settings.rtss_games.iter().any(|g| g.eq_ignore_ascii_case(&e)));
        let in_rtss = self.feed_rtss(&style, visible && rtss_game, live, &frame_times);
        let visible = visible && !in_rtss;
        let hook_game = if self.settings.overlay_enabled && !self.settings.always_show && !self.editor_open && !rtss_game { seen.unwrap_or(0) } else { 0 };
        winapi::OVERLAY_FOR.store(hook_game, std::sync::atomic::Ordering::Relaxed);
        self.game_proc.store(self.game_in_front().unwrap_or(0), std::sync::atomic::Ordering::Relaxed);
        let frame = overlay::Frame {
            visible,
            game_rect: self.game_in_front().and(self.fg.as_ref()).map(|f| f.rect),
            live,
            frame_times: &frame_times,
            recording_secs: self.fps.recording().map(|r| r.1),
            alerts: &self.firing,
        };
        overlay::show(ctx, &self.history, &self.settings.appearance, &style, frame);
        if visible || self.settings.overlay_enabled {
            // Live values while shown; otherwise keep watching for a game coming to the front.
            ctx.request_repaint_after(Duration::from_millis(250));
        }
    }

    /// Writes the overlay into RivaTuner while `want`; true while RivaTuner shows it, so our
    /// window stays hidden. RivaTuner not running: started once (admin prompt), and until it
    /// runs our window is used.
    fn feed_rtss(&mut self, style: &theme::OverlayStyle, want: bool, live: Option<fps::Live>, frame_times: &[f32]) -> bool {
        if !want {
            if std::mem::take(&mut self.rtss.1) {
                rtss::release();
                self.rtss.0.clear();
            }
            return false;
        }
        if !rtss::running() && !std::mem::replace(&mut self.rtss.3, true) {
            rtss::start();
        }
        let snap = self.history.latest().cloned().unwrap_or_default();
        let content = overlay::Content { snap: &snap, history: None, live, frame_times, recording_secs: self.fps.recording().map(|r| r.1), clock: style.show_clock.then(overlay::clock), alerts: &self.firing };
        let text = rtss::text(style, &content);
        // Unchanged text is rewritten now and then, so a restarted RivaTuner gets it back.
        if text != self.rtss.0 || self.rtss.2.elapsed() > Duration::from_secs(1) {
            self.rtss.1 = rtss::update(&text);
            self.rtss.2 = Instant::now();
            self.rtss.0 = text;
        }
        self.rtss.1
    }

    /// Check for a newer GitHub release, then download, verify and install it.
    fn update_button(&mut self, ui: &mut egui::Ui) {
        let c = ui.ctx().clone();
        let repaint = move || c.request_repaint();
        match self.updater.state() {
            update::State::Idle => {
                if ui.small_button(format!("v{} · Check for updates", update::CURRENT)).clicked() {
                    self.updater.check(repaint);
                }
            }
            update::State::Checking => _ = ui.label("Checking for updates…"),
            update::State::UpToDate => {
                if ui.small_button(format!("v{} is the latest · Check again", update::CURRENT)).clicked() {
                    self.updater.check(repaint);
                }
            }
            update::State::Available(r) => {
                if ui.button(format!("Update to v{}", r.version)).clicked() {
                    self.updater.install(r, repaint);
                }
            }
            update::State::Downloading => _ = ui.label("Downloading update…"),
            update::State::Installing => _ = ui.label("Installing update…"),
            update::State::Failed(e) => {
                if ui.small_button("Retry update").on_hover_text(&e).clicked() {
                    self.updater.check(repaint);
                }
                ui.colored_label(self.settings.appearance.level(theme::Level::Bad), format!("Update failed: {e}"));
            }
        }
    }

    fn tab_button(&mut self, ui: &mut egui::Ui, tab: Tab, name: &str) {
        if ui.selectable_label(self.tab == tab, name).clicked() {
            self.tab = tab;
        }
    }
}

impl eframe::App for App {
    /// Runs every frame, also while the window is hidden in the tray (then `ui` does not run):
    /// sensors, hotkeys, tray, saving, and the overlay and its editor.
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let overlay_fonts: Vec<&str> = std::iter::once(self.settings.appearance.overlay.font.as_str()).chain(self.settings.profiles.iter().map(|p| p.style.font.as_str())).collect();
        fonts::sync(ctx, &self.settings.appearance.font, &overlay_fonts);
        if self.hide_on_start {
            // eframe shows the window once its first frame is drawn; keep hiding it until that is past.
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
            self.hide_on_start = ctx.cumulative_pass_nr() < 5;
            ctx.request_repaint();
        }
        self.refresh_foreground();
        self.drain_samples();
        self.handle_tray(ctx);
        // Closing the window keeps Petrolium running in the tray; Quit in the tray menu exits.
        if self.tray.is_some() && !self.quitting && ctx.input(|i| i.viewport().close_requested()) {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
        }
        self.firing = self.history.latest().map(|s| self.settings.alerts.firing(s)).unwrap_or_default();

        // A fullscreen program in front draws frames: none arriving means the trace stalled.
        let expect_frames = self.fg.as_ref().is_some_and(|f| f.covers_monitor);
        if expect_frames && self.fps.stalled() && self.fps_started.elapsed() > Duration::from_secs(20) {
            self.restart_fps = true;
        }
        if std::mem::take(&mut self.restart_fps) {
            self.fps_started = Instant::now();
            let c = ctx.clone();
            self.fps = fps::Fps::start(move || c.request_repaint());
        }
        self.poll.store(self.settings.appearance.poll_ms, std::sync::atomic::Ordering::Relaxed);
        if self.settings != self.saved {
            if self.settings.appearance != self.saved.appearance {
                theme::apply(ctx, &self.settings.appearance);
            }
            store::save("settings.json", &self.settings);
            self.saved = self.settings.clone();
        }
        if self.autostart != self.autostart_applied {
            match winapi::set_autostart(self.autostart) {
                Ok(()) => self.autostart_applied = self.autostart,
                Err(e) => {
                    self.autostart = self.autostart_applied;
                    self.note = e;
                }
            }
        }
        if let Some(t) = &self.tray {
            t.sync(self.settings.overlay_enabled, self.settings.always_show, self.autostart);
        }
        if self.updater.state() == update::State::Installing && !self.quitting {
            // The installer waits for this process to exit, replaces it and starts the new version.
            self.quitting = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        self.overlay_and_editor(ctx);
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let firing = self.firing.clone();
        let (_, active) = profiles::resolve(&self.settings.appearance.overlay, &self.settings.profiles, self.style_choice, self.game.as_deref());
        let active = active.clone();

        egui::Panel::top("tabs").show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.heading("Petrolium");
                ui.label(&self.gpu_name);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    // Builds from source have no release file to update from.
                    if update::Kind::detect().is_some() {
                        self.update_button(ui)
                    }
                });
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
                ui.colored_label(self.settings.appearance.level(theme::Level::Bad), format!("âš  {msg}"));
            }
        });

        if self.tab == Tab::Overlay && self.open_programs.0.elapsed() > std::time::Duration::from_secs(2) {
            self.open_programs = (std::time::Instant::now(), winapi::open_programs());
        }
        let rtss_status = if self.tab != Tab::Overlay || self.settings.rtss_games.is_empty() {
            String::new()
        } else if !rtss::installed() {
            "RivaTuner Statistics Server is not installed: get it free from guru3d.com. Until then Petrolium's own overlay is used.".to_string()
        } else if !rtss::running() {
            "RivaTuner is not running yet: Petrolium starts it (admin prompt) when an RTSS game comes up. Turn on its \"Start with Windows\" to skip the prompt.".to_string()
        } else {
            String::new()
        };
        let rendering: Vec<(u32, String, f32)> = if self.tab == Tab::Overlay {
            let mut v: Vec<_> = self.fps.rendering().into_iter().filter_map(|pid| Some((pid, self.exe(pid)?, self.fps.live(pid)?.fps))).collect();
            v.sort_by(|a, b| b.2.total_cmp(&a.2));
            v
        } else {
            Vec::new()
        };
        let fps_status = self.fps.status();
        let mut restart_fps = false;
        egui::CentralPanel::default().show(ui, |ui| match self.tab {
            Tab::Dashboard => dashboard::show(ui, &mut self.settings.appearance, &self.history, &mut self.selected),
            Tab::Overlay => customize::overlay_tab(
                ui,
                &mut self.settings.appearance,
                customize::OverlayEdit {
                    enabled: &mut self.settings.overlay_enabled,
                    always_show: &mut self.settings.always_show,
                    busy_windows: &mut self.settings.busy_windows,
                    open_programs: &self.open_programs.1,
                    autostart: &mut self.autostart,
                    games: &mut self.settings.games,
                    rtss_games: &mut self.settings.rtss_games,
                    rtss_status: &rtss_status,
                    profiles: &mut self.settings.profiles,
                    editing: &mut self.editing_style,
                    active: &active,
                    hotkey_error: &self.hotkey_error,
                    fps_status: &fps_status,
                    rendering: &rendering,
                    restart_fps: &mut restart_fps,
                    open_editor: &mut self.editor_open,
                    note: &mut self.note,
                },
            ),
            Tab::Benchmark => {
                if !self.note.is_empty() {
                    ui.label(&self.note);
                }
                if self.bench.running() {
                    ui.add(egui::ProgressBar::new(self.bench.progress()).text("Runningâ€¦ keep this window visible"));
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
                    ui.label("In a game: Ctrl+Alt+B starts recording, press it again to stop. The result lands here.");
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
                    for stat in sensors::Stat::by_group() {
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
                ui.add(egui::Slider::new(&mut a.gpu_temp_c, 50.0..=100.0).text("GPU temp Â°C"));
                ui.add(egui::Slider::new(&mut a.vram_pct, 50.0..=100.0).text("VRAM %"));
            }
        });

        if restart_fps {
            self.restart_fps = true;
        }
    }

    /// Every window is cleared to the overlay's see-through key color; the main window and the
    /// editor paint over all of it, the overlay leaves it where nothing is drawn.
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        let k = overlay::KEY;
        // Elsewhere the overlay window is truly transparent instead.
        [k[0] as f32 / 255.0, k[1] as f32 / 255.0, k[2] as f32 / 255.0, if cfg!(windows) { 1.0 } else { 0.0 }]
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        store::save("settings.json", &self.settings);
        rtss::release();
    }
}

/// The app icon (icon.png), for the window, taskbar and tray. The exe's own icon is icon.ico (build.rs).
pub fn icon() -> egui::IconData {
    eframe::icon_data::from_png_bytes(include_bytes!("../icon.png")).expect("icon.png is a valid PNG")
}

fn main() -> eframe::Result {
    // The window app has no console: keep the reason for a crash where it can be found.
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        if overlay::CREATING.load(std::sync::atomic::Ordering::Relaxed) {
            return; // caught and retried (see overlay::show)
        }
        let when = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
        let text = format!("v{} at unix {when}: {info}
{}

", update::CURRENT, std::backtrace::Backtrace::force_capture());
        let path = store::path("crash.log");
        let _ = std::fs::create_dir_all(path.parent().unwrap_or(&path));
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&path) {
            use std::io::Write;
            let _ = f.write_all(text.as_bytes());
        }
        default_hook(info);
    }));
    if !winapi::claim_single_instance() {
        return Ok(());
    }
    // Windows startup launches us with --background: tray only, no window.
    let background = std::env::args().any(|a| a == "--background");
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([1000.0, 640.0]).with_title("Petrolium").with_icon(icon()).with_visible(!background),
        // The benchmark must not be capped at the monitor refresh rate.
        glow_options: eframe::egui_glow::GlowConfiguration { vsync: false, ..Default::default() },
        // OpenGL draws through the window surface Windows' color key works on, which is what
        // makes the overlay see-through; wgpu's Vulkan/DX12 swapchains bypass it.
        renderer: eframe::Renderer::Glow,
        ..Default::default()
    };
    eframe::run_native("Petrolium", options, Box::new(|cc| Ok(Box::new(App::new(cc)))))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn profiles_copying_the_default_become_plain_games() {
        let mut s = Settings::default();
        s.upgrade();
        let copy = profiles::Profile { name: "javaw".into(), exe: "javaw.exe".into(), style: s.appearance.overlay.clone() };
        let mut own = profiles::Profile { name: "Other".into(), exe: "other.exe".into(), style: s.appearance.overlay.clone() };
        own.style.font_size += 4.0;
        s.profiles = vec![copy, own];
        s.upgrade();
        assert_eq!(s.games, ["javaw.exe"]);
        assert_eq!(s.profiles.len(), 1);
        assert_eq!(s.profiles[0].exe, "other.exe");
    }
    use sensors::Stat;

    #[test]
    fn old_settings_get_the_new_overlay_once_keeping_names() {
        let mut old: Settings = serde_json::from_str(r#"{"appearance":{"overlay":{"stats":["GpuTemp"],"labels":["Hot"]}}}"#).unwrap();
        assert_eq!(old.overlay_version, 0);
        old.upgrade();
        assert_eq!(old.appearance.overlay.stats, overlay::Preset::Detailed.stats());
        assert_eq!(old.appearance.overlay.labels[0], "Hot");
        assert_eq!(old.appearance.overlay.labels.len(), Stat::ALL.len());
        old.appearance.overlay.stats = vec![Stat::Ram];
        old.upgrade();
        assert_eq!(old.appearance.overlay.stats, [Stat::Ram]);
        let mut new = Settings::default();
        new.appearance.overlay.stats = vec![Stat::Ram];
        new.upgrade();
        assert_eq!(new.appearance.overlay.stats, [Stat::Ram]);
    }

}
