//! One reading of every stat, and the thread that produces them.
//! Read-only: only NVML getters and OS counters are called.

use nvml_wrapper::Nvml;
use nvml_wrapper::enum_wrappers::device::{Clock, TemperatureSensor};
use nvml_wrapper::bitmasks::device::ThrottleReasons;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::Sender;
use std::time::{Duration, Instant};
use sysinfo::System;

/// A stat the hardware or API does not report is `None`, never zero.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Snapshot {
    /// Seconds since the sampler started.
    pub t: f64,
    pub gpu_temp: Option<f32>,
    pub gpu_usage: Option<f32>,
    pub core_mhz: Option<f32>,
    pub mem_mhz: Option<f32>,
    pub vram_used_mb: Option<f32>,
    pub vram_total_mb: Option<f32>,
    pub fan_pct: Option<f32>,
    pub fan_rpm: Option<f32>,
    pub power_w: Option<f32>,
    pub power_limit_w: Option<f32>,
    /// `Some("power cap")` etc. while the GPU is being held back; `None` when fine or unknown.
    pub throttle: Option<String>,
    pub ram_used_gb: Option<f32>,
    pub ram_total_gb: Option<f32>,
    pub cpu_usage: Option<f32>,
    pub cpu_mhz: Option<f32>,
    /// Usage of each logical core, in order.
    #[serde(default)]
    pub cpu_cores: Vec<f32>,
    /// What the game in front uses of each (`None` without a game): CPU as a share of the whole
    /// processor, so it compares with `cpu_usage`.
    #[serde(default)]
    pub game_cpu: Option<f32>,
    #[serde(default)]
    pub game_ram_mb: Option<f32>,
    #[serde(default)]
    pub game_gpu: Option<f32>,
    #[serde(default)]
    pub game_vram_mb: Option<f32>,
    /// Frame rate of the game in front, from PresentMon; filled in by the UI, not the sampler.
    pub fps: Option<f32>,
    pub frametime_ms: Option<f32>,
    pub fps_1pct_low: Option<f32>,
}

impl Snapshot {
    pub fn vram_pct(&self) -> Option<f32> {
        Some(self.vram_used_mb? / self.vram_total_mb? * 100.0)
    }
    pub fn power_pct(&self) -> Option<f32> {
        Some(self.power_w? / self.power_limit_w? * 100.0)
    }
    pub fn ram_pct(&self) -> Option<f32> {
        Some(self.ram_used_gb? / self.ram_total_gb? * 100.0)
    }
}

/// Why the GPU is slowing down, in plain words. Idle and app-requested clocks are not throttling.
fn throttle_reason(r: ThrottleReasons) -> Option<String> {
    let mut why = Vec::new();
    if r.intersects(ThrottleReasons::HW_THERMAL_SLOWDOWN | ThrottleReasons::SW_THERMAL_SLOWDOWN) {
        why.push("too hot");
    }
    if r.intersects(ThrottleReasons::SW_POWER_CAP | ThrottleReasons::HW_POWER_BRAKE_SLOWDOWN) {
        why.push("power cap");
    }
    if r.contains(ThrottleReasons::HW_SLOWDOWN) {
        why.push("hardware slowdown");
    }
    (!why.is_empty()).then(|| why.join(" + "))
}


pub struct Sampler {
    nvml: Option<Nvml>,
    /// AMD/Intel card on Linux, used only when there is no NVIDIA one.
    sysfs: Option<crate::gpu_sysfs::SysfsGpu>,
    sys: System,
    start: Instant,
    /// Process of the game in front, 0 = none; set by the UI.
    game: Arc<AtomicU32>,
    #[cfg(windows)]
    pdh: Option<crate::gpu_pdh::Pdh>,
    /// Linux: (pid, GPU busy nanoseconds, when) at the last reading, for a usage rate.
    #[cfg(not(windows))]
    gpu_busy: Option<(u32, u64, Instant)>,
}

impl Sampler {
    pub fn new(game: Arc<AtomicU32>) -> Self {
        let mut sys = System::new();
        sys.refresh_cpu_all();
        let nvml = Nvml::init().ok();
        let sysfs = if nvml.as_ref().is_some_and(|n| n.device_by_index(0).is_ok()) { None } else { crate::gpu_sysfs::SysfsGpu::detect() };
        Self {
            nvml,
            sysfs,
            sys,
            start: Instant::now(),
            game,
            #[cfg(windows)]
            pdh: crate::gpu_pdh::Pdh::new(),
            #[cfg(not(windows))]
            gpu_busy: None,
        }
    }

    pub fn gpu_name(&self) -> Option<String> {
        self.nvml.as_ref().and_then(|n| n.device_by_index(0).ok()?.name().ok()).or_else(|| self.sysfs.as_ref().map(|g| g.name.clone()))
    }

