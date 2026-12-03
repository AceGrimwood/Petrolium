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
        fn RegGetValueW(key: isize, sub: *const u16, value: *const u16, flags: u32, kind: *mut u32, data: *mut u8, len: *mut u32) -> i32;
        fn RegOpenKeyExW(key: isize, sub: *const u16, opts: u32, access: u32, out: *mut isize) -> i32;
        fn RegEnumKeyExW(key: isize, i: u32, name: *mut u16, len: *mut u32, r: *mut u32, class: *mut u16, class_len: *mut u32, time: *mut u64) -> i32;
        fn RegSetKeyValueW(key: isize, sub: *const u16, value: *const u16, kind: u32, data: *const u8, len: u32) -> i32;
        fn RegCloseKey(key: isize) -> i32;
    }
    #[link(name = "shell32")]
    unsafe extern "system" {
        fn ShellExecuteW(hwnd: isize, op: *const u16, file: *const u16, params: *const u16, dir: *const u16, show: i32) -> isize;
    }

    const HKEY_CURRENT_USER: isize = 0x8000_0001u32 as i32 as isize;
    const HKEY_LOCAL_MACHINE: isize = 0x8000_0002u32 as i32 as isize;
    /// Petrolium's scheduled task that starts RivaTuner with admin rights and no prompt, the way
    /// Afterburner starts it. Created once (one admin prompt); on demand only, no trigger.
    const TASK: &str = r"Petrolium\RivaTuner";

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(Some(0)).collect()
    }

    /// A registry text value, or None.
    fn reg_text(root: isize, sub: &str, value: &str, flags: u32) -> Option<String> {
        const RRF_RT_REG_SZ: u32 = 2;
        let mut buf = vec![0u16; 1024];
        let mut len = (buf.len() * 2) as u32;
        let ok = unsafe { RegGetValueW(root, wide(sub).as_ptr(), wide(value).as_ptr(), RRF_RT_REG_SZ | flags, std::ptr::null_mut(), buf.as_mut_ptr() as *mut u8, &mut len) } == 0;
        ok.then(|| String::from_utf16_lossy(&buf[..(len as usize / 2).saturating_sub(1)]))
    }

    /// RTSS.exe, from the path its installer records.
    fn exe() -> Option<std::path::PathBuf> {
        const KEY_WOW64_32: u32 = 0x0002_0000; // RTSS is a 32-bit program
        let path = std::path::PathBuf::from(reg_text(HKEY_LOCAL_MACHINE, r"SOFTWARE\Unwinder\RTSS", "InstallPath", KEY_WOW64_32)?);
        path.is_file().then_some(path)
    }

    pub fn installed() -> bool {
        exe().is_some()
    }

    fn quiet(program: &str) -> std::process::Command {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let mut c = std::process::Command::new(program);
        c.creation_flags(CREATE_NO_WINDOW).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
        c
    }

    /// Our task exists, so RivaTuner can start without a prompt.
    pub fn task_ready() -> bool {
        quiet("schtasks").args(["/Query", "/TN", TASK]).status().is_ok_and(|s| s.success())
    }

    /// The task: RTSS.exe with the highest rights the user has, allowed on battery, no time limit.
    fn task_xml(rtss: &std::path::Path) -> String {
        let esc = |s: &str| s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
        let dir = rtss.parent().map(|d| d.to_string_lossy().into_owned()).unwrap_or_default();
        format!(
            r#"<?xml version="1.0" encoding="UTF-16"?>
<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
  <RegistrationInfo><Description>Starts RivaTuner Statistics Server for Petrolium's in-game overlay.</Description></RegistrationInfo>
  <Principals><Principal id="Author"><LogonType>InteractiveToken</LogonType><RunLevel>HighestAvailable</RunLevel></Principal></Principals>
  <Settings>
    <MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy>
    <DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>
    <StopIfGoingOnBatteries>false</StopIfGoingOnBatteries>
    <ExecutionTimeLimit>PT0S</ExecutionTimeLimit>
    <Priority>5</Priority>
  </Settings>
  <Actions Context="Author"><Exec><Command>{}</Command><WorkingDirectory>{}</WorkingDirectory></Exec></Actions>
</Task>"#,
            esc(&rtss.to_string_lossy()),
            esc(&dir)
        )
    }

    /// Starts RivaTuner through our task. Without the task yet, creates it first, which shows
    /// Windows' admin prompt once; `prompt` false skips that (e.g. at Petrolium's start).
    pub fn start(prompt: bool) {
        let Some(rtss) = exe() else { return };
        if task_ready() {
            let _ = quiet("schtasks").args(["/Run", "/TN", TASK]).status();
        } else if prompt {
            let xml = std::env::temp_dir().join("petrolium-rivatuner-task.xml");
            let bytes: Vec<u8> = std::iter::once(0xFEFFu16).chain(task_xml(&rtss).encode_utf16()).flat_map(u16::to_le_bytes).collect();
            if std::fs::write(&xml, bytes).is_err() {
                return;
            }
            let params = format!(r#"/c schtasks /Create /TN "{TASK}" /XML "{}" /F && schtasks /Run /TN "{TASK}""#, xml.display());
            const SW_HIDE: i32 = 0;
            unsafe { ShellExecuteW(0, wide("runas").as_ptr(), wide("cmd.exe").as_ptr(), wide(&params).as_ptr(), std::ptr::null(), SW_HIDE) };
        }
        keep_tray_icon_hidden();
    }

    /// One icon in the taskbar, like Afterburner's: RivaTuner's tray icon stays in the hidden
    /// overflow (Windows 11's per-program "show in taskbar" setting, this user only).
    fn keep_tray_icon_hidden() {
        const KEY: &str = r"Control Panel\NotifyIconSettings";
        const KEY_READ: u32 = 0x20019;
        const REG_DWORD: u32 = 4;
        let mut root = 0isize;
        if unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, wide(KEY).as_ptr(), 0, KEY_READ, &mut root) } != 0 {
            return;
        }
        let mut names = Vec::new();
        for i in 0.. {
            let mut name = [0u16; 256];
            let mut len = name.len() as u32;
            let r = unsafe { RegEnumKeyExW(root, i, name.as_mut_ptr(), &mut len, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut()) };
            if r != 0 {
                break;
            }
            names.push(String::from_utf16_lossy(&name[..len as usize]));
        }
        unsafe { RegCloseKey(root) };
        for n in names {
            let sub = format!(r"{KEY}\{n}");
            if reg_text(HKEY_CURRENT_USER, &sub, "ExecutablePath", 0).is_some_and(|p| p.to_ascii_lowercase().ends_with(r"\rtss.exe")) {
                let zero = 0u32.to_le_bytes();
                unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, wide(&sub).as_ptr(), wide("IsPromoted").as_ptr(), REG_DWORD, zero.as_ptr(), 4) };
            }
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
    pub fn task_ready() -> bool {
        false
    }
    pub fn start(_prompt: bool) {}
}

