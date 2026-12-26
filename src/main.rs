// The laptop's lights are only written to when "Lights" is switched on in the window.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod lights;
mod tray;
mod looks;
mod sound;
mod win;
use eframe::egui::{self, ecolor::Hsva, Color32, Pos2, Rect, Sense, Stroke, Vec2};
use serde::{Deserialize, Serialize};

type Rgb = [u8; 3];
const W: f32 = 19.0;
const H: f32 = 8.0;
const CANVAS_H: f32 = 9.6; // drawing area, the gradient still uses H
const GRID: f32 = 0.25; // step in key units when several keys are moved
fn snap(v: f32) -> f32 { (v / GRID).round() * GRID }

#[derive(Serialize, Deserialize, Clone)]
struct Key { code: u32, name: String, x: f32, y: f32, w: f32, h: f32, paint: Option<Rgb>, breathe: bool, locked: bool }

#[derive(Serialize, Deserialize, PartialEq, Clone, Copy)]
enum Anim { None, #[serde(alias = "Horizontal", alias = "Vertical")] Breathe, Droplets, Plasma, Fire, Rain, Stars, Scanner, Thunder, Solar, Flare, Ether }
#[derive(Serialize, Deserialize, PartialEq, Clone, Copy)]
enum Press { Off, OnlyKey, Glow, Ripple, Cross, Row, Column }
impl Press {
    /// The effects that travel away from the pressed key.
    fn waves(self) -> bool { matches!(self, Press::Ripple | Press::Cross | Press::Row | Press::Column) }
}
/// One pad or the lid logo. Unless `own` is set, it follows the keyboard.
#[derive(Serialize, Deserialize, Clone, Copy)]
#[serde(default)]
struct Zone { own: bool, color: Rgb, anim: ZoneAnim, speed: f32, press: Press, sleep: bool }
impl Default for Zone {
    fn default() -> Self { Zone { own: false, color: [255, 0, 60], anim: ZoneAnim::Static, speed: 0.3, press: Press::Off, sleep: false } }
}
#[derive(Serialize, Deserialize, PartialEq, Clone, Copy)]
enum ZoneAnim { Static, Breathe, Cycle }
/// Which of Pad L, Pad M, Pad R, Logo a code stands for.
fn zone(code: u32) -> Option<usize> { (0x2000..0x2004).contains(&code).then(|| (code - 0x2000) as usize) }

#[derive(Serialize, Deserialize, PartialEq, Clone, Copy)]
enum Mode { #[serde(alias = "White")] Custom, Lol, Cs2 }
/// Default binds as scan codes, i.e. key positions, so they also fit QWERTZ.
fn game_keys(cs: bool) -> Vec<(u32, Rgb)> {
    let groups: &[(&[u32], Rgb)] = if cs {
        &[(&[0x11, 0x1E, 0x1F, 0x20], [255, 40, 0]), (&[0x39, 0x1D, 0x2A], [255, 180, 0]), // move, jump, crouch, walk
          (&[2, 3, 4, 5, 6], [0, 255, 60]), (&[7, 8, 9, 10, 11], [0, 120, 40]), // weapons, grenades
          (&[0x10, 0x12, 0x13, 0x21, 0x22], [0, 180, 255]), // Q E R F G
          (&[0x14, 0x2C, 0x2D, 0x2E, 0x2F], [160, 60, 255]), (&[0x01, 0x0F, 0x15, 0x16, 0x30], [255, 255, 255])] // T Z X C V; Esc Tab Y U B
    } else {
        &[(&[0x10, 0x11, 0x12, 0x13], [0, 180, 255]), (&[0x20, 0x21], [255, 200, 0]), // QWER, summoners
          (&[2, 3, 4, 5, 6, 7, 8], [0, 255, 60]), (&[0x1E, 0x1F, 0x23], [255, 90, 0]), // items, attack move / stop / hold
          (&[0x22, 0x2F], [255, 0, 0]), (&[0x1D, 0x2A, 0x38], [160, 60, 255]), // pings, modifiers
          (&[0x01, 0x0F, 0x15, 0x19, 0x1C, 0x30, 0x39], [255, 255, 255])] // Esc Tab Y P Enter B Space
    };
    groups.iter().flat_map(|&(keys, color)| keys.iter().map(move |&k| (k, color))).collect()
}

#[derive(PartialEq, Clone, Copy)]
enum Output { Idle, Off, Red, Green, Blue, Preview, Zone }
#[derive(PartialEq, Clone, Copy)]
enum Tool { Paint, Erase, Press, Layout }

#[derive(Serialize, Deserialize)]
#[serde(default)]
struct Cfg {
    #[serde(default)] version: u32, // older files get the current German layout once
    keys: Vec<Key>, legend: isize, // 0 = QWERTY, 1 = QWERTZ, else a Windows layout handle
    iso: bool, count: usize, x99: bool, blend: f32, offset: f32, spread: f32, heading: u8, wave: bool, drift: f32, desat: f32, storm: f32,
    numpad_own: bool, numpad: Rgb,
    anim: Anim, dir: u8, split: bool, split_at: f32, anim_speed: f32, linear: bool, anim_painted: bool, press: Press, fx: Rgb,
    ripple_reach: f32, sleep: bool, strokes: u32, fade_in: f32, hold: f32, fade_out: f32,
    zones: [Zone; 4],
    rest_logo: Rgb, rest_pads: Rgb, // shown when the lights are off
    sound: bool, sound_keys: bool, sound_fx: bool, sound_ambient: bool, volume: f32, vol_keys: f32, vol_fx: f32, vol_ambient: f32, thunder_spread: f32,
    mode: Mode, games: [Vec<(u32, Rgb)>; 2],
    // per game: the offered colors, those that breathe, and "everything breathes"
    swatches: [Vec<Rgb>; 2], pulse: [Vec<Rgb>; 2], pulse_all: [bool; 2],
}
impl Default for Cfg {
    fn default() -> Self {
        Cfg { version: 6, keys: layout(true), legend: 1, iso: true, count: 6, x99: false, blend: 1.0, offset: 0.0, spread: 1.0, heading: 0, wave: true, drift: 0.25, desat: 0.0, storm: 4.0,
            numpad_own: false, numpad: [0, 220, 220],
            anim: Anim::None, dir: 0, split: false, split_at: 0.5, anim_speed: 0.5, linear: false, anim_painted: false, press: Press::Off, fx: [255; 3],
            ripple_reach: 15.0, sleep: false, strokes: 1, fade_in: 0.5, hold: 5.0, fade_out: 2.0, zones: [Zone::default(); 4], rest_logo: [255, 0, 0], rest_pads: [0, 128, 255],
            sound: false, sound_keys: true, sound_fx: true, sound_ambient: false, volume: 0.3, vol_keys: 1.0, vol_fx: 1.0, vol_ambient: 1.0, thunder_spread: 3.0,
            mode: Mode::Custom, games: [game_keys(false), game_keys(true)], swatches: Default::default(), pulse: Default::default(), pulse_all: [false; 2] }
    }
}

impl Cfg {
    /// Switches to a preset shape and keeps what was painted on each key.
    fn use_layout(&mut self, de: bool) {
        let mut new = layout(de);
        for k in &mut new { if let Some(o) = self.keys.iter().find(|o| o.code == k.code && k.code != 0) { k.paint = o.paint; k.breathe = o.breathe; k.locked = o.locked; } }
        self.keys = new; self.iso = de; if de { self.legend = 1; }
    }
}

/// Approximate full-size layout: "name@scancode[:width]", "|" starts the numpad. de = German Stealth 18.
fn layout(de: bool) -> Vec<Key> {
    let pick = |a: &'static str, b: &'static str| if de { a } else { b };
    let rows = [
        format!("Esc@1 F1@3B F2@3C F3@3D F4@3E F5@3F F6@40 F7@41 F8@42 F9@43 F10@44 F11@57 F12@58 {}", pick("Rollen@46 Einfg@152 Entf@153 | Druck@137 Bild⬆@149 Bild⬇@151 Power@0", "PrtSc@137 Del@153 | Home@147 End@14F PgUp@149 PgDn@151")),
        format!("{} 1@2 2@3 3@4 4@5 5@6 6@7 7@8 8@9 9@A 0@B -@C =@D {} | Num@145 /@135 *@37 -@4A", pick("^@29:0.5", "`@29"), pick("Backspace@E:1.5", "Backspace@E:2")),
        format!("{} Q@10 W@11 E@12 R@13 T@14 Y@15 U@16 I@17 O@18 P@19 [@1A ]@1B {} | 7@47 8@48 9@49 +@4E", pick("Tab@F:1.25", "Tab@F:1.5"), pick("#@2B:1.25", "\\@2B:1.5")),
        format!("{} A@1E S@1F D@20 F@21 G@22 H@23 J@24 K@25 L@26 ;@27 '@28 {} | 4@4B 5@4C 6@4D", pick("Caps@3A:1.5", "Caps@3A:1.75"), pick("Enter@1C:2", "Enter@1C:2.25")),
        format!("{} Z@2C X@2D C@2E V@2F B@30 N@31 M@32 ,@33 .@34 /@35 {} Up@148 | 1@4F 2@50 3@51 Enter@11C", pick("Shift@2A:2", "Shift@2A:2.25"), pick("Shift@36:1.5", "Shift@36:1.75")),
        format!("{} {}", pick("Strg@1D:2 Win@15B Alt@38 Space@39:5.3 AltGr@138:0.8 <@56:0.8 Copilot@6E:0.8 Fn@0:0.8 Lt@14B Dn@150 Rt@14D", "Ctrl@1D:1.25 Fn@0 Win@15B Alt@38 Space@39:5.75 AltGr@138 Ctrl@11D Lt@14B Dn@150 Rt@14D"), pick("0@52 .@53", "| 0@52:2 .@53")),
    ];
    let right = if de { 14.5 } else { 15.0 }; // where the numpad block starts
    let mut keys = Vec::new();
    let mut add = |code, name: &str, x, y, w, h| keys.push(Key { code, name: name.into(), x, y, w, h, paint: None, breathe: false, locked: false });
    for (row, line) in rows.iter().enumerate() {
        let (mut x, mut numpad) = (0.0, false);
        let (y, h) = if row == 0 { (0.0, 0.5) } else { (row as f32 - 0.5, 1.0) };
        for item in line.split_whitespace() {
            if item == "|" { x = right; numpad = true; continue; }
            let (name, rest) = item.rsplit_once('@').unwrap();
            let (code, w) = rest.split_once(':').unwrap_or((rest, "1"));
            let mut w: f32 = w.parse().unwrap();
            let code = u32::from_str_radix(code, 16).unwrap();
            if de && !numpad && row == 0 { w = right / 16.0; } // Esc to Entf share the width evenly
            if de && !numpad && row == 1 { w *= right / 14.0; } // ^ to Backspace add up to 14
            // German numpad + and Enter are two rows tall
            let h = if de && (code == 0x4E || code == 0x11C) { 2.0 } else { h };
            add(code, name, x, y, w, h);
            x += w;
        }
    }
    for (i, n) in ["Pad L", "Pad M", "Pad R"].iter().enumerate() { add(0x2000 + i as u32, n, i as f32 * (right + 4.0) / 3.0, 5.75, (right + 4.0) / 3.0, if de { 0.5 } else { 1.0 }); }
    let (y, w, h) = if de { (6.5, 2.5, 3.0) } else { (6.75, 2.0, 1.0) };
    add(0x2003, "Logo", (right + 4.0 - w) / 2.0, y, w, h);
    keys
}

/// Writes the layout, marked against its preset, next to the program and opens it.
fn export(c: &Cfg) -> Result<String, String> {
    let mut base = layout(c.iso);
    let mut out = format!("preset {}\ncode name x y w h\n", if c.iso { "DE" } else { "US" });
    for k in &c.keys {
        let mark = match base.iter().position(|b| b.code == k.code && b.name == k.name) {
            Some(i) => { let b = base.remove(i); if (b.x - k.x).abs() + (b.y - k.y).abs() + (b.w - k.w).abs() + (b.h - k.h).abs() > 0.01 { "CHANGED" } else { "" } }
            None => "NEW",
        };
        out += &format!("{:X} {} {:.2} {:.2} {:.2} {:.2} {mark}\n", k.code, k.name, k.x, k.y, k.w, k.h);
    }
    for b in base { out += &format!("{:X} {} REMOVED\n", b.code, b.name); }
    let path = std::env::current_exe().map_err(|e| e.to_string())?.with_file_name("layout_changes.txt");
    std::fs::write(&path, out).map_err(|e| e.to_string())?;
    let _ = std::process::Command::new("notepad").arg(&path).spawn();
    Ok(path.display().to_string())
}

/// Edges of a key under the pointer: 1 left, 2 right, 4 top, 8 bottom.
fn edges(r: Rect, p: Pos2, u: f32) -> u8 {
    if !r.expand(4.0).contains(p) { return 0; }
    let (mx, my) = ((u * 0.2).min(r.width() / 4.0), (u * 0.2).min(r.height() / 4.0));
    (p.x < r.left() + mx) as u8 | ((p.x > r.right() - mx) as u8) << 1 | ((p.y < r.top() + my) as u8) << 2 | ((p.y > r.bottom() - my) as u8) << 3
}
fn nearest(list: &[f32], v: f32) -> f32 { list.iter().copied().min_by(|a, b| (a - v).abs().total_cmp(&(b - v).abs())).unwrap_or(v) }

fn label(legend: isize, k: &Key) -> String {
    let tables: [(u32, &str, &str); 4] = [(0x02, "1234567890-=", "1234567890ß´"), (0x10, "QWERTYUIOP[]", "QWERTZUIOPÜ+"),
        (0x1E, "ASDFGHJKL;'`", "ASDFGHJKLÖÄ^"), (0x2B, "\\ZXCVBNM,./", "#YXCVBNM,.-")];
    let printable = tables.iter().any(|t| k.code >= t.0 && k.code < t.0 + t.1.chars().count() as u32) || k.code == 0x56;
    if !printable { return k.name.clone(); }
    if legend > 1 { return win::legend(legend, k.code).unwrap_or(k.name.clone()); }
    if k.code == 0x56 { return "<".into(); }
    for (start, us, de) in tables {
        if let Some(c) = k.code.checked_sub(start).and_then(|i| if legend == 1 { de } else { us }.chars().nth(i as usize)) { return c.into(); }
    }
    k.name.clone()
}

fn mix(a: Rgb, b: Rgb, f: f32) -> Rgb {
    std::array::from_fn(|i| (a[i] as f32 + (b[i] as f32 - a[i] as f32) * f.clamp(0.0, 1.0)) as u8)
}
/// Hue, saturation and value as 0..1, straight on the bytes sent to the lights.
fn hsv(h: f32, s: f32, v: f32) -> Rgb {
    [5.0, 3.0, 1.0].map(|n: f32| { let k = (n + h.rem_euclid(1.0) * 6.0) % 6.0; ((v - v * s * k.min(4.0 - k).clamp(0.0, 1.0)) * 255.0).round() as u8 })
}
/// The hue at pos, where 1 is one pass through n evenly spaced colors.
/// blend is the share of each color's band that ramps linearly into the next: 0 hard, 1 all the way.
fn palette(n: usize, blend: f32, pos: f32) -> f32 {
    let n = n.clamp(1, 6);
    let x = pos.rem_euclid(1.0) * n as f32;
    let i = (x as usize).min(n - 1);
    let f = if blend <= 0.0 || n == 1 { 0.0 } else { ((x - i as f32 - 1.0 + blend) / blend).clamp(0.0, 1.0) };
    (i as f32 + f) / n as f32
}
fn swatch(ui: &mut egui::Ui, c: Rgb, on: bool) -> egui::Response {
    let (area, resp) = ui.allocate_exact_size(Vec2::splat(28.0), Sense::click());
    ui.painter().rect_filled(area.shrink(3.0), 4.0, Color32::from_rgb(c[0], c[1], c[2]));
    let (width, color) = if on { (3.0_f32, Color32::WHITE) } else { (1.0_f32, Color32::GRAY) };
    ui.painter().rect_stroke(area.shrink(if on { 1.5 } else { 3.0 }), 4.0, Stroke::new(width, color));
    resp
}
fn center(k: &Key) -> Pos2 { Pos2::new(k.x + k.w / 2.0, k.y + k.h / 2.0) }
fn file() -> std::path::PathBuf { std::path::PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default()).join("msi_rgb_tool.json") }

fn state_file() -> std::path::PathBuf { file().with_file_name("msi_rgb_tool.state") }
/// The last On / Off choice, so a restart keeps it.
fn saved_state() -> Option<Output> {
    match std::fs::read_to_string(state_file()).ok()?.as_str() { "on" => Some(Output::Preview), "off" => Some(Output::Off), _ => None }
}

/// Keeps the tray's sound choice for the next start, without saving other unsaved changes.
fn save_sound(c: &Cfg) -> std::io::Result<()> {
    let saved = std::fs::read_to_string(file()).ok().and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok()).filter(|v| v.is_object());
    let mut v = match saved { Some(v) => v, None => serde_json::to_value(c)? };
    v["sound"] = c.sound.into();
    std::fs::write(file(), v.to_string())
}

