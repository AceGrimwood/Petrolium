//! Recent samples kept in memory, plus CSV export.

use crate::sensors::Snapshot;
use std::collections::VecDeque;

/// One hour at 1 sample/s.
const CAPACITY: usize = 3600;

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

    /// Plot points `[t, value]` for one stat; samples where it is missing are skipped.
    pub fn series(&self, f: impl Fn(&Snapshot) -> Option<f32>) -> Vec<[f64; 2]> {
        self.0.iter().filter_map(|s| Some([s.t, f(s)? as f64])).collect()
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
