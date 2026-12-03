//! Stand-in for `winapi.rs` on Linux and macOS. Hotkeys (X11 and macOS), the program in front
//! (X11 and macOS; not Wayland, which keeps it private), and start at sign-in work; FPS capture
//! does not exist here (see `request_fps_permission`).

use std::sync::mpsc::Sender;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Hotkey {
    ToggleOverlay,
    CycleProfile,
    ToggleRecording,
}

/// Ctrl+Alt+O, Ctrl+Alt+P and Ctrl+Alt+B, as on Windows. Must be called on the main thread (macOS).
pub fn spawn_hotkeys(tx: Sender<Hotkey>, on_press: impl Fn() + Send + Sync + 'static) -> Result<(), String> {
    use global_hotkey::hotkey::{Code, HotKey, Modifiers};
    use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};
    let manager = GlobalHotKeyManager::new().map_err(|e| format!("Global hotkeys unavailable: {e}"))?;
    let mods = Some(Modifiers::CONTROL | Modifiers::ALT);
    let keys = [(HotKey::new(mods, Code::KeyO), Hotkey::ToggleOverlay), (HotKey::new(mods, Code::KeyP), Hotkey::CycleProfile), (HotKey::new(mods, Code::KeyB), Hotkey::ToggleRecording)];
    let failed: Vec<String> = keys.iter().filter(|(k, _)| manager.register(*k).is_err()).map(|(k, _)| k.into_string()).collect();
    let ids: Vec<(u32, Hotkey)> = keys.iter().map(|(k, h)| (k.id(), *h)).collect();
    let tx = std::sync::Mutex::new(tx);
    GlobalHotKeyEvent::set_event_handler(Some(move |e: GlobalHotKeyEvent| {
        if e.state() == HotKeyState::Pressed {
            if let Some((_, h)) = ids.iter().find(|(id, _)| *id == e.id()) {
                let _ = tx.lock().map(|t| t.send(*h));
                on_press();
            }
        }
    }));
    // Lives as long as the app: dropping it unregisters the keys.
    Box::leak(Box::new(manager));
    if failed.is_empty() { Ok(()) } else { Err(format!("Hotkey already in use by another program: {}", failed.join(", "))) }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Foreground {
    pub pid: u32,
    pub exe: Option<String>,
    /// Screen rectangle in physical pixels: left, top, right, bottom.
    pub rect: [i32; 4],
    pub covers_monitor: bool,
    /// Windows' own game list; there is no such list here.
    pub windows_game: bool,
}

pub static OVERLAY_FOR: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// No change events here: the caller polls on its own timer.
pub fn watch_foreground(_wake: impl Fn() + Send + Sync + 'static) {}

pub fn foreground_changed() -> bool {
    false
}

pub fn window_visible(_title: &str) -> Option<bool> {
    None
}

/// Nothing outside winit touches the overlay here, so the caller lets winit do it (returns false).
pub fn show_window(_title: &str, _show: bool) -> bool {
    false
}

/// Name of a process's program, e.g. `game` or `Steam`.
pub fn exe_name(pid: u32) -> Option<String> {
    let mut sys = sysinfo::System::new();
    let p = sysinfo::Pid::from_u32(pid);
    sys.refresh_processes(sysinfo::ProcessesToUpdate::Some(&[p]), true);
    sys.process(p).map(|p| p.name().to_string_lossy().into_owned())
}

#[cfg(target_os = "linux")]
mod x11 {
    use x11rb::connection::Connection;
    use x11rb::protocol::xproto::{Atom, AtomEnum, ConnectionExt, Window};
    use x11rb::rust_connection::RustConnection;

    pub struct X {
        conn: RustConnection,
        root: Window,
        active: Atom,
        client_list: Atom,
        pid: Atom,
        state: Atom,
        fullscreen: Atom,
    }

    /// One connection for the app's life; `None` without an X server (pure Wayland, or a console).
    pub fn get() -> Option<&'static X> {
        static X: std::sync::OnceLock<Option<X>> = std::sync::OnceLock::new();
        X.get_or_init(|| {
            let (conn, screen) = x11rb::connect(None).ok()?;
            let root = conn.setup().roots.get(screen)?.root;
            let atom = |n: &str| conn.intern_atom(false, n.as_bytes()).ok()?.reply().ok().map(|r| r.atom);
            Some(X {
                active: atom("_NET_ACTIVE_WINDOW")?,
                client_list: atom("_NET_CLIENT_LIST")?,
                pid: atom("_NET_WM_PID")?,
                state: atom("_NET_WM_STATE")?,
                fullscreen: atom("_NET_WM_STATE_FULLSCREEN")?,
                conn,
                root,
            })
        })
        .as_ref()
    }

    impl X {
        fn prop32(&self, w: Window, prop: Atom, ty: AtomEnum, len: u32) -> Vec<u32> {
            self.conn.get_property(false, w, prop, ty, 0, len).ok().and_then(|c| c.reply().ok()).and_then(|r| r.value32().map(|v| v.collect())).unwrap_or_default()
        }

        pub fn pid_of(&self, w: Window) -> Option<u32> {
            self.prop32(w, self.pid, AtomEnum::CARDINAL, 1).first().copied()
        }

        pub fn windows(&self) -> Vec<Window> {
            self.prop32(self.root, self.client_list, AtomEnum::WINDOW, 4096)
        }

        /// (pid, rect, fills the screen) of the active window.
        pub fn active(&self) -> Option<(u32, [i32; 4], bool)> {
            let w = *self.prop32(self.root, self.active, AtomEnum::WINDOW, 1).first().filter(|w| **w != 0)?;
            let pid = self.pid_of(w)?;
            let g = self.conn.get_geometry(w).ok()?.reply().ok()?;
            let at = self.conn.translate_coordinates(w, self.root, 0, 0).ok()?.reply().ok()?;
            let rect = [at.dst_x as i32, at.dst_y as i32, at.dst_x as i32 + g.width as i32, at.dst_y as i32 + g.height as i32];
            let root = self.conn.get_geometry(self.root).ok()?.reply().ok()?;
            let full = self.prop32(w, self.state, AtomEnum::ATOM, 32).contains(&self.fullscreen) || (g.width >= root.width && g.height >= root.height);
            Some((pid, rect, full))
        }
    }
}

