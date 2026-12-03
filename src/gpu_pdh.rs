//! GPU usage and video memory from Windows' own performance counters, the ones Task Manager shows.
//! Works for every vendor (NVIDIA, AMD, Intel) and per process. Read-only, no admin rights.

use std::collections::HashMap;

#[link(name = "pdh")]
unsafe extern "system" {
    fn PdhOpenQueryW(source: *const u16, user: usize, query: *mut isize) -> u32;
    fn PdhAddEnglishCounterW(query: isize, path: *const u16, user: usize, counter: *mut isize) -> u32;
    fn PdhCollectQueryData(query: isize) -> u32;
    fn PdhGetFormattedCounterArrayW(counter: isize, format: u32, size: *mut u32, count: *mut u32, items: *mut Item) -> u32;
    fn PdhCloseQuery(query: isize) -> u32;
}

#[repr(C)]
struct Item {
    name: *const u16,
    status: u32,
    value: f64,
}

const PDH_FMT_DOUBLE: u32 = 0x200;
const PDH_FMT_NOCAP100: u32 = 0x8000;
const PDH_MORE_DATA: u32 = 0x8000_07D2;

/// One reading. Usage in percent, memory in bytes.
#[derive(Default, Debug)]
pub struct Reading {
    /// Busiest engine of the busiest adapter, as Task Manager's "GPU" column.
    pub usage: Option<f32>,
    /// Dedicated video memory in use on the adapter that uses most.
    pub vram_used: Option<f64>,
    pub proc_usage: HashMap<u32, f32>,
    pub proc_vram: HashMap<u32, f64>,
}

pub struct Pdh {
    query: isize,
    engine: isize,
    proc_mem: isize,
    adapter_mem: isize,
}

impl Drop for Pdh {
    fn drop(&mut self) {
        unsafe { PdhCloseQuery(self.query) };
    }
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

/// `pid_1234_luid_0x0_0x1_phys_0_eng_0_engtype_3D` -> the value after `key_`.
fn field<'a>(name: &'a str, key: &str) -> Option<&'a str> {
    let at = name.find(&format!("{key}_"))? + key.len() + 1;
    let rest = &name[at..];
    // luid has two parts joined by "_": keep both.
    let take = if key == "luid" { rest.match_indices('_').nth(1).map_or(rest.len(), |(i, _)| i) } else { rest.find('_').unwrap_or(rest.len()) };
    Some(&rest[..take])
}

impl Pdh {
    pub fn new() -> Option<Self> {
        unsafe {
            let mut query = 0;
            if PdhOpenQueryW(std::ptr::null(), 0, &mut query) != 0 {
                return None;
            }
            let add = |path: &str| {
                let mut c = 0;
                (PdhAddEnglishCounterW(query, wide(path).as_ptr(), 0, &mut c) == 0).then_some(c)
            };
            let (Some(engine), Some(proc_mem), Some(adapter_mem)) =
                (add(r"\GPU Engine(*)\Utilization Percentage"), add(r"\GPU Process Memory(*)\Dedicated Usage"), add(r"\GPU Adapter Memory(*)\Dedicated Usage"))
            else {
                PdhCloseQuery(query);
                return None;
            };
            // Rates need two collections: this is the first.
            PdhCollectQueryData(query);
            Some(Self { query, engine, proc_mem, adapter_mem })
        }
    }

    fn values(counter: isize) -> Vec<(String, f64)> {
        unsafe {
            let (mut size, mut count) = (0u32, 0u32);
            let fmt = PDH_FMT_DOUBLE | PDH_FMT_NOCAP100;
            if PdhGetFormattedCounterArrayW(counter, fmt, &mut size, &mut count, std::ptr::null_mut()) != PDH_MORE_DATA {
                return Vec::new();
            }
            // Items first, then their names, in one buffer; u64 keeps it aligned.
            let mut buf = vec![0u64; (size as usize).div_ceil(8)];
            let items = buf.as_mut_ptr() as *mut Item;
            if PdhGetFormattedCounterArrayW(counter, fmt, &mut size, &mut count, items) != 0 {
                return Vec::new();
            }
            (0..count as usize)
                .filter_map(|i| {
                    let it = &*items.add(i);
                    if it.status != 0 || it.name.is_null() {
                        return None;
                    }
                    let len = (0..).take_while(|&k| *it.name.add(k) != 0).count();
                    Some((String::from_utf16_lossy(std::slice::from_raw_parts(it.name, len)), it.value))
                })
                .collect()
        }
    }

