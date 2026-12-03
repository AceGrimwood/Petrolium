//! "Tell me if temp > X." Off by default.

use crate::sensors::Snapshot;
use serde::{Deserialize, Serialize};

#[derive(Clone, Serialize, Deserialize)]
pub struct Alerts {
    pub enabled: bool,
    pub gpu_temp_c: f32,
    pub vram_pct: f32,
}

impl Default for Alerts {
    fn default() -> Self {
        Self { enabled: false, gpu_temp_c: 85.0, vram_pct: 95.0 }
    }
}

impl Alerts {
    /// Messages for every threshold currently exceeded.
    pub fn firing(&self, s: &Snapshot) -> Vec<String> {
        let mut out = Vec::new();
        if !self.enabled {
            return out;
        }
        if let Some(t) = s.gpu_temp.filter(|t| *t > self.gpu_temp_c) {
            out.push(format!("GPU is {t:.0}°C (limit {:.0}°C)", self.gpu_temp_c));
        }
        if let Some(v) = s.vram_pct().filter(|v| *v > self.vram_pct) {
            out.push(format!("VRAM is {v:.0}% full (limit {:.0}%)", self.vram_pct));
        }
        out
    }
}
