//! GPU readings from Linux sysfs, for cards without NVML (AMD's amdgpu, and whatever Intel exposes).
//! Read-only. Every file is optional: a stat the driver does not provide stays `None`.
//! Untested on real hardware; on other systems there is no /sys/class/drm, so `detect` finds nothing.

use crate::sensors::Snapshot;
use std::path::{Path, PathBuf};

pub struct SysfsGpu {
    /// /sys/class/drm/cardN/device
    dev: PathBuf,
    /// The driver's hwmon directory inside it, if any.
    hwmon: Option<PathBuf>,
    pub name: String,
}

fn read_num(p: &Path) -> Option<f64> {
    std::fs::read_to_string(p).ok()?.trim().parse().ok()
}

fn read_str(p: &Path) -> Option<String> {
    std::fs::read_to_string(p).ok().map(|s| s.trim().to_string())
}

impl SysfsGpu {
    /// The first AMD or Intel graphics card found.
    pub fn detect() -> Option<Self> {
        let mut cards: Vec<PathBuf> = std::fs::read_dir("/sys/class/drm")
            .ok()?
            .filter_map(|e| e.ok())
            .filter(|e| e.file_name().to_str().is_some_and(|n| n.starts_with("card") && n[4..].bytes().all(|b| b.is_ascii_digit())))
            .map(|e| e.path().join("device"))
            .collect();
        cards.sort();
        cards.into_iter().find_map(|dev| {
            let vendor = match read_str(&dev.join("vendor"))?.as_str() {
                "0x1002" => "AMD",
                "0x8086" => "Intel",
                _ => return None,
            };
            let driver = std::fs::read_link(dev.join("driver")).ok().and_then(|d| d.file_name().map(|n| n.to_string_lossy().into_owned()));
            let name = format!("{vendor} GPU{}", driver.map(|d| format!(" ({d})")).unwrap_or_default());
            let hwmon = std::fs::read_dir(dev.join("hwmon")).ok().and_then(|mut d| d.find_map(|e| e.ok())).map(|e| e.path());
            Some(Self { dev, hwmon, name })
        })
    }

    pub fn fill(&self, s: &mut Snapshot) {
        let hw = |f: &str| self.hwmon.as_ref().and_then(|h| read_num(&h.join(f)));
        s.gpu_temp = hw("temp1_input").map(|v| v as f32 / 1000.0);
        s.gpu_usage = read_num(&self.dev.join("gpu_busy_percent")).map(|v| v as f32);
        // amdgpu reports clocks in Hz; Intel's i915 in MHz, in the card directory.
        s.core_mhz = hw("freq1_input").map(|v| v as f32 / 1e6).or_else(|| read_num(&self.dev.join("../gt_cur_freq_mhz")).map(|v| v as f32));
        s.mem_mhz = hw("freq2_input").map(|v| v as f32 / 1e6);
        s.vram_used_mb = read_num(&self.dev.join("mem_info_vram_used")).map(|v| v as f32 / 1048576.0);
        s.vram_total_mb = read_num(&self.dev.join("mem_info_vram_total")).map(|v| v as f32 / 1048576.0);
        s.fan_rpm = hw("fan1_input").map(|v| v as f32);
        s.fan_pct = hw("pwm1").map(|v| v as f32 / 255.0 * 100.0);
        // Microwatts; "average" is what amdgpu has, "input" what some others use.
        s.power_w = hw("power1_average").or_else(|| hw("power1_input")).map(|v| v as f32 / 1e6);
        s.power_limit_w = hw("power1_cap").map(|v| v as f32 / 1e6);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_numbers_with_trailing_newline_and_ignores_junk() {
        let dir = std::env::temp_dir().join("petrolium-sysfs-test");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("temp1_input"), "45000\n").unwrap();
        std::fs::write(dir.join("bad"), "n/a\n").unwrap();
        assert_eq!(read_num(&dir.join("temp1_input")), Some(45000.0));
        assert_eq!(read_num(&dir.join("bad")), None);
        assert_eq!(read_num(&dir.join("missing")), None);
    }

    #[test]
    fn fills_what_exists_and_leaves_the_rest_empty() {
        let dir = std::env::temp_dir().join("petrolium-sysfs-fill");
        let hw = dir.join("hwmon0");
        std::fs::create_dir_all(&hw).unwrap();
        std::fs::write(hw.join("temp1_input"), "61000").unwrap();
        std::fs::write(dir.join("gpu_busy_percent"), "37").unwrap();
        std::fs::write(hw.join("power1_average"), "120500000").unwrap();
        let g = SysfsGpu { dev: dir, hwmon: Some(hw), name: "t".into() };
        let mut s = Snapshot::default();
        g.fill(&mut s);
        assert_eq!(s.gpu_temp, Some(61.0));
        assert_eq!(s.gpu_usage, Some(37.0));
        assert_eq!(s.power_w, Some(120.5));
        assert_eq!(s.fan_rpm, None);
        assert_eq!(s.vram_total_mb, None);
    }
}
