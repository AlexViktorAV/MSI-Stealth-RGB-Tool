// Small synthesized sounds, mixed on their own thread. No sound files.
use std::{sync::mpsc, time::{Duration, Instant}};
use windows_sys::Win32::Media::Audio::*;

#[derive(Clone, Copy, PartialEq)]
pub enum Theme { Plain, Thunder, Solar, Flare, Ether, Fire, Matrix, Aurora, Water }
pub enum Cue { Key, Burst, Strike(f32, f32) } // Strike: how far 0..1, seconds until it is heard
enum Msg { Play(Theme, Cue, f32), Ambient(Option<Theme>, f32), Master(f32), Stop }
const RATE: f32 = 22050.0;
const FADE: f32 = 3.0; // seconds to fade in after sound is switched on
const WARM: Duration = Duration::from_secs(60); // the output stays open this long in silence, so the next sound is not late

struct Voice { t: f32, freq: f32, sweep: f32, tone: f32, noise: f32, k: f32, low: f32, phase: f32, attack: f32, decay: f32, gain: f32, strike: u32, lead: bool, dying: bool }

/// freq Hz, sweep (share per second), tone level, noise level, low pass 0..1, attack s, decay s, delay s
fn voice(v: &mut Vec<Voice>, freq: f32, sweep: f32, tone: f32, noise: f32, k: f32, attack: f32, decay: f32, delay: f32) {
    if v.len() < 64 { v.push(Voice { t: -delay, freq, sweep, tone, noise, k, low: 0.0, phase: 0.0, attack, decay, gain: 1.0, strike: 0, lead: false, dying: false }); }
}

fn add(v: &mut Vec<Voice>, theme: Theme, cue: Cue, r: f32) {
    let note = [1.0, 1.125, 1.25, 1.5, 1.6667][(r * 4.99) as usize]; // pentatonic
    match (cue, theme) {
        (Cue::Key, Theme::Plain) => voice(v, 1700.0 + r * 300.0, 0.0, 0.12, 0.25, 0.5, 0.001, 0.012, 0.0),
        (Cue::Key, Theme::Thunder | Theme::Water) => voice(v, 420.0 + r * 380.0, 9.0, 0.3, 0.0, 1.0, 0.002, 0.035, 0.0),
        (Cue::Key, Theme::Solar) => voice(v, 523.0 * note, 0.0, 0.2, 0.0, 1.0, 0.005, 0.22, 0.0),
        (Cue::Key, Theme::Aurora) => voice(v, 1046.0 * note, 0.0, 0.12, 0.0, 1.0, 0.01, 0.3, 0.0),
        (Cue::Key, Theme::Ether) => { voice(v, 660.0 * note, 0.0, 0.12, 0.0, 1.0, 0.03, 0.55, 0.0); voice(v, 1320.0 * note, 0.003, 0.05, 0.0, 1.0, 0.05, 0.7, 0.0); }
        (Cue::Key, Theme::Fire | Theme::Flare) => voice(v, 0.0, 0.0, 0.0, 0.3 + r * 0.3, 0.45, 0.001, 0.008 + r * 0.02, 0.0),
        (Cue::Key, Theme::Matrix) => voice(v, 900.0 * note, -2.0, 0.14, 0.0, 1.0, 0.002, 0.03, 0.0),
        (Cue::Strike(far, delay), _) => {
            let mut x = r;
            let mut next = move || { x = (x * 97.31 + 0.1379).fract(); x };
            let near = 1.0 - far;
            if far < 0.6 { // close: a sharp crack and the tearing after it
                voice(v, 0.0, 0.0, 0.0, 0.6 * near, 0.8 - far, 0.001, 0.04, delay);
                voice(v, 0.0, 0.0, 0.0, 0.45 * near, 0.25, 0.004, 0.16, delay + 0.03);
            }
            // the thump, duller and softer the farther away
            voice(v, 0.0, 0.0, 0.0, 0.25 + 0.4 * near, 0.015 + 0.06 * near, 0.01 + 0.25 * far, 0.2 + 0.2 * far, delay + 0.05);
            if next() < 0.45 { return; } // short: a single strike
            // long: it keeps rolling, a different way each time
            let rolls = 3 + (next() * 6.0) as u32;
            let mut at = delay + 0.2;
            for i in 0..rolls {
                let level = (0.2 + 0.4 * next()) * (1.0 - 0.45 * far) * (1.0 - 0.6 * i as f32 / rolls as f32);
                voice(v, 0.0, 0.0, 0.0, level, 0.012 + 0.04 * near * next(), 0.05 + 0.25 * next(), 0.35 + 0.8 * next(), at);
                at += 0.2 + 0.5 * next();
            }
            voice(v, 38.0 + 18.0 * next(), -0.1, 0.1 + 0.1 * near, 0.0, 1.0, 0.15, 1.2, delay + 0.1);
        }
        (Cue::Burst, Theme::Flare) => voice(v, 0.0, 0.0, 0.0, 0.25, 0.07, 0.5, 0.7, 0.0),
        (Cue::Burst, _) => add(v, theme, Cue::Key, r),
    }
}

