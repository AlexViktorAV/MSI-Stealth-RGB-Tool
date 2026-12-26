// The only code that writes to the lights.
// One HID feature report per controller: 0C 00 <count> 00, then {id, R, G, B} per light.
// Nothing is saved in the controller and no effect commands are sent (a malformed effect
// can kill the backlight for good: github.com/Askannz/msi-perkeyrgb/issues/24).
// Protocol: Linux patch "HID: steelseries: Add MSI Raider A18 HX A9WJG RGB support"
// and the notes of github.com/Shadowjump/M-Helper. No code copied.

pub type Rgb = [u8; 3];
const LEN: usize = 525; // report ID 0 + 524 bytes
const KEY_COUNT: usize = 0x66;

#[derive(Clone, Copy, PartialEq)]
pub enum Kind { Keyboard, Bar, Matrix }

fn kind_of(pid: u16) -> Option<Kind> {
    match pid {
        0x1122 | 0x113A => Some(Kind::Keyboard),
        0x1161 | 0x115F => Some(Kind::Bar), // 115F: the Stealth 18 AI Studio's own, zone numbers not confirmed
        0x114B => Some(Kind::Matrix),
        _ => None,
    }
}

#[derive(Default)]
pub struct Frame { pub keys: Vec<(u8, Rgb)>, pub pads: [Rgb; 3], pub logo: Rgb, pub zone: Option<u8> } // zone: light only this one of the bar

/// The id of a key's light (its HID usage code), from the Windows scan code used in the layout.
pub fn usage(code: u32, name: &str) -> Option<u8> {
    const LOW: [u8; 0x59] = [
        0, 0x29, 0x1E, 0x1F, 0x20, 0x21, 0x22, 0x23, 0x24, 0x25, 0x26, 0x27, 0x2D, 0x2E, 0x2A, 0x2B, // 00
        0x14, 0x1A, 0x08, 0x15, 0x17, 0x1C, 0x18, 0x0C, 0x12, 0x13, 0x2F, 0x30, 0x28, 0xE0, 0x04, 0x16, // 10
        0x07, 0x09, 0x0A, 0x0B, 0x0D, 0x0E, 0x0F, 0x33, 0x34, 0x35, 0xE1, 0x31, 0x1D, 0x1B, 0x06, 0x19, // 20
        0x05, 0x11, 0x10, 0x36, 0x37, 0x38, 0xE5, 0x55, 0xE2, 0x2C, 0x39, 0x3A, 0x3B, 0x3C, 0x3D, 0x3E, // 30
        0x3F, 0x40, 0x41, 0x42, 0x43, 0, 0x47, 0x5F, 0x60, 0x61, 0x56, 0x5C, 0x5D, 0x5E, 0x57, 0x59, // 40
        0x5A, 0x5B, 0x62, 0x63, 0, 0, 0x64, 0x44, 0x45, // 50
    ];
    let id = match code {
        0 => match name { "Fn" => 0xF0, "Power" => 0x66, _ => 0 },
        1..=0x58 => LOW[code as usize],
        0x6E => 0xE4, // Copilot: assumed to use the light of the right Ctrl it replaced
        0x11C => 0x58, 0x11D => 0xE4, 0x135 => 0x54, 0x137 => 0x46, 0x138 => 0xE6, 0x145 => 0x53,
        0x147 => 0x4A, 0x148 => 0x52, 0x149 => 0x4B, 0x14B => 0x50, 0x14D => 0x4F, 0x14F => 0x4D,
        0x150 => 0x51, 0x151 => 0x4E, 0x152 => 0x49, 0x153 => 0x4C, 0x15B => 0xE3, 0x15D => 0x65,
        _ => 0,
    };
    (id != 0).then_some(id)
}