/// Exists while "Start minimized" is on.
fn minimized_file() -> std::path::PathBuf { file().with_file_name("msi_rgb_tool.minimized") }

fn logo_file() -> std::path::PathBuf { file().with_file_name("msi_rgb_tool_logo.svg") }

/// The built-in lid logo. An SVG dropped onto the window replaces it.
const LOGO: &[u8] = include_bytes!(env!("MSI_LOGO"));
include!(concat!(env!("OUT_DIR"), "/icon.rs"));
const TITLE: &str = "MSI RGB Tool";

/// The .ico the exe was built with, for the title bar and taskbar.
fn window_icon() -> Option<egui::IconData> {
    let data = WINDOW_ICON?;
    if data.starts_with(b"\x89PNG") { return eframe::icon_data::from_png_bytes(data).ok(); }
    // else a 32-bit bitmap: 40 byte header, then BGRA rows from the bottom up
    let int = |at: usize| Some(u32::from_le_bytes(data.get(at..at + 4)?.try_into().ok()?));
    if int(0)? != 40 || *data.get(14)? != 32 { return None; }
    let (width, height) = (int(4)?, int(8)? / 2);
    if width == 0 || width > 256 || height > 256 { return None; }
    let pixels = data.get(40..40 + (width * height * 4) as usize)?;
    let rgba = pixels.chunks(width as usize * 4).rev().flat_map(|row| row.chunks(4).flat_map(|p| [p[2], p[1], p[0], p[3]])).collect();
    Some(egui::IconData { rgba, width, height })
}

/// Saves the settings and leaves a windowless copy with the tray icon. That copy closes this one.
fn to_tray(cfg: &str) -> bool { std::fs::write(file(), cfg).is_ok() && win::launch(&["--background"]) }

/// Settings and "lights on", for the thread that watches for minimizing (a minimized window is not updated).
type Shared = std::sync::Arc<std::sync::Mutex<String>>;

struct Logo { tree: resvg::usvg::Tree, tex: Option<egui::TextureHandle> }