pub struct Player { tx: mpsc::Sender<Msg>, ambient: (Option<Theme>, u16), master: Option<u16> }

impl Player {
    pub fn new() -> Self {
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || unsafe { run(rx) });
        Player { tx, ambient: (None, 0), master: None }
    }
    pub fn play(&self, theme: Theme, cue: Cue, volume: f32) { let _ = self.tx.send(Msg::Play(theme, cue, volume)); }
    /// The master volume, live. None is the hard off: everything playing or waiting is dropped.
    pub fn master(&mut self, volume: Option<f32>) {
        let now = volume.map(|v| (v * 1000.0) as u16);
        if now == self.master { return; }
        self.master = now;
        if volume.is_none() { self.ambient = (None, 0); }
        let _ = self.tx.send(volume.map_or(Msg::Stop, Msg::Master));
    }
    pub fn ambient(&mut self, theme: Option<Theme>, volume: f32) {
        let now = (theme, (volume * 1000.0) as u16);
        if now != self.ambient { self.ambient = now; let _ = self.tx.send(Msg::Ambient(theme, volume)); }
    }
}

unsafe fn close(device: &mut HWAVEOUT, headers: &mut [WAVEHDR]) {
    if device.is_null() { return; }
    waveOutReset(*device);
    for h in headers { waveOutUnprepareHeader(*device, h, std::mem::size_of::<WAVEHDR>() as u32); }
    waveOutClose(*device);
    *device = std::ptr::null_mut();
}

