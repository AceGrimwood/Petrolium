//! Linux frame source: MangoHud's CSV log.
//!
//! The package (packaging/linux) sets for every session: `MANGOHUD=1`, which loads MangoHud's
//! Vulkan layer into Vulkan programs (Proton games and most native ones), and `MANGOHUD_CONFIG`
//! with its HUD hidden and logging from the start, every 100 ms, into `DIR`. MangoHud appends a
//! row per interval and flushes it, so the log is live. Rows are samples (frame rate and frame
//! time), not single frames: each becomes as many frames of its frame time as it covers, which
//! keeps FPS, 1% low and the frame-time graph meaningful.

use super::{Shared, Status, Wake};
use std::collections::HashMap;
use std::io::{Read, Seek, SeekFrom};
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};

/// Where MangoHud writes its logs: `output_folder` in packaging/linux/90-petrolium-mangohud.conf.
pub const DIR: &str = "/tmp/petrolium";
/// How often the logs are read.
const EVERY: Duration = Duration::from_millis(200);
/// A log not written for this long belongs to a program that has ended: it is deleted.
const DONE: Duration = Duration::from_secs(600);
/// A log longer than this is emptied once read; MangoHud appends, so it carries on from the start.
const MAX_LEN: u64 = 1 << 20;
/// Rows read from a log already running when Petrolium starts: about the last second.
const BACKLOG_ROWS: usize = 10;

pub fn setup_missing() -> Option<String> {
    let on_path = |exe: &str| std::env::var_os("PATH").is_some_and(|p| std::env::split_paths(&p).any(|d| d.join(exe).is_file()));
    if !on_path("mangohud") {
        return Some("MangoHud is not installed: install the mangohud package.".into());
    }
    if std::env::var("MANGOHUD").as_deref() != Ok("1") {
        return Some("MangoHud is not on for games yet: sign out and back in once after installing Petrolium.".into());
    }
    None
}

/// Column positions in MangoHud's frame-metrics header.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Columns {
    fps: usize,
    frametime: usize,
    /// Nanoseconds since logging started.
    elapsed: Option<usize>,
}

impl Columns {
    fn from_header(line: &str) -> Option<Columns> {
        let names: Vec<&str> = line.trim().split(',').collect();
        let find = |n: &str| names.iter().position(|c| c.trim().eq_ignore_ascii_case(n));
        Some(Columns { fps: find("fps")?, frametime: find("frametime")?, elapsed: find("elapsed") })
    }

    /// (frame rate, frame time in ms, elapsed ns) of one row; `None` for rows without frames.
    fn parse(&self, line: &str) -> Option<(f32, f32, Option<f64>)> {
        let f: Vec<&str> = line.trim().split(',').collect();
        let fps: f32 = f.get(self.fps)?.trim().parse().ok()?;
        let ms: f32 = f.get(self.frametime)?.trim().parse().ok()?;
        let elapsed = self.elapsed.and_then(|i| f.get(i)?.trim().parse().ok());
        (fps > 0.0 && ms > 0.0 && fps.is_finite() && ms.is_finite()).then_some((fps, ms, elapsed))
    }
}

/// The program a log belongs to, from its name `<program>_YYYY-MM-DD_HH-MM-SS.csv`.
/// `None` for anything else, such as MangoHud's end-of-run `..._summary.csv`.
fn program_of(path: &Path) -> Option<String> {
    let stem = path.file_name()?.to_str()?.strip_suffix(".csv")?;
    let mut parts = stem.rsplitn(3, '_');
    let (time, date, program) = (parts.next()?, parts.next()?, parts.next()?);
    let stamp = |s: &str, n: usize| s.len() == n && s.bytes().all(|b| b.is_ascii_digit() || b == b'-');
    (stamp(time, 8) && stamp(date, 10) && !program.is_empty()).then(|| program.to_string())
}

/// How many frames a sample stands for: its frame rate over the time since the previous sample.
fn frames_in(fps: f32, secs: f64) -> usize {
    ((fps as f64 * secs).round() as usize).clamp(1, 1000)
}

/// The running process a log belongs to: the newest whose program name matches. MangoHud names
/// a Wine/Proton game after its .exe, which is the process's first argument and (cut to 15
/// characters by the kernel) its name.
fn pid_of(sys: &mut sysinfo::System, program: &str) -> Option<u32> {
    sys.refresh_processes(sysinfo::ProcessesToUpdate::All, true);
    let base = |s: &str| s.rsplit(['/', '\\']).next().unwrap_or(s).to_string();
    sys.processes()
        .iter()
        .filter(|(_, p)| p.thread_kind().is_none())
        .filter(|(_, p)| {
            let name = p.name().to_string_lossy();
            name == program
                || (name.len() >= 15 && program.starts_with(&*name))
                || p.exe().and_then(|e| e.file_name()).is_some_and(|f| f.to_string_lossy() == program)
                || p.cmd().first().is_some_and(|c| base(&c.to_string_lossy()) == program)
        })
        .max_by_key(|(_, p)| p.start_time())
        .map(|(pid, _)| pid.as_u32())
}

#[derive(Default)]
struct Log {
    offset: u64,
    cols: Option<Columns>,
    /// Text after the last complete line.
    rest: String,
    pid: Option<u32>,
    /// When the process was last looked for, while not found.
    looked: Option<Instant>,
    last_elapsed: Option<f64>,
    seen_rows: bool,
}