impl Logo {
    fn parse(data: &[u8]) -> Result<Logo, String> {
        let tree = resvg::usvg::Tree::from_data(data, &Default::default()).map_err(|e| e.to_string())?;
        Ok(Logo { tree, tex: None })
    }

    /// A white mask of the given pixel height, so the light color can tint it.
    fn mask(&mut self, ctx: &egui::Context, height: u32) -> Option<egui::TextureHandle> {
        use resvg::tiny_skia;
        // the window redraws on every resize step: render the SVG again only when the size doubles or halves
        let height = height.next_power_of_two().clamp(128, 1024);
        if self.tex.as_ref().map(|t| t.size()[1] as u32) != Some(height) {
            let size = self.tree.size();
            let s = height as f32 / size.height();
            let w = ((size.width() * s).round() as u32).clamp(1, 4096);
            let mut map = tiny_skia::Pixmap::new(w, height)?;
            resvg::render(&self.tree, tiny_skia::Transform::from_scale(s, s), &mut map.as_mut());
            let mask: Vec<u8> = map.data().chunks(4).flat_map(|p| [p[3]; 4]).collect();
            let image = egui::ColorImage::from_rgba_premultiplied([w as usize, height as usize], &mask);
            self.tex = Some(ctx.load_texture("logo", image, egui::TextureOptions::LINEAR));
        }
        self.tex.clone()
    }
}

struct App {
    player: sound::Player, burst: (f64, f32), next_burst: f64, saved_state: Output,
    shared: Shared,
    autostart: bool, start_min: bool,
    tab: usize,
    logo: Option<Logo>,
    found: Vec<lights::Found>, link: Option<lights::Link>, output: Output, zone: u8, light_msg: String, // never saved: off at every start
    steelseries: Vec<u32>, next_check: f64, kill_failed: bool,
    c: Cfg, tool: Tool, color: Rgb, brush: Rgb, paint_breathes: bool,
    rx: std::sync::mpsc::Receiver<u32>, installed: Vec<(isize, String)>,
    pressed: std::collections::HashMap<u32, f64>, ripples: Vec<(Pos2, f64, bool)>,
    last: f64, awake: f64, count: u32, next_drop: f64, seed: u32,
    sel: Vec<usize>, marquee: Option<Pos2>, grab: Option<(u8, Vec<[f32; 4]>)>, sizes: (Vec<f32>, Vec<f32>), unmapped: Option<u32>, rebind: bool, status: String,
    undo: Vec<String>, redo: Vec<String>, now: String, step: i8, before: Option<Vec<Key>>,
}

impl App {
    /// The selected key, if exactly one is selected.
    fn single(&self) -> Option<usize> { match self.sel[..] { [i] => Some(i), _ => None } }

    fn new() -> Self {
        let raw = std::fs::read_to_string(file()).unwrap_or_default();
        let mut c: Cfg = serde_json::from_str(&raw).unwrap_or_default();
        if c.version < 3 {
            let _ = std::fs::copy(file(), file().with_extension(format!("v{}.json.bak", c.version)));
            if c.version < 2 { c.use_layout(true); }
            else if c.iso {
                let new = layout(true);
                if let (Some(k), Some(n)) = (c.keys.iter_mut().find(|k| k.code == 0x2003), new.iter().find(|k| k.code == 0x2003)) { (k.x, k.y, k.w, k.h) = (n.x, n.y, n.w, n.h); }
            }
            c.version = 3;
        }
        if c.version < 4 {
            let _ = std::fs::copy(file(), file().with_extension("v3.json.bak"));
            // the two German top row keys are Page Up / Down, Pos1 / Ende only with Fn; colors are kept
            if c.iso {
                for k in &mut c.keys {
                    if k.code == 0x147 && k.name == "Pos1" { (k.code, k.name) = (0x149, "Bild⬆".into()); }
                    if k.code == 0x14F && k.name == "Ende" { (k.code, k.name) = (0x151, "Bild⬇".into()); }
                }
            }
            c.version = 4;
        }
        if c.version < 5 {
            let _ = std::fs::copy(file(), file().with_extension("v4.json.bak"));
            let old: serde_json::Value = serde_json::from_str(&raw).unwrap_or_default();
            if old["mode"] == "White" { (c.desat, c.anim) = (1.0, Anim::None); }
            // "one color per row" is now 6 hard colors, top to bottom
            if old["gradient"] == false {
                (c.blend, c.heading, c.spread, c.wave) = (0.0, 2, 1.0, false);
            } else { c.wave = c.drift > 0.0; }
            if c.drift <= 0.0 { c.drift = 0.25; }
            c.spread = c.spread.clamp(0.1, 3.0);
            for k in &mut c.keys { k.locked = false; }
            c.version = 5;
        }
        if c.version < 6 {
            let old: serde_json::Value = serde_json::from_str(&raw).unwrap_or_default();
            if old["smooth"] == false { c.blend = 0.0; }
            if old["gradient"] != false { if let Some(a) = old["angle"].as_f64() { c.heading = (a / 45.0).round() as u8; } }
            c.version = 6;
        }
        tray::SOUND.store(c.sound, std::sync::atomic::Ordering::SeqCst);
        let logo = std::fs::read(logo_file()).ok().and_then(|d| Logo::parse(&d).ok()).or_else(|| Logo::parse(LOGO).ok());
        App { player: sound::Player::new(), burst: (-1e9, 7.0), next_burst: 0.0, saved_state: Output::Idle, shared: Default::default(), autostart: { let on = win::startup(); if on { win::set_startup(true); } on }, tab: 0, start_min: minimized_file().exists(), steelseries: Vec::new(), next_check: 0.0, kill_failed: false, found: lights::scan(), link: None, output: Output::Idle, zone: 0, light_msg: String::new(), logo, c, tool: Tool::Paint, color: [255; 3], brush: [255; 3], paint_breathes: false, rx: win::watch(), installed: win::layouts(),
            pressed: Default::default(), ripples: Vec::new(), last: -1e9, awake: 0.0, count: 0, next_drop: 0.0, seed: 7,
            sel: Vec::new(), marquee: None, grab: None, sizes: Default::default(), unmapped: None, rebind: false, status: String::new(), undo: Vec::new(), redo: Vec::new(), now: String::new(), step: 0, before: None }
    }

    /// "Sound" in the tray menu.
    fn tray_sound(&mut self) {
        use std::sync::atomic::Ordering::SeqCst;
        if tray::SOUND_TOGGLE.swap(false, SeqCst) {
            self.c.sound = !self.c.sound;
            if !self.c.sound { self.player.master(None); } // silent at once, also while SteelSeries GG pauses the events
            if let Err(e) = save_sound(&self.c) { self.status = e.to_string(); }
        }
        tray::SOUND.store(self.c.sound, SeqCst);
    }

    fn press(&mut self, code: u32, t: f64) {
        if self.rebind { if let Some(k) = self.single().and_then(|i| self.c.keys.get_mut(i)) { k.code = code; } self.rebind = false; }
        if t - self.last > (self.c.hold + self.c.fade_out) as f64 { self.count = 0; }
        self.count += 1;
        if self.count == self.c.strokes { self.awake = t; }
        self.last = t;
        // with Fn held, a key can send another code (Bild⬆ sends Pos1): light the same key
        let has = |c: u32| self.c.keys.iter().any(|k| k.code == c);
        let code = match code { 0x147 if !has(code) => 0x149, 0x14F if !has(code) => 0x151, _ => code };
        self.pressed.insert(code, t);
        if self.c.sound && self.c.sound_keys && self.output != Output::Off { self.player.play(self.theme(), sound::Cue::Key, self.c.vol_keys); }
        let mut known = false;
        for k in self.c.keys.iter().filter(|k| k.code == code) { self.ripples.push((center(k), t, false)); known = true; }
        if !known { self.unmapped = Some(code); }
    }

    fn envelope(&self, age: f64) -> f32 { (1.0 - (age as f32 - self.c.hold) / self.c.fade_out).clamp(0.0, 1.0).powi(2) }

    fn ripple(&self, mut out: Rgb, p: Pos2, t: f64, shape: Press) -> Rgb {
        let (dy, dx) = (self.c.heading as f32 * std::f32::consts::FRAC_PI_4).sin_cos();
        for &(from, start, drop) in &self.ripples {
            let pos = if drop { from + Vec2::new(dx, dy) * ((t - start) as f32 * 6.0) } else { from };
            // typed waves can be limited to the key's row, column or both; droplets stay round
            let (column, row) = ((p.x - pos.x).abs() <= 0.6, (p.y - pos.y).abs() <= 0.5);
            if !drop && match shape { Press::Cross => !row && !column, Press::Row => !row, Press::Column => !column, _ => false } { continue; }
            let travelled = (t - start) as f32 * 10.0; // the ring moves 10 keys per second
            let off = p.distance(pos) - travelled;
            out = mix(out, self.c.fx, (-off * off).exp() * (1.0 - (travelled / self.c.ripple_reach).powi(3)).max(0.0));
        }
        out
    }

