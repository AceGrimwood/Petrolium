//! The two Windows calls we need, declared directly: global hotkeys and the foreground program.
//! Neither needs admin rights, a driver or injection.

use std::sync::mpsc::Sender;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Hotkey {
    ToggleOverlay,
    CycleProfile,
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
    fn GetWindowThreadProcessId(hwnd: isize, pid: *mut u32) -> u32;
    fn FindWindowW(class: *const u16, title: *const u16) -> isize;
    fn ShowWindow(hwnd: isize, cmd: i32) -> i32;
    fn SetForegroundWindow(hwnd: isize) -> i32;
}

#[link(name = "advapi32")]
unsafe extern "system" {
    fn RegCreateKeyExW(key: isize, sub: *const u16, reserved: u32, class: *const u16, options: u32, sam: u32, sec: *const u8, out: *mut isize, disp: *mut u32) -> i32;
    fn RegSetValueExW(key: isize, name: *const u16, reserved: u32, ty: u32, data: *const u8, len: u32) -> i32;
    fn RegDeleteValueW(key: isize, name: *const u16) -> i32;
    fn RegQueryValueExW(key: isize, name: *const u16, reserved: *mut u32, ty: *mut u32, data: *mut u8, len: *mut u32) -> i32;
    fn RegCloseKey(key: isize) -> i32;
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn CreateMutexW(attrs: *const u8, initial_owner: i32, name: *const u16) -> isize;
    fn GetLastError() -> u32;
    fn OpenProcess(access: u32, inherit: i32, pid: u32) -> isize;
    fn QueryFullProcessImageNameW(process: isize, flags: u32, name: *mut u16, size: *mut u32) -> i32;
    fn CloseHandle(h: isize) -> i32;
}

const MOD_ALT: u32 = 1;
const MOD_CONTROL: u32 = 2;
const MOD_NOREPEAT: u32 = 0x4000;
const WM_HOTKEY: u32 = 0x0312;
const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;

/// Ctrl+Alt+O and Ctrl+Alt+P, delivered on `tx`. Returns an error text if another program already owns a key.
pub fn spawn_hotkeys(tx: Sender<Hotkey>, on_press: impl Fn() + Send + 'static) -> Result<(), String> {
    let (ready_tx, ready_rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        // Registration and the message loop must live on the same thread.
        let keys = [(1, 'O', Hotkey::ToggleOverlay), (2, 'P', Hotkey::CycleProfile)];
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

/// File name of the program owning the foreground window, e.g. `game.exe`.
pub fn foreground_exe() -> Option<String> {
    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd == 0 {
            return None;
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, &mut pid);
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if h == 0 {
            return None; // elevated or protected process
        }
        let mut buf = [0u16; 1024];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(h, 0, buf.as_mut_ptr(), &mut len);
        CloseHandle(h);
        if ok == 0 {
            return None;
        }
        let path = String::from_utf16_lossy(&buf[..len as usize]);
        path.rsplit(['\\', '/']).next().map(str::to_string)
    }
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
