//! JSON persistence: %APPDATA%\Petrolium on Windows, ~/Library/Application Support/Petrolium on macOS,
//! $XDG_CONFIG_HOME (or ~/.config)/Petrolium elsewhere.

use serde::{Serialize, de::DeserializeOwned};
use std::path::PathBuf;

fn dir() -> PathBuf {
    // Some launchers start programs with a thin environment: fall back step by step, never to the
    // working directory (which may be anywhere, even read-only).
    let home = |sub: &[&str]| std::env::var_os("HOME").map(|h| sub.iter().fold(PathBuf::from(h), |p, s| p.join(s)));
    let base = if cfg!(windows) {
        std::env::var_os("APPDATA").map(PathBuf::from).or_else(|| std::env::var_os("USERPROFILE").map(|p| PathBuf::from(p).join("AppData").join("Roaming")))
    } else if cfg!(target_os = "macos") {
        home(&["Library", "Application Support"])
    } else {
        std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).filter(|p| p.is_absolute()).or_else(|| home(&[".config"]))
    }
    .or_else(|| std::env::current_exe().ok().and_then(|e| e.parent().map(PathBuf::from)))
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("Petrolium")
}

pub fn path(name: &str) -> PathBuf {
    dir().join(name)
}

/// JSON text, ignoring the byte-order mark some editors (and PowerShell) put in front.
fn parse<T: DeserializeOwned>(text: &str) -> Option<T> {
    serde_json::from_str(text.trim_start_matches('\u{feff}')).ok()
}

/// Missing file -> default. A corrupt file must not stop the app starting, nor be lost when
/// defaults are saved over it: it is kept as `<name>.bad`.
pub fn load<T: DeserializeOwned + Default>(name: &str) -> T {
    let p = path(name);
    let Ok(text) = std::fs::read_to_string(&p) else { return T::default() };
    parse(&text).unwrap_or_else(|| {
        let _ = std::fs::copy(&p, path(&format!("{name}.bad")));
        T::default()
    })
}

pub fn save<T: Serialize>(name: &str, value: &T) {
    let _ = std::fs::create_dir_all(dir());
    if let Ok(s) = serde_json::to_string_pretty(value) {
        // Written beside the file and moved over it: a crash or a killed process (the installer
        // closing the app) can never leave a half-written settings file behind.
        let tmp = path(&format!("{name}.tmp"));
        if std::fs::write(&tmp, s).is_ok() && std::fs::rename(&tmp, path(name)).is_err() {
            let _ = std::fs::remove_file(tmp);
        }
    }
}

/// Copies `name` to `copy` (same folder) unless that copy already exists.
pub fn keep_copy(name: &str, copy: &str) {
    let to = path(copy);
    if !to.exists() {
        let _ = std::fs::copy(path(name), to);
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn reads_json_with_byte_order_mark() {
        assert_eq!(super::parse::<Vec<u8>>("\u{feff}[1, 2]"), Some(vec![1, 2]));
        assert_eq!(super::parse::<Vec<u8>>("[1, 2]"), Some(vec![1, 2]));
        assert_eq!(super::parse::<Vec<u8>>("nope"), None);
    }
}