    /// The animations that depend on where a light is.
    fn pattern(&self, base: Rgb, p: Pos2, t: f64) -> Rgb {
        let s = (t * self.c.anim_speed as f64) as f32;
        let hash = |v: f32| ((v * 12.9898).sin() * 43758.547).rem_euclid(1.0);
        match self.c.anim {
            Anim::Plasma => {
                let v = (p.x * 0.45 + s * 2.0).sin() + (p.y * 0.8 - s * 1.3).sin() + ((p.x + p.y) * 0.3 + s).sin();
                let h = 0.55 + v * 0.11; // green through blue to violet
                let c = Color32::from(Hsva::new(h.rem_euclid(1.0), 1.0, 1.0, 1.0));
                [c.r(), c.g(), c.b()]
            }
            Anim::Fire => {
                let flicker = (p.x * 1.7 + s * 7.0).sin() * (p.x * 0.6 - s * 4.3).sin() + (p.y * 2.3 + s * 9.0).sin() * 0.4;
                let heat = (p.y / H * 0.9 + flicker * 0.3).clamp(0.0, 1.0);
                mix(mix([60, 0, 0], [255, 40, 0], (heat * 2.0).min(1.0)), [255, 200, 0], (heat * 2.0 - 1.0).max(0.0))
            }
            Anim::Rain => {
                let col = hash(p.x.floor());
                let d = (s * (4.0 + col * 5.0) + col * 40.0).rem_euclid(H + 6.0) - p.y;
                if (0.0..0.8).contains(&d) { [190, 255, 190] } else { mix([0, 12, 0], [0, 255, 60], if d > 0.0 { (1.0 - d / 4.5).max(0.0) } else { 0.0 }) }
            }
            Anim::Stars => {
                // stars drift along the direction, one row of them per lane, and twinkle on the way
                let (dy, dx) = (self.c.heading as f32 * std::f32::consts::FRAC_PI_4).sin_cos();
                let lane = (p.y * dx - p.x * dy).round();
                let x = p.x * dx + p.y * dy - s * 4.0 + hash(lane) * 40.0;
                let cell = (x / 4.0).floor();
                let h = hash(cell + lane * 31.0);
                let d = x - cell * 4.0 - 1.0 - h * 2.0;
                let spark = (-(d / 0.65).powi(2)).exp() * (0.6 + 0.4 * (s * 5.0 + h * 40.0).sin());
                mix(mix([0; 3], base, 0.15), self.c.fx, spark)
            }
            Anim::Scanner => {
                // one sweep after the other, the way the direction points
                let (dy, dx) = (self.c.heading as f32 * std::f32::consts::FRAC_PI_4).sin_cos();
                let down = ((p.y + 0.5) / 6.0).min(0.999);
                let u = (p.x / W * dx + down * dy - dx.min(0.0) - dy.min(0.0)) / (dx.abs() + dy.abs());
                let x = (s * 0.5).fract() * 1.3 - 0.15;
                mix([0; 3], base, 0.05 + 0.95 * (-((u - x) / 0.1).powi(2)).exp())
            }
            Anim::Thunder => looks::thunder(p, s, (t - self.burst.0) as f32, self.burst.1),
            Anim::Solar => looks::solar(p, s),
            Anim::Flare => looks::flare(p, s, (t - self.burst.0) as f32, self.burst.1),
            Anim::Ether => looks::ether(p, s),
            _ => base,
        }
    }

    fn theme(&self) -> sound::Theme {
        use sound::Theme as T;
        if self.c.mode != Mode::Custom { return T::Plain; }
        match self.c.anim { Anim::Thunder => T::Thunder, Anim::Solar => T::Solar, Anim::Flare => T::Flare, Anim::Ether => T::Ether, Anim::Fire => T::Fire,
            Anim::Rain => T::Matrix, Anim::Plasma | Anim::Stars => T::Aurora, Anim::Droplets => T::Water, _ => T::Plain }
    }

    fn random(&mut self) -> u32 { self.seed ^= self.seed << 13; self.seed ^= self.seed >> 17; self.seed ^= self.seed << 5; self.seed }

    /// Lightning, flares and the ambient sound.
    fn events(&mut self, t: f64) {
        self.player.master((self.c.sound && self.output != Output::Off).then_some(self.c.volume * self.c.volume)); // squared: finer at the quiet end
        let fx = self.c.sound && self.c.sound_fx && self.output != Output::Off;
        if matches!(self.c.anim, Anim::Thunder | Anim::Flare) && self.c.mode == Mode::Custom && t >= self.next_burst {
            self.burst = (t, 1.0 + (self.random() % 130) as f32 / 10.0);
            let gap = if self.c.anim == Anim::Thunder {
                let a = self.c.storm as f64;
                // above 6, strikes also come in quick clusters
                if ((self.random() % 100) as f64) < (a - 6.0) * 15.0 { 0.15 + (self.random() % 20) as f64 / 100.0 }
                else { 24.0 / a.max(1.0).powf(1.3) * (0.5 + (self.random() % 100) as f64 / 100.0) }
            } else { (2.5 + (self.random() % 60) as f64 / 10.0) / self.c.anim_speed.max(0.1) as f64 };
            self.next_burst = t + gap;
            if fx {
                let cue = if self.c.anim == Anim::Thunder {
                    let far = (self.random() % 100) as f32 / 100.0;
                    sound::Cue::Strike(far, far * self.c.thunder_spread)
                } else { sound::Cue::Burst };
                self.player.play(self.theme(), cue, self.c.vol_fx);
            }
        }
        let ambient = (self.c.sound && self.c.sound_ambient && self.output != Output::Off).then(|| self.theme());
        self.player.ambient(ambient, self.c.vol_ambient);
    }

    /// Brightness under "dark until typing".
    fn awake_level(&self, t: f64) -> f32 {
        let up = if self.count >= self.c.strokes { ((t - self.awake) as f32 / self.c.fade_in).clamp(0.0, 1.0) } else { 0.0 };
        up * self.envelope(t - self.last)
    }

    /// A pad or the logo with its own settings.
    fn zone_color(&self, z: Zone, p: Pos2, t: f64) -> Rgb {
        let phase = (t * z.speed as f64).fract() as f32;
        let mut out = match z.anim {
            ZoneAnim::Static => z.color,
            ZoneAnim::Breathe => mix([0; 3], z.color, 0.15 + 0.85 * (0.5 - 0.5 * (phase * std::f32::consts::TAU).cos())),
            ZoneAnim::Cycle => { let c = Color32::from(Hsva::new(phase, 1.0, 1.0, 1.0)); [c.r(), c.g(), c.b()] }
        };
        let typed = self.envelope(t - self.last); // any key counts
        match z.press {
            Press::Off => {}
            Press::OnlyKey => out = mix([0; 3], out, typed),
            Press::Glow => out = mix(out, self.c.fx, typed),
            Press::Ripple | Press::Cross | Press::Row | Press::Column => out = self.ripple(out, p, t, z.press),
        }
        if z.sleep { out = mix([0; 3], out, self.awake_level(t)); }
        out
    }

    fn color_of(&self, k: &Key, t: f64) -> Rgb {
        let c = &self.c;
        let p = center(k);
        if let Some(z) = zone(k.code).map(|i| c.zones[i]).filter(|z| z.own) { return self.zone_color(z, p, t); }
        let numpad = matches!(k.code, 0x37 | 0x47..=0x53 | 0x11C | 0x135 | 0x145);
        match c.mode {
            Mode::Custom => {}
            m => {
                let i = (m == Mode::Cs2) as usize;
                let Some(col) = c.games[i].iter().find(|g| g.0 == k.code).map(|g| g.1) else { return [0; 3] };
                if !c.pulse_all[i] && !c.pulse[i].contains(&col) { return col; }
                let ph = (t * c.anim_speed as f64).fract() as f32;
                let v = if c.linear { 1.0 - (ph * 2.0 - 1.0).abs() } else { 0.5 - 0.5 * (ph * std::f32::consts::TAU).cos() };
                return mix([0; 3], col, 0.15 + 0.85 * v);
            }
        }
        let mut out = if let Some(col) = k.paint { col }
            else if numpad && c.numpad_own { c.numpad }
            else {
                let (dy, dx) = (c.heading as f32 * std::f32::consts::FRAC_PI_4).sin_cos();
                let down = ((p.y + 0.5) / 6.0).min(0.999); // so 6 colors going down are one per row
                // 0 at the side the arrow starts from, 1 where it points
                let mut pos = (p.x / W * dx + down * dy - dx.min(0.0) - dy.min(0.0)) / (dx.abs() + dy.abs()) * c.spread;
                // x99: the cross direction counts too, so keys side by side differ for every arrow (no random seed)
                if c.x99 { pos = (pos + (down * dx - p.x / W * dy) * 0.618 * c.spread) * 99.0; }
                if c.wave { pos -= (t * c.drift as f64).fract() as f32; }
                hsv(palette(c.count, c.blend, pos) + c.offset / 360.0, 1.0, 1.0)
            };
        let wave = |offset: f32| {
            let ph = ((t * c.anim_speed as f64).fract() as f32 - offset).rem_euclid(1.0);
            let v = if c.linear { 1.0 - (ph * 2.0 - 1.0).abs() } else { 0.5 - 0.5 * (ph * std::f32::consts::TAU).cos() };
            0.15 + 0.85 * v
        };
        // direction: 0 in place, 1 right, 2 left, 3 down, 4 up; split: 1/3 move out, 2/4 move in
        let mut off = match c.dir { 0 => 0.0, 1 | 2 => p.x / W, _ => p.y / H };
        if c.dir != 0 { if c.split { off = (off - c.split_at).abs(); } if c.dir % 2 == 0 { off = -off; } }
        let level = if k.paint.is_some() && k.breathe { wave(off) } else if k.paint.is_some() && !c.anim_painted { 1.0 } else {
            match c.anim { Anim::Breathe => wave(off), Anim::Droplets => 0.2, _ => 1.0 }
        };
        out = mix([0; 3], out, level);
        if k.paint.is_none() || (c.anim_painted && !k.breathe) { out = self.pattern(out, p, t); }
        // toward white at the same brightness
        if k.paint.is_none() { let top = out[0].max(out[1]).max(out[2]); out = mix(out, [top; 3], c.desat); }
        match c.press {
            Press::OnlyKey => out = mix([0; 3], out, self.pressed.get(&k.code).map_or(0.0, |&s| self.envelope(t - s))),
            Press::Glow => out = mix(out, c.fx, self.pressed.get(&k.code).map_or(0.0, |&s| self.envelope(t - s))),
            _ => {}
        }
        if c.press.waves() || c.anim == Anim::Droplets {
            out = self.ripple(out, p, t, c.press);
        }
        if c.sleep {
            out = mix([0; 3], out, self.awake_level(t));
        }
        out
    }

