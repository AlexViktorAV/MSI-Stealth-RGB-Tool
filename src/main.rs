// The laptop's lights are only written to when "Lights" is switched on in the window.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod lights;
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
enum Anim { None, #[serde(alias = "Horizontal", alias = "Vertical")] Breathe, Droplets, Plasma, Fire, Rain, Stars, Scanner }
#[derive(Serialize, Deserialize, PartialEq, Clone, Copy)]
enum Press { Off, OnlyKey, Glow, Ripple, Cross }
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
enum Mode { Custom, White, Lol, Cs2 }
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
enum Output { Off, Red, Green, Blue, Preview, Zone }
#[derive(PartialEq, Clone, Copy)]
enum Tool { Paint, Lock, Erase, Press, Layout }

#[derive(Serialize, Deserialize)]
#[serde(default)]
struct Cfg {
    #[serde(default)] version: u32, // older files get the current German layout once
    keys: Vec<Key>, legend: isize, // 0 = QWERTY, 1 = QWERTZ, else a Windows layout handle
    iso: bool, gradient: bool, rows: [Rgb; 6], numpad_own: bool, numpad: Rgb, angle: f32, spread: f32, drift: f32, skip_from: f32, skip_width: f32,
    anim: Anim, dir: u8, split: bool, split_at: f32, anim_speed: f32, linear: bool, anim_painted: bool, press: Press, fx: Rgb,
    ripple_reach: f32, sleep: bool, strokes: u32, fade_in: f32, hold: f32, fade_out: f32,
    zones: [Zone; 4],
    mode: Mode, white: Rgb, white_numpad: bool, games: [Vec<(u32, Rgb)>; 2],
}
impl Default for Cfg {
    fn default() -> Self {
        Cfg { version: 4, keys: layout(true), legend: 1, iso: true, gradient: true,
            rows: [[255, 0, 60], [255, 120, 0], [255, 220, 0], [0, 220, 90], [0, 140, 255], [150, 60, 255]],
            numpad_own: false, numpad: [0, 220, 220], angle: 0.0, spread: 1.0, drift: 0.05, skip_from: 0.25, skip_width: 0.0,
            anim: Anim::None, dir: 0, split: false, split_at: 0.5, anim_speed: 0.5, linear: false, anim_painted: false, press: Press::Off, fx: [255; 3],
            ripple_reach: 15.0, sleep: false, strokes: 1, fade_in: 0.5, hold: 5.0, fade_out: 2.0, zones: [Zone::default(); 4],
            mode: Mode::Custom, white: [255; 3], white_numpad: true, games: [game_keys(false), game_keys(true)] }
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
fn center(k: &Key) -> Pos2 { Pos2::new(k.x + k.w / 2.0, k.y + k.h / 2.0) }
fn file() -> std::path::PathBuf { std::path::PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default()).join("msi_rgb_tool.json") }

fn logo_file() -> std::path::PathBuf { file().with_file_name("msi_rgb_tool_logo.svg") }

/// The built-in lid logo. An SVG dropped onto the window replaces it.
const LOGO: &[u8] = include_bytes!("../assets/msi_logo.svg");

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
    autostart: bool,
    tab: usize,
    logo: Option<Logo>,
    found: Vec<lights::Found>, link: Option<lights::Link>, output: Output, zone: u8, light_msg: String, // never saved: off at every start
    steelseries: Vec<u32>, next_check: f64, kill_failed: bool,
    c: Cfg, tool: Tool, color: Rgb, paint_breathes: bool,
    rx: std::sync::mpsc::Receiver<u32>, installed: Vec<(isize, String)>,
    pressed: std::collections::HashMap<u32, f64>, ripples: Vec<(Pos2, f64)>,
    last: f64, awake: f64, count: u32, next_drop: f64, seed: u32,
    sel: Vec<usize>, marquee: Option<Pos2>, grab: Option<(u8, Vec<[f32; 4]>)>, sizes: (Vec<f32>, Vec<f32>), unmapped: Option<u32>, rebind: bool, status: String,
    undo: Vec<String>, redo: Vec<String>, now: String, step: i8, before: Option<Vec<Key>>,
}

impl App {
    /// The selected key, if exactly one is selected.
    fn single(&self) -> Option<usize> { match self.sel[..] { [i] => Some(i), _ => None } }

