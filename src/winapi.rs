//! The two Windows calls we need, declared directly: global hotkeys and the foreground program.
//! Neither needs admin rights, a driver or injection.

use std::sync::mpsc::Sender;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Hotkey {
    ToggleOverlay,
    CycleProfile,
    ToggleRecording,
}

#[repr(C)]
struct Msg {
    hwnd: isize,
    message: u32,
    wparam: usize,
    lparam: isize,
    time: u32,
    pt: [i32; 2],
    private: u32,
}

#[link(name = "user32")]
unsafe extern "system" {
    fn RegisterHotKey(hwnd: isize, id: i32, modifiers: u32, vk: u32) -> i32;
    fn GetMessageW(msg: *mut Msg, hwnd: isize, min: u32, max: u32) -> i32;
    fn GetForegroundWindow() -> isize;
    fn EnumWindows(cb: unsafe extern "system" fn(isize, isize) -> i32, lparam: isize) -> i32;
    fn IsWindowVisible(hwnd: isize) -> i32;
    fn GetWindowTextLengthW(hwnd: isize) -> i32;
    fn GetWindowThreadProcessId(hwnd: isize, pid: *mut u32) -> u32;
    fn FindWindowW(class: *const u16, title: *const u16) -> isize;
    fn ShowWindow(hwnd: isize, cmd: i32) -> i32;
    fn SetForegroundWindow(hwnd: isize) -> i32;
    fn GetWindowRect(hwnd: isize, rect: *mut [i32; 4]) -> i32;
    fn MonitorFromWindow(hwnd: isize, flags: u32) -> isize;
    fn GetMonitorInfoW(monitor: isize, info: *mut MonitorInfo) -> i32;
}

#[link(name = "user32")]
unsafe extern "system" {
    fn GetDC(hwnd: isize) -> isize;
    fn ReleaseDC(hwnd: isize, dc: isize) -> i32;
    fn GetSystemMetrics(index: i32) -> i32;
}

#[link(name = "gdi32")]
unsafe extern "system" {
    fn CreateCompatibleDC(dc: isize) -> isize;
    fn CreateCompatibleBitmap(dc: isize, w: i32, h: i32) -> isize;
    fn SelectObject(dc: isize, obj: isize) -> isize;
    fn BitBlt(dst: isize, x: i32, y: i32, w: i32, h: i32, src: isize, sx: i32, sy: i32, rop: u32) -> i32;
    fn GetDIBits(dc: isize, bmp: isize, start: u32, lines: u32, bits: *mut u8, info: *mut BitmapInfoHeader, usage: u32) -> i32;
    fn DeleteObject(obj: isize) -> i32;
    fn DeleteDC(dc: isize) -> i32;
}

#[repr(C)]
struct BitmapInfoHeader {
    size: u32,
    width: i32,
    height: i32,
    planes: u16,
    bit_count: u16,
    compression: u32,
    size_image: u32,
    x_ppm: i32,
    y_ppm: i32,
    clr_used: u32,
    clr_important: u32,
    /// Room for the color table GetDIBits may write; unused for 32-bit.
    colors: [u32; 4],
}

/// The primary screen as RGBA pixels: (width, height, pixels). Used as the overlay editor's backdrop.
pub fn capture_screen() -> Option<(usize, usize, Vec<u8>)> {
    const SRCCOPY: u32 = 0x00CC_0020;
    unsafe {
        let (w, h) = (GetSystemMetrics(0), GetSystemMetrics(1));
        if w <= 0 || h <= 0 {
            return None;
        }
        let screen = GetDC(0);
        let mem = CreateCompatibleDC(screen);
        let bmp = CreateCompatibleBitmap(screen, w, h);
        let old = SelectObject(mem, bmp);
        let ok = BitBlt(mem, 0, 0, w, h, screen, 0, 0, SRCCOPY) != 0;
        SelectObject(mem, old);
        let mut info = BitmapInfoHeader { size: 40, width: w, height: -h, planes: 1, bit_count: 32, compression: 0, size_image: 0, x_ppm: 0, y_ppm: 0, clr_used: 0, clr_important: 0, colors: [0; 4] };
        let mut px = vec![0u8; (w * h * 4) as usize];
        let lines = if ok { GetDIBits(mem, bmp, 0, h as u32, px.as_mut_ptr(), &mut info, 0) } else { 0 };
        DeleteObject(bmp);
        DeleteDC(mem);
        ReleaseDC(0, screen);
        if lines != h {
            return None;
        }
        for p in px.chunks_exact_mut(4) {
            p.swap(0, 2); // BGRA -> RGBA
            p[3] = 255;
        }
        Some((w as usize, h as usize, px))
    }
}