    /// Droplets appear and old ripples go.
    fn animate(&mut self, t: f64) {
        self.events(t);
        if self.c.anim == Anim::Droplets && t >= self.next_drop && !self.c.keys.is_empty() {
            self.seed ^= self.seed << 13; self.seed ^= self.seed >> 17; self.seed ^= self.seed << 5;
            self.ripples.push((center(&self.c.keys[self.seed as usize % self.c.keys.len()]), t, true));
            if self.c.sound && self.c.sound_fx && self.c.sound_ambient && self.output != Output::Off { self.player.play(sound::Theme::Water, sound::Cue::Burst, self.c.vol_fx * 0.4); }
            self.next_drop = t + 0.3 / self.c.anim_speed as f64;
        }
        self.ripples.retain(|r| t - r.1 < self.c.ripple_reach as f64 / 10.0);
    }

    /// Hands the current colors to the sending thread.
    /// Lights off: keys black, logo and pads in their rest colors.
    fn rest_frame(&self) -> lights::Frame { lights::Frame { pads: [self.c.rest_pads; 3], logo: self.c.rest_logo, ..Default::default() } }

    fn send_lights(&mut self, t: f64) {
        let solid = match self.output {
            Output::Idle => { self.link = None; return; }
            Output::Off => {
                let rest = self.rest_frame();
                let _ = self.link.get_or_insert_with(|| lights::start(&self.found)).tx.send(rest);
                return;
            }
            Output::Red => Some([255, 0, 0]), Output::Green => Some([0, 255, 0]), Output::Blue => Some([0, 0, 255]),
            Output::Preview | Output::Zone => None,
        };
        if let Some(e) = self.link.as_ref().and_then(|l| l.error.lock().ok()?.take()) { self.light_msg = e; }
        let mut frame = lights::Frame::default();
        frame.zone = (self.output == Output::Zone).then_some(self.zone);
        for k in &self.c.keys {
            let color = solid.unwrap_or_else(|| self.color_of(k, t));
            match k.code {
                0x2000..=0x2002 => frame.pads[(k.code - 0x2000) as usize] = color,
                0x2003 => frame.logo = color,
                code => if let Some(id) = lights::usage(code, &k.name) { frame.keys.push((id, color)); }
            }
        }
        let link = self.link.get_or_insert_with(|| lights::start(&self.found));
        let _ = link.tx.send(frame);
    }

    /// Tray "Close": keys black, logo and pads at rest, then the laptop takes over.
    fn quit(&mut self) -> ! {
        if self.output != Output::Idle && self.steelseries.is_empty() {
            let rest = self.rest_frame();
            self.link.take().unwrap_or_else(|| lights::start(&self.found)).finish(rest);
        }
        tray::exit()
    }

    fn controls(&mut self, ui: &mut egui::Ui) {
        let usable = self.found.iter().any(|f| f.kind.is_some());
        ui.horizontal(|ui| {
            ui.strong("Laptop lights");
            ui.add_enabled_ui(usable, |ui| for (v, n) in [(Output::Off, "Off"), (Output::Preview, "On")] {
                if ui.selectable_value(&mut self.output, v, n).clicked() { (self.light_msg, self.link) = (String::new(), None); }
            });
        });
        if self.output == Output::Off { ui.label("Keys black. The tool stays in the tray to keep it that way."); }
        if !usable { ui.label("No supported light controller found (see Setup)."); }
        if !self.light_msg.is_empty() { ui.label(&self.light_msg); }
        ui.horizontal(|ui| {
            if ui.button("Save").clicked() {
                let r = serde_json::to_string(&self.c).map_err(|e| e.to_string()).and_then(|s| std::fs::write(file(), s).map_err(|e| e.to_string()));
                self.status = r.map_or_else(|e| e, |_| "Saved".into());
            }
            if ui.add_enabled(!self.undo.is_empty(), egui::Button::new("Undo")).clicked() { self.step = -1; }
            if ui.add_enabled(!self.redo.is_empty(), egui::Button::new("Redo")).clicked() { self.step = 1; }
            ui.label(&self.status);
        });
        if ui.checkbox(&mut self.autostart, "Start with Windows").changed() && !win::set_startup(self.autostart) {
            self.autostart = !self.autostart;
            self.status = "Windows did not save that".into();
        }
        if ui.checkbox(&mut self.start_min, "Start minimized").on_hover_text("Opens in the tray only").changed() {
            let done = if self.start_min { std::fs::write(minimized_file(), "") } else { std::fs::remove_file(minimized_file()) };
            if let Err(e) = done { self.status = e.to_string(); self.start_min = !self.start_min; }
        }
        ui.separator();
        ui.horizontal(|ui| for (i, n) in ["Look", "Typing", "Pads & logo", "Sound", "Setup"].into_iter().enumerate() {
            if ui.selectable_value(&mut self.tab, i, n).clicked() {
                self.tool = if i == 1 { Tool::Press } else { Tool::Paint };
                self.sel.clear();
            }
        });
        ui.separator();
        match self.tab { 0 => self.look_tab(ui), 1 => self.typing_tab(ui), 2 => self.zones_tab(ui), 3 => self.sound_tab(ui), _ => self.setup_tab(ui) }
        ui.separator();
        let marked: Vec<String> = self.c.keys.iter().filter(|k| k.paint.is_some() || k.locked).map(|k| label(self.c.legend, k)).collect();
        if !marked.is_empty() {
            let more = if marked.len() > 8 { " …" } else { "" };
            ui.label(format!("Painted keys: {}{more}", marked[..marked.len().min(8)].join(", ")));
            if ui.button("Clear painted keys").clicked() { for k in &mut self.c.keys { (k.paint, k.breathe, k.locked) = (None, false, false); } }
        }
        if ui.button("Reset all looks to default").on_hover_text("Keeps your key layout and legends. Undo brings your settings back.").clicked() {
            let mut keys = self.c.keys.clone();
            for k in &mut keys { (k.paint, k.breathe, k.locked) = (None, false, false); }
            self.c = Cfg { keys, legend: self.c.legend, iso: self.c.iso, ..Cfg::default() };
        }
    }