    pub fn sample(&mut self) -> Snapshot {
        let mut s = Snapshot { t: self.start.elapsed().as_secs_f64(), ..Default::default() };

        if let Some(dev) = self.nvml.as_ref().and_then(|n| n.device_by_index(0).ok()) {
            s.gpu_temp = dev.temperature(TemperatureSensor::Gpu).ok().map(|v| v as f32);
            s.gpu_usage = dev.utilization_rates().ok().map(|u| u.gpu as f32);
            s.core_mhz = dev.clock_info(Clock::Graphics).ok().map(|v| v as f32);
            s.mem_mhz = dev.clock_info(Clock::Memory).ok().map(|v| v as f32);
            if let Ok(m) = dev.memory_info() {
                s.vram_used_mb = Some(m.used as f32 / 1048576.0);
                s.vram_total_mb = Some(m.total as f32 / 1048576.0);
            }
            s.fan_pct = dev.fan_speed(0).ok().map(|v| v as f32);
            s.fan_rpm = dev.fan_speed_rpm(0).ok().map(|v| v as f32);
            s.power_w = dev.power_usage().ok().map(|mw| mw as f32 / 1000.0);
            s.power_limit_w = dev.enforced_power_limit().ok().map(|mw| mw as f32 / 1000.0);
            s.throttle = dev.current_throttle_reasons().ok().and_then(throttle_reason);
        }

        if let Some(g) = &self.sysfs {
            g.fill(&mut s);
        }

        self.sys.refresh_cpu_all();
        self.sys.refresh_memory();
        s.cpu_usage = Some(self.sys.global_cpu_usage());
        let cpus = self.sys.cpus();
        s.cpu_cores = cpus.iter().map(|c| c.cpu_usage()).collect();
        if !cpus.is_empty() {
            s.cpu_mhz = Some(cpus.iter().map(|c| c.frequency() as f32).sum::<f32>() / cpus.len() as f32);
        }
        s.ram_used_gb = Some(self.sys.used_memory() as f32 / 1073741824.0);
        s.ram_total_gb = Some(self.sys.total_memory() as f32 / 1073741824.0);
        self.game_stats(&mut s);
        s
    }

    /// The game's own share, next to the whole system's.
    fn game_stats(&mut self, s: &mut Snapshot) {
        let pid = self.game.load(Ordering::Relaxed);
        #[cfg(windows)]
        if let Some(p) = &mut self.pdh {
            // Windows' counters cover every vendor; NVML, where present, is kept for the totals.
            let r = p.read();
            s.gpu_usage = s.gpu_usage.or(r.usage);
            s.vram_used_mb = s.vram_used_mb.or(r.vram_used.map(|b| (b / 1048576.0) as f32));
            if pid != 0 {
                s.game_gpu = Some(r.proc_usage.get(&pid).copied().unwrap_or(0.0));
                s.game_vram_mb = r.proc_vram.get(&pid).map(|b| (*b / 1048576.0) as f32);
            }
        }
        if pid == 0 {
            return;
        }
        let spid = sysinfo::Pid::from_u32(pid);
        self.sys.refresh_processes_specifics(sysinfo::ProcessesToUpdate::Some(&[spid]), true, sysinfo::ProcessRefreshKind::nothing().with_cpu().with_memory());
        if let Some(p) = self.sys.process(spid) {
            s.game_cpu = Some(p.cpu_usage() / self.sys.cpus().len().max(1) as f32);
            s.game_ram_mb = Some(p.memory() as f32 / 1048576.0);
        }
        #[cfg(not(windows))]
        {
            // NVIDIA: the driver's per-process numbers. Others: the kernel's per-client counters.
            if let Some(dev) = self.nvml.as_ref().and_then(|n| n.device_by_index(0).ok()) {
                use nvml_wrapper::enums::device::UsedGpuMemory;
                s.game_vram_mb = dev.running_graphics_processes().ok().and_then(|ps| {
                    ps.iter().find(|p| p.pid == pid).and_then(|p| match p.used_gpu_memory {
                        UsedGpuMemory::Used(b) => Some(b as f32 / 1048576.0),
                        UsedGpuMemory::Unavailable => None,
                    })
                });
                let since = (std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_micros() as u64).saturating_sub(2_000_000);
                s.game_gpu = dev.process_utilization_stats(since).ok().map(|v| v.iter().filter(|u| u.pid == pid).map(|u| u.sm_util as f32).fold(0.0, f32::max));
            } else if let Some((busy_ns, vram)) = crate::gpu_sysfs::client_usage(pid) {
                s.game_vram_mb = vram.map(|b| b as f32 / 1048576.0);
                let now = Instant::now();
                if let Some((p, before, at)) = self.gpu_busy.filter(|(p, ..)| *p == pid) {
                    let _ = p;
                    let ns = now.duration_since(at).as_nanos().max(1) as f64;
                    s.game_gpu = Some(((busy_ns.saturating_sub(before)) as f64 / ns * 100.0).min(100.0) as f32);
                }
                self.gpu_busy = Some((pid, busy_ns, now));
            }
        }
    }
}