#[link(name = "user32")]
unsafe extern "system" {
    fn SetLayeredWindowAttributes(hwnd: isize, key: u32, alpha: u8, flags: u32) -> i32;
}

#[link(name = "dwmapi")]
unsafe extern "system" {
    fn DwmSetWindowAttribute(hwnd: isize, attr: u32, value: *const i32, size: u32) -> i32;
}

/// Makes the window titled `title` show nothing where it is exactly `key` (see-through and
/// click-through there), and appear and disappear without Windows' fade animation.
/// False if the window does not exist yet.
pub fn prepare_overlay(title: &str, key: [u8; 3]) -> bool {
    const LWA_COLORKEY: u32 = 1;
    unsafe {
        let hwnd = FindWindowW(std::ptr::null(), wide(title).as_ptr());
        if hwnd == 0 {
            return false;
        }
        let colorref = key[0] as u32 | (key[1] as u32) << 8 | (key[2] as u32) << 16;
        SetLayeredWindowAttributes(hwnd, colorref, 255, LWA_COLORKEY);
        dwm_osd_look(hwnd);
        true
    }
}

/// No show/hide animation, and none of the thin frame and round corners Windows 11 gives
/// borderless windows: neither belongs on an OSD.
unsafe fn dwm_osd_look(hwnd: isize) {
    const DWMWA_TRANSITIONS_FORCEDISABLED: u32 = 3;
    const DWMWA_WINDOW_CORNER_PREFERENCE: u32 = 33;
    const DWMWA_BORDER_COLOR: u32 = 34;
    let (on, square, no_border) = (1i32, 1i32, 0xFFFF_FFFEu32 as i32);
    unsafe {
        DwmSetWindowAttribute(hwnd, DWMWA_TRANSITIONS_FORCEDISABLED, &on, 4);
        DwmSetWindowAttribute(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE, &square, 4);
        DwmSetWindowAttribute(hwnd, DWMWA_BORDER_COLOR, &no_border, 4);
    }
}

#[repr(C)]
struct WndClassExW {
    size: u32,
    style: u32,
    wnd_proc: unsafe extern "system" fn(isize, u32, usize, isize) -> isize,
    cls_extra: i32,
    wnd_extra: i32,
    instance: isize,
    icon: isize,
    cursor: isize,
    background: isize,
    menu_name: *const u16,
    class_name: *const u16,
    icon_small: isize,
}

#[link(name = "user32")]
unsafe extern "system" {
    fn DefWindowProcW(hwnd: isize, msg: u32, wparam: usize, lparam: isize) -> isize;
    fn RegisterClassExW(class: *const WndClassExW) -> u16;
    fn CreateWindowExW(ex: u32, class: *const u16, title: *const u16, style: u32, x: i32, y: i32, w: i32, h: i32, parent: isize, menu: isize, inst: isize, param: *const u8) -> isize;
    fn SetWindowPos(hwnd: isize, after: isize, x: i32, y: i32, w: i32, h: i32, flags: u32) -> i32;
    fn SetClassLongPtrW(hwnd: isize, index: i32, value: isize) -> usize;
    fn InvalidateRect(hwnd: isize, rect: *const [i32; 4], erase: i32) -> i32;
}

#[link(name = "gdi32")]
unsafe extern "system" {
    fn CreateSolidBrush(color: u32) -> isize;
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetModuleHandleW(name: *const u16) -> isize;
}

/// (window, color it shows now) of the overlay's backdrop; 0 until first needed.
static BACKDROP: std::sync::Mutex<(isize, [u8; 4])> = std::sync::Mutex::new((0, [0; 4]));