    fn look_tab(&mut self, ui: &mut egui::Ui) {
        ui.heading("Look");
        let c = &mut self.c;
        ui.horizontal_wrapped(|ui| for (n, mode, anim, v) in [("Rainbow", Mode::Custom, Anim::None, 0.0),
            ("Droplets", Mode::Custom, Anim::Droplets, 0.5), ("Aurora", Mode::Custom, Anim::Plasma, 0.4), ("Fire", Mode::Custom, Anim::Fire, 1.0),
            ("Matrix rain", Mode::Custom, Anim::Rain, 0.8), ("Twinkle", Mode::Custom, Anim::Stars, 0.5), ("Scanner", Mode::Custom, Anim::Scanner, 0.6), ("Thunder", Mode::Custom, Anim::Thunder, 1.0), ("Solar system", Mode::Custom, Anim::Solar, 0.4), ("Solar flare", Mode::Custom, Anim::Flare, 0.7), ("Ether", Mode::Custom, Anim::Ether, 0.3), ("League of Legends", Mode::Lol, Anim::None, 0.0), ("CS2", Mode::Cs2, Anim::None, 0.0)] {
            let plain = matches!(c.anim, Anim::None | Anim::Breathe);
            let on = c.mode == mode && (mode != Mode::Custom || if anim == Anim::None { plain } else { c.anim == anim });
            if ui.selectable_label(on, n).clicked() && !on {
                c.mode = mode;
                if mode == Mode::Custom {
                    c.anim = if anim == Anim::None && c.anim == Anim::Breathe { Anim::Breathe } else { anim };
                    if anim != Anim::None { c.anim_speed = v; c.dir = 0; }
                }
            }
        });
        ui.separator();
        match c.mode {
            Mode::Custom => {}
            mode => {
                let cs = mode == Mode::Cs2;
                let i = cs as usize;
                self.tool = Tool::Paint;
                for &(_, col) in &c.games[i] { if !c.swatches[i].contains(&col) { c.swatches[i].push(col); } }
                if self.brush != [0; 3] && !c.swatches[i].contains(&self.brush) { self.brush = c.swatches[i].first().copied().unwrap_or([0; 3]); }
                ui.label("Pick a color, then click keys on the left. Black turns a key off.");
                ui.horizontal_wrapped(|ui| {
                    for &col in &c.swatches[i] { if swatch(ui, col, self.brush == col).clicked() { self.brush = col; } }
                    if swatch(ui, [0; 3], self.brush == [0; 3]).on_hover_text("Off (not in use)").clicked() { self.brush = [0; 3]; }
                    if ui.button("+").on_hover_text("New color").clicked() {
                        let mut new = hsv(c.swatches[i].len() as f32 * 0.618, 1.0, 1.0);
                        while c.swatches[i].contains(&new) { new[2] = new[2].wrapping_add(1); }
                        c.swatches[i].push(new);
                        self.brush = new;
                    }
                });
                if let Some(n) = c.swatches[i].iter().position(|&x| x == self.brush) {
                    let old = self.brush;
                    let mut new = old;
                    let used = c.games[i].iter().filter(|g| g.1 == old).count();
                    let mut pulses = c.pulse[i].contains(&old);
                    let mut remove = false;
                    ui.horizontal(|ui| {
                        ui.label("Change");
                        ui.color_edit_button_srgb(&mut new);
                        ui.label(format!("({used} keys)"));
                        remove = ui.button("Remove").on_hover_text("Its keys turn off").clicked();
                    });
                    if ui.checkbox(&mut pulses, "this color breathes").changed() {
                        if pulses { c.pulse[i].push(old); } else { c.pulse[i].retain(|&x| x != old); }
                    }
                    if remove {
                        c.swatches[i].remove(n);
                        c.games[i].retain(|g| g.1 != old);
                        c.pulse[i].retain(|&x| x != old);
                    } else if new != old {
                        // never merge with black or another color while dragging in the picker
                        while new == [0; 3] || c.swatches[i].contains(&new) { new[2] = new[2].wrapping_add(1); }
                        c.swatches[i][n] = new;
                        for g in &mut c.games[i] { if g.1 == old { g.1 = new; } }
                        for x in &mut c.pulse[i] { if *x == old { *x = new; } }
                        self.brush = new;
                    }
                }
                ui.separator();
                ui.checkbox(&mut c.pulse_all[i], "breathing (all keys)");
                if c.pulse_all[i] || !c.pulse[i].is_empty() {
                    ui.add(egui::Slider::new(&mut c.anim_speed, 0.1..=3.0).text("speed"));
                    ui.checkbox(&mut c.linear, "even (linear) fade");
                }
                ui.separator();
                if ui.button("Reset to default keys").clicked() {
                    c.games[i] = game_keys(cs);
                    c.swatches[i].clear();
                    c.pulse[i].clear();
                    c.pulse_all[i] = false;
                }
                return;
            }
        }
        if c.anim == Anim::Thunder && ui.add(egui::Slider::new(&mut c.storm, 1.0..=10.0).text("lightning aggressiveness")).changed() { self.next_burst = 0.0; }
        if matches!(c.anim, Anim::None | Anim::Breathe) {
            let mut breathe = c.anim == Anim::Breathe;
            if ui.checkbox(&mut breathe, "breathing").changed() { c.anim = if breathe { Anim::Breathe } else { Anim::None }; c.dir = 0; }
        }
        let breathing = c.anim == Anim::Breathe || c.keys.iter().any(|k| k.paint.is_some() && k.breathe);
        if c.anim != Anim::None || breathing { ui.add(egui::Slider::new(&mut c.anim_speed, 0.1..=3.0).text("speed")); }
        if breathing {
            ui.horizontal(|ui| {
                ui.label("Moves");
                let arrows = if c.split { ["⬅➡", "➡⬅", "⬆⬇", "⬇⬆"] } else { ["➡", "⬅", "⬇", "⬆"] };
                ui.selectable_value(&mut c.dir, 0, "in place");
                for (i, a) in arrows.iter().enumerate() { ui.selectable_value(&mut c.dir, i as u8 + 1, *a); }
            });
            if c.dir != 0 { ui.checkbox(&mut c.split, "from / to a split line"); if c.split { ui.add(egui::Slider::new(&mut c.split_at, 0.0..=1.0).text("split position")); } }
            ui.checkbox(&mut c.linear, "even (linear) fade");
        }
        if matches!(c.anim, Anim::Droplets | Anim::Stars) { ui.horizontal(|ui| { ui.label("Drop / star color"); ui.color_edit_button_srgb(&mut c.fx); }); }
        if c.anim != Anim::None && c.keys.iter().any(|k| k.paint.is_some()) { ui.checkbox(&mut c.anim_painted, "also animate painted keys"); }
        if matches!(c.anim, Anim::None | Anim::Breathe | Anim::Droplets | Anim::Stars | Anim::Scanner) {
            ui.add(egui::Slider::new(&mut c.heading, 0..=7).text("direction (0 right, 2 down, 4 left, 6 up)"));
        }
        ui.heading("Colors");
        if matches!(c.anim, Anim::Plasma | Anim::Fire | Anim::Rain | Anim::Thunder | Anim::Solar | Anim::Flare | Anim::Ether) { ui.label("This animation brings its own colors."); return; }
        ui.add(egui::Slider::new(&mut c.count, 1..=6).text("number of colors"));
        ui.add(egui::Slider::new(&mut c.offset, 0.0..=360.0).suffix("°").text("offset (hue start)"));
        ui.add(egui::Slider::new(&mut c.desat, 0.0..=1.0).text("desaturate (1 = white)"));
        if c.count > 1 {
            ui.add(egui::Slider::new(&mut c.blend, 0.0..=1.0).text("blend (0 = hard, 1 = smooth)"));
            ui.add(egui::Slider::new(&mut c.spread, 0.1..=3.0).text("scale (1 = all colors once)"));
            ui.checkbox(&mut c.x99, "x99 (scattered)");
            ui.checkbox(&mut c.wave, "Animate wave");
            if c.wave { ui.add(egui::Slider::new(&mut c.drift, 0.05..=1.0).text("wave speed")); }
        }
        ui.horizontal(|ui| { ui.checkbox(&mut c.numpad_own, "Separate numpad color"); if c.numpad_own { ui.color_edit_button_srgb(&mut c.numpad); } });
        ui.separator();
        ui.heading("Paint keys");
        ui.horizontal(|ui| for (v, n) in [(Tool::Paint, "Paint"), (Tool::Erase, "Erase")] { ui.selectable_value(&mut self.tool, v, n); });
        if self.tool == Tool::Paint { ui.horizontal(|ui| { ui.color_edit_button_srgb(&mut self.color); ui.checkbox(&mut self.paint_breathes, "painted keys breathe"); }); }
    }

    fn typing_tab(&mut self, ui: &mut egui::Ui) {
        let c = &mut self.c;
        if c.mode != Mode::Custom { ui.label("Typing effects are off while a game look is selected."); return; }
        ui.heading("When you press a key");
        for (v, n) in [(Press::Off, "Nothing"), (Press::OnlyKey, "Only pressed keys light up"), (Press::Glow, "Pressed key glows"), (Press::Ripple, "Ripple"), (Press::Cross, "Crosshair"), (Press::Row, "Horizontal"), (Press::Column, "Vertical")] { ui.radio_value(&mut c.press, v, n); }
        let own = |f: &dyn Fn(&Zone) -> bool| c.zones.iter().any(|z| z.own && f(z));
        let waves = c.press.waves() || c.anim == Anim::Droplets || own(&|z| z.press.waves());
        let color = waves || c.press == Press::Glow || own(&|z| z.press == Press::Glow);
        let timed = matches!(c.press, Press::OnlyKey | Press::Glow) || c.sleep || own(&|z| z.sleep || matches!(z.press, Press::OnlyKey | Press::Glow));
        if color { ui.horizontal(|ui| { ui.label("Effect color"); ui.color_edit_button_srgb(&mut c.fx); }); }
        if waves { ui.add(egui::Slider::new(&mut c.ripple_reach, 2.0..=25.0).text("ripple falloff (keys)")); }
        ui.separator();
        ui.checkbox(&mut c.sleep, "Keyboard dark until you type");
        if c.sleep {
            ui.add(egui::Slider::new(&mut c.strokes, 1..=10).text("keys to wake"));
            ui.add(egui::Slider::new(&mut c.fade_in, 0.05..=5.0).text("fade in s"));
        }
        if timed {
            ui.add(egui::Slider::new(&mut c.hold, 0.5..=30.0).text("stay on s"));
            ui.add(egui::Slider::new(&mut c.fade_out, 0.2..=8.0).text("fade out s"));
        }
        ui.separator();
        ui.label("Click keys on the left to try it.");
    }

