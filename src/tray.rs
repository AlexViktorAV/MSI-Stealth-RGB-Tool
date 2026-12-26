// One copy at a time, and the tray icon.
// Every copy has a hidden window of this class, its title says whether the lights are on.
use crate::win;
use std::{ptr::{null, null_mut}, sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering::SeqCst}};
use windows_sys::Win32::{Foundation::*, System::{LibraryLoader::GetModuleHandleW, Threading::*}, UI::{Shell::*, WindowsAndMessaging::*}};

const CLASS: &str = "MsiStealthRgbTool";
const CLICK: u32 = WM_APP + 1;
static WINDOW: AtomicUsize = AtomicUsize::new(0);
static WINDOWED: AtomicBool = AtomicBool::new(false);
static SHOWN: AtomicBool = AtomicBool::new(false);
static TASKBAR: AtomicU32 = AtomicU32::new(0);

fn wide(s: &str) -> Vec<u16> { s.encode_utf16().chain([0]).collect() }
pub struct Closed { pub any: bool, pub stuck: bool }
pub static QUIT: AtomicBool = AtomicBool::new(false);
pub static STARTUP_CHANGED: AtomicBool = AtomicBool::new(false);
pub static SOUND: AtomicBool = AtomicBool::new(false); // what the menu shows, kept current by the app
pub static SOUND_TOGGLE: AtomicBool = AtomicBool::new(false); // asked for in the menu, done by the app

unsafe fn started(h: HANDLE) -> u64 {
    let mut t: [FILETIME; 4] = std::mem::zeroed();
    let [a, b, c, d] = &mut t;
    if GetProcessTimes(h, a, b, c, d) == 0 { return 0; }
    (t[0].dwHighDateTime as u64) << 32 | t[0].dwLowDateTime as u64
}

/// Closes the other copies: the older ones, or all of them. Older builds and renamed exes are found by name.
pub fn close_copies(all: bool) -> Closed {
    let mut result = Closed { any: false, stuck: false };
    unsafe {
        let class = wide(CLASS);
        let mut copies: Vec<(u32, HWND)> = Vec::new();
        let mut w = null_mut();
        loop {
            w = FindWindowExW(null_mut(), w, class.as_ptr(), null());
            if w.is_null() { break; }
            let mut id = 0;
            GetWindowThreadProcessId(w, &mut id);
            copies.push((id, w));
        }
        for id in win::named_copies() { if !copies.iter().any(|c| c.0 == id) { copies.push((id, null_mut())); } }
        let mine = started(GetCurrentProcess());
        for (id, window) in copies {
            if id == std::process::id() { continue; }
            let h = OpenProcess(PROCESS_TERMINATE | PROCESS_SYNCHRONIZE | PROCESS_QUERY_LIMITED_INFORMATION, 0, id);
            if h.is_null() { result.stuck |= GetLastError() == ERROR_ACCESS_DENIED; continue; }
            if all || started(h) <= mine {
                result.any = true;
                // ask first, so its tray icon goes away too
                if !window.is_null() { PostMessageW(window, WM_CLOSE, 0, 0); WaitForSingleObject(h, 800); }
                if WaitForSingleObject(h, 0) != WAIT_OBJECT_0 {
                    TerminateProcess(h, 0);
                    result.stuck |= WaitForSingleObject(h, 2000) != WAIT_OBJECT_0;
                }
            }
            CloseHandle(h);
        }
    }
    result
}

unsafe fn icon_data(window: HWND) -> NOTIFYICONDATAW {
    let mut d: NOTIFYICONDATAW = std::mem::zeroed();
    d.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
    (d.hWnd, d.uID, d.uCallbackMessage) = (window, 1, CLICK);
    d
}

