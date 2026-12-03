//! Shows the overlay through RivaTuner Statistics Server (RTSS), which draws it inside the game
//! like Afterburner's. Petrolium only writes text into RTSS's documented shared memory
//! (RTSSSharedMemory.h in the RTSS SDK); RTSS does the drawing, and its own game compatibility
//! and anti-cheat rules apply. Frame rate and frame time come from RTSS itself (`<FR>`, `<FT>`).

use crate::overlay::{Content, core_labels, rows};
use crate::sensors::Stat;
use crate::theme::{OverlayStyle, Rgba};

/// Our name in the OSD slot table, so we find our slot again and free only ours.
const OWNER: &str = "Petrolium";

/// The overlay as RTSS text: colors, sizes and alignment are RTSS tags.
pub fn text(o: &OverlayStyle, c: &Content) -> String {
    let hex = |c: Rgba| format!("{:02X}{:02X}{:02X}", c[0], c[1], c[2]);
    // Color variables: C0 is the value color, then one per distinct name color.
    let mut colors: Vec<Rgba> = vec![o.value];
    let mut color_var = |col: Rgba| match colors.iter().position(|c| *c == col) {
        Some(i) => i,
        None => {
            colors.push(col);
            colors.len() - 1
        }
    };
    let mut body = String::new();
    if let Some(t) = &c.clock {
        body += &format!("<C0>{t}<C>\n");
    }
    if let Some(secs) = c.recording_secs {
        body += &format!("<C0>REC {secs:.0} s<C>\n");
    }
    for row in rows(o) {
        let v = color_var(o.label_color(row.stats[0]));
        body += &format!("<C{v}>{}<C>", row.label);
        for s in row.stats {
            let value = match s {
                // RTSS measures these itself, in the game, every frame.
                Stat::Fps => "<FR>".to_string(),
                Stat::FrameTime => "<FT>".to_string(),
                _ => s.fmt(c.value(s), false),
            };
            let unit = if o.show_units && (c.value(s).is_some() || matches!(s, Stat::Fps | Stat::FrameTime)) { s.unit().trim() } else { "" };
            body += &format!(" <C0><A0>{value}<A><S0>{}{unit}<S><C>", if unit.is_empty() { "" } else { " " });
        }
        body.push('\n');
    }
    if o.stats.contains(&Stat::CpuCores) && o.mode(Stat::CpuCores).text() && !c.snap.cpu_cores.is_empty() {
        let v = color_var(o.label_color(Stat::CpuCores));
        for (i, (l, u)) in core_labels(o, c.snap.cpu_cores.len()).iter().zip(&c.snap.cpu_cores).enumerate() {
            let sep = if i + 1 == c.snap.cpu_cores.len() || (i + 1) % o.cores_per_line == 0 { "\n" } else { "  " };
            body += &format!("<C{v}>{l}<C> <C0><A0>{u:.0}<A><S0>%<S><C>{sep}");
        }
    }
    for a in c.alerts {
        body += &format!("<C0><S0>{a}<S><C>\n");
    }
    // Variables first: colors, small text for units, values right-aligned in 4 characters.
    let vars: String = colors.iter().enumerate().map(|(i, c)| format!("<C{i}={}>", hex(*c))).collect();
    format!("{vars}<S0=55><A0=-4>{}", body.trim_end())
}