    fn zones_tab(&mut self, ui: &mut egui::Ui) {
        let c = &mut self.c;
        ui.label("Without own settings, a light follows the keyboard.");
        ui.horizontal(|ui| { ui.label("When lights are off: logo"); ui.color_edit_button_srgb(&mut c.rest_logo); ui.label("pads"); ui.color_edit_button_srgb(&mut c.rest_pads); });
        for (i, name) in ["Pad L", "Pad M", "Pad R", "Logo"].into_iter().enumerate() {
            egui::CollapsingHeader::new(name).show(ui, |ui| {
                let z = &mut c.zones[i];
                ui.checkbox(&mut z.own, "own settings");
                ui.add_enabled_ui(z.own, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.color_edit_button_srgb(&mut z.color);
                        for (v, n) in [(ZoneAnim::Static, "Static"), (ZoneAnim::Breathe, "Breathing"), (ZoneAnim::Cycle, "Color cycle")] { ui.selectable_value(&mut z.anim, v, n); }
                    });
                    if z.anim != ZoneAnim::Static { ui.add(egui::Slider::new(&mut z.speed, 0.05..=3.0).text("speed")); }
                    ui.horizontal_wrapped(|ui| {
                        ui.label("On any key:");
                        for (v, n) in [(Press::Off, "Nothing"), (Press::OnlyKey, "Light up"), (Press::Glow, "Effect color"), (Press::Ripple, "Ripple"), (Press::Cross, "Crosshair")] { ui.selectable_value(&mut z.press, v, n); }
                    });
                    ui.checkbox(&mut z.sleep, "dark until typing");
                });
            });
        }
    }

    fn sound_tab(&mut self, ui: &mut egui::Ui) {
        let c = &mut self.c;
        ui.heading("Sound");
        ui.checkbox(&mut c.sound, "Sound on");
        ui.add_enabled_ui(c.sound, |ui| {
            ui.add(egui::Slider::new(&mut c.volume, 0.0..=1.0).step_by(0.1).text("master volume"));
            ui.separator();
            ui.checkbox(&mut c.sound_keys, "Keystrokes");
            ui.add_enabled(c.sound_keys, egui::Slider::new(&mut c.vol_keys, 0.0..=1.0).step_by(0.1).text("keystroke volume"));
            ui.checkbox(&mut c.sound_fx, "Look events (thunder, solar flares)");
            ui.add_enabled(c.sound_fx, egui::Slider::new(&mut c.vol_fx, 0.0..=1.0).step_by(0.1).text("event volume"));
            ui.add_enabled(c.sound_fx, egui::Slider::new(&mut c.thunder_spread, 0.0..=8.0).step_by(0.1).text("thunder delay spread s"));
            ui.checkbox(&mut c.sound_ambient, "Quiet background ambience");
            ui.add_enabled(c.sound_ambient, egui::Slider::new(&mut c.vol_ambient, 0.0..=1.0).step_by(0.1).text("ambience volume"));
        });
        ui.label("The sounds follow the selected look. Nothing plays while the lights are off.");
    }

    fn setup_tab(&mut self, ui: &mut egui::Ui) {
        let mut edit = self.tool == Tool::Layout;
        if ui.checkbox(&mut edit, "Edit key layout").changed() { self.tool = if edit { Tool::Layout } else { Tool::Paint }; self.sel.clear(); }
        if self.tool == Tool::Layout {
            ui.label("Drag a key to move it, click it and drag an edge or corner to resize.");
            ui.label("Several keys: Ctrl+click to add or remove, or drag a box (from empty space, or with Ctrl). Drag any selected key to move them in grid steps.");
            if self.sel.len() > 1 { ui.label(format!("{} keys selected", self.sel.len())); }
            ui.horizontal(|ui| {
                if ui.button("Revert edits").clicked() { if let Some(k) = &self.before { self.c.keys = k.clone(); self.sel.clear(); } }
                if ui.button("Export layout file").clicked() { self.status = export(&self.c).unwrap_or_else(|e| e); }
            });
            if let Some(i) = self.single().filter(|&i| i < self.c.keys.len()) {
                let k = &mut self.c.keys[i];
                ui.horizontal(|ui| { ui.text_edit_singleline(&mut k.name); ui.label(format!("code {:X}", k.code)); });
                ui.horizontal(|ui| {
                    if ui.button(if self.rebind { "Press a key…" } else { "Rebind" }).clicked() { self.rebind = true; }
                    if ui.button("Duplicate").clicked() { let mut n = self.c.keys[i].clone(); n.x += 0.5; self.c.keys.push(n); self.sel = vec![self.c.keys.len() - 1]; }
                    if ui.button("Delete").clicked() { self.c.keys.remove(i); self.sel.clear(); }
                });
            }
        }
        if let Some(code) = self.unmapped {
            ui.horizontal(|ui| {
                ui.label(format!("Unmapped key pressed: {code:X}"));
                if ui.button("Add to layout").clicked() {
                    self.c.keys.push(Key { code, name: "Any".into(), x: 15.0, y: 7.0, w: 1.0, h: 1.0, paint: Some(self.color), breathe: self.paint_breathes, locked: false });
                    self.sel = vec![self.c.keys.len() - 1];
                    self.tool = Tool::Layout;
                    self.unmapped = None;
                }
            });
        }
        ui.label("Drop an SVG file onto the window to replace the logo.");
        let current = match self.c.legend { 0 => "QWERTY (US)".into(), 1 => "QWERTZ (DE/AT)".into(), h => self.installed.iter().find(|l| l.0 == h).map_or("?".into(), |l| l.1.clone()) };
        egui::ComboBox::from_label("legends").selected_text(current).show_ui(ui, |ui| {
            ui.selectable_value(&mut self.c.legend, 0, "QWERTY (US)");
            ui.selectable_value(&mut self.c.legend, 1, "QWERTZ (DE/AT)");
            for (h, n) in &self.installed { ui.selectable_value(&mut self.c.legend, *h, n); }
        });
        ui.horizontal(|ui| {
            ui.label("Reset shape:");
            for (de, n) in [(false, "US"), (true, "Stealth 18 DE")] {
                if ui.button(n).clicked() {
                    self.c.use_layout(de); self.sel.clear();
                }
            }
        });
        ui.separator();
        egui::CollapsingHeader::new("Hardware tests").show(ui, |ui| {
            for f in &self.found { ui.label(&f.info); }
            ui.horizontal_wrapped(|ui| for (v, n) in [(Output::Red, "Red"), (Output::Green, "Green"), (Output::Blue, "Blue"), (Output::Zone, "Find bar zone"), (Output::Off, "Stop")] {
                if ui.selectable_value(&mut self.output, v, n).clicked() { (self.light_msg, self.link) = (String::new(), None); }
            });
            if self.output == Output::Zone { ui.add(egui::Slider::new(&mut self.zone, 0..=5).text("zone lit white")); }
            if ui.button("Rescan").clicked() { (self.output, self.link, self.found) = (Output::Idle, None, lights::scan()); }
        });
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        let t = ctx.input(|i| i.time);
        if tray::QUIT.load(std::sync::atomic::Ordering::SeqCst) {
            if let Ok(s) = serde_json::to_string(&self.c) { let _ = std::fs::write(file(), s); }
            self.quit();
        }
        if tray::STARTUP_CHANGED.swap(false, std::sync::atomic::Ordering::SeqCst) { self.autostart = win::startup(); }
        self.tray_sound();
        // closing with the lights on or off: the tray copy keeps them that way
        if self.output != Output::Idle && ctx.input(|i| i.viewport().close_requested()) {
            if serde_json::to_string(&self.c).is_ok_and(|s| to_tray(&s)) { self.output = Output::Idle; } // only once
        }
        while let Ok(code) = self.rx.try_recv() { self.press(code, t); }
        if t >= self.next_check { (self.steelseries, self.next_check) = (win::steelseries(), t + 2.0); }
        if !self.steelseries.is_empty() {
            self.link = None; // nothing is sent while SteelSeries is in control
            egui::CentralPanel::default().show(ctx, |ui| {
                ui.heading("SteelSeries GG is running");
                ui.label("It would override this tool's colors. Closing it also stops its other features, such as Sonar audio.");
                if ui.button("Close SteelSeries GG").clicked() {
                    self.kill_failed = !win::kill(&self.steelseries);
                    self.next_check = t + 0.5;
                }
                if self.kill_failed { ui.label("Windows did not allow it. Quit it from the tray icon, or start this tool as administrator."); }
            });
            ctx.request_repaint_after(std::time::Duration::from_millis(500));
            return;
        }
        self.kill_failed = false;
        for path in ctx.input(|i| i.raw.dropped_files.clone()).into_iter().filter_map(|f| f.path) {
            let loaded = std::fs::read(&path).map_err(|e| e.to_string()).and_then(|d| Logo::parse(&d).map(|logo| (d, logo)));
            self.status = match loaded {
                Ok((d, logo)) => { self.logo = Some(logo); std::fs::write(logo_file(), d).map_or_else(|e| e.to_string(), |_| "Logo loaded".into()) }
                Err(e) => format!("Not a usable SVG: {e}"),
            };
        }
        self.animate(t);
        ctx.input_mut(|i| {
            use egui::{Key as K, Modifiers as M};
            if i.consume_key(M::COMMAND | M::SHIFT, K::Z) || i.consume_key(M::COMMAND, K::Y) { self.step = 1; }
            else if i.consume_key(M::COMMAND, K::Z) { self.step = -1; }
        });
        if self.tool != Tool::Layout { self.before = None; } else if self.before.is_none() { self.before = Some(self.c.keys.clone()); }
        egui::SidePanel::right("controls").min_width(340.0).show(ctx, |ui| { egui::ScrollArea::vertical().show(ui, |ui| self.controls(ui)); });
        egui::CentralPanel::default().show(ctx, |ui| {
            let avail = ui.available_size();
            let u = (avail.x / W).min(avail.y / CANVAS_H);
            let (resp, painter) = ui.allocate_painter(Vec2::new(W * u, CANVAS_H * u), Sense::click_and_drag());
            let origin = resp.rect.min;
            let rect = |k: &Key| Rect::from_min_size(origin + Vec2::new(k.x, k.y) * u, Vec2::new(k.w, k.h) * u).shrink(2.0);
            let at = |keys: &[Key], p: Pos2| keys.iter().rposition(|k| rect(k).contains(p));
            if self.tool == Tool::Layout {
                let len = self.c.keys.len();
                self.sel.retain(|&i| i < len);
                let current = self.single().map(|i| rect(&self.c.keys[i]));
                let hover = resp.hover_pos().and_then(|p| current.map(|r| edges(r, p, u)));
                let shown = if resp.dragged() { self.grab.as_ref().map(|g| g.0) } else { hover };
                use egui::CursorIcon as C;
                if let Some(e) = shown.filter(|&e| e != 0) {
                    ctx.set_cursor_icon(match e { 1 | 2 => C::ResizeHorizontal, 4 | 8 => C::ResizeVertical, 5 | 10 => C::ResizeNwSe, _ => C::ResizeNeSw });
                }
                let origin_p = ctx.input(|i| i.pointer.press_origin());
                let add = ctx.input(|i| i.modifiers.command || i.modifiers.shift);
                if resp.drag_started() || resp.clicked() {
                    if let Some(p) = origin_p.or(resp.interact_pointer_pos()) {
                        // edges only work on a single key that is already selected
                        let e = if add { 0 } else { current.map_or(0, |r| edges(r, p, u)) };
                        let hit = at(&self.c.keys, p);
                        self.grab = None;
                        self.marquee = None;
                        if add && resp.clicked() {
                            if let Some(i) = hit {
                                match self.sel.iter().position(|&s| s == i) { Some(n) => { self.sel.remove(n); } None => self.sel.push(i) }
                            }
                        } else if e == 0 {
                            match hit {
                                Some(i) if !add => if resp.clicked() || !self.sel.contains(&i) { self.sel = vec![i]; },
                                _ => {
                                    if !add { self.sel.clear(); }
                                    if resp.drag_started() { self.marquee = Some(p); }
                                }
                            }
                        }
                        if resp.drag_started() && self.marquee.is_none() {
                            self.grab = Some((e, self.sel.iter().map(|&i| { let k = &self.c.keys[i]; [k.x, k.y, k.w, k.h] }).collect()));
                        }
                        // 1/2, 4/5 (width only) and 1; larger only if that size already exists
                        let (mut ws, mut hs) = (vec![0.5, 0.8, 1.0], vec![0.5, 1.0]);
                        for k in self.c.keys.iter().chain(layout(self.c.iso).iter()).filter(|k| !(0x2000..0x2004).contains(&k.code)) {
                            if k.w > 1.01 { ws.push(k.w); }
                            if k.h > 1.01 { hs.push(k.h); }
                        }
                        self.sizes = (ws, hs);
                    }
                }
                if resp.dragged() && self.marquee.is_none() {
                    if let (Some((e, orig)), Some(a), Some(b)) = (&self.grab, origin_p, resp.interact_pointer_pos()) {
                        let (d, e) = ((b - a) / u, *e);
                        if orig.len() > 1 {
                            // the offset is snapped, so the keys keep their places relative to each other
                            for (&i, o) in self.sel.iter().zip(orig) {
                                if let Some(k) = self.c.keys.get_mut(i) { k.x = o[0] + snap(d.x); k.y = o[1] + snap(d.y); }
                            }
                        } else if let (Some(o), Some(k)) = (orig.first(), self.sel.first().and_then(|&i| self.c.keys.get_mut(i))) {
                            if e == 0 {
                                k.x = ((o[0] + d.x) * 20.0).round() / 20.0;
                                k.y = ((o[1] + d.y) * 20.0).round() / 20.0;
                            }
                            if e & 3 != 0 {
                                k.w = nearest(&self.sizes.0, o[2] + if e & 1 != 0 { -d.x } else { d.x });
                                if e & 1 != 0 { k.x = o[0] + o[2] - k.w; }
                            }
                            if e & 12 != 0 {
                                k.h = nearest(&self.sizes.1, o[3] + if e & 4 != 0 { -d.y } else { d.y });
                                if e & 4 != 0 { k.y = o[1] + o[3] - k.h; }
                            }
                        }
                    }
                }
            } else if resp.is_pointer_button_down_on() || resp.clicked() {
                if let Some(i) = resp.interact_pointer_pos().and_then(|p| at(&self.c.keys, p)) {
                    let (color, breathe, code) = (self.color, self.paint_breathes, self.c.keys[i].code);
                    let k = &mut self.c.keys[i];
                    match self.tool {
                        Tool::Paint if self.c.mode != Mode::Custom => {
                            let g = &mut self.c.games[(self.c.mode == Mode::Cs2) as usize];
                            g.retain(|x| x.0 != code);
                            if self.brush != [0; 3] { g.push((code, self.brush)); }
                        }
                        Tool::Paint => match zone(code).map(|i| &mut self.c.zones[i]).filter(|z| z.own) {
                            Some(z) => z.color = color,
                            None => { k.paint = Some(color); k.breathe = breathe; }
                        },
                        Tool::Erase => { k.paint = None; k.locked = false; }
                        _ => if ctx.input(|i| i.pointer.primary_pressed()) { self.press(code, t) },
                    }
                }
            }
            if self.tool != Tool::Layout { self.marquee = None; }
            let area_box = self.marquee.zip(ctx.input(|i| i.pointer.latest_pos())).map(|(a, b)| Rect::from_two_pos(a, b));
            if let Some(area) = area_box {
                if !ctx.input(|i| i.pointer.primary_down()) {
                    for (i, k) in self.c.keys.iter().enumerate() { if rect(k).intersects(area) && !self.sel.contains(&i) { self.sel.push(i); } }
                    self.marquee = None;
                }
            }
            let logo = self.c.keys.iter().find(|k| k.code == 0x2003).map(rect).and_then(|area| {
                let logo = self.logo.as_mut()?;
                let size = logo.tree.size();
                let fit = Vec2::new(size.width(), size.height()) * (area.width() / size.width()).min(area.height() / size.height());
                let height = (fit.y * ctx.pixels_per_point()).round().clamp(1.0, 2048.0) as u32;
                Some((logo.mask(ctx, height)?, Rect::from_center_size(area.center(), fit)))
            });
            for (i, k) in self.c.keys.iter().enumerate() {
                let [r, g, b] = self.color_of(k, t);
                let area = rect(k);
                let logo = logo.as_ref().filter(|_| k.code == 0x2003);
                if let Some((tex, fit)) = logo {
                    painter.image(tex.id(), *fit, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::from_rgb(r, g, b));
                } else {
                    painter.rect_filled(area, 5.0, Color32::from_rgb(r, g, b));
                }
                let selected = self.tool == Tool::Layout && (self.sel.contains(&i) || area_box.is_some_and(|b| rect(k).intersects(b)));
                if selected || k.locked || self.tool == Tool::Layout { painter.rect_stroke(area, 5.0, Stroke::new(if selected { 3.0_f32 } else { 1.0_f32 }, Color32::WHITE)); }
                if logo.is_some() { continue; }
                let bright = 0.3 * r as f32 + 0.59 * g as f32 + 0.11 * b as f32 > 110.0;
                painter.text(area.center(), egui::Align2::CENTER_CENTER, label(self.c.legend, k),
                    egui::FontId::proportional((u * 0.24).round().max(1.0)), if bright { Color32::BLACK } else { Color32::WHITE });
            }
            if let Some(area) = area_box.filter(|_| self.marquee.is_some()) {
                ui.painter().rect_stroke(area, 0.0, Stroke::new(1.0_f32, Color32::LIGHT_BLUE));
            }
        });
        self.send_lights(t);
        if matches!(self.output, Output::Off | Output::Preview) && self.output != self.saved_state {
            self.saved_state = self.output;
            let _ = std::fs::write(state_file(), if self.output == Output::Off { "off" } else { "on" });
        }
        if let (Ok(mut shared), Ok(cfg)) = (self.shared.lock(), serde_json::to_string(&self.c)) { *shared = cfg; }
        // undo history: one step per finished change
        if self.step != 0 {
            let (from, to) = if self.step < 0 { (&mut self.undo, &mut self.redo) } else { (&mut self.redo, &mut self.undo) };
            if let Some(s) = from.pop() {
                if let Ok(c) = serde_json::from_str(&s) { to.push(std::mem::replace(&mut self.now, s)); self.c = c; self.sel.clear(); }
            }
            self.step = 0;
        } else if !ctx.input(|i| i.pointer.any_down()) {
            if let Ok(s) = serde_json::to_string(&self.c) {
                if s != self.now {
                    let old = std::mem::replace(&mut self.now, s);
                    if !old.is_empty() { self.undo.push(old); self.redo.clear(); }
                    if self.undo.len() > 200 { self.undo.remove(0); }
                }
            }
        }
        ctx.request_repaint_after(std::time::Duration::from_millis(33));
    }
}

