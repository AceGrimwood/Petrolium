//! Stand-in for `winapi.rs` on platforms other than Windows. Untested there: everything that
//! needs the OS (hotkeys, foreground window, screenshot, start-at-login) reports "unsupported"
//! instead, so the monitor, graphs and an always-visible overlay can still work.

use std::sync::mpsc::Sender;

#[allow(dead_code)] // never produced without hotkeys
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Hotkey {
    ToggleOverlay,
    CycleProfile,
    ToggleRecording,
}

pub fn spawn_hotkeys(_tx: Sender<Hotkey>, _on_press: impl Fn() + Send + 'static) -> Result<(), String> {
    Err("Global hotkeys are only available on Windows.".into())
}

#[derive(Clone, Debug, PartialEq)]
pub struct Foreground {
    pub pid: u32,
    pub exe: Option<String>,
    pub rect: [i32; 4],
    pub covers_monitor: bool,
}

/// Finding the window in front is not implemented here, so no game is ever detected:
/// turn on "Always show" to see the overlay.
pub fn foreground() -> Option<Foreground> {
    None
}

pub fn open_programs() -> Vec<String> {
    Vec::new()
}

pub fn exe_name(pid: u32) -> Option<String> {
    std::fs::read_to_string(format!("/proc/{pid}/comm")).ok().map(|s| s.trim().to_string())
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

pub fn kill_with_us(_child: &std::process::Child) {}

pub fn request_fps_permission() -> Result<(), String> {
    Err("FPS capture is only available on Windows.".into())
}

pub fn claim_single_instance() -> bool {
    true
}

pub fn autostart_enabled() -> bool {
    false
}

pub fn set_autostart(_on: bool) -> Result<(), String> {
    Err("Starting at sign-in is only available on Windows.".into())
}