/// A see-through overlay background: the overlay window itself can only show a pixel fully or
/// not at all (color key), so a partly opaque background is a second, plain window of that color
/// and opacity, kept exactly behind the overlay window titled `overlay`. `None` hides it.
/// Must be called on the thread that runs the window event loop.
pub fn overlay_backdrop(overlay: &str, show: Option<[u8; 4]>) {
    const WS_EX: u32 = 0x0008_0000 | 0x20 | 0x80 | 0x8 | 0x0800_0000; // layered, transparent, tool, topmost, noactivate
    const WS_POPUP: u32 = 0x8000_0000;
    const LWA_ALPHA: u32 = 2;
    const GCLP_HBRBACKGROUND: i32 = -10;
    const SWP_NOACTIVATE: u32 = 0x10;
    const SWP_SHOWWINDOW: u32 = 0x40;
    let mut b = BACKDROP.lock().unwrap();
    unsafe {
        let Some(c) = show.filter(|c| c[3] > 0) else {
            if b.0 != 0 {
                ShowWindow(b.0, 0);
            }
            return;
        };
        let target = FindWindowW(std::ptr::null(), wide(overlay).as_ptr());
        let mut r = [0i32; 4];
        if target == 0 || GetWindowRect(target, &mut r) == 0 {
            return;
        }
        if b.0 == 0 {
            let class = wide("PetroliumBackdrop");
            let inst = GetModuleHandleW(std::ptr::null());
            let wc = WndClassExW {
                size: std::mem::size_of::<WndClassExW>() as u32,
                style: 0,
                wnd_proc: DefWindowProcW,
                cls_extra: 0,
                wnd_extra: 0,
                instance: inst,
                icon: 0,
                cursor: 0,
                background: 0,
                menu_name: std::ptr::null(),
                class_name: class.as_ptr(),
                icon_small: 0,
            };
            RegisterClassExW(&wc);
            let hwnd = CreateWindowExW(WS_EX, class.as_ptr(), wide("Petrolium overlay backdrop").as_ptr(), WS_POPUP, 0, 0, 1, 1, 0, 0, inst, std::ptr::null());
            if hwnd == 0 {
                return;
            }
            dwm_osd_look(hwnd);
            *b = (hwnd, [0; 4]); // color [0;4] never matches a shown one: set below
        }
        if b.1 != c {
            let old = SetClassLongPtrW(b.0, GCLP_HBRBACKGROUND, CreateSolidBrush(c[0] as u32 | (c[1] as u32) << 8 | (c[2] as u32) << 16));
            if old != 0 {
                DeleteObject(old as isize);
            }
            SetLayeredWindowAttributes(b.0, 0, c[3], LWA_ALPHA);
            InvalidateRect(b.0, std::ptr::null(), 1);
            b.1 = c;
        }
        // Inserted after the overlay: directly beneath it, and topmost like it.
        SetWindowPos(b.0, target, r[0], r[1], r[2] - r[0], r[3] - r[1], SWP_NOACTIVATE | SWP_SHOWWINDOW);
    }
}

#[link(name = "shell32")]
unsafe extern "system" {
    fn ShellExecuteW(hwnd: isize, verb: *const u16, file: *const u16, params: *const u16, dir: *const u16, show: i32) -> isize;
}

#[repr(C)]
struct MonitorInfo {
    size: u32,
    monitor: [i32; 4],
    work: [i32; 4],
    flags: u32,
}

#[link(name = "advapi32")]
unsafe extern "system" {
    fn RegCreateKeyExW(key: isize, sub: *const u16, reserved: u32, class: *const u16, options: u32, sam: u32, sec: *const u8, out: *mut isize, disp: *mut u32) -> i32;
    fn RegSetValueExW(key: isize, name: *const u16, reserved: u32, ty: u32, data: *const u8, len: u32) -> i32;
    fn RegDeleteValueW(key: isize, name: *const u16) -> i32;
    fn RegQueryValueExW(key: isize, name: *const u16, reserved: *mut u32, ty: *mut u32, data: *mut u8, len: *mut u32) -> i32;
    fn RegCloseKey(key: isize) -> i32;
    fn RegOpenKeyExW(key: isize, sub: *const u16, options: u32, sam: u32, out: *mut isize) -> i32;
    fn RegEnumKeyExW(key: isize, index: u32, name: *mut u16, len: *mut u32, reserved: *mut u32, class: *mut u16, class_len: *mut u32, time: *mut u64) -> i32;
    fn AllocateAndInitializeSid(authority: *const [u8; 6], count: u8, s0: u32, s1: u32, s2: u32, s3: u32, s4: u32, s5: u32, s6: u32, s7: u32, sid: *mut isize) -> i32;
    fn CheckTokenMembership(token: isize, sid: isize, is_member: *mut i32) -> i32;
    fn FreeSid(sid: isize) -> isize;
}