/// Runs the sampler on its own thread so the UI never waits on a driver call.
/// Stops when the receiver is dropped.
/// `every_ms` is read before each wait, so changing it takes effect at the next reading.
pub fn spawn(tx: Sender<Snapshot>, every_ms: Arc<AtomicU32>, game: Arc<AtomicU32>, on_sample: impl Fn() + Send + 'static) -> Option<String> {
    let mut sampler = Sampler::new(game);
    let name = sampler.gpu_name();
    std::thread::spawn(move || loop {
        if tx.send(sampler.sample()).is_err() {
            return;
        }
        on_sample();
        std::thread::sleep(Duration::from_millis(every_ms.load(Ordering::Relaxed) as u64));
    });
    name
}

/// A stat that can be shown on a card, graph or the overlay.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Stat {
    GpuTemp,
    GpuUsage,
    CoreClock,
    MemClock,
    Vram,
    Fan,
    Power,
    PowerLimit,
    CpuUsage,
    CpuClock,
    Ram,
    Fps,
    FrameTime,
    Fps1Low,
    VramMb,
    RamMb,
    CpuCores,
    GameCpu,
    GameRam,
    GameGpu,
    GameVram,
}

impl Stat {
    /// New stats go at the end: saved per-stat colors and labels are stored by this position.
    pub const ALL: [Stat; 21] = [
        Stat::GpuTemp, Stat::GpuUsage, Stat::CoreClock, Stat::MemClock, Stat::Vram, Stat::Fan,
        Stat::Power, Stat::PowerLimit, Stat::CpuUsage, Stat::CpuClock, Stat::Ram,
        Stat::Fps, Stat::FrameTime, Stat::Fps1Low, Stat::VramMb, Stat::RamMb, Stat::CpuCores,
        Stat::GameCpu, Stat::GameRam, Stat::GameGpu, Stat::GameVram,
    ];

