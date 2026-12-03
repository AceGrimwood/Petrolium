//! Frame rate of any game without touching it: Intel PresentMon (MIT, bundled) reads the
//! present events Windows already logs (ETW). No injection, so anti-cheat has nothing to object to.
//! Windows only lets admins or members of "Performance Log Users" read those events.

use std::collections::{HashMap, VecDeque};
use std::io::{BufRead, BufReader, Read};
#[cfg(windows)]
use std::path::PathBuf;
use std::process::Child;
#[cfg(windows)]
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[cfg(windows)]
const PRESENTMON: &[u8] = include_bytes!("../vendor/presentmon/PresentMon.exe");
#[cfg(windows)]
const PRESENTMON_LICENSE: &[u8] = include_bytes!("../vendor/presentmon/LICENSE.txt");
#[cfg(windows)]
const PRESENTMON_FILE: &str = "PresentMon-2.6.0.exe";
#[cfg(windows)]
const SESSION: &str = "Petrolium";
/// How much frame history is kept per process (for 1% low and the frame-time graph).
const KEEP: Duration = Duration::from_secs(10);
/// A process counts as rendering if it presented this recently.
const RECENT: Duration = Duration::from_secs(1);

#[derive(Clone, PartialEq, Debug)]
pub enum Status {
    Starting,
    Running,
    /// Windows refused the trace session: needs admin or "Performance Log Users".
    NoPermission,
    Failed(String),
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Live {
    pub fps: f32,
    pub frametime_ms: f32,
    pub low_1pct: f32,
}

#[derive(Default)]
struct Proc {
    /// (arrival, ms since this process's previous present)
    frames: VecDeque<(Instant, f32)>,
}

struct Recording {
    pid: u32,
    started: Instant,
    frames_ms: Vec<f32>,
}

struct Shared {
    status: Status,
    procs: HashMap<u32, Proc>,
    recording: Option<Recording>,
    /// When the last frame of any program arrived (or capture started).
    last_frame: Instant,
}

pub struct Fps {
    shared: Arc<Mutex<Shared>>,
    child: Option<Child>,
}

impl Drop for Fps {
    fn drop(&mut self) {
        if let Some(c) = &mut self.child {
            let _ = c.kill();
        }
    }
}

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
#[cfg(windows)]
fn extract() -> std::io::Result<PathBuf> {
    let exe = crate::store::path(PRESENTMON_FILE);
    if let Some(dir) = exe.parent() {
        std::fs::create_dir_all(dir)?;
    }
    if std::fs::metadata(&exe).map(|m| m.len() as usize) .ok() != Some(PRESENTMON.len()) {
        std::fs::write(&exe, PRESENTMON)?;
    }
    let lic = crate::store::path("PresentMon-LICENSE.txt");
    if !lic.exists() {
        std::fs::write(lic, PRESENTMON_LICENSE)?;
    }
    Ok(exe)
}

/// Starts PresentMon, which reports every present event on stdout as CSV.
#[cfg(windows)]
fn launch() -> Result<Child, String> {
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    use std::os::windows::process::CommandExt;
    let exe = extract().map_err(|e| format!("could not unpack PresentMon to {}: {e}", crate::store::path(PRESENTMON_FILE).display()))?;
    Command::new(exe)
        .args(["--output_stdout", "--stop_existing_session", "--session_name", SESSION, "--no_track_input"])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map_err(|e| format!("could not start PresentMon: {e}"))
}

/// PresentMon reads Windows' ETW events; nothing equivalent is wired up elsewhere.
#[cfg(not(windows))]
fn launch() -> Result<Child, String> {
    Err("FPS capture is only available on Windows".into())
}

impl Fps {
    /// Starts capturing every process. `on_change` is called when frames or status arrive.
    pub fn start(on_change: impl Fn() + Send + Sync + 'static) -> Fps {
        let shared = Arc::new(Mutex::new(Shared { status: Status::Starting, procs: HashMap::new(), recording: None, last_frame: Instant::now() }));
        let fail = |shared: &Arc<Mutex<Shared>>, msg: String| shared.lock().unwrap().status = Status::Failed(msg);
        let mut child = match launch() {
            Ok(c) => c,
            Err(e) => {
                fail(&shared, e);
                return Fps { shared, child: None };
            }
        };
        crate::winapi::kill_with_us(&child);
        let on_change = Arc::new(on_change);

        let (stdout, mut stderr) = (child.stdout.take().unwrap(), child.stderr.take().unwrap());
        let errors = Arc::new(Mutex::new(String::new()));
        {
            let errors = errors.clone();
            std::thread::spawn(move || {
                let _ = stderr.read_to_string(&mut errors.lock().unwrap());
            });
        }
        {
            let (shared, on_change) = (shared.clone(), on_change.clone());
            std::thread::spawn(move || {
                let mut cols = None;
                let mut since_prune = 0u32;
                for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                    let Some(c) = cols else {
                        cols = Columns::from_header(&line);
                        if cols.is_some() {
                            shared.lock().unwrap().status = Status::Running;
                            on_change();
                        }
                        continue;
                    };
                    let Some((pid, ms)) = c.parse(&line) else { continue };
                    let now = Instant::now();
                    let mut sh = shared.lock().unwrap();
                    sh.last_frame = now;
                    if let Some(r) = sh.recording.as_mut().filter(|r| r.pid == pid) {
                        r.frames_ms.push(ms);
                    }
                    let p = sh.procs.entry(pid).or_default();
                    p.frames.push_back((now, ms));
                    while p.frames.front().is_some_and(|f| now - f.0 > KEEP) {
                        p.frames.pop_front();
                    }
                    since_prune += 1;
                    if since_prune > 2000 {
                        since_prune = 0;
                        sh.procs.retain(|_, p| p.frames.back().is_some_and(|f| now - f.0 < KEEP));
                    }
                }
                // stdout closed: PresentMon has exited. Give the stderr reader a moment to finish.
                std::thread::sleep(Duration::from_millis(300));
                let err = errors.lock().unwrap().clone();
                let mut sh = shared.lock().unwrap();
                sh.status = if err.contains("access denied") {
                    Status::NoPermission
                } else {
                    let last = err.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("PresentMon stopped").trim();
                    Status::Failed(last.trim_start_matches("error: ").to_string())
                };
                drop(sh);
                on_change();
            });
        }
        Fps { shared, child: Some(child) }
    }