#[cfg(windows)]
mod shm {
    use super::OWNER;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn OpenFileMappingW(access: u32, inherit: i32, name: *const u16) -> isize;
        fn MapViewOfFile(map: isize, access: u32, high: u32, low: u32, bytes: usize) -> *mut u8;
        fn UnmapViewOfFile(addr: *const u8) -> i32;
        fn CloseHandle(h: isize) -> i32;
    }

    const FILE_MAP_ALL_ACCESS: u32 = 0xF001F;
    const SIGNATURE: u32 = u32::from_be_bytes(*b"RTSS");
    // Header fields (DWORD offsets) and OSD entry layout from RTSSSharedMemory.h.
    const VERSION: usize = 4;
    const OSD_ENTRY_SIZE: usize = 20;
    const OSD_ARR_OFFSET: usize = 24;
    const OSD_ARR_SIZE: usize = 28;
    const OSD_FRAME: usize = 32;
    const BUSY: usize = 36;
    const ENTRY_OSD: usize = 0;
    const ENTRY_OWNER: usize = 256;
    const ENTRY_OSD_EX: usize = 512;
    const OSD_LEN: usize = 256;
    const OSD_EX_LEN: usize = 4096;

    /// RTSS's shared memory, mapped for one call.
    struct Mem {
        map: isize,
        base: *mut u8,
    }

    impl Drop for Mem {
        fn drop(&mut self) {
            unsafe {
                UnmapViewOfFile(self.base);
                CloseHandle(self.map);
            }
        }
    }

    impl Mem {
        fn open() -> Option<Mem> {
            let name: Vec<u16> = "RTSSSharedMemoryV2".encode_utf16().chain(Some(0)).collect();
            unsafe {
                let map = OpenFileMappingW(FILE_MAP_ALL_ACCESS, 0, name.as_ptr());
                if map == 0 {
                    return None;
                }
                let base = MapViewOfFile(map, FILE_MAP_ALL_ACCESS, 0, 0, 0);
                if base.is_null() {
                    CloseHandle(map);
                    return None;
                }
                let m = Mem { map, base };
                (m.u32(0) == SIGNATURE && m.u32(VERSION) >= 0x0002_0000).then_some(m)
            }
        }

        fn u32(&self, off: usize) -> u32 {
            unsafe { std::ptr::read_volatile(self.base.add(off) as *const u32) }
        }

        fn atomic(&self, off: usize) -> &std::sync::atomic::AtomicU32 {
            unsafe { &*(self.base.add(off) as *const std::sync::atomic::AtomicU32) }
        }

        /// OSD slots after the first, which belongs to Afterburner-style primary clients.
        fn entries(&self) -> impl Iterator<Item = *mut u8> + '_ {
            let (off, size, count) = (self.u32(OSD_ARR_OFFSET) as usize, self.u32(OSD_ENTRY_SIZE) as usize, self.u32(OSD_ARR_SIZE) as usize);
            (1..count).map(move |i| unsafe { self.base.add(off + i * size) })
        }

        fn owner_is(e: *mut u8, name: &str) -> bool {
            let owner = unsafe { std::slice::from_raw_parts(e.add(ENTRY_OWNER), 256) };
            let len = owner.iter().position(|b| *b == 0).unwrap_or(owner.len());
            &owner[..len] == name.as_bytes()
        }

        fn bump_frame(&self) {
            self.atomic(OSD_FRAME).fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        }
    }

    /// Copies `text` into `dst` (`cap` bytes) as a zero-ended Latin-1 string (RTSS reads ANSI
    /// text, so "°" must be one byte), cut short if needed.
    unsafe fn put(dst: *mut u8, cap: usize, text: &str) {
        let bytes: Vec<u8> = text.chars().map(|c| u8::try_from(u32::from(c)).unwrap_or(b'?')).take(cap - 1).collect();
        unsafe {
            std::ptr::copy_nonoverlapping(bytes.as_ptr(), dst, bytes.len());
            *dst.add(bytes.len()) = 0;
        }
    }

    /// Writes the OSD text into our slot, taking a free one the first time.
    /// False when RTSS is not running or every slot is taken.
    pub fn update(text: &str) -> bool {
        let Some(m) = Mem::open() else { return false };
        let version = m.u32(VERSION);
        let slot = m.entries().find(|e| Mem::owner_is(*e, OWNER)).or_else(|| {
            let free = m.entries().find(|e| Mem::owner_is(*e, ""))?;
            unsafe { put(free.add(ENTRY_OWNER), 256, OWNER) };
            Some(free)
        });
        let Some(e) = slot else { return false };
        unsafe {
            if version >= 0x0002_0007 {
                // v2.14+: bit 0 of dwBusy is set while RTSS is drawing; skip this update then.
                let lock = version >= 0x0002_000e;
                if lock && m.atomic(BUSY).fetch_or(1, std::sync::atomic::Ordering::SeqCst) & 1 != 0 {
                    return true;
                }
                put(e.add(ENTRY_OSD_EX), OSD_EX_LEN, text);
                if lock {
                    m.atomic(BUSY).store(0, std::sync::atomic::Ordering::SeqCst);
                }
            } else {
                put(e.add(ENTRY_OSD), OSD_LEN, text);
            }
        }
        m.bump_frame();
        true
    }

    /// Empties and frees our slot.
    pub fn release() {
        let Some(m) = Mem::open() else { return };
        let size = m.u32(OSD_ENTRY_SIZE) as usize;
        for e in m.entries().filter(|e| Mem::owner_is(*e, OWNER)) {
            unsafe { std::ptr::write_bytes(e, 0, size) };
            m.bump_frame();
        }
    }

    pub fn running() -> bool {
        Mem::open().is_some()
    }

    #[link(name = "advapi32")]
    unsafe extern "system" {
        fn RegGetValueW(key: isize, sub: *const u16, value: *const u16, flags: u32, kind: *mut u32, data: *mut u16, len: *mut u32) -> i32;
    }
    #[link(name = "shell32")]
    unsafe extern "system" {
        fn ShellExecuteW(hwnd: isize, op: *const u16, file: *const u16, params: *const u16, dir: *const u16, show: i32) -> isize;
    }

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(Some(0)).collect()
    }

    /// RTSS.exe, from the path its installer records.
    fn exe() -> Option<std::path::PathBuf> {
        const HKEY_LOCAL_MACHINE: isize = 0x8000_0002u32 as i32 as isize;
        const RRF_RT_REG_SZ: u32 = 2;
        const KEY_WOW64_32: u32 = 0x0002_0000; // RTSS is a 32-bit program
        let mut buf = vec![0u16; 1024];
        let mut len = (buf.len() * 2) as u32;
        let ok = unsafe {
            RegGetValueW(HKEY_LOCAL_MACHINE, wide(r"SOFTWARE\Unwinder\RTSS").as_ptr(), wide("InstallPath").as_ptr(), RRF_RT_REG_SZ | KEY_WOW64_32, std::ptr::null_mut(), buf.as_mut_ptr(), &mut len)
        } == 0;
        let path = std::path::PathBuf::from(String::from_utf16_lossy(&buf[..(len as usize / 2).saturating_sub(1)]));
        (ok && path.is_file()).then_some(path)
    }

    pub fn installed() -> bool {
        exe().is_some()
    }

    /// Starts RivaTuner, which asks for admin rights (Windows shows the prompt).
    pub fn start() {
        if let Some(path) = exe() {
            let dir = path.parent().map(|d| d.to_string_lossy().into_owned()).unwrap_or_default();
            const SW_SHOWMINNOACTIVE: i32 = 7;
            unsafe { ShellExecuteW(0, wide("runas").as_ptr(), wide(&path.to_string_lossy()).as_ptr(), std::ptr::null(), wide(&dir).as_ptr(), SW_SHOWMINNOACTIVE) };
        }
    }
}