/// Whether Windows will hand this process the frame events PresentMon reads: it must run as
/// administrator (elevated) or belong to "Performance Log Users". Without either, Windows starts
/// the trace but silently drops every event, so PresentMon itself never reports an error.
pub fn can_read_frame_events() -> bool {
    const NT_AUTHORITY: [u8; 6] = [0, 0, 0, 0, 0, 5];
    const BUILTIN: u32 = 32;
    // Administrators, Performance Log Users.
    [544u32, 559].into_iter().any(|group| unsafe {
        let mut sid = 0isize;
        if AllocateAndInitializeSid(&NT_AUTHORITY, 2, BUILTIN, group, 0, 0, 0, 0, 0, 0, &mut sid) == 0 {
            return true; // cannot tell: let PresentMon try
        }
        let mut member = 0i32;
        let ok = CheckTokenMembership(0, sid, &mut member) != 0;
        FreeSid(sid);
        !ok || member != 0
    })
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn CreateMutexW(attrs: *const u8, initial_owner: i32, name: *const u16) -> isize;
    fn CreateJobObjectW(attrs: *const u8, name: *const u16) -> isize;
    fn SetInformationJobObject(job: isize, class: i32, info: *const u8, len: u32) -> i32;
    fn AssignProcessToJobObject(job: isize, process: isize) -> i32;
    fn GetLastError() -> u32;
    fn CreateToolhelp32Snapshot(flags: u32, pid: u32) -> isize;
    fn Process32FirstW(snapshot: isize, entry: *mut ProcessEntry) -> i32;
    fn Process32NextW(snapshot: isize, entry: *mut ProcessEntry) -> i32;
    fn CloseHandle(h: isize) -> i32;
    fn OpenProcess(access: u32, inherit: i32, pid: u32) -> isize;
    fn QueryFullProcessImageNameW(process: isize, flags: u32, name: *mut u16, len: *mut u32) -> i32;
    fn GetLocalTime(t: *mut [u16; 8]);
}

/// Wall-clock hours, minutes, seconds.
pub fn local_time() -> (u16, u16, u16) {
    let mut t = [0u16; 8]; // SYSTEMTIME: year, month, weekday, day, hour, minute, second, ms
    unsafe { GetLocalTime(&mut t) };
    (t[4], t[5], t[6])
}

const MOD_ALT: u32 = 1;
const MOD_CONTROL: u32 = 2;
const MOD_NOREPEAT: u32 = 0x4000;
const WM_HOTKEY: u32 = 0x0312;
const TH32CS_SNAPPROCESS: u32 = 2;

/// PROCESSENTRY32W
#[repr(C)]
struct ProcessEntry {
    size: u32,
    usage: u32,
    pid: u32,
    heap: usize,
    module: u32,
    threads: u32,
    parent: u32,
    priority: i32,
    flags: u32,
    exe: [u16; 260],
}

/// Ctrl+Alt+O, Ctrl+Alt+P and Ctrl+Alt+B, delivered on `tx`. Returns an error text if another program already owns a key.
pub fn spawn_hotkeys(tx: Sender<Hotkey>, on_press: impl Fn() + Send + 'static) -> Result<(), String> {
    let (ready_tx, ready_rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        // Registration and the message loop must live on the same thread.
        let keys = [(1, 'O', Hotkey::ToggleOverlay), (2, 'P', Hotkey::CycleProfile), (3, 'B', Hotkey::ToggleRecording)];
        let mut failed = Vec::new();
        for (id, key, _) in keys {
            if unsafe { RegisterHotKey(0, id, MOD_CONTROL | MOD_ALT | MOD_NOREPEAT, key as u32) } == 0 {
                failed.push(format!("Ctrl+Alt+{key}"));
            }
        }
        let _ = ready_tx.send(failed);
        let mut msg = Msg { hwnd: 0, message: 0, wparam: 0, lparam: 0, time: 0, pt: [0; 2], private: 0 };
        while unsafe { GetMessageW(&mut msg, 0, 0, 0) } > 0 {
            if msg.message == WM_HOTKEY {
                if let Some((_, _, h)) = keys.iter().find(|(id, ..)| *id as usize == msg.wparam) {
                    if tx.send(*h).is_err() {
                        return;
                    }
                    on_press();
                }
            }
        }
    });
    match ready_rx.recv() {
        Ok(failed) if failed.is_empty() => Ok(()),
        Ok(failed) => Err(format!("Hotkey already in use by another program: {}", failed.join(", "))),
        Err(_) => Err("Hotkey thread failed to start".into()),
    }
}