unsafe fn show(window: HWND) {
    if SHOWN.load(SeqCst) { return; }
    let mut d = icon_data(window);
    d.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
    // resource 1 is the .ico the exe was built with
    let own = LoadImageW(GetModuleHandleW(null()), 1 as *const u16, IMAGE_ICON, GetSystemMetrics(SM_CXSMICON), GetSystemMetrics(SM_CYSMICON), 0);
    d.hIcon = if own.is_null() { LoadIconW(null_mut(), IDI_APPLICATION) } else { own as HICON };
    for (to, from) in d.szTip.iter_mut().zip(wide("MSI Stealth RGB Tool")) { *to = from; }
    SHOWN.store(Shell_NotifyIconW(NIM_ADD, &d) != 0, SeqCst);
}

unsafe fn quit(window: HWND) -> ! {
    if SHOWN.load(SeqCst) { Shell_NotifyIconW(NIM_DELETE, &icon_data(window)); }
    std::process::exit(0)
}

unsafe fn menu(window: HWND) {
    let menu = CreatePopupMenu();
    let startup = win::startup();
    AppendMenuW(menu, MF_STRING, 1, wide("Open").as_ptr());
    AppendMenuW(menu, MF_STRING | if SOUND.load(SeqCst) { MF_CHECKED } else { 0 }, 4, wide("Sound").as_ptr());
    AppendMenuW(menu, MF_STRING | if startup { MF_CHECKED } else { 0 }, 2, wide("Start with Windows").as_ptr());
    AppendMenuW(menu, MF_SEPARATOR, 0, null());
    AppendMenuW(menu, MF_STRING, 3, wide("Close").as_ptr());
    let mut p: POINT = std::mem::zeroed();
    GetCursorPos(&mut p);
    SetForegroundWindow(window);
    let choice = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_RIGHTBUTTON, p.x, p.y, 0, window, null());
    DestroyMenu(menu);
    match choice {
        1 => open(),
        2 => { win::set_startup(!startup); STARTUP_CHANGED.store(true, SeqCst); }
        3 => { close_copies(true); QUIT.store(true, SeqCst); }
        4 => SOUND_TOGGLE.store(true, SeqCst),
        _ => {}
    }
}

/// Brings up the window. From the tray copy that is a new one, which closes this copy.
fn open() { if WINDOWED.load(SeqCst) { win::focus(crate::TITLE) } else { win::launch(&["--show"]); } }

/// Takes the icon away before the program ends some other way.
pub fn remove() { if SHOWN.swap(false, SeqCst) { unsafe { Shell_NotifyIconW(NIM_DELETE, &icon_data(WINDOW.load(SeqCst) as HWND)); } } }

/// Removes the icon and ends the program.
pub fn exit() -> ! { unsafe { quit(WINDOW.load(SeqCst) as HWND) } }

unsafe extern "system" fn proc(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match message {
        CLICK => match l as u32 { WM_RBUTTONUP => menu(window), WM_LBUTTONDBLCLK => open(), _ => {} },
        WM_CLOSE => quit(window),
        WM_TIMER => show(window), // the taskbar may not be ready right after sign-in
        m if m == TASKBAR.load(SeqCst) => { SHOWN.store(false, SeqCst); show(window); } // Explorer restarted
        _ => return DefWindowProcW(window, message, w, l),
    }
    0
}

pub fn start(windowed: bool) {
    WINDOWED.store(windowed, SeqCst);
    std::thread::spawn(|| unsafe {
        let class = wide(CLASS);
        let mut wc: WNDCLASSW = std::mem::zeroed();
        wc.lpfnWndProc = Some(proc);
        (wc.hInstance, wc.lpszClassName) = (GetModuleHandleW(null()), class.as_ptr());
        RegisterClassW(&wc);
        TASKBAR.store(RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()), SeqCst);
        let window = CreateWindowExW(0, class.as_ptr(), null(), 0, 0, 0, 0, 0, null_mut(), null_mut(), wc.hInstance, null());
        WINDOW.store(window as usize, SeqCst);
        show(window);
        SetTimer(window, 1, 2000, None);
        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 { DispatchMessageW(&msg); }
    });
}