    fn new() -> Self {
        let mut c: Cfg = std::fs::read_to_string(file()).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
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
        let logo = std::fs::read(logo_file()).ok().and_then(|d| Logo::parse(&d).ok()).or_else(|| Logo::parse(LOGO).ok());
        App { autostart: { let on = win::startup(); if on { win::set_startup(true); } on }, tab: 0, steelseries: Vec::new(), next_check: 0.0, kill_failed: false, found: lights::scan(), link: None, output: Output::Off, zone: 0, light_msg: String::new(), logo, c, tool: Tool::Paint, color: [255; 3], paint_breathes: false, rx: win::watch(), installed: win::layouts(),
            pressed: Default::default(), ripples: Vec::new(), last: -1e9, awake: 0.0, count: 0, next_drop: 0.0, seed: 7,
            sel: Vec::new(), marquee: None, grab: None, sizes: Default::default(), unmapped: None, rebind: false, status: String::new(), undo: Vec::new(), redo: Vec::new(), now: String::new(), step: 0, before: None }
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
        let mut known = false;
        for k in self.c.keys.iter().filter(|k| k.code == code) { self.ripples.push((center(k), t)); known = true; }
        if !known { self.unmapped = Some(code); }
    }

    fn envelope(&self, age: f64) -> f32 { (1.0 - (age as f32 - self.c.hold) / self.c.fade_out).clamp(0.0, 1.0).powi(2) }

