//! Frame rate of any game, read from what the system (or a frame-rate tool) already records:
//! - Windows: Intel PresentMon (MIT, bundled) reads the present events Windows logs (ETW). No
//!   injection, so anti-cheat has nothing to object to. Windows only lets admins or members of
//!   "Performance Log Users" read those events.
//! - Linux: MangoHud's log. The package turns MangoHud on for Vulkan games, with its own HUD
//!   hidden and logging to `/tmp/petrolium` (see `packaging/linux`).
//! - macOS: the Metal Performance HUD's log in the system log, for games started with it on.
//!
//! Every source feeds the same per-process frame times, so the rest of the app does not care.

use std::collections::{HashMap, VecDeque};
use std::io::{BufRead, BufReader, Read};
use std::process::Child;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[cfg(target_os = "linux")]
#[path = "fps_mangohud.rs"]
mod mangohud;
#[cfg(target_os = "macos")]
#[path = "fps_metal.rs"]
mod metal;
#[cfg(windows)]
#[path = "fps_presentmon.rs"]
mod presentmon;

/// How much frame history is kept per process (for 1% low and the frame-time graph).
const KEEP: Duration = Duration::from_secs(10);
/// A process counts as rendering if it presented this recently.
const RECENT: Duration = Duration::from_secs(1);

#[derive(Clone, PartialEq, Debug)]
pub enum Status {
    Starting,
    Running,
    /// Windows refused the trace session: needs admin or "Performance Log Users".
    #[cfg_attr(not(windows), allow(dead_code))]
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
    since_prune: u32,
}

impl Shared {
    /// One frame of `pid`, drawn `ms` after its previous one.
    fn push(&mut self, pid: u32, ms: f32, now: Instant) {
        self.last_frame = now;
        if let Some(r) = self.recording.as_mut().filter(|r| r.pid == pid) {
            r.frames_ms.push(ms);
        }
        let p = self.procs.entry(pid).or_default();
        p.frames.push_back((now, ms));
        while p.frames.front().is_some_and(|f| now - f.0 > KEEP) {
            p.frames.pop_front();
        }
        self.since_prune += 1;
        if self.since_prune > 2000 {
            self.since_prune = 0;
            self.procs.retain(|_, p| p.frames.back().is_some_and(|f| now - f.0 < KEEP));
        }
    }
}

type Wake = Arc<dyn Fn() + Send + Sync>;

pub struct Fps {
    shared: Arc<Mutex<Shared>>,
    child: Option<Child>,
    /// Tells a source's reader thread to end.
    stop: Arc<AtomicBool>,
}

impl Drop for Fps {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(c) = &mut self.child {
            let _ = c.kill();
        }
    }
}

/// Text lines of a source's output. PresentMon's messages are UTF-16 when redirected while other
/// text may be UTF-8, so each line is cleaned on its own: in UTF-16 every ASCII character carries
/// a NUL byte, and byte-order marks appear. Dropping both leaves the ASCII text (all that is
/// needed: column names, process ids and times) whichever encoding came, or a mix of both.
#[cfg_attr(target_os = "linux", allow(dead_code))]
pub fn text_lines(r: impl Read) -> impl Iterator<Item = String> {
    let mut r = BufReader::new(r);
    std::iter::from_fn(move || loop {
        let mut bytes = Vec::new();
        if r.read_until(b'\n', &mut bytes).ok()? == 0 {
            return None;
        }
        // NUL, and the UTF-16 (FF FE) and UTF-8 (EF BB BF) byte-order marks.
        bytes.retain(|b| !matches!(b, 0x00 | 0xFF | 0xFE));
        let line = String::from_utf8_lossy(&bytes);
        let line = line.trim_start_matches('\u{feff}').trim_end_matches(['\r', '\n']);
        // Blank lines carry nothing (and UTF-16's last NUL would make one).
        if !line.is_empty() {
            return Some(line.to_string());
        }
    })
}

