//! Windows frame source: the bundled Intel PresentMon reports every present event as CSV.

use super::{Shared, Status, Wake, text_lines};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const PRESENTMON: &[u8] = include_bytes!("../vendor/presentmon/PresentMon.exe");
const PRESENTMON_LICENSE: &[u8] = include_bytes!("../vendor/presentmon/LICENSE.txt");
const PRESENTMON_FILE: &str = "PresentMon-2.6.0.exe";
const SESSION: &str = "Petrolium";

/// Column positions in PresentMon's CSV header.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Columns {
    pid: usize,
    ms: usize,
}

impl Columns {
    pub fn from_header(line: &str) -> Option<Columns> {
        let names: Vec<&str> = line.trim().split(',').collect();
        let find = |n: &str| names.iter().position(|c| c.eq_ignore_ascii_case(n));
        Some(Columns { pid: find("ProcessID")?, ms: find("MsBetweenPresents").or_else(|| find("FrameTime"))? })
    }

    /// (pid, ms between presents) for one CSV row; `None` for rows without a usable time.
    pub fn parse(&self, line: &str) -> Option<(u32, f32)> {
        let f: Vec<&str> = line.trim().split(',').collect();
        let pid = f.get(self.pid)?.parse().ok()?;
        let ms: f32 = f.get(self.ms)?.parse().ok()?;
        (ms > 0.0 && ms.is_finite()).then_some((pid, ms))
    }
}

/// Writes the bundled PresentMon (and its MIT notice) next to the settings, once per version.
fn extract() -> std::io::Result<PathBuf> {
    let exe = crate::store::path(PRESENTMON_FILE);
    if let Some(dir) = exe.parent() {
        std::fs::create_dir_all(dir)?;
    }
    if std::fs::metadata(&exe).map(|m| m.len() as usize).ok() != Some(PRESENTMON.len()) {
        std::fs::write(&exe, PRESENTMON)?;
    }
    let lic = crate::store::path("PresentMon-LICENSE.txt");
    if !lic.exists() {
        std::fs::write(lic, PRESENTMON_LICENSE)?;
    }
    Ok(exe)
}

/// Starts PresentMon, which reports every present event on stdout as CSV.
fn launch() -> Result<Child, Status> {
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    use std::os::windows::process::CommandExt;
    if !crate::winapi::can_read_frame_events() {
        return Err(Status::NoPermission);
    }
    let exe = extract().map_err(|e| Status::Failed(format!("could not unpack PresentMon to {}: {e}", crate::store::path(PRESENTMON_FILE).display())))?;
    Command::new(exe)
        // Only the time between presents is read. GPU and display tracking are off: PresentMon
        // holds every frame back until the GPU and display report it, and on laptops whose
        // GPUs share the screen (NVIDIA + Intel) those reports can stop, so no frame came out.
        // They also multiply the events Windows must deliver, which made it drop them.
        .args(["--output_stdout", "--stop_existing_session", "--session_name", SESSION, "--no_track_input", "--no_track_gpu", "--no_track_display"])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map_err(|e| Status::Failed(format!("could not start PresentMon: {e}")))
}

pub fn start(shared: &Arc<Mutex<Shared>>, on_change: Wake) -> Result<Child, Status> {
    let mut child = launch()?;
    crate::winapi::kill_with_us(&child);
    let (stdout, stderr) = (child.stdout.take().unwrap(), child.stderr.take().unwrap());
    let errors = Arc::new(Mutex::new(String::new()));
    {
        let errors = errors.clone();
        std::thread::spawn(move || {
            for line in text_lines(stderr) {
                let mut e = errors.lock().unwrap();
                e.push_str(&line);
                e.push('\n');
            }
        });
    }
    let shared = shared.clone();
    std::thread::spawn(move || {
        let mut cols = None;
        for line in text_lines(stdout) {
            let Some(c) = cols else {
                cols = Columns::from_header(&line);
                if cols.is_some() {
                    shared.lock().unwrap().status = Status::Running;
                    on_change();
                }
                continue;
            };
            if let Some((pid, ms)) = c.parse(&line) {
                shared.lock().unwrap().push(pid, ms, Instant::now());
            }
        }
        // stdout closed: PresentMon has exited. Give the stderr reader a moment to finish.
        std::thread::sleep(Duration::from_millis(300));
        let err = errors.lock().unwrap().clone();
        let mut sh = shared.lock().unwrap();
        sh.status = if err.to_ascii_lowercase().contains("access denied") {
            Status::NoPermission
        } else {
            let last = err.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("PresentMon stopped").trim();
            Status::Failed(last.trim_start_matches("error: ").to_string())
        };
        drop(sh);
        on_change();
    });
    Ok(child)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_columns_by_name_in_any_order() {
        let c = Columns::from_header("Application,ProcessID,SwapChainAddress,PresentRuntime,MsBetweenPresents,MsCPUBusy").unwrap();
        assert_eq!(c.parse("game.exe,1234,0x1,DXGI,16.6,3.0"), Some((1234, 16.6)));
        assert_eq!(c.parse("game.exe,1234,0x1,DXGI,NA,3.0"), None);
        assert_eq!(c.parse("short,row"), None);
        assert!(Columns::from_header("Application,MsCPUBusy").is_none());
    }

    #[test]
    fn older_frametime_column_also_works() {
        let c = Columns::from_header("Application,ProcessID,FrameTime").unwrap();
        assert_eq!(c.parse("<unknown>,77,8.3"), Some((77, 8.3)));
    }

    #[test]
    fn reads_utf16_csv() {
        let text = "\u{feff}Application,ProcessID,MsBetweenPresents\r\ngame.exe,42,16.7\r\n";
        let utf16: Vec<u8> = text.encode_utf16().flat_map(u16::to_le_bytes).collect();
        let lines: Vec<String> = text_lines(&utf16[..]).collect();
        let c = Columns::from_header(&lines[0]).unwrap();
        assert_eq!(c.parse(&lines[1]), Some((42, 16.7)));
    }
}