#[link(name = "user32")]
unsafe extern "system" {
    fn SetWinEventHook(min: u32, max: u32, module: isize, cb: unsafe extern "system" fn(isize, u32, isize, i32, i32, u32, u32), pid: u32, thread: u32, flags: u32) -> isize;
}

/// Set by the hook when the window in front changes, moves or un-minimizes; read by `foreground_changed`.
static FG_DIRTY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);
/// The game the overlay belongs to; 0 = none, or "always show" (then the hook leaves it alone).
pub static OVERLAY_FOR: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
static FG_WAKE: std::sync::OnceLock<Box<dyn Fn() + Send + Sync>> = std::sync::OnceLock::new();
const OVERLAY_TITLE: &str = "Petrolium overlay";

unsafe extern "system" fn on_win_event(_hook: isize, event: u32, hwnd: isize, object: i32, _child: i32, _thread: u32, _time: u32) {
    const EVENT_SYSTEM_FOREGROUND: u32 = 0x0003;
    const EVENT_OBJECT_LOCATIONCHANGE: u32 = 0x800B;
    unsafe {
        let front = GetForegroundWindow();
        if event == EVENT_OBJECT_LOCATIONCHANGE && (object != 0 || hwnd != front) {
            return; // the caret, the cursor, or a window not in front
        }
        if event == EVENT_SYSTEM_FOREGROUND {
            // Hide or show at once, on this thread, the moment Windows switches: waiting for the
            // UI's next frame leaves the overlay over the program switched to, or late on the game.
            let game = OVERLAY_FOR.load(std::sync::atomic::Ordering::Relaxed);
            let mut pid = 0u32;
            GetWindowThreadProcessId(hwnd, &mut pid);
            if game != 0 && pid != std::process::id() {
                const SW_HIDE: i32 = 0;
                const SW_SHOWNOACTIVATE: i32 = 4;
                let back = pid == game;
                let o = FindWindowW(std::ptr::null(), wide(OVERLAY_TITLE).as_ptr());
                if o != 0 {
                    ShowWindow(o, if back { SW_SHOWNOACTIVATE } else { SW_HIDE });
                }
                let (b, color) = BACKDROP.lock().map(|b| *b).unwrap_or((0, [0; 4]));
                if b != 0 && (!back || color[3] > 0) {
                    ShowWindow(b, if back { SW_SHOWNOACTIVATE } else { SW_HIDE });
                }
            }
        }
    }
    FG_DIRTY.store(true, std::sync::atomic::Ordering::Relaxed);
    if let Some(w) = FG_WAKE.get() {
        w();
    }
}

/// Calls `wake` the moment another window comes to the front, or the one in front moves, so the
/// overlay follows a game without polling delay.
pub fn watch_foreground(wake: impl Fn() + Send + Sync + 'static) {
    if FG_WAKE.set(Box::new(wake)).is_err() {
        return;
    }
    std::thread::spawn(|| unsafe {
        // Out of context: the callback runs here, nothing is loaded into other programs.
        for (min, max) in [(0x0003, 0x0003), (0x0016, 0x0017), (0x800B, 0x800B)] {
            SetWinEventHook(min, max, 0, on_win_event, 0, 0, 0);
        }
        let mut msg = Msg { hwnd: 0, message: 0, wparam: 0, lparam: 0, time: 0, pt: [0; 2], private: 0 };
        while GetMessageW(&mut msg, 0, 0, 0) > 0 {}
    });
}

