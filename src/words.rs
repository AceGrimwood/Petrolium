//! Numbers -> plain words and colors.

use eframe::egui::Color32;

pub const GOOD: Color32 = Color32::from_rgb(80, 200, 120);
pub const WARN: Color32 = Color32::from_rgb(240, 190, 60);
pub const BAD: Color32 = Color32::from_rgb(235, 90, 80);
pub const DIM: Color32 = Color32::from_gray(140);

pub fn gpu_temp(c: f32, throttling: bool) -> (&'static str, Color32) {
    if throttling {
        ("throttling", BAD)
    } else if c < 60.0 {
        ("cool", GOOD)
    } else if c < 80.0 {
        ("warm", WARN)
    } else {
        ("hot", BAD)
    }
}

pub fn load(pct: f32) -> (&'static str, Color32) {
    if pct < 30.0 {
        ("light", GOOD)
    } else if pct < 80.0 {
        ("busy", WARN)
    } else {
        ("maxed out", BAD)
    }
}

pub fn fmt(v: Option<f32>, unit: &str) -> String {
    match v {
        Some(v) => format!("{v:.0}{unit}"),
        None => "n/a".into(),
    }
}