/// No window: the tray icon, and the lights as last set.
fn background(state: Output) -> ! {
    tray::start(false);
    let mut app = App::new();
    app.output = state;
    let start = std::time::Instant::now();
    loop {
        let t = start.elapsed().as_secs_f64();
        if tray::QUIT.load(std::sync::atomic::Ordering::SeqCst) {
            app.quit();
        }
        app.tray_sound();
        while let Ok(code) = app.rx.try_recv() { app.press(code, t); }
        if t >= app.next_check { (app.steelseries, app.next_check) = (win::steelseries(), t + 2.0); }
        if app.steelseries.is_empty() { app.animate(t); app.send_lights(t); } else { app.link = None; }
        std::thread::sleep(std::time::Duration::from_millis(33));
    }
}

fn main() -> eframe::Result {
    // only one copy may drive the lights, also at sign-in: the newest one wins
    let old = tray::close_copies(false);
    let has = |flag: &str| std::env::args().any(|a| a == flag);
    let show = has("--show"); // "Open" in the tray menu
    let state = saved_state().unwrap_or(if old.any && !show { Output::Preview } else { Output::Idle });
    if has("--background") || (!show && minimized_file().exists()) { background(state); }
    tray::start(true);
    let mut viewport = egui::ViewportBuilder::default().with_inner_size([1300.0, 700.0]).with_min_inner_size([900.0, 500.0]);
    if let Some(icon) = window_icon() { viewport = viewport.with_icon(std::sync::Arc::new(icon)); }
    let options = eframe::NativeOptions { viewport, vsync: false, ..Default::default() };
    let result = eframe::run_native(TITLE, options, Box::new(move |cc| {
        cc.egui_ctx.set_visuals(egui::Visuals::dark());
        let mut app = App::new();
        app.output = state;
        if old.stuck { app.light_msg = "Another copy is running that Windows would not close. End it in Task Manager.".into(); }
        let shared = app.shared.clone();
        std::thread::spawn(move || loop {
            std::thread::sleep(std::time::Duration::from_millis(200));
            if !win::minimized(TITLE) { continue; }
            let Some(cfg) = shared.lock().ok().map(|s| s.clone()) else { continue };
            if !cfg.is_empty() && to_tray(&cfg) { tray::exit(); }
        });
        Ok(Box::new(app))
    }));
    tray::remove();
    result
}