pub use shm::{installed, release, running, start, task_ready, update};

/// Where RivaTuner Statistics Server is downloaded (free; installed by the user).
pub const DOWNLOAD: &str = "https://www.guru3d.com/download/rtss-rivatuner-statistics-server-download/";

/// RivaTuner's state for the Overlay tab.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum State {
    NotInstalled,
    /// Installed; starting it needs the one-time admin prompt.
    NeedsSetup,
    Ready,
    Running,
}

/// Checked at most every 2 seconds (asking for the task runs a program).
pub fn state() -> State {
    static CACHE: std::sync::Mutex<Option<(std::time::Instant, State)>> = std::sync::Mutex::new(None);
    let mut c = CACHE.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((at, s)) = *c {
        if at.elapsed() < std::time::Duration::from_secs(2) {
            return s;
        }
    }
    let s = if running() {
        State::Running
    } else if !installed() {
        State::NotInstalled
    } else if task_ready() {
        State::Ready
    } else {
        State::NeedsSetup
    };
    *c = Some((std::time::Instant::now(), s));
    s
}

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

#[cfg(all(test, windows))]
mod task_tests {
    #[test]
    #[ignore] // shows the admin prompt once: cargo test -- --ignored sets_up_task --nocapture
    fn sets_up_task() {
        super::start(true);
        for _ in 0..60 {
            if super::task_ready() {
                return;
            }
            std::thread::sleep(std::time::Duration::from_secs(1));
        }
        panic!("task not created");
    }
}
