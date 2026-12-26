// Windows: global key watcher (nothing is stored) and installed keyboard layouts.
use std::{collections::HashSet, ptr::null_mut, sync::{mpsc, Mutex, OnceLock}};
use windows_sys::Win32::{Globalization::*, UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*}};
use windows_sys::Win32::{Foundation::{CloseHandle, INVALID_HANDLE_VALUE}, System::{Diagnostics::ToolHelp::*, Threading::{OpenProcess, TerminateProcess, PROCESS_TERMINATE}}};

static TX: OnceLock<Mutex<(mpsc::Sender<u32>, HashSet<u32>)>> = OnceLock::new();

unsafe extern "system" fn hook(n: i32, w: usize, l: isize) -> isize {
    if n >= 0 {
        let k = &*(l as *const KBDLLHOOKSTRUCT);
        // scan codes above 0xFF are fake (e.g. the extra Ctrl sent with AltGr)
        if k.scanCode <= 0xFF {
            let code = match k.scanCode {
                0 => 0x1000 | k.vkCode,
                0x36 => 0x36,
                s => s | if k.flags & 1 != 0 { 0x100 } else { 0 },
            };
            if let Some(Ok(mut g)) = TX.get().map(|m| m.lock()) {
                if k.flags & 0x80 != 0 { g.1.remove(&code); }
                else if g.1.insert(code) { let _ = g.0.send(code); }
            }
        }
    }
    CallNextHookEx(null_mut(), n, w, l)
}

pub fn watch() -> mpsc::Receiver<u32> {
    let (tx, rx) = mpsc::channel();
    let _ = TX.set(Mutex::new((tx, HashSet::new())));
    std::thread::spawn(|| unsafe {
        SetWindowsHookExW(WH_KEYBOARD_LL, Some(hook), null_mut(), 0);
        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {}
    });
    rx
}

/// (handle, display name) of every layout installed in Windows.
pub fn layouts() -> Vec<(isize, String)> {
    unsafe {
        let mut h = [null_mut(); 32];
        let n = GetKeyboardLayoutList(32, h.as_mut_ptr());
        h[..n.max(0) as usize].iter().map(|&h| {
            let (mut loc, mut name) = ([0u16; 85], [0u16; 128]);
            LCIDToLocaleName(h as u32 & 0xFFFF, loc.as_mut_ptr(), 85, 0);
            let len = GetLocaleInfoEx(loc.as_ptr(), 2, name.as_mut_ptr(), 128);
            let name = String::from_utf16_lossy(&name[..(len - 1).max(0) as usize]);
            (h as isize, format!("{name} [{:08X}]", h as u32))
        }).collect()
    }
}

/// The legend printed on a scan code in a given layout.
pub fn legend(layout: isize, scan: u32) -> Option<String> {
    unsafe {
        let vk = MapVirtualKeyExW(scan, 3, layout as _);
        let (state, mut buf) = ([0u8; 256], [0u16; 8]);
        // flag 4: do not disturb the keyboard state (dead keys)
        let n = ToUnicodeEx(vk, scan, state.as_ptr(), buf.as_mut_ptr(), 8, 4, layout as _);
        (n != 0 && buf[0] > 32).then(|| String::from_utf16_lossy(&buf[..1]).to_uppercase())
    }
}

/// Process ids of the SteelSeries programs that would override the lights.
pub fn steelseries() -> Vec<u32> { processes(|n| ["steelseriesgg.exe", "steelseriesggclient.exe", "steelseriesengine.exe", "steelseriesprism.exe"].contains(&n)) }

/// Other processes that are this tool by name: "msi_rgb_tool.exe", "MSI Stealth RGB Tool (1).exe" and the like.
pub fn named_copies() -> Vec<u32> {
    let own = std::env::current_exe().ok().and_then(|p| Some(p.file_name()?.to_string_lossy().to_lowercase()));
    processes(|n| {
        let plain: String = n.chars().filter(char::is_ascii_alphanumeric).collect();
        own.as_deref() == Some(n) || (n.ends_with(".exe") && (plain.contains("msirgbtool") || plain.contains("msistealthrgbtool")))
    })
}

/// Starts another copy of this exe.
pub fn launch(args: &[&str]) -> bool { std::env::current_exe().and_then(|exe| std::process::Command::new(exe).args(args).spawn()).is_ok() }

/// Restores this process's window with that title and puts it in front.
pub fn focus(title: &str) {
    let title: Vec<u16> = title.encode_utf16().chain([0]).collect();
    let mut w = null_mut();
    loop {
        unsafe {
            w = FindWindowExW(null_mut(), w, std::ptr::null(), title.as_ptr());
            if w.is_null() { return; }
            let mut id = 0;
            GetWindowThreadProcessId(w, &mut id);
            if id == std::process::id() { ShowWindow(w, SW_RESTORE); SetForegroundWindow(w); return; }
        }
    }
}

/// Whether this process's window with that title is minimized.
pub fn minimized(title: &str) -> bool {
    let title: Vec<u16> = title.encode_utf16().chain([0]).collect();
    let mut w = null_mut();
    loop {
        unsafe {
            w = FindWindowExW(null_mut(), w, std::ptr::null(), title.as_ptr());
            if w.is_null() { return false; }
            let mut id = 0;
            GetWindowThreadProcessId(w, &mut id);
            if id == std::process::id() { return IsIconic(w) != 0; }
        }
    }
}

fn processes(wanted: impl Fn(&str) -> bool) -> Vec<u32> {
    let mut ids = Vec::new();
    unsafe {
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snapshot == INVALID_HANDLE_VALUE { return ids; }
        let mut p: PROCESSENTRY32W = std::mem::zeroed();
        p.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
        let mut more = Process32FirstW(snapshot, &mut p);
        while more != 0 {
            let len = p.szExeFile.iter().position(|&c| c == 0).unwrap_or(p.szExeFile.len());
            if p.th32ProcessID != std::process::id() && wanted(&String::from_utf16_lossy(&p.szExeFile[..len]).to_lowercase()) { ids.push(p.th32ProcessID); }
            more = Process32NextW(snapshot, &mut p);
        }
        CloseHandle(snapshot);
    }
    ids
}

/// Ends those processes. False if Windows refused for any of them.
pub fn kill(ids: &[u32]) -> bool {
    ids.iter().fold(true, |all, &id| unsafe {
        let h = OpenProcess(PROCESS_TERMINATE, 0, id);
        if h.is_null() { return false; }
        let ok = TerminateProcess(h, 0) != 0;
        CloseHandle(h);
        all && ok
    })
}

/// "Start with Windows": a per-user Run entry, no admin rights needed.
const RUN: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
fn reg(args: &[&str]) -> bool {
    use std::os::windows::process::CommandExt;
    std::process::Command::new("reg").args(args).creation_flags(0x0800_0000 /* no console window */).status().is_ok_and(|s| s.success())
}
pub fn startup() -> bool { reg(&["query", RUN, "/v", "MSI_RGB_Tool"]) }
pub fn set_startup(on: bool) -> bool {
    if !on { return reg(&["delete", RUN, "/v", "MSI_RGB_Tool", "/f"]); }
    let Ok(exe) = std::env::current_exe() else { return false };
    let command = format!("\"{}\" --background", exe.display());
    reg(&["add", RUN, "/v", "MSI_RGB_Tool", "/t", "REG_SZ", "/d", &command, "/f"])
}