/// Key ids of the report the reference projects send; fills the slots the layout leaves free.
const KNOWN: [u8; KEY_COUNT] = [
    0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0a, 0x0b, 0x0c, 0x0d, 0x0e, 0x0f, 0x10, 0x11, 0x12, 0x13,
    0x14, 0x15, 0x16, 0x17, 0x18, 0x19, 0x1a, 0x1b, 0x1c, 0x1d, 0x1e, 0x1f, 0x20, 0x21, 0x22, 0x23,
    0x24, 0x25, 0x26, 0x27, 0x28, 0x29, 0x2a, 0x2b, 0x2c, 0x2d, 0x2e, 0x2f, 0x30, 0x31, 0x33, 0x34,
    0x35, 0x36, 0x37, 0x38, 0x39, 0x3a, 0x3b, 0x3c, 0x3d, 0x3e, 0x3f, 0x40, 0x41, 0x42, 0x43, 0x44,
    0x45, 0x46, 0x47, 0x49, 0x4b, 0x4c, 0x4e, 0x4f, 0x50, 0x51, 0x52, 0x53, 0x54, 0x55, 0x56, 0x57,
    0x58, 0x59, 0x5a, 0x5b, 0x5c, 0x5d, 0x5e, 0x5f, 0x60, 0x61, 0x62, 0x63, 0x64, 0x66, 0xe0, 0xe1,
    0xe2, 0xe3, 0xe4, 0xe5, 0xe6, 0xf0,
];

fn report(kind: Kind, f: &Frame) -> [u8; LEN] {
    let (count, leds): (usize, Vec<(u8, Rgb)>) = match kind {
        Kind::Keyboard => {
            let mut leds: Vec<(u8, Rgb)> = Vec::new();
            let spare = KNOWN.iter().map(|&id| (id, [0; 3]));
            for (id, c) in f.keys.iter().copied().chain(spare) {
                if leds.len() < KEY_COUNT && !leds.iter().any(|l| l.0 == id) { leds.push((id, c)); }
            }
            (KEY_COUNT, leds)
        }
        // Zones 0..5. Taken as 0, 1, 2 = pads and the rest = lid logo (the Raider A18 uses 0, 1, 2 and 5).
        Kind::Bar => (0x06, (0..6u8).map(|i| (i, match f.zone {
            Some(z) => if z == i { [255; 3] } else { [0; 3] },
            None => *f.pads.get(i as usize).unwrap_or(&f.logo),
        })).collect()),
        // 53 LEDs in a row, a third for each pad.
        Kind::Matrix => (0x35, (0..0x35u8).map(|i| (i, f.pads[i as usize * 3 / 0x35])).collect()),
    };
    let mut buf = [0u8; LEN];
    (buf[1], buf[3]) = (0x0C, count as u8);
    // unused slots must not read as light 0
    for slot in buf[5..].chunks_exact_mut(4) { slot[0] = 0xFF; }
    for (slot, (id, c)) in buf[5..].chunks_exact_mut(4).zip(leds) { slot.copy_from_slice(&[id, c[0], c[1], c[2]]); }
    buf
}

// ---- Windows ----

use std::{ptr::{null, null_mut}, sync::{mpsc, Arc, Mutex}, time::{Duration, Instant}};
use windows_sys::Win32::{
    Devices::{DeviceAndDriverInstallation::*, HumanInterfaceDevice::*},
    Foundation::{CloseHandle, GetLastError, GENERIC_READ, GENERIC_WRITE, HANDLE, INVALID_HANDLE_VALUE},
    Storage::FileSystem::{CreateFileW, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING},
};

/// One SteelSeries HID interface found in Windows.
pub struct Found { pub kind: Option<Kind>, pub info: String, pid: u16, path: Vec<u16> }

unsafe fn open(path: &[u16], access: u32) -> Option<HANDLE> {
    let h = CreateFileW(path.as_ptr(), access, FILE_SHARE_READ | FILE_SHARE_WRITE, null(), OPEN_EXISTING, 0, null_mut());
    (h != INVALID_HANDLE_VALUE).then_some(h)
}