#[cfg(not(windows))]
mod shm {
    pub fn update(_text: &str) -> bool {
        false
    }
    pub fn release() {}
    pub fn running() -> bool {
        false
    }
    pub fn installed() -> bool {
        false
    }
    pub fn start() {}
}

pub use shm::{installed, release, running, start, update};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sensors::Snapshot;

    #[test]
    fn rows_become_tagged_text_with_rtss_measuring_fps() {
        let o = OverlayStyle { stats: vec![Stat::GpuTemp, Stat::GpuUsage, Stat::Fps], show_clock: false, ..Default::default() };
        let snap = Snapshot { gpu_temp: Some(61.0), gpu_usage: Some(97.4), ..Default::default() };
        let c = Content { snap: &snap, history: None, live: None, frame_times: &[], recording_secs: None, clock: None, alerts: &[] };
        let t = text(&o, &c);
        assert!(t.starts_with("<C0=FF9614>"), "{t}");
        assert!(t.contains("GPU<C> <C0><A0>61<A><S0> °C<S><C> <C0><A0>97<A><S0> %<S><C>"), "{t}");
        assert!(t.contains("<A0><FR><A><S0> FPS"), "{t}");
        assert_eq!(t.lines().count(), 2);
    }

    #[test]
    #[ignore] // needs RivaTuner running: cargo test -- --ignored live_rtss
    fn live_rtss() {
        assert!(running());
        assert!(update("<C0=FF9614><C0>Petrolium test<C>"));
        assert!(update("<C0=FF9614><C0>Petrolium test 2<C>")); // same slot again
        release();
    }
}

#[cfg(all(test, windows))]
mod install_tests {
    #[test]
    #[ignore] // reads this machine's registry: cargo test -- --ignored finds_rtss --nocapture
    fn finds_rtss() {
        assert!(super::installed());
    }
}