/// The window in front and its program: X11 (also games under XWayland) and macOS.
pub fn foreground() -> Option<Foreground> {
    #[cfg(target_os = "linux")]
    {
        let (pid, rect, covers_monitor) = x11::get()?.active()?;
        Some(Foreground { pid, exe: exe_name(pid), rect, covers_monitor, windows_game: false })
    }
    #[cfg(target_os = "macos")]
    {
        // Only the app in front: its window size is not public without screen-recording
        // permission, so macOS games are found from the list the user adds them to.
        let ws = objc2_app_kit::NSWorkspace::sharedWorkspace();
        let app = ws.frontmostApplication()?;
        let pid = app.processIdentifier() as u32;
        Some(Foreground { pid, exe: exe_name(pid), rect: [0; 4], covers_monitor: false, windows_game: false })
    }
    #[cfg(not(any(target_os = "linux", target_os = "macos")))]
    None
}

/// Programs with a window open, sorted, without duplicates or Petrolium itself.
pub fn open_programs() -> Vec<String> {
    #[cfg(target_os = "linux")]
    let pids: Vec<u32> = x11::get().map(|x| x.windows().into_iter().filter_map(|w| x.pid_of(w)).collect()).unwrap_or_default();
    #[cfg(target_os = "macos")]
    let pids: Vec<u32> = objc2_app_kit::NSWorkspace::sharedWorkspace()
        .runningApplications()
        .iter()
        .filter(|a| a.activationPolicy() == objc2_app_kit::NSApplicationActivationPolicy::Regular)
        .map(|a| a.processIdentifier() as u32)
        .collect();
    #[cfg(not(any(target_os = "linux", target_os = "macos")))]
    let pids: Vec<u32> = Vec::new();
    let mut sys = sysinfo::System::new();
    sys.refresh_processes(sysinfo::ProcessesToUpdate::All, true);
    let mut names: Vec<String> = pids
        .into_iter()
        .filter(|p| *p != std::process::id())
        .filter_map(|p| sys.process(sysinfo::Pid::from_u32(p)).map(|p| p.name().to_string_lossy().into_owned()))
        .collect();
    names.sort_by_key(|n| n.to_lowercase());
    names.dedup_by(|a, b| a.eq_ignore_ascii_case(b));
    names
}

pub fn capture_screen() -> Option<(usize, usize, Vec<u8>)> {
    None
}

pub fn prepare_overlay(_title: &str, _key: [u8; 3]) -> bool {
    true
}

pub fn overlay_backdrop(_overlay: &str, _show: Option<[u8; 4]>) {}

/// Wall-clock hours, minutes, seconds.
pub fn local_time() -> (u16, u16, u16) {
    #[cfg(unix)]
    unsafe {
        let now = libc::time(std::ptr::null_mut());
        let mut tm: libc::tm = std::mem::zeroed();
        if !libc::localtime_r(&now, &mut tm).is_null() {
            return (tm.tm_hour as u16, tm.tm_min as u16, tm.tm_sec as u16);
        }
    }
    (0, 0, 0)
}

pub fn request_fps_permission() -> Result<(), String> {
    Err("FPS capture is only available on Windows.".into())
}

pub fn claim_single_instance() -> bool {
    true
}

/// Linux: an XDG autostart entry. macOS: a launch agent. Both start it hidden in the background.
fn autostart_file() -> Option<std::path::PathBuf> {
    let home = std::path::PathBuf::from(std::env::var_os("HOME")?);
    if cfg!(target_os = "macos") {
        Some(home.join("Library/LaunchAgents/io.github.acegrimwood.petrolium.plist"))
    } else {
        let config = std::env::var_os("XDG_CONFIG_HOME").map(std::path::PathBuf::from).filter(|p| p.is_absolute()).unwrap_or_else(|| home.join(".config"));
        Some(config.join("autostart/petrolium.desktop"))
    }
}

pub fn autostart_enabled() -> bool {
    autostart_file().is_some_and(|f| f.exists())
}

pub fn set_autostart(on: bool) -> Result<(), String> {
    let file = autostart_file().ok_or("No home folder")?;
    if !on {
        return match std::fs::remove_file(&file) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.to_string()),
            _ => Ok(()),
        };
    }
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let exe = exe.to_string_lossy();
    // No tray on Linux to bring a hidden window back: start it shown there.
    let text = if cfg!(target_os = "macos") {
        let esc = exe.replace('&', "&amp;").replace('<', "&lt;");
        format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n<plist version=\"1.0\"><dict>\n<key>Label</key><string>io.github.acegrimwood.petrolium</string>\n<key>ProgramArguments</key><array><string>{esc}</string><string>--background</string></array>\n<key>RunAtLoad</key><true/>\n</dict></plist>\n"
        )
    } else {
        format!("[Desktop Entry]\nType=Application\nName=Petrolium\nExec=\"{}\"\nIcon=petrolium\nX-GNOME-Autostart-enabled=true\n", exe.replace('"', "\\\""))
    };
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    std::fs::write(&file, text).map_err(|e| e.to_string())
}
