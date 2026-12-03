//! "Tell me if temp > X." Off by default.

use crate::sensors::Snapshot;
use serde::{Deserialize, Serialize};

#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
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

#[cfg(test)]
mod tests {
    use super::*;

    fn hot() -> Snapshot {
        Snapshot { gpu_temp: Some(90.0), vram_used_mb: Some(7900.0), vram_total_mb: Some(8000.0), ..Default::default() }
    }

    #[test]
    fn off_by_default() {
        assert!(Alerts::default().firing(&hot()).is_empty());
    }

    #[test]
    fn fires_when_enabled_and_over_limit() {
        let a = Alerts { enabled: true, ..Default::default() };
        assert_eq!(a.firing(&hot()).len(), 2);
        assert!(a.firing(&Snapshot::default()).is_empty()); // missing data never alerts
    }
}