/// True once after each change `watch_foreground` saw (and at start).
pub fn foreground_changed() -> bool {
    FG_DIRTY.swap(false, std::sync::atomic::Ordering::Relaxed)
}

/// Shows (without taking focus) or hides the window titled `title`. The overlay is shown and
/// hidden this way, never through winit: winit skips the call when its own remembered state
/// already matches, and that memory goes stale whenever the foreground hook shows or hides the
/// overlay directly, so an alt-tab could leave the overlay stuck hidden or stuck shown.
pub fn show_window(title: &str, show: bool) -> bool {
    const SW_HIDE: i32 = 0;
    const SW_SHOWNOACTIVATE: i32 = 4;
    unsafe {
        let h = FindWindowW(std::ptr::null(), wide(title).as_ptr());
        if h != 0 {
            ShowWindow(h, if show { SW_SHOWNOACTIVATE } else { SW_HIDE });
        }
    }
    true
}

/// Whether the window titled `title` is shown; `None` if it does not exist.
pub fn window_visible(title: &str) -> Option<bool> {
    unsafe {
        let h = FindWindowW(std::ptr::null(), wide(title).as_ptr());
        (h != 0).then(|| IsWindowVisible(h) != 0)
    }
}

/// The window in front and the program it belongs to.
#[derive(Clone, Debug, PartialEq)]
pub struct Foreground {
    pub pid: u32,
    pub exe: Option<String>,
    /// Screen rectangle in physical pixels: left, top, right, bottom.
    pub rect: [i32; 4],
    /// Covers its whole monitor (fullscreen or borderless), as games usually do.
    pub covers_monitor: bool,
    /// Windows itself counts the program as a game (see `windows_game`).
    pub windows_game: bool,
}

pub fn foreground() -> Option<Foreground> {
    const MONITOR_DEFAULTTONEAREST: u32 = 2;
    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd == 0 {
            return None;
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, &mut pid);
        let mut rect = [0i32; 4];
        GetWindowRect(hwnd, &mut rect);
        let mut mi = MonitorInfo { size: std::mem::size_of::<MonitorInfo>() as u32, monitor: [0; 4], work: [0; 4], flags: 0 };
        let covers_monitor = GetMonitorInfoW(MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST), &mut mi) != 0
            && rect[0] <= mi.monitor[0]
            && rect[1] <= mi.monitor[1]
            && rect[2] >= mi.monitor[2]
            && rect[3] >= mi.monitor[3];
        Some(Foreground { pid, exe: exe_name(pid), rect, covers_monitor, windows_game: windows_game(pid) })
    }
}

/// Full path of a running program, lowercased. None for processes that refuse to be opened.
fn exe_path(pid: u32) -> Option<String> {
    const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if h == 0 {
            return None;
        }
        let mut buf = [0u16; 1024];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(h, 0, buf.as_mut_ptr(), &mut len) != 0;
        CloseHandle(h);
        ok.then(|| String::from_utf16_lossy(&buf[..len as usize]).to_lowercase())
    }
}

/// Whether Windows counts the program as a game: Game Bar and Game Mode keep the programs they
/// recognize (from Microsoft's list of known games, or "Remember this is a game" in Game Bar)
/// under HKCU\System\GameConfigStore\Children, each with its full path in MatchedExeFullPath.
/// The list is re-read at most every 30 s, as Windows adds games it recognizes.
pub fn windows_game(pid: u32) -> bool {
    static LIST: std::sync::Mutex<Option<(std::time::Instant, Vec<String>)>> = std::sync::Mutex::new(None);
    let Some(path) = exe_path(pid) else { return false };
    let mut list = LIST.lock().unwrap();
    if list.as_ref().is_none_or(|(at, _)| at.elapsed() > std::time::Duration::from_secs(30)) {
        *list = Some((std::time::Instant::now(), game_config_store()));
    }
    list.as_ref().is_some_and(|(_, games)| games.contains(&path))
}