unsafe fn run(rx: mpsc::Receiver<Msg>) {
    let (mut voices, mut ambient, mut volume) = (Vec::<Voice>::new(), None::<Theme>, 0.3f32); // the last is the ambience volume
    let (mut master, mut strikes, mut latest) = (0.3f32, 0u32, 0u32);
    let (mut seed, mut time, mut low, mut idle) = (7u32, 0.0f32, 0.0f32, Instant::now());
    let mut random = move || { seed ^= seed << 13; seed ^= seed >> 17; seed ^= seed << 5; seed as f32 / u32::MAX as f32 };
    let (mut on, mut fade) = (false, 0.0f32);
    let mut device: HWAVEOUT = std::ptr::null_mut();
    let mut buffers = vec![[0i16; 512]; 3];
    let mut headers: Vec<WAVEHDR> = (0..3).map(|_| std::mem::zeroed()).collect();
    let mut queued = [false; 3];
    let size = std::mem::size_of::<WAVEHDR>() as u32;
    loop {
        // nothing open, nothing to play and no need to be ready: wait without using any time
        let first = if device.is_null() && ambient.is_none() && voices.is_empty() && !(on && idle.elapsed() < WARM) { match rx.recv() { Ok(m) => Some(m), Err(_) => return } } else { None };
        for msg in first.into_iter().chain(rx.try_iter()) {
            match msg {
                Msg::Play(theme, cue, gain) => {
                    let n = voices.len();
                    let strike = matches!(cue, Cue::Strike(..));
                    add(&mut voices, theme, cue, random());
                    for x in &mut voices[n..] { x.gain = gain; }
                    if strike {
                        strikes += 1;
                        for x in &mut voices[n..] { x.strike = strikes; }
                        if let Some(x) = voices.get_mut(n) { x.lead = true; }
                    }
                }
                Msg::Ambient(theme, v) => (ambient, volume) = (theme, v),
                Msg::Master(v) => {
                    master = v;
                    if !on { (on, idle) = (true, Instant::now()); } // switched on: open the output right away
                }
                Msg::Stop => { voices.clear(); (ambient, low, on, fade) = (None, 0.0, false, 0.0); close(&mut device, &mut headers); }
            }
        }
        if device.is_null() && ambient.is_none() && voices.is_empty() && !(on && idle.elapsed() < WARM) { continue; }
        if ambient.is_some() || !voices.is_empty() { idle = Instant::now(); }
        if device.is_null() {
            let format = WAVEFORMATEX { wFormatTag: WAVE_FORMAT_PCM as u16, nChannels: 1, nSamplesPerSec: RATE as u32, nAvgBytesPerSec: RATE as u32 * 2, nBlockAlign: 2, wBitsPerSample: 16, cbSize: 0 };
            if waveOutOpen(&mut device, WAVE_MAPPER, &format, 0, 0, CALLBACK_NULL) != 0 { device = std::ptr::null_mut(); voices.clear(); std::thread::sleep(Duration::from_secs(1)); continue; }
            for (h, b) in headers.iter_mut().zip(&mut buffers) {
                *h = std::mem::zeroed();
                (h.lpData, h.dwBufferLength) = (b.as_mut_ptr().cast(), 1024);
                waveOutPrepareHeader(device, h, size);
            }
            queued = [false; 3];
        } else if idle.elapsed() > WARM {
            close(&mut device, &mut headers);
            continue;
        }
        // a new strike takes over from the one before, so frequent lightning does not pile up and get louder
        if let Some(i) = voices.iter().position(|v| v.lead && v.t >= 0.0) {
            voices[i].lead = false;
            for v in &mut voices { if v.strike != 0 && v.strike == latest { v.dying = true; } }
            latest = voices[i].strike;
        }
        for i in 0..3 {
            if queued[i] && std::ptr::addr_of!(headers[i].dwFlags).read_unaligned() & WHDR_DONE == 0 { continue; }
            for sample in &mut buffers[i] {
                time += 1.0 / RATE;
                let white = random() * 2.0 - 1.0;
                let sine = |f: f32| (time * f * std::f32::consts::TAU).sin();
                let mut out = 0.0;
                let n = voices.len();
                match ambient {
                    Some(Theme::Thunder) => { low += (white - low) * 0.35; out += low * 0.06; if random() < 0.0004 { voice(&mut voices, 600.0 + random() * 900.0, 6.0, 0.05, 0.0, 1.0, 0.001, 0.02, 0.0); } }
                    Some(Theme::Solar) => out += (sine(55.0) + sine(82.5) * 0.6 + sine(110.3) * 0.3) * 0.04 * (1.0 + 0.3 * sine(0.11)),
                    Some(Theme::Flare) => { low += (white - low) * 0.02; out += low * 0.5; }
                    Some(Theme::Ether | Theme::Aurora) => out += (sine(220.0) * (1.0 + sine(0.13)) + sine(277.2) * (1.0 + sine(0.09)) + sine(330.0) * (1.0 + sine(0.07))) * 0.012,
                    Some(Theme::Fire) => { low += (white - low) * 0.03; out += low * 0.15; if random() < 0.0005 { voice(&mut voices, 0.0, 0.0, 0.0, random() * 0.3, 0.7, 0.001, 0.006, 0.0); } }
                    _ => {}
                }
                out *= volume;
                for x in &mut voices[n..] { x.gain = volume; }
                for v in &mut voices {
                    v.t += 1.0 / RATE;
                    if v.dying { v.gain *= 0.9998; }
                    if v.t < 0.0 { continue; }
                    v.phase += v.freq * (1.0 + v.sweep * v.t) / RATE;
                    v.low += (white - v.low) * v.k;
                    let envelope = (v.t / v.attack).min(1.0) * (-v.t / v.decay).exp();
                    out += v.gain * envelope * (v.tone * (v.phase * std::f32::consts::TAU).sin() + v.noise * v.low * ((2.0 - v.k) / v.k).sqrt());
                }
                fade = (fade + 1.0 / (FADE * RATE)).min(1.0);
                *sample = ((out * master * fade * fade).clamp(-1.0, 1.0) * 32000.0) as i16; // squared: an even rise by ear
            }
            voices.retain(|v| v.t < v.attack + v.decay * 6.0 && !(v.dying && v.gain < 0.002));
            headers[i].dwFlags &= !WHDR_DONE;
            queued[i] = waveOutWrite(device, &mut headers[i], size) == 0;
            // the output is gone (unplugged, audio service restarted): open it again
            if !queued[i] { close(&mut device, &mut headers); std::thread::sleep(Duration::from_secs(1)); break; }
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}