/// Reads a log's new rows into frames. True if any arrived.
fn read(path: &Path, log: &mut Log, program: &str, sys: &mut sysinfo::System, shared: &Mutex<Shared>) -> bool {
    let Ok(mut f) = std::fs::File::open(path) else { return false };
    let len = f.metadata().map(|m| m.len()).unwrap_or(0);
    if len < log.offset {
        log.offset = 0; // emptied
        log.rest.clear();
    }
    if len == log.offset || f.seek(SeekFrom::Start(log.offset)).is_err() {
        return false;
    }
    let mut buf = Vec::new();
    if f.take(len - log.offset).read_to_end(&mut buf).is_err() {
        return false;
    }
    log.offset += buf.len() as u64;
    log.rest.push_str(&String::from_utf8_lossy(&buf));
    let Some(end) = log.rest.rfind('\n') else { return false };
    let text: String = log.rest.drain(..=end).collect();

    let mut rows = Vec::new();
    for line in text.lines() {
        match log.cols {
            None => log.cols = Columns::from_header(line),
            Some(c) => rows.extend(c.parse(line)),
        }
    }
    if !log.seen_rows {
        // A game already running when Petrolium started: only its last moments are current.
        rows.drain(..rows.len().saturating_sub(BACKLOG_ROWS));
    }
    log.seen_rows |= !rows.is_empty();
    if log.pid.is_none() && !rows.is_empty() && log.looked.is_none_or(|t| t.elapsed() > Duration::from_secs(5)) {
        log.looked = Some(Instant::now());
        log.pid = pid_of(sys, program);
    }
    let Some(pid) = log.pid else { return false };
    let now = Instant::now();
    let mut sh = shared.lock().unwrap();
    for &(fps, ms, elapsed) in &rows {
        let secs = match (elapsed, log.last_elapsed) {
            (Some(e), Some(p)) if e > p && e - p < 5e9 => (e - p) / 1e9,
            _ => 0.1,
        };
        log.last_elapsed = elapsed.or(log.last_elapsed);
        for _ in 0..frames_in(fps, secs) {
            sh.push(pid, ms, now);
        }
    }
    drop(sh);
    if log.offset > MAX_LEN && log.rest.is_empty() && std::fs::OpenOptions::new().write(true).open(path).and_then(|f| f.set_len(0)).is_ok() {
        log.offset = 0;
    }
    !rows.is_empty()
}

/// The log folder, shared by every user's games like /tmp itself. The package's tmpfiles.d rule
/// makes it at boot; this covers running without the package.
fn make_dir() -> std::io::Result<()> {
    let dir = Path::new(DIR);
    if !dir.is_dir() {
        std::fs::create_dir_all(dir)?;
        std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o1777))?;
    }
    Ok(())
}

pub fn start(shared: &Arc<Mutex<Shared>>, on_change: Wake, stop: &Arc<AtomicBool>) -> Result<(), Status> {
    make_dir().map_err(|e| Status::Failed(format!("could not create {DIR}: {e}")))?;
    shared.lock().unwrap().status = Status::Running;
    let (shared, stop) = (shared.clone(), stop.clone());
    std::thread::spawn(move || {
        let mut logs: HashMap<PathBuf, Log> = HashMap::new();
        let mut sys = sysinfo::System::new();
        let uid = unsafe { libc::getuid() };
        while !stop.load(Ordering::Relaxed) {
            let mut any = false;
            for entry in std::fs::read_dir(DIR).into_iter().flatten().flatten() {
                let path = entry.path();
                let Ok(meta) = entry.metadata() else { continue };
                if !meta.is_file() || meta.uid() != uid {
                    continue;
                }
                let age = meta.modified().ok().and_then(|m| SystemTime::now().duration_since(m).ok()).unwrap_or_default();
                let program = program_of(&path);
                // Ended programs' logs, and MangoHud's summaries, are of no further use.
                if age > DONE || (program.is_none() && age > Duration::from_secs(60)) {
                    let _ = std::fs::remove_file(&path);
                    continue;
                }
                let Some(program) = program else { continue };
                let log = logs.entry(path.clone()).or_default();
                any |= read(&path, log, &program, &mut sys, &shared);
            }
            logs.retain(|p, _| p.exists());
            if any {
                on_change();
            }
            std::thread::sleep(EVERY);
        }
    });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn program_comes_from_the_log_name() {
        assert_eq!(program_of(Path::new("/tmp/petrolium/Cyberpunk2077.exe_2026-12-03_18-05-36.csv")).as_deref(), Some("Cyberpunk2077.exe"));
        assert_eq!(program_of(Path::new("/tmp/petrolium/my_game_2026-12-03_18-05-36.csv")).as_deref(), Some("my_game"));
        assert_eq!(program_of(Path::new("/tmp/petrolium/my_game_2026-12-03_18-05-36_summary.csv")), None);
        assert_eq!(program_of(Path::new("/tmp/petrolium/notes.csv")), None);
    }

    #[test]
    fn reads_mangohud_rows() {
        let c = Columns::from_header("fps,frametime,cpu_load,cpu_power,gpu_load,cpu_temp,gpu_temp,gpu_core_clock,gpu_mem_clock,gpu_vram_used,gpu_power,ram_used,swap_used,process_rss,cpu_mhz,elapsed").unwrap();
        assert_eq!(c.parse("143.9,6.95,31,0,97,60,70,2100,9000,5.1,220,12.3,0,2.5,4300,1500000000"), Some((143.9, 6.95, Some(1.5e9))));
        assert_eq!(c.parse("0,0,1,0,0,0,0,0,0,0,0,0,0,0,0,10"), None);
        assert!(Columns::from_header("os,cpu,gpu,ram,kernel,driver,cpuscheduler").is_none());
    }

    #[test]
    fn a_sample_stands_for_the_frames_it_covers() {
        assert_eq!(frames_in(144.0, 0.1), 14);
        assert_eq!(frames_in(5.0, 0.1), 1);
    }
}