/// MatchedExeFullPath of every entry in Windows' game list, lowercased.
fn game_config_store() -> Vec<String> {
    const KEY_READ: u32 = 0x20019;
    let mut out = Vec::new();
    unsafe {
        let mut key = 0isize;
        if RegOpenKeyExW(HKEY_CURRENT_USER, wide(r"System\GameConfigStore\Children").as_ptr(), 0, KEY_READ, &mut key) != 0 {
            return out;
        }
        for i in 0.. {
            let mut name = [0u16; 256];
            let mut len = name.len() as u32;
            if RegEnumKeyExW(key, i, name.as_mut_ptr(), &mut len, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut()) != 0 {
                break;
            }
            let mut child = 0isize;
            if RegOpenKeyExW(key, name.as_ptr(), 0, KEY_READ, &mut child) != 0 {
                continue;
            }
            let mut buf = [0u16; 1024];
            let mut bytes = (buf.len() * 2) as u32;
            let mut ty = 0u32;
            if RegQueryValueExW(child, wide("MatchedExeFullPath").as_ptr(), std::ptr::null_mut(), &mut ty, buf.as_mut_ptr() as *mut u8, &mut bytes) == 0 {
                let chars = (bytes as usize / 2).min(buf.len());
                let len = buf[..chars].iter().position(|c| *c == 0).unwrap_or(chars);
                if len > 0 {
                    out.push(String::from_utf16_lossy(&buf[..len]).to_lowercase());
                }
            }
            RegCloseKey(child);
        }
        RegCloseKey(key);
    }
    out
}

unsafe extern "system" fn collect_window(hwnd: isize, out: isize) -> i32 {
    unsafe {
        if IsWindowVisible(hwnd) != 0 && GetWindowTextLengthW(hwnd) > 0 {
            let mut pid = 0u32;
            GetWindowThreadProcessId(hwnd, &mut pid);
            (*(out as *mut Vec<u32>)).push(pid);
        }
    }
    1
}

/// Programs with a visible titled window, sorted, without duplicates or Petrolium itself.
pub fn open_programs() -> Vec<String> {
    let mut pids: Vec<u32> = Vec::new();
    unsafe { EnumWindows(collect_window, &mut pids as *mut Vec<u32> as isize) };
    pids.sort_unstable();
    pids.dedup();
    let mut names: Vec<String> = pids.into_iter().filter(|p| *p != std::process::id()).filter_map(exe_name).collect();
    names.sort_by_key(|n| n.to_lowercase());
    names.dedup_by(|a, b| a.eq_ignore_ascii_case(b));
    names
}

/// File name of a process, e.g. `game.exe`. Read from the process list, so it also works for
/// elevated or anti-cheat-protected games that refuse to be opened.
pub fn exe_name(pid: u32) -> Option<String> {
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap == -1 {
            return None;
        }
        let mut e = ProcessEntry { size: std::mem::size_of::<ProcessEntry>() as u32, usage: 0, pid: 0, heap: 0, module: 0, threads: 0, parent: 0, priority: 0, flags: 0, exe: [0; 260] };
        let mut found = None;
        let mut ok = Process32FirstW(snap, &mut e);
        while ok != 0 {
            if e.pid == pid {
                let len = e.exe.iter().position(|c| *c == 0).unwrap_or(e.exe.len());
                found = Some(String::from_utf16_lossy(&e.exe[..len]));
                break;
            }
            ok = Process32NextW(snap, &mut e);
        }
        CloseHandle(snap);
        found
    }
}

/// Ends `child` when Petrolium ends, even if Petrolium is killed.
pub fn kill_with_us(child: &std::process::Child) {
    use std::os::windows::io::AsRawHandle;
    const JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE: u32 = 0x2000;
    const EXTENDED_LIMIT_INFORMATION: i32 = 9;
    // JOBOBJECT_EXTENDED_LIMIT_INFORMATION is 144 bytes on x64; LimitFlags sits after two i64s.
    let mut info = [0u8; 144];
    info[16..20].copy_from_slice(&JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE.to_le_bytes());
    unsafe {
        let job = CreateJobObjectW(std::ptr::null(), std::ptr::null());
        if job != 0 {
            SetInformationJobObject(job, EXTENDED_LIMIT_INFORMATION, info.as_ptr(), info.len() as u32);
            AssignProcessToJobObject(job, child.as_raw_handle() as isize);
            // The job handle is deliberately never closed: closing it is what kills the child.
        }
    }
}

