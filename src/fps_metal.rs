//! macOS frame source: the Metal Performance HUD's log.
//!
//! A game started with `MTL_HUD_ENABLED=1 MTL_HUD_LOG_ENABLED=1` writes its frame statistics to
//! the system log about once a second, as `metal-HUD: <first frame>,<misses>,<memory>,` followed
//! by a present interval and a GPU time for each frame. `log stream` hands those lines over as
//! they are written, with the process id, and needs no special rights. Built into macOS: there
//! is nothing to install.

use super::{Shared, Status, Wake, text_lines};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::Instant;

pub const LAUNCH_OPTION: &str = "MTL_HUD_ENABLED=1 MTL_HUD_LOG_ENABLED=1 %command%";

pub fn start(shared: &Arc<Mutex<Shared>>, on_change: Wake) -> Result<Child, Status> {
    let mut child = Command::new("/usr/bin/log")
        .args(["stream", "--style", "ndjson", "--level", "info", "--predicate", "eventMessage CONTAINS \"metal-HUD\""])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| Status::Failed(format!("could not read the system log: {e}")))?;
    let stdout = child.stdout.take().unwrap();
    shared.lock().unwrap().status = Status::Running;
    let shared = shared.clone();
    std::thread::spawn(move || {
        for line in text_lines(stdout) {
            let Some((pid, frames)) = parse_line(&line) else { continue };
            let now = Instant::now();
            let mut sh = shared.lock().unwrap();
            for ms in frames {
                sh.push(pid, ms, now);
            }
            drop(sh);
            on_change();
        }
        shared.lock().unwrap().status = Status::Failed("the system log stream stopped".into());
        on_change();
    });
    Ok(child)
}

/// (pid, present intervals in ms) from one line of `log stream --style ndjson`.
fn parse_line(line: &str) -> Option<(u32, Vec<f32>)> {
    let v: serde_json::Value = serde_json::from_str(line).ok()?;
    let pid = u32::try_from(v.get("processID")?.as_u64()?).ok()?;
    Some((pid, intervals(v.get("eventMessage")?.as_str()?)?))
}

/// Present intervals (ms) from a `metal-HUD:` message: after the first frame number, the missed
/// frames and the memory used come pairs of present interval and GPU time.
fn intervals(msg: &str) -> Option<Vec<f32>> {
    let data = msg.split_once("metal-HUD:")?.1;
    let nums: Vec<f32> = data.split(',').map(|f| f.trim().parse::<f32>()).collect::<Result<_, _>>().ok()?;
    let times: Vec<f32> = nums.get(3..)?.iter().step_by(2).copied().filter(|v| *v > 0.0 && v.is_finite()).collect();
    // Apple does not document the unit. Read as seconds if every interval is under one: no
    // game holds 1000+ FPS for a whole second's worth of frames.
    let scale = if times.iter().all(|v| *v < 1.0) { 1000.0 } else { 1.0 };
    (!times.is_empty()).then(|| times.iter().map(|v| v * scale).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_present_intervals() {
        assert_eq!(intervals("metal-HUD: 120,0,512.5,16.7,4.1,16.6,4.0"), Some(vec![16.7, 16.6]));
        let secs = intervals("metal-HUD: 120,0,512.5,0.0167,0.004,0.0166,0.004").unwrap();
        assert!(secs.len() == 2 && (secs[0] - 16.7).abs() < 0.01 && (secs[1] - 16.6).abs() < 0.01);
        assert_eq!(intervals("something else"), None);
        let line = r#"{"processID":4242,"eventMessage":"metal-HUD: 1,0,100,8.3,2.0"}"#;
        assert_eq!(parse_line(line), Some((4242, vec![8.3])));
        assert_eq!(parse_line("Filtering the log data using \"eventMessage CONTAINS ...\""), None);
    }
}
