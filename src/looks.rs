// Looks that bring their own colors. p is in key units, s is time times speed.
use eframe::egui::{ecolor::Hsva, Color32, Pos2};
type Rgb = [u8; 3];
use crate::mix;
fn hash(v: f32) -> f32 { ((v * 12.9898).sin() * 43758.547).rem_euclid(1.0) }
fn hsv(h: f32, s: f32, v: f32) -> Rgb { let c = Color32::from(Hsva::new(h, s, v, 1.0)); [c.r(), c.g(), c.b()] }

/// A dark storm; a jagged bolt at x strikes `age` seconds ago and flickers twice.
pub fn thunder(p: Pos2, s: f32, age: f32, x: f32) -> Rgb {
    let cloud = 0.5 + 0.25 * (p.x * 0.5 + s * 0.7).sin() + 0.25 * (p.x * 0.23 - p.y * 0.8 - s * 0.4).sin();
    let sky = mix([0, 0, 8], [8, 14, 55], cloud);
    let flash = if age < 0.08 { 1.0 } else if age < 0.15 { 0.15 } else if age < 0.23 { 0.85 } else { (-(age - 0.23) / 0.25).exp() * 0.6 };
    let bolt = x + (1..=p.y.clamp(0.0, 6.0) as i32).map(|row| (hash(x + row as f32) - 0.5) * 2.6).sum::<f32>();
    let near = if p.y < 6.0 { (-((p.x - bolt) / 0.7).powi(2)).exp() } else { 0.0 };
    mix(mix(sky, [90, 110, 210], flash * 0.55), [235, 240, 255], flash * near)
}

/// The sun with five planets on flattened orbits.
pub fn solar(p: Pos2, s: f32) -> Rgb {
    let (dx, dy) = (p.x - 7.25, p.y - 2.75);
    let d = (dx * dx + dy * dy * 2.2).sqrt();
    let mut out = mix([0; 3], [150, 160, 200], ((s * 1.5 + hash(p.x + p.y * 31.0) * 40.0).sin() - 0.93).max(0.0) * 6.0);
    out = mix(out, [255, 70, 0], (2.4 - d).clamp(0.0, 1.0));
    out = mix(out, [255, 200 + (30.0 * (s * 4.0).sin()) as u8, 20], (1.5 - d).clamp(0.0, 1.0));
    for (i, (r, color)) in [(2.8, [190, 190, 190]), (4.0, [255, 150, 40]), (5.4, [0, 110, 255]), (6.8, [255, 20, 0]), (9.0, [170, 80, 255])].into_iter().enumerate() {
        let a = s * 9.0 / (r * f32::sqrt(r)) + i as f32 * 2.3;
        let off = (p.x - 7.25 - r * a.cos()).hypot((p.y - 2.75 - (r * 0.55).min(2.6) * a.sin()) * 1.2);
        out = mix(out, color, (-(off / 0.75).powi(4)).exp());
    }
    out
}

/// The sun's surface, with a flare erupting at x from the bottom.
pub fn flare(p: Pos2, s: f32, age: f32, x: f32) -> Rgb {
    let heat = 0.5 + 0.25 * (p.x * 1.1 + s * 2.3).sin() * (p.y * 1.7 - s * 1.9).sin() + 0.25 * (p.x * 0.4 - p.y * 0.9 + s).sin();
    let surface = mix([70, 0, 0], [255, 70, 0], heat);
    let off = (p.x - x).hypot((p.y - 5.5) * 1.6) - age * 6.0;
    let fade = (1.0 - age / 2.2).max(0.0);
    let ring = (-(off / 1.1).powi(2)).exp() * fade;
    mix(mix(surface, [255, 190, 0], ring * 1.5), [255, 255, 210], (ring - 0.5).max(0.0) * 2.0)
}

/// Slow luminous mist from teal to violet with soft white glints.
pub fn ether(p: Pos2, s: f32) -> Rgb {
    let a = (p.x * 0.35 + s * 0.9).sin() + (p.y * 0.6 - s * 0.7).sin();
    let b = (p.x * 0.6 - p.y * 0.4 + s * 1.3).sin();
    let mist = hsv(0.62 + a * 0.08, 0.75 - 0.25 * b.max(0.0), 0.55 + 0.35 * b);
    let glint = (1.0 - ((s * 0.25 + hash(p.x * 3.0 + p.y * 17.0) * 9.0).fract() - 0.5).abs() * 12.0).max(0.0);
    mix(mist, [235, 250, 255], glint)
}