    fn ripple(&self, mut out: Rgb, p: Pos2, t: f64, cross: bool) -> Rgb {
        for &(pos, start) in &self.ripples {
            if cross && (p.x - pos.x).abs() > 0.6 && (p.y - pos.y).abs() > 0.5 { continue; }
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
                let h = hash(p.x + p.y * 31.0);
                let spark = (1.0 - ((s * 0.4 + h * 7.0).fract() - 0.5).abs() * 9.0).max(0.0);
                mix(mix([0; 3], base, 0.15), self.c.fx, spark)
            }
            Anim::Scanner => {
                let x = (1.0 - ((s * 0.5).fract() * 2.0 - 1.0).abs()) * W;
                mix([0; 3], base, 0.05 + 0.95 * (-((p.x - x) / 1.5).powi(2)).exp())
            }
            _ => base,
        }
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
            Press::Ripple | Press::Cross => out = self.ripple(out, p, t, z.press == Press::Cross),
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
            Mode::White => return if numpad && !c.white_numpad { [0; 3] } else { c.white },
            m => return c.games[(m == Mode::Cs2) as usize].iter().find(|g| g.0 == k.code).map_or([0; 3], |g| g.1),
        }
        let mut out = if let Some(col) = k.paint { col }
            else if numpad && c.numpad_own { c.numpad }
            else if c.gradient && !k.locked {
                let (s, co) = c.angle.to_radians().sin_cos();
                let mut h = ((p.x / W * co + p.y / H * s) / (co + s) * c.spread + (t * c.drift as f64).fract() as f32).rem_euclid(1.0);
                if c.skip_width > 0.0 { h = (c.skip_from + c.skip_width + h * (1.0 - c.skip_width)).rem_euclid(1.0); }
                let rgb = Color32::from(Hsva::new(h, 1.0, 1.0, 1.0));
                [rgb.r(), rgb.g(), rgb.b()]
            } else { c.rows[((k.y + 0.5).max(0.0) as usize).min(5)] };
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
        match c.press {
            Press::OnlyKey => out = mix([0; 3], out, self.pressed.get(&k.code).map_or(0.0, |&s| self.envelope(t - s))),
            Press::Glow => out = mix(out, c.fx, self.pressed.get(&k.code).map_or(0.0, |&s| self.envelope(t - s))),
            _ => {}
        }
        if matches!(c.press, Press::Ripple | Press::Cross) || c.anim == Anim::Droplets {
            out = self.ripple(out, p, t, c.press == Press::Cross);
        }
        if c.sleep {
            out = mix([0; 3], out, self.awake_level(t));
        }
        out
    }

    /// Droplets appear and old ripples go.
    fn animate(&mut self, t: f64) {
        if self.c.anim == Anim::Droplets && t >= self.next_drop && !self.c.keys.is_empty() {
            self.seed ^= self.seed << 13; self.seed ^= self.seed >> 17; self.seed ^= self.seed << 5;
            self.ripples.push((center(&self.c.keys[self.seed as usize % self.c.keys.len()]), t));
            self.next_drop = t + 0.3 / self.c.anim_speed as f64;
        }
        self.ripples.retain(|r| t - r.1 < self.c.ripple_reach as f64 / 10.0);
    }

    /// Hands the current colors to the sending thread.
    fn send_lights(&mut self, t: f64) {
        let solid = match self.output {
            Output::Off => { self.link = None; return; }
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

    fn controls(&mut self, ui: &mut egui::Ui) {
        let usable = self.found.iter().any(|f| f.kind.is_some());
        ui.horizontal(|ui| {
            ui.strong("Laptop lights");
            ui.add_enabled_ui(usable, |ui| for (v, n) in [(Output::Off, "Off"), (Output::Preview, "On")] {
                if ui.selectable_value(&mut self.output, v, n).clicked() { (self.light_msg, self.link) = (String::new(), None); }
            });
        });
        if self.output == Output::Preview { ui.label("Closing the window keeps the lights running."); }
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
        ui.separator();
        ui.horizontal(|ui| for (i, n) in ["Look", "Typing", "Pads & logo", "Setup"].into_iter().enumerate() {
            if ui.selectable_value(&mut self.tab, i, n).clicked() {
                self.tool = if i == 1 { Tool::Press } else { Tool::Paint };
                self.sel.clear();
            }
        });
        ui.separator();
        match self.tab { 0 => self.look_tab(ui), 1 => self.typing_tab(ui), 2 => self.zones_tab(ui), _ => self.setup_tab(ui) }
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
        // the number is the scroll speed for plain colors, else the animation speed
        ui.horizontal_wrapped(|ui| for (n, mode, anim, v) in [("My colors", Mode::Custom, Anim::None, 0.0), ("Rainbow wave", Mode::Custom, Anim::None, 0.25), ("White", Mode::White, Anim::None, 0.0),
            ("Breathing / wave", Mode::Custom, Anim::Breathe, 0.25), ("Droplets", Mode::Custom, Anim::Droplets, 0.5), ("Aurora", Mode::Custom, Anim::Plasma, 0.4), ("Fire", Mode::Custom, Anim::Fire, 1.0),
            ("Matrix rain", Mode::Custom, Anim::Rain, 0.8), ("Twinkle", Mode::Custom, Anim::Stars, 0.5), ("Scanner", Mode::Custom, Anim::Scanner, 0.6), ("League of Legends", Mode::Lol, Anim::None, 0.0), ("CS2", Mode::Cs2, Anim::None, 0.0)] {
            let on = c.mode == mode && (mode != Mode::Custom || c.anim == anim && (anim != Anim::None || (c.gradient && c.drift > 0.0) == (v > 0.0)));
            if ui.selectable_label(on, n).clicked() && !on {
                c.mode = mode;
                if mode == Mode::Custom {
                    c.anim = anim;
                    if anim == Anim::None { c.drift = v; c.gradient |= v > 0.0; } else { c.anim_speed = v; c.dir = 0; }
                }
            }
        });
        ui.separator();
        match c.mode {
            Mode::Custom => {}
            Mode::White => {
                ui.horizontal(|ui| { ui.label("Tone"); ui.color_edit_button_srgb(&mut c.white); });
                ui.checkbox(&mut c.white_numpad, "numpad lit too");
                return;
            }
            mode => {
                ui.label("Only the game's keys are lit. Click keys on the left to add, recolor or erase them.");
                if self.tool != Tool::Erase { self.tool = Tool::Paint; }
                ui.horizontal(|ui| {
                    ui.selectable_value(&mut self.tool, Tool::Paint, "Paint");
                    ui.selectable_value(&mut self.tool, Tool::Erase, "Erase");
                    ui.color_edit_button_srgb(&mut self.color);
                });
                let cs = mode == Mode::Cs2;
                if ui.button("Reset to default keys").clicked() { c.games[cs as usize] = game_keys(cs); }
                return;
            }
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
        ui.heading("Base colors");
        if matches!(c.anim, Anim::Plasma | Anim::Fire | Anim::Rain) { ui.label("This animation brings its own colors."); return; }
        ui.horizontal(|ui| { ui.selectable_value(&mut c.gradient, true, "Rainbow gradient"); ui.selectable_value(&mut c.gradient, false, "One color per row"); });
        if c.gradient {
            ui.add(egui::Slider::new(&mut c.angle, 0.0..=90.0).text("tilt (0 = across, 90 = down)"));
            ui.add(egui::Slider::new(&mut c.spread, 0.0..=3.0).text("rainbow repeats"));
            ui.add(egui::Slider::new(&mut c.drift, 0.0..=1.0).text("scroll speed"));
            egui::CollapsingHeader::new("Leave out some colors").show(ui, |ui| {
                ui.add(egui::Slider::new(&mut c.skip_width, 0.0..=0.9).text("how much"));
                ui.add(egui::Slider::new(&mut c.skip_from, 0.0..=1.0).text("starting at hue"));
            });
        }
        if !c.gradient || c.keys.iter().any(|k| k.locked) { ui.horizontal(|ui| { ui.label("Rows"); for r in &mut c.rows { ui.color_edit_button_srgb(r); } }); }
        ui.horizontal(|ui| { ui.checkbox(&mut c.numpad_own, "Separate numpad color"); if c.numpad_own { ui.color_edit_button_srgb(&mut c.numpad); } });
        ui.separator();
        ui.heading("Paint keys");
        ui.horizontal(|ui| for (v, n) in [(Tool::Paint, "Paint"), (Tool::Erase, "Erase"), (Tool::Lock, "Use row color")] { ui.selectable_value(&mut self.tool, v, n); });
        if self.tool == Tool::Paint { ui.horizontal(|ui| { ui.color_edit_button_srgb(&mut self.color); ui.checkbox(&mut self.paint_breathes, "painted keys breathe"); }); }
    }

    fn typing_tab(&mut self, ui: &mut egui::Ui) {
        let c = &mut self.c;
        if c.mode != Mode::Custom { ui.label("Typing effects are off while White or a game look is selected."); return; }
        ui.heading("When you press a key");
        for (v, n) in [(Press::Off, "Nothing"), (Press::OnlyKey, "Only pressed keys light up"), (Press::Glow, "Pressed key glows"), (Press::Ripple, "Ripple"), (Press::Cross, "Crosshair")] { ui.radio_value(&mut c.press, v, n); }
        let own = |f: &dyn Fn(&Zone) -> bool| c.zones.iter().any(|z| z.own && f(z));
        let waves = matches!(c.press, Press::Ripple | Press::Cross) || c.anim == Anim::Droplets || own(&|z| matches!(z.press, Press::Ripple | Press::Cross));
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
            if ui.button("Rescan").clicked() { (self.output, self.link, self.found) = (Output::Off, None, lights::scan()); }
        });
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        let t = ctx.input(|i| i.time);
        // closing with the lights on: save, and leave a windowless copy running them
        if self.output == Output::Preview && ctx.input(|i| i.viewport().close_requested()) {
            let saved = serde_json::to_string(&self.c).ok().and_then(|s| std::fs::write(file(), s).ok());
            if saved.is_some() { if let Ok(exe) = std::env::current_exe() { let _ = std::process::Command::new(exe).arg("--background").spawn(); } }
            self.output = Output::Off; // only once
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
                        Tool::Paint | Tool::Erase | Tool::Lock if self.c.mode == Mode::White => {}
                        Tool::Paint | Tool::Erase if self.c.mode != Mode::Custom => {
                            let g = &mut self.c.games[(self.c.mode == Mode::Cs2) as usize];
                            g.retain(|x| x.0 != code);
                            if self.tool == Tool::Paint { g.push((code, color)); }
                        }
                        Tool::Paint => match zone(code).map(|i| &mut self.c.zones[i]).filter(|z| z.own) {
                            Some(z) => z.color = color,
                            None => { k.paint = Some(color); k.breathe = breathe; }
                        },
                        Tool::Lock => k.locked = true,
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

/// No window: the saved look, animated until the tool is opened again.
fn background() -> ! {
    let mut app = App::new();
    app.output = Output::Preview;
    let start = std::time::Instant::now();
    loop {
        let t = start.elapsed().as_secs_f64();
        while let Ok(code) = app.rx.try_recv() { app.press(code, t); }
        if t >= app.next_check { (app.steelseries, app.next_check) = (win::steelseries(), t + 2.0); }
        if app.steelseries.is_empty() { app.animate(t); app.send_lights(t); } else { app.link = None; }
        std::thread::sleep(std::time::Duration::from_millis(33));
    }
}

fn main() -> eframe::Result {
    if std::env::args().any(|a| a == "--background") { background(); }
    // only one copy may drive the lights
    let others = win::others();
    let took_over = !others.is_empty();
    win::kill(&others);
    let options = eframe::NativeOptions { viewport: egui::ViewportBuilder::default().with_inner_size([1300.0, 700.0]).with_min_inner_size([900.0, 500.0]), vsync: false, ..Default::default() };
    eframe::run_native("MSI RGB Tool", options, Box::new(move |cc| {
        cc.egui_ctx.set_visuals(egui::Visuals::dark());
        let mut app = App::new();
        if took_over || std::env::args().any(|a| a == "--on") { app.output = Output::Preview; }
        Ok(Box::new(app))
    }))
}
