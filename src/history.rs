//! Recent samples kept in memory, plus CSV export.

use crate::sensors::Snapshot;
use std::collections::VecDeque;

/// One hour at 5 samples/s, the fastest polling; slower polling keeps more than an hour.
const CAPACITY: usize = 18_000;

#[derive(Default)]
pub struct History(VecDeque<Snapshot>);

impl History {
    pub fn push(&mut self, s: Snapshot) {
        if self.0.len() == CAPACITY {
            self.0.pop_front();
        }
        self.0.push_back(s);
    }

    pub fn latest(&self) -> Option<&Snapshot> {
        self.0.back()
    }

    /// Samples from the last `secs` seconds.
    pub fn window(&self, secs: f64) -> impl Iterator<Item = &Snapshot> {
        let from = self.latest().map_or(0.0, |s| s.t) - secs;
        self.0.iter().filter(move |s| s.t >= from)
    }

    pub fn to_csv(&self) -> String {
        let mut out = String::from(
            "t_s,gpu_temp_c,gpu_usage_pct,core_mhz,mem_mhz,vram_used_mb,fan_pct,fan_rpm,power_w,power_limit_w,throttle,ram_used_gb,cpu_usage_pct,cpu_mhz\n",
        );
        let c = |v: Option<f32>| v.map(|v| format!("{v:.1}")).unwrap_or_default();
        for s in &self.0 {
            out += &format!(
                "{:.0},{},{},{},{},{},{},{},{},{},{},{},{},{}\n",
                s.t, c(s.gpu_temp), c(s.gpu_usage), c(s.core_mhz), c(s.mem_mhz), c(s.vram_used_mb),
                c(s.fan_pct), c(s.fan_rpm), c(s.power_w), c(s.power_limit_w),
                s.throttle.as_deref().unwrap_or(""), c(s.ram_used_gb), c(s.cpu_usage), c(s.cpu_mhz),
            );
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn snap(t: f64, temp: Option<f32>) -> Snapshot {
        Snapshot { t, gpu_temp: temp, ..Default::default() }
    }

    #[test]
    fn window_keeps_only_recent_samples() {
        let mut h = History::default();
        for t in 0..100 {
            h.push(snap(t as f64, Some(50.0)));
        }
        assert_eq!(h.window(10.0).count(), 11);
    }

    #[test]
    fn ring_buffer_caps_at_one_hour() {
        let mut h = History::default();
        for t in 0..(CAPACITY + 50) {
            h.push(snap(t as f64, None));
        }
        assert_eq!(h.window(1e9).count(), CAPACITY);
    }

    #[test]
    fn csv_has_header_and_blank_for_missing() {
        let mut h = History::default();
        h.push(snap(1.0, Some(61.5)));
        h.push(snap(2.0, None));
        let csv = h.to_csv();
        let lines: Vec<&str> = csv.lines().collect();
        assert_eq!(lines.len(), 3);
        assert!(lines[1].starts_with("1,61.5,"));
        assert!(lines[2].starts_with("2,,"));
        assert_eq!(lines[0].split(',').count(), lines[1].split(',').count());
    }
}