#[cfg_attr(not(target_os = "linux"), allow(unused_variables))]
/// Starts this system's source; `Ok(Some)` is a helper process to stop with the capture.
fn start_source(shared: &Arc<Mutex<Shared>>, wake: Wake, stop: &Arc<AtomicBool>) -> Result<Option<Child>, Status> {
    #[cfg(windows)]
    return presentmon::start(shared, wake).map(Some);
    #[cfg(target_os = "linux")]
    return mangohud::start(shared, wake, stop).map(|()| None);
    #[cfg(target_os = "macos")]
    return metal::start(shared, wake).map(Some);
    #[allow(unreachable_code)]
    {
        let _ = (shared, wake, stop);
        Err(Status::Failed("FPS capture is not available on this system".into()))
    }
}

/// What the FPS section says about where frame rates come from, and what a game needs.
pub fn source_help() -> &'static str {
    if cfg!(windows) {
        "Frame rates come from Windows' own present events: nothing is injected into games."
    } else if cfg!(target_os = "linux") {
        "Frame rates come from MangoHud's log (its own HUD stays hidden). Petrolium's package turns MangoHud on for Vulkan games, which covers Proton and most native games, after you sign out and back in once. OpenGL games need the Steam launch option: mangohud %command%"
    } else if cfg!(target_os = "macos") {
        "Frame rates come from the Metal Performance HUD that macOS logs. Turn it on per game, e.g. as the Steam launch option below (macOS then also draws its own small HUD)."
    } else {
        ""
    }
}

/// Text to copy for a game's launch options, where one is needed.
pub fn launch_option() -> Option<&'static str> {
    #[cfg(target_os = "macos")]
    return Some(metal::LAUNCH_OPTION);
    #[allow(unreachable_code)]
    None
}

/// A setup step still missing on this system, if any.
pub fn setup_missing() -> Option<String> {
    #[cfg(target_os = "linux")]
    return mangohud::setup_missing();
    #[allow(unreachable_code)]
    None
}

impl Fps {
    /// Starts capturing every process. `on_change` is called when frames or status arrive.
    pub fn start(on_change: impl Fn() + Send + Sync + 'static) -> Fps {
        let shared = Arc::new(Mutex::new(Shared { status: Status::Starting, procs: HashMap::new(), recording: None, last_frame: Instant::now(), since_prune: 0 }));
        let stop = Arc::new(AtomicBool::new(false));
        let child = match start_source(&shared, Arc::new(on_change), &stop) {
            Ok(c) => c,
            Err(status) => {
                shared.lock().unwrap().status = status;
                None
            }
        };
        Fps { shared, child, stop }
    }

    /// Running, but no program's frames for a while. Windows itself (dwm) draws whenever anything
    /// on screen changes, so this means the trace has stopped delivering events (Windows drops
    /// them when its trace buffers overflow), and capture should be restarted. Elsewhere frames
    /// only come from games, so silence means nothing.
    pub fn stalled(&self) -> bool {
        let sh = self.shared.lock().unwrap();
        cfg!(windows) && sh.status == Status::Running && sh.last_frame.elapsed() > Duration::from_secs(5)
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
    fn reads_utf16_utf8_and_mixed_lines() {
        let text = "\u{feff}Application,ProcessID\r\ngame.exe,42\r\n";
        let utf16: Vec<u8> = text.encode_utf16().flat_map(u16::to_le_bytes).collect();
        let lines: Vec<String> = text_lines(&utf16[..]).collect();
        assert_eq!(lines, ["Application,ProcessID", "game.exe,42"]);
        // UTF-8, also after a UTF-16 message, reads the same.
        let mut mixed: Vec<u8> = "\u{feff}warning\n".encode_utf16().flat_map(u16::to_le_bytes).collect();
        mixed.extend_from_slice("\u{feff}a,b\r\nc,d".as_bytes());
        let lines: Vec<String> = text_lines(&mixed[..]).collect();
        assert_eq!(lines, ["warning", "a,b", "c,d"]);
    }
}

#[cfg(test)]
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
