//! JSON persistence under %APPDATA%\Petrolium.

use serde::{Serialize, de::DeserializeOwned};
use std::path::PathBuf;

fn dir() -> PathBuf {
    let base = std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."));
    base.join("Petrolium")
}

pub fn path(name: &str) -> PathBuf {
    dir().join(name)
}

/// Missing or unreadable file -> default. A corrupt file must not stop the app starting.
pub fn load<T: DeserializeOwned + Default>(name: &str) -> T {
    std::fs::read_to_string(path(name)).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}

pub fn save<T: Serialize>(name: &str, value: &T) {
    let _ = std::fs::create_dir_all(dir());
    if let Ok(s) = serde_json::to_string_pretty(value) {
        let _ = std::fs::write(path(name), s);
    }
}