    pub fn read(&mut self) -> Reading {
        if unsafe { PdhCollectQueryData(self.query) } != 0 {
            return Reading::default();
        }
        reading(&Self::values(self.engine), &Self::values(self.proc_mem), &Self::values(self.adapter_mem))
    }
}

fn reading(engines: &[(String, f64)], proc_mem: &[(String, f64)], adapter_mem: &[(String, f64)]) -> Reading {
    let mut r = Reading::default();
    // Sum per (adapter, engine type), per process and overall; the busiest engine type is the usage.
    let mut per_proc: HashMap<(u32, &str, &str), f64> = HashMap::new();
    let mut total: HashMap<(&str, &str), f64> = HashMap::new();
    for (name, v) in engines {
        let (Some(pid), Some(luid), Some(eng)) = (field(name, "pid").and_then(|p| p.parse().ok()), field(name, "luid"), field(name, "engtype")) else { continue };
        *per_proc.entry((pid, luid, eng)).or_default() += v;
        *total.entry((luid, eng)).or_default() += v;
    }
    for ((pid, ..), v) in per_proc {
        let e = r.proc_usage.entry(pid).or_default();
        *e = e.max((v as f32).min(100.0));
    }
    if !engines.is_empty() {
        r.usage = Some(total.values().fold(0.0f64, |a, b| a.max(*b)).min(100.0) as f32);
    }
    for (name, v) in proc_mem {
        if let Some(pid) = field(name, "pid").and_then(|p| p.parse().ok()) {
            *r.proc_vram.entry(pid).or_default() += v;
        }
    }
    r.vram_used = adapter_mem.iter().map(|(_, v)| *v).reduce(f64::max);
    r
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_instance_names() {
        let n = "pid_1234_luid_0x00000000_0x0000D1B8_phys_0_eng_3_engtype_3D";
        assert_eq!(field(n, "pid"), Some("1234"));
        assert_eq!(field(n, "luid"), Some("0x00000000_0x0000D1B8"));
        assert_eq!(field(n, "engtype"), Some("3D"));
    }

    #[test]
    fn busiest_engine_type_wins_and_processes_add_up() {
        let e = |pid: u32, eng: u32, ty: &str, v: f64| (format!("pid_{pid}_luid_0x0_0x1_phys_0_eng_{eng}_engtype_{ty}"), v);
        let engines = [e(10, 0, "3D", 30.0), e(10, 1, "3D", 10.0), e(10, 2, "Copy", 5.0), e(20, 0, "3D", 20.0), e(20, 4, "VideoDecode", 50.0)];
        let mem = [("pid_10_luid_0x0_0x1_phys_0".to_string(), 1e9), ("pid_20_luid_0x0_0x1_phys_0".to_string(), 2e8)];
        let r = reading(&engines, &mem, &[("luid_0x0_0x1_phys_0".into(), 3e9)]);
        assert_eq!(r.proc_usage[&10], 40.0);
        assert_eq!(r.proc_usage[&20], 50.0);
        assert_eq!(r.usage, Some(60.0)); // 3D: 30 + 10 + 20
        assert_eq!(r.proc_vram[&10], 1e9);
        assert_eq!(r.vram_used, Some(3e9));
    }

    #[test]
    #[ignore] // reads this machine's counters: cargo test -- --ignored live_counters --nocapture
    fn live_counters() {
        let mut p = Pdh::new().expect("GPU counters");
        std::thread::sleep(std::time::Duration::from_millis(500));
        let r = p.read();
        println!("usage {:?} vram {:?} procs {} / {}", r.usage, r.vram_used, r.proc_usage.len(), r.proc_vram.len());
        assert!(r.usage.is_some() && r.vram_used.is_some());
    }
}
