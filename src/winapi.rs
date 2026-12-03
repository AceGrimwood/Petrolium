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
}

#[link(name = "kernel32")]
unsafe extern "system" {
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
