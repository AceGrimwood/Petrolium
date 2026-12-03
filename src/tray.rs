//! Notification-area icon with a menu for the settings people reach for most.

use std::sync::mpsc::{Receiver, channel};
use tray_icon::menu::{CheckMenuItem, Menu, MenuEvent, MenuId, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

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
    _icon: TrayIcon,
    overlay: CheckMenuItem,
    always_show: CheckMenuItem,
    autostart: CheckMenuItem,
    pub actions: Receiver<Action>,
}

/// A red disc on a dark ring, drawn in code so there is no image asset to ship.
fn icon() -> Icon {
    const N: u32 = 32;
    let mut px = Vec::with_capacity((N * N * 4) as usize);
    for y in 0..N {
        for x in 0..N {
            let d = ((x as f32 - 15.5).powi(2) + (y as f32 - 15.5).powi(2)).sqrt();
            px.extend_from_slice(&match d {
                d if d <= 9.0 => [214, 38, 38, 255],
                d if d <= 14.0 => [40, 40, 40, 255],
                _ => [0, 0, 0, 0],
            });
        }
    }
    Icon::from_rgba(px, N, N).expect("icon size matches pixel data")
}

impl Tray {
    /// Must be created on the thread that runs the window event loop.
    pub fn new(on_event: impl Fn() + Send + Sync + Clone + 'static) -> Result<Self, String> {
        let open = MenuItem::new("Open Petrolium", true, None);
        let editor = MenuItem::new("Overlay editor…", true, None);
        let overlay = CheckMenuItem::new("Show overlay over games (Ctrl+Alt+O)", true, false, None);
        let always_show = CheckMenuItem::new("Always show overlay, not only in games", true, false, None);
        let autostart = CheckMenuItem::new("Start with Windows", true, false, None);
        let quit = MenuItem::new("Quit", true, None);
        let menu = Menu::new();
        menu.append_items(&[&open, &editor, &PredefinedMenuItem::separator(), &overlay, &always_show, &autostart, &PredefinedMenuItem::separator(), &quit])
            .map_err(|e| e.to_string())?;

        let (tx, actions) = channel();
        let ids: [(MenuId, Action); 6] = [
            (open.id().clone(), Action::Open),
            (editor.id().clone(), Action::OverlayEditor),
            (overlay.id().clone(), Action::ToggleOverlay),
            (always_show.id().clone(), Action::ToggleAlwaysShow),
            (autostart.id().clone(), Action::ToggleAutostart),
            (quit.id().clone(), Action::Quit),
        ];
        let (tx2, ping) = (tx.clone(), on_event.clone());
        MenuEvent::set_event_handler(Some(std::sync::Arc::new(move |e: MenuEvent| {
            if let Some((_, a)) = ids.iter().find(|(id, _)| *id == e.id) {
                let _ = tx2.send(*a);
                ping();
            }
        })));
        TrayIconEvent::set_event_handler(Some(move |e: TrayIconEvent| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e {
                let _ = tx.send(Action::Open);
                on_event();
            }
        }));

        let _icon = TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_menu_on_left_click(false)
            .with_tooltip("Petrolium")
            .with_icon(icon())
            .build()
            .map_err(|e| e.to_string())?;
        Ok(Self { _icon, overlay, always_show, autostart, actions })
    }

    /// Reflect current state in the menu check marks.
    pub fn sync(&self, overlay: bool, always_show: bool, autostart: bool) {
        for (item, on) in [(&self.overlay, overlay), (&self.always_show, always_show), (&self.autostart, autostart)] {
            if item.is_checked() != on {
                item.set_checked(on);
            }
        }
    }
}
