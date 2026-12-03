//! Numbers -> plain words. Colors come from the user's theme via `Level`.

use crate::theme::Level;

pub fn gpu_temp(c: f32, throttling: bool) -> (&'static str, Level) {
    if throttling {
        ("throttling", Level::Bad)
    } else if c < 60.0 {
        ("cool", Level::Good)
    } else if c < 80.0 {
        ("warm", Level::Warn)
    } else {
        ("hot", Level::Bad)
    }
}

pub fn load(pct: f32) -> (&'static str, Level) {
    if pct < 30.0 {
        ("light", Level::Good)
    } else if pct < 80.0 {
        ("busy", Level::Warn)
    } else {
        ("maxed out", Level::Bad)
    }
}

/// `unit` may carry a leading space (" MHz"); `None` becomes "n/a".
pub fn fmt(v: Option<f32>, unit: &str) -> String {
    match v {
        Some(v) => format!("{v:.0}{unit}"),
        None => "n/a".into(),
    }
}
