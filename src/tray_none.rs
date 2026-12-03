//! No notification-area icon outside Windows and macOS: on Linux it needs GTK, which eframe does not use.
//! Same surface as `tray.rs`, but `Tray::new` always fails, so the app simply runs without a tray.

use std::sync::mpsc::Receiver;

#[allow(dead_code)] // never produced without a tray
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Action {
    Open,
    OverlayEditor,
    ToggleOverlay,
    ToggleAlwaysShow,
    ToggleAutostart,
    Quit,
}

pub struct Tray {
    pub actions: Receiver<Action>,
}

impl Tray {
    pub fn new(_on_event: impl Fn() + Send + Sync + Clone + 'static) -> Result<Self, String> {
        Err("no tray icon on this platform".into())
    }

    pub fn sync(&self, _overlay: bool, _always_show: bool, _autostart: bool) {}
}