    /// Running, but no program's frames for a while. Windows itself (dwm) draws whenever anything
    /// on screen changes, so this means the trace has stopped delivering events (Windows drops
    /// them when its trace buffers overflow), and capture should be restarted.
    pub fn stalled(&self) -> bool {
        let sh = self.shared.lock().unwrap();
        sh.status == Status::Running && sh.last_frame.elapsed() > Duration::from_secs(5)
    }

    pub fn status(&self) -> Status {
        self.shared.lock().unwrap().status.clone()
    }

    /// Current frame rate of a process, if it is rendering.
    pub fn live(&self, pid: u32) -> Option<Live> {
        let sh = self.shared.lock().unwrap();
        let frames = &sh.procs.get(&pid)?.frames;
        let now = Instant::now();
        let recent: Vec<f32> = frames.iter().filter(|f| now - f.0 < RECENT).map(|f| f.1).collect();
        if recent.len() < 2 {
            return None;
        }
        let avg_ms = recent.iter().sum::<f32>() / recent.len() as f32;
        let all: Vec<f32> = frames.iter().map(|f| f.1).collect();
        let s = crate::benchmark::frame_stats(&all)?;
        Some(Live { fps: 1000.0 / avg_ms, frametime_ms: avg_ms, low_1pct: s.low_1pct })
    }

    /// Up to `n` most recent frame times (ms) of a process, oldest first.
    pub fn frame_times(&self, pid: u32, n: usize) -> Vec<f32> {
        let sh = self.shared.lock().unwrap();
        sh.procs.get(&pid).map_or_else(Vec::new, |p| p.frames.iter().rev().take(n).rev().map(|f| f.1).collect())
    }

    /// Processes that presented a frame within the last second.
    pub fn rendering(&self) -> Vec<u32> {
        let sh = self.shared.lock().unwrap();
        let now = Instant::now();
        sh.procs.iter().filter(|(_, p)| p.frames.back().is_some_and(|f| now - f.0 < RECENT)).map(|(pid, _)| *pid).collect()
    }

    pub fn start_recording(&self, pid: u32) {
        self.shared.lock().unwrap().recording = Some(Recording { pid, started: Instant::now(), frames_ms: Vec::new() });
    }

    /// (pid, seconds so far) while recording.
    pub fn recording(&self) -> Option<(u32, f32)> {
        self.shared.lock().unwrap().recording.as_ref().map(|r| (r.pid, r.started.elapsed().as_secs_f32()))
    }

    /// Stops recording; returns the frame times (ms) captured for that process.
    pub fn stop_recording(&self) -> Option<(u32, Vec<f32>)> {
        self.shared.lock().unwrap().recording.take().map(|r| (r.pid, r.frames_ms))
    }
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
}

#[cfg(all(test, windows))]
mod live_tests {
    /// Needs a game drawing frames: `cargo test -- --ignored live_fps --nocapture`.
    #[test]
    #[ignore]
    fn live_fps() {
        let f = super::Fps::start(|| {});
        std::thread::sleep(std::time::Duration::from_secs(6));
        println!("status {:?}", f.status());
        for pid in f.rendering() {
            println!("{pid} {:?} {}", f.live(pid), crate::winapi::exe_name(pid).unwrap_or_default());
        }
    }
}