/// Lists every SteelSeries interface. Reads descriptions only, nothing is sent.
pub fn scan() -> Vec<Found> {
    let mut found = Vec::new();
    unsafe {
        let mut guid = std::mem::zeroed();
        HidD_GetHidGuid(&mut guid);
        let mut len = 0;
        if CM_Get_Device_Interface_List_SizeW(&mut len, &guid, null(), CM_GET_DEVICE_INTERFACE_LIST_PRESENT) != CR_SUCCESS { return found; }
        let mut list = vec![0u16; len as usize];
        if CM_Get_Device_Interface_ListW(&guid, null(), list.as_mut_ptr(), len, CM_GET_DEVICE_INTERFACE_LIST_PRESENT) != CR_SUCCESS { return found; }
        for part in list.split(|&c| c == 0).filter(|p| !p.is_empty()) {
            let lower = String::from_utf16_lossy(part).to_lowercase();
            if !lower.contains("vid_1038") { continue; }
            let path: Vec<u16> = part.iter().copied().chain([0]).collect();
            let Some(h) = open(&path, 0) else { continue };
            let mut attr: HIDD_ATTRIBUTES = std::mem::zeroed();
            attr.Size = std::mem::size_of::<HIDD_ATTRIBUTES>() as u32;
            let mut caps: HIDP_CAPS = std::mem::zeroed();
            let mut data = std::mem::zeroed();
            if HidD_GetAttributes(h, &mut attr) != 0 && HidD_GetPreparsedData(h, &mut data) != 0 {
                HidP_GetCaps(data, &mut caps);
                HidD_FreePreparsedData(data);
            }
            CloseHandle(h);
            // the other interfaces are media keys and the like, not lights
            if caps.UsagePage >= 0xFF00 {
                let pid = attr.ProductID;
                // only a known controller's own lighting interface is ever written to
                let lighting = lower.contains("&mi_00") && caps.UsagePage >= 0xFF00 && caps.FeatureReportByteLength as usize == LEN;
                let kind = kind_of(pid).filter(|_| lighting);
                let what = match kind { Some(Kind::Keyboard) => "keyboard", Some(Kind::Bar) => "light bar", Some(Kind::Matrix) => "matrix light bar", None => "not used" };
                let info = format!("1038:{pid:04X} page {:04X} feature {}: {what}", caps.UsagePage, caps.FeatureReportByteLength);
                found.push(Found { kind, info, pid, path });
            }
        }
    }
    found
}

/// A running connection. Dropping it stops the sending thread; the lights keep the last colors.
pub struct Link { pub tx: mpsc::Sender<Frame>, pub error: Arc<Mutex<Option<String>>>, thread: std::thread::JoinHandle<()> }

impl Link {
    /// Sends a last frame and waits until it is out.
    pub fn finish(self, last: Frame) { let _ = self.tx.send(last); drop(self.tx); let _ = self.thread.join(); }
}

pub fn start(found: &[Found]) -> Link {
    let devices: Vec<(Kind, u16, Vec<u16>)> = found.iter().filter_map(|f| Some((f.kind?, f.pid, f.path.clone()))).collect();
    let (tx, rx) = mpsc::channel::<Frame>();
    let error = Arc::new(Mutex::new(None));
    let failed = error.clone();
    let thread = std::thread::spawn(move || unsafe {
        let fail = |text: String| if let Ok(mut e) = failed.lock() { *e = Some(text); };
        let mut open_devices = Vec::new();
        for (kind, pid, path) in devices {
            match open(&path, GENERIC_READ | GENERIC_WRITE) {
                Some(h) => open_devices.push((kind, pid, h, [0u8; LEN])),
                None => fail(format!("1038:{pid:04X}: could not open (Windows error {})", GetLastError())),
            }
        }
        let Ok(mut frame) = rx.recv() else { return };
        let mut refreshed = Instant::now();
        loop {
            // the colors are lost in sleep, so they are sent again now and then
            let refresh = refreshed.elapsed() >= Duration::from_secs(2);
            if refresh { refreshed = Instant::now(); }
            // a controller that rejects a report is left alone from then on (no retries, they can hang it)
            open_devices.retain_mut(|(kind, pid, h, last)| {
                if *kind == Kind::Keyboard && frame.zone.is_some() { return true; }
                let next = report(*kind, &frame);
                if !refresh && next == *last { return true; }
                if HidD_SetFeature(*h, next.as_ptr().cast(), LEN as u32) == 0 {
                    fail(format!("1038:{pid:04X}: sending failed (Windows error {})", GetLastError()));
                    CloseHandle(*h);
                    return false;
                }
                *last = next;
                std::thread::sleep(Duration::from_millis(10));
                true
            });
            std::thread::sleep(Duration::from_millis(30)); // caps the rate near 25 per second
            match rx.recv_timeout(Duration::from_secs(2)) {
                Ok(f) => frame = f,
                Err(mpsc::RecvTimeoutError::Timeout) => {}
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
            }
            while let Ok(f) = rx.try_recv() { frame = f; }
        }
        for (_, _, h, _) in open_devices { CloseHandle(h); }
    });
    Link { tx, error, thread }
}
