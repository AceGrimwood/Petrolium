//! Fonts installed on the system, for the interface and the overlay.
//! The interface font replaces egui's proportional font; an overlay font is a named family.

use eframe::egui::{self, Context, FontData, FontDefinitions, FontFamily};
use std::sync::{Mutex, OnceLock};

fn db() -> &'static fontdb::Database {
    static DB: OnceLock<fontdb::Database> = OnceLock::new();
    DB.get_or_init(|| {
        let mut db = fontdb::Database::new();
        db.load_system_fonts();
        db
    })
}

/// Every installed font family, sorted, without duplicates.
pub fn installed() -> &'static [String] {
    static NAMES: OnceLock<Vec<String>> = OnceLock::new();
    NAMES.get_or_init(|| {
        let mut v: Vec<String> = db().faces().filter_map(|f| f.families.first().map(|(n, _)| n.clone())).collect();
        v.sort_by_key(|n| n.to_lowercase());
        v.dedup();
        v
    })
}

/// The regular face of `family` as egui font data.
fn load(family: &str) -> Option<FontData> {
    let db = db();
    let q = fontdb::Query { families: &[fontdb::Family::Name(family)], ..Default::default() };
    let id = db.query(&q)?;
    db.with_face_data(id, |data, index| FontData { index, ..FontData::from_owned(data.to_vec()) })
}

struct Installed {
    requested: (String, Vec<String>),
    /// What `requested` was when the previous frame began: egui applies fonts one frame late.
    active: Vec<String>,
}

static STATE: Mutex<Option<Installed>> = Mutex::new(None);

/// Call at the start of every frame. `ui_font` replaces the interface font ("" = built-in);
/// `overlay` lists the families the overlay styles use. Fonts that cannot be loaded are ignored.
pub fn sync(ctx: &Context, ui_font: &str, overlay: &[&str]) {
    let mut names: Vec<String> = overlay.iter().filter(|n| !n.is_empty()).map(|n| n.to_string()).collect();
    names.sort();
    names.dedup();
    let want = (ui_font.to_string(), names);
    let mut guard = STATE.lock().unwrap();
    let st = guard.get_or_insert_with(|| Installed { requested: (String::new(), Vec::new()), active: Vec::new() });
    st.active = st.requested.1.clone();
    if st.requested == want {
        return;
    }
    let mut defs = FontDefinitions::default();
    let mut add = |name: &str| -> bool {
        let Some(data) = load(name) else { return false };
        defs.font_data.insert(name.to_string(), std::sync::Arc::new(data));
        true
    };
    if !want.0.is_empty() && add(&want.0) {
        defs.families.entry(FontFamily::Proportional).or_default().insert(0, want.0.clone());
    }
    let fallback = defs.families[&FontFamily::Proportional].clone();
    for n in &want.1 {
        if add(n) {
            let mut list = vec![n.clone()];
            list.extend(fallback.iter().filter(|f| *f != n).cloned());
            defs.families.insert(FontFamily::Name(n.as_str().into()), list);
        }
    }
    ctx.set_fonts(defs);
    ctx.request_repaint();
    st.requested = want;
}

/// The family to draw overlay text in: the chosen font once it is active, else monospace or proportional.
pub fn family(name: &str, mono: bool) -> FontFamily {
    let ready = !name.is_empty() && STATE.lock().unwrap().as_ref().is_some_and(|s| s.active.iter().any(|n| n == name));
    if ready {
        FontFamily::Name(name.into())
    } else if mono {
        FontFamily::Monospace
    } else {
        FontFamily::Proportional
    }
}

/// A drop-down of installed fonts with a search box; "" is the built-in font. Returns true on change.
pub fn picker(ui: &mut egui::Ui, id: &str, current: &mut String) -> bool {
    let before = current.clone();
    let shown = if current.is_empty() { "Default".to_string() } else { current.clone() };
    // Stay open on a click in the search box; close only when a font is picked.
    egui::ComboBox::from_id_salt(id).selected_text(shown).width(220.0).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show_ui(ui, |ui| {
        let filter_id = ui.id().with("filter");
        let mut filter: String = ui.data(|d| d.get_temp(filter_id)).unwrap_or_default();
        ui.add(egui::TextEdit::singleline(&mut filter).hint_text("Search fonts"));
        ui.data_mut(|d| d.insert_temp(filter_id, filter.clone()));
        let needle = filter.to_lowercase();
        if ui.selectable_value(current, String::new(), "Default").clicked() {
            ui.close();
        }
        for name in installed().iter().filter(|n| n.to_lowercase().contains(&needle)) {
            if ui.selectable_value(current, name.clone(), name).clicked() {
                ui.close();
            }
        }
    });
    *current != before
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_and_loads_an_installed_font() {
        let first = installed().first().expect("a system always has some font").clone();
        assert!(load(&first).is_some_and(|d| !d.font.is_empty()));
        assert!(load("No Such Font 12345").is_none());
    }

    #[test]
    fn unknown_or_not_yet_active_font_falls_back() {
        assert_eq!(family("No Such Font 12345", true), FontFamily::Monospace);
        assert_eq!(family("", false), FontFamily::Proportional);
    }
}