fn this_user() -> String {
    let user = std::env::var("USERNAME").unwrap_or_default();
    match std::env::var("USERDOMAIN") {
        Ok(d) if !d.is_empty() => format!("{d}\\{user}"),
        _ => user,
    }
}

/// Asks Windows (one admin prompt) to add this user to "Performance Log Users"
/// (well-known SID S-1-5-32-559, so it works whatever the system language), which lets
/// FPS capture run without admin from the next sign-in on.
pub fn request_fps_permission() -> Result<(), String> {
    const SW_HIDE: i32 = 0;
    let user = this_user().replace('\'', "''");
    let params = format!("-NoProfile -Command \"Add-LocalGroupMember -SID 'S-1-5-32-559' -Member '{user}'\"");
    let rc = unsafe { ShellExecuteW(0, wide("runas").as_ptr(), wide("powershell.exe").as_ptr(), wide(&params).as_ptr(), std::ptr::null(), SW_HIDE) };
    if rc > 32 { Ok(()) } else { Err("The admin prompt was cancelled or refused.".into()) }
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

/// True if this is the only Petrolium. Otherwise the running one is brought to the front
/// (it may be hidden in the tray) and the caller should exit.
pub fn claim_single_instance() -> bool {
    const ERROR_ALREADY_EXISTS: u32 = 183;
    const SW_SHOW: i32 = 5;
    const SW_RESTORE: i32 = 9;
    unsafe {
        CreateMutexW(std::ptr::null(), 0, wide("Local\\Petrolium-single-instance").as_ptr());
        if GetLastError() != ERROR_ALREADY_EXISTS {
            return true;
        }
        let hwnd = FindWindowW(std::ptr::null(), wide("Petrolium").as_ptr());
        if hwnd != 0 {
            ShowWindow(hwnd, SW_SHOW);
            ShowWindow(hwnd, SW_RESTORE);
            SetForegroundWindow(hwnd);
        }
        false
    }
}

const RUN_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
const RUN_VALUE: &str = "Petrolium";
const HKEY_CURRENT_USER: isize = 0x8000_0001u32 as i32 as isize;
const KEY_QUERY_VALUE: u32 = 0x1;
const KEY_SET_VALUE: u32 = 0x2;

fn run_key(access: u32) -> Option<isize> {
    let mut key = 0isize;
    let rc = unsafe { RegCreateKeyExW(HKEY_CURRENT_USER, wide(RUN_KEY).as_ptr(), 0, std::ptr::null(), 0, access, std::ptr::null(), &mut key, std::ptr::null_mut()) };
    (rc == 0).then_some(key)
}

/// Is Petrolium listed in the current user's Run key?
pub fn autostart_enabled() -> bool {
    let Some(key) = run_key(KEY_QUERY_VALUE) else { return false };
    let mut len = 0u32;
    let rc = unsafe { RegQueryValueExW(key, wide(RUN_VALUE).as_ptr(), std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut(), &mut len) };
    unsafe { RegCloseKey(key) };
    rc == 0
}

/// Starts this exe (hidden in the tray) at sign-in. Per-user, no admin rights.
pub fn set_autostart(on: bool) -> Result<(), String> {
    let key = run_key(KEY_SET_VALUE).ok_or("Could not open the Windows startup list")?;
    let rc = unsafe {
        if on {
            let exe = std::env::current_exe().map_err(|e| e.to_string())?;
            let cmd = wide(&format!("\"{}\" --background", exe.display()));
            RegSetValueExW(key, wide(RUN_VALUE).as_ptr(), 0, 1, cmd.as_ptr() as *const u8, (cmd.len() * 2) as u32)
        } else {
            match RegDeleteValueW(key, wide(RUN_VALUE).as_ptr()) {
                2 => 0, // already absent
                rc => rc,
            }
        }
    };
    unsafe { RegCloseKey(key) };
    if rc == 0 { Ok(()) } else { Err(format!("Windows refused the startup change (error {rc})")) }
}

#[cfg(test)]
mod game_list_tests {
    #[test]
    #[ignore] // reads this machine's game list: cargo test -- --ignored windows_game_list --nocapture
    fn windows_game_list() {
        let games = super::game_config_store();
        println!("{} games, e.g. {:?}", games.len(), games.iter().find(|g| g.ends_with("javaw.exe")));
        assert!(!games.is_empty());
    }
}