    /// Overlay row this stat belongs to in the grouped (Afterburner) layout.
    pub fn group(self) -> &'static str {
        match self {
            Stat::GpuTemp | Stat::GpuUsage | Stat::CoreClock | Stat::Fan | Stat::Power | Stat::PowerLimit | Stat::GameGpu | Stat::GameVram => "GPU",
            Stat::MemClock | Stat::Vram | Stat::VramMb => "MEM",
            Stat::CpuUsage | Stat::CpuClock | Stat::CpuCores | Stat::GameCpu => "CPU",
            Stat::Ram | Stat::RamMb | Stat::GameRam => "RAM",
            Stat::Fps | Stat::FrameTime | Stat::Fps1Low => "FPS",
        }
    }

    /// Groups in the order lists show them.
    pub const GROUPS: [&'static str; 5] = ["GPU", "MEM", "CPU", "RAM", "FPS"];

    /// All stats, each group's together (game stats beside their system counterparts).
    pub fn by_group() -> Vec<Stat> {
        let mut v = Stat::ALL.to_vec();
        v.sort_by_key(|s| Stat::GROUPS.iter().position(|g| *g == s.group()));
        v
    }

    /// Value with this stat's precision and, if asked, its unit; `None` becomes "n/a".
    pub fn fmt(self, v: Option<f32>, with_unit: bool) -> String {
        let Some(v) = v else { return "n/a".into() };
        let unit = if with_unit { self.unit() } else { "" };
        match self {
            Stat::FrameTime => format!("{v:.1}{unit}"),
            _ => format!("{v:.0}{unit}"),
        }
    }

    pub fn index(self) -> usize {
        Stat::ALL.iter().position(|s| *s == self).unwrap_or(0)
    }

    /// Fixed top of a graph's Y axis, or `None` to scale to the data.
    pub fn fixed_max(self) -> Option<f32> {
        match self {
            Stat::GpuTemp | Stat::GpuUsage | Stat::Vram | Stat::Fan | Stat::PowerLimit | Stat::CpuUsage | Stat::Ram | Stat::CpuCores | Stat::GameCpu | Stat::GameGpu => Some(100.0),
            _ => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Stat::GpuTemp => "GPU temp",
            Stat::GpuUsage => "GPU usage",
            Stat::CoreClock => "GPU core clock",
            Stat::MemClock => "GPU memory clock",
            Stat::Vram => "VRAM used",
            Stat::Fan => "Fan speed",
            Stat::Power => "Power draw",
            Stat::PowerLimit => "Power limit used",
            Stat::CpuUsage => "CPU usage",
            Stat::CpuClock => "CPU clock",
            Stat::Ram => "RAM used",
            Stat::Fps => "Framerate",
            Stat::FrameTime => "Frame time",
            Stat::Fps1Low => "1% low",
            Stat::VramMb => "VRAM used (MB)",
            Stat::RamMb => "RAM used (MB)",
            Stat::CpuCores => "CPU usage per core",
            Stat::GameCpu => "Game CPU usage",
            Stat::GameRam => "Game RAM used (MB)",
            Stat::GameGpu => "Game GPU usage",
            Stat::GameVram => "Game VRAM used (MB)",
        }
    }

    pub fn unit(self) -> &'static str {
        match self {
            Stat::GpuTemp => "°C",
            Stat::CoreClock | Stat::MemClock | Stat::CpuClock => " MHz",
            Stat::Power => " W",
            Stat::GpuUsage | Stat::Vram | Stat::Fan | Stat::PowerLimit | Stat::CpuUsage | Stat::Ram | Stat::CpuCores | Stat::GameCpu | Stat::GameGpu => "%",
            Stat::Fps => " FPS",
            Stat::FrameTime => " ms",
            Stat::Fps1Low => " FPS",
            Stat::VramMb | Stat::RamMb | Stat::GameRam | Stat::GameVram => " MB",
        }
    }

    pub fn value(self, s: &Snapshot) -> Option<f32> {
        match self {
            Stat::GpuTemp => s.gpu_temp,
            Stat::GpuUsage => s.gpu_usage,
            Stat::CoreClock => s.core_mhz,
            Stat::MemClock => s.mem_mhz,
            Stat::Vram => s.vram_pct(),
            Stat::Fan => s.fan_pct,
            Stat::Power => s.power_w,
            Stat::PowerLimit => s.power_pct(),
            Stat::CpuUsage => s.cpu_usage,
            Stat::CpuClock => s.cpu_mhz,
            Stat::Ram => s.ram_pct(),
            Stat::Fps => s.fps,
            Stat::FrameTime => s.frametime_ms,
            Stat::Fps1Low => s.fps_1pct_low,
            Stat::VramMb => s.vram_used_mb,
            Stat::RamMb => s.ram_used_gb.map(|g| g * 1024.0),
            // One number for cards and graphs: the busiest core.
            Stat::CpuCores => s.cpu_cores.iter().copied().reduce(f32::max),
            Stat::GameCpu => s.game_cpu,
            Stat::GameRam => s.game_ram_mb,
            Stat::GameGpu => s.game_gpu,
            Stat::GameVram => s.game_vram_mb,
        }
    }

    /// Why a card is empty, shown instead of a bare "n/a".
    pub fn missing_why(self) -> &'static str {
        match self {
            Stat::Fan => "this GPU reports no fan (common on laptops)",
            Stat::PowerLimit | Stat::Power => "driver does not report power for this GPU",
            Stat::Fps | Stat::FrameTime | Stat::Fps1Low => "no game in front, or FPS capture is off (see the Overlay tab)",
            Stat::GameCpu | Stat::GameRam | Stat::GameGpu | Stat::GameVram => "no game in front, or not reported for it",
            _ => "not reported by the driver",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn idle_and_app_clocks_are_not_throttling() {
        assert_eq!(throttle_reason(ThrottleReasons::GPU_IDLE | ThrottleReasons::APPLICATIONS_CLOCKS_SETTING), None);
    }

    #[test]
    fn reasons_are_named_in_plain_words() {
        let r = throttle_reason(ThrottleReasons::SW_POWER_CAP | ThrottleReasons::HW_THERMAL_SLOWDOWN).unwrap();
        assert!(r.contains("power cap") && r.contains("too hot"));
    }

    #[test]
    fn percentages_need_both_numbers() {
        let s = Snapshot { vram_used_mb: Some(2000.0), ..Default::default() };
        assert_eq!(s.vram_pct(), None);
        let s = Snapshot { vram_used_mb: Some(2000.0), vram_total_mb: Some(8000.0), ..s };
        assert_eq!(s.vram_pct(), Some(25.0));
    }

    #[test]
    fn game_stats_sit_in_their_hardware_group() {
        assert_eq!(Stat::GameGpu.group(), "GPU");
        assert_eq!(Stat::GameVram.group(), "GPU");
        assert_eq!(Stat::GameCpu.group(), "CPU");
        assert_eq!(Stat::GameRam.group(), "RAM");
        let order = Stat::by_group();
        let at = |s: Stat| order.iter().position(|x| *x == s).unwrap();
        assert!(at(Stat::GameCpu) > at(Stat::CpuCores) && at(Stat::GameCpu) < at(Stat::Ram));
    }

    #[test]
    fn stat_index_matches_all() {
        for (i, s) in Stat::ALL.iter().enumerate() {
            assert_eq!(s.index(), i);
        }
    }
}
