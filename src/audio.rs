//! Procedurally synthesised battle sounds: no asset files needed.

use crate::sim::Snd;
use crate::util::*;
use macroquad::audio::{load_sound_from_bytes, play_sound, PlaySoundParams, Sound};

const SR: u32 = 22050;
const VARIANTS: usize = 3;
const ALL: [Snd; 13] = [Snd::Rifle, Snd::Smg, Snd::Mg, Snd::Pistol, Snd::Cannon, Snd::Heavy, Snd::Boom, Snd::BigBoom, Snd::Ping, Snd::Flame, Snd::Rocket, Snd::Whistle, Snd::Thump];

fn wav(samples: &[f32]) -> Vec<u8> {
    let n = samples.len() as u32;
    let mut b = Vec::with_capacity(44 + n as usize * 2);
    b.extend_from_slice(b"RIFF");
    b.extend_from_slice(&(36 + n * 2).to_le_bytes());
    b.extend_from_slice(b"WAVEfmt ");
    b.extend_from_slice(&16u32.to_le_bytes());
    b.extend_from_slice(&1u16.to_le_bytes());
    b.extend_from_slice(&1u16.to_le_bytes());
    b.extend_from_slice(&SR.to_le_bytes());
    b.extend_from_slice(&(SR * 2).to_le_bytes());
    b.extend_from_slice(&2u16.to_le_bytes());
    b.extend_from_slice(&16u16.to_le_bytes());
    b.extend_from_slice(b"data");
    b.extend_from_slice(&(n * 2).to_le_bytes());
    let peak = samples.iter().fold(0.0f32, |a, &s| a.max(s.abs())).max(1e-6);
    for &s in samples {
        let v = (s / peak * 0.95 * 32767.0) as i16;
        b.extend_from_slice(&v.to_le_bytes());
    }
    b
}

struct Lp(f32, f32);
impl Lp {
    fn new(cut: f32) -> Lp {
        let rc = 1.0 / (TAU * cut);
        let dt = 1.0 / SR as f32;
        Lp(dt / (rc + dt), 0.0)
    }
    fn f(&mut self, x: f32) -> f32 {
        self.1 += self.0 * (x - self.1);
        self.1
    }
}

/// Simple feedback-delay "outdoor" echo tail
fn echo(buf: &mut Vec<f32>, delay_s: f32, fb: f32, extra_s: f32) {
    let d = (delay_s * SR as f32) as usize;
    buf.extend(std::iter::repeat_n(0.0, (extra_s * SR as f32) as usize));
    let mut lp = Lp::new(1800.0);
    for i in d..buf.len() {
        let e = lp.f(buf[i - d]) * fb;
        buf[i] += e;
    }
}

fn synth(s: Snd, r: &mut Rng) -> Vec<f32> {
    let secs = |x: f32| (x * SR as f32) as usize;
    let sr = SR as f32;
    let mut out = Vec::new();
    match s {
        Snd::Rifle | Snd::Smg | Snd::Pistol | Snd::Mg => {
            let (len, crack, body, cut) = match s {
                Snd::Rifle => (0.35, 0.010, 0.11, 5200.0),
                Snd::Mg => (0.28, 0.008, 0.09, 4600.0),
                Snd::Smg => (0.22, 0.006, 0.07, 3600.0),
                _ => (0.18, 0.005, 0.06, 3000.0),
            };
            let cut = cut * r.range(0.85, 1.15);
            let mut lp = Lp::new(cut);
            let mut lp2 = Lp::new(320.0);
            let f0 = r.range(70.0, 110.0);
            for i in 0..secs(len) {
                let t = i as f32 / sr;
                let n = r.range(-1.0, 1.0);
                let crack_e = (-t / crack).exp();
                let body_e = (-t / body).exp();
                let v = lp.f(n) * (crack_e * 1.4 + body_e * 0.5) + lp2.f(n) * body_e * 1.6 + (t * f0 * TAU).sin() * (-t / 0.04).exp() * 0.6;
                out.push(v);
            }
            echo(&mut out, r.range(0.09, 0.16), 0.35, 0.35);
        }
        Snd::Cannon | Snd::Heavy => {
            let heavy = s == Snd::Heavy;
            let len = if heavy { 1.6 } else { 1.1 };
            let mut lp = Lp::new(if heavy { 900.0 } else { 1400.0 });
            let mut lp2 = Lp::new(140.0);
            let f0 = if heavy { 38.0 } else { 52.0 };
            for i in 0..secs(len) {
                let t = i as f32 / sr;
                let n = r.range(-1.0, 1.0);
                let v = lp.f(n) * ((-t / 0.03).exp() * 1.2 + (-t / 0.25).exp() * 0.4) + lp2.f(n) * (-t / 0.4).exp() * 2.5 + (t * f0 * TAU).sin() * (-t / 0.18).exp() * 0.8;
                out.push(v);
            }
            echo(&mut out, r.range(0.18, 0.3), 0.4, 0.8);
        }
        Snd::Boom | Snd::BigBoom => {
            let big = s == Snd::BigBoom;
            let len = if big { 2.4 } else { 1.5 };
            let mut lp = Lp::new(if big { 600.0 } else { 900.0 });
            let mut lp2 = Lp::new(90.0);
            let mut lp3 = Lp::new(4000.0);
            for i in 0..secs(len) {
                let t = i as f32 / sr;
                let n = r.range(-1.0, 1.0);
                let rumble = lp2.f(n) * (-t / if big { 0.9 } else { 0.5 }).exp() * 4.0;
                let blast = lp.f(n) * (-t / 0.12).exp() * 1.5;
                let debris = if t > 0.15 && r.chance(0.002) { lp3.f(n) * 3.0 * (-t / 0.8).exp() } else { lp3.f(n) * 0.05 * (-t / 0.4).exp() };
                out.push(rumble + blast + debris + (t * 30.0 * TAU).sin() * (-t / 0.3).exp());
            }
            echo(&mut out, r.range(0.25, 0.4), 0.35, 0.8);
        }
        Snd::Ping => {
            let fs = [r.range(1800.0, 2300.0), r.range(3100.0, 3600.0), r.range(4700.0, 5300.0)];
            let mut lp = Lp::new(3000.0);
            for i in 0..secs(0.7) {
                let t = i as f32 / sr;
                let mut v = lp.f(r.range(-1.0, 1.0)) * (-t / 0.008).exp() * 2.0;
                for (k, f) in fs.iter().enumerate() {
                    v += (t * f * TAU).sin() * (-t / (0.15 / (k as f32 + 1.0))).exp() * 0.5;
                }
                out.push(v);
            }
        }
        Snd::Flame => {
            let mut lp = Lp::new(500.0);
            let mut lp2 = Lp::new(2400.0);
            for i in 0..secs(1.2) {
                let t = i as f32 / sr;
                let env = (t / 0.08).min(1.0) * (1.0 - (t - 0.8).max(0.0) / 0.4);
                let n = r.range(-1.0, 1.0);
                let flick = 1.0 + 0.4 * (t * 23.0 * TAU).sin();
                out.push((lp.f(n) * 2.5 + lp2.f(n) * 0.5 * flick) * env);
            }
        }
        Snd::Rocket => {
            let mut lp = Lp::new(1200.0);
            for i in 0..secs(0.9) {
                let t = i as f32 / sr;
                let a = Lp::new(800.0 + t * 4000.0).0;
                lp.0 = a;
                let env = (t / 0.03).min(1.0) * (-t / 0.45).exp();
                out.push(lp.f(r.range(-1.0, 1.0)) * env * 2.0);
            }
        }
        Snd::Whistle => {
            let len = 1.4;
            let mut ph = 0.0;
            let f0 = r.range(1300.0, 1700.0);
            let mut lp = Lp::new(2500.0);
            for i in 0..secs(len) {
                let t = i as f32 / sr;
                let f = f0 * (1.0 - t / len * 0.45);
                ph += f / sr * TAU;
                let env = (t / 0.3).min(1.0) * (1.0 - (t - len + 0.1).max(0.0) / 0.1);
                out.push((ph.sin() * 0.6 + lp.f(r.range(-1.0, 1.0)) * 0.3) * env);
            }
        }
        Snd::Thump => {
            let mut lp = Lp::new(250.0);
            let mut lp2 = Lp::new(1800.0);
            for i in 0..secs(0.6) {
                let t = i as f32 / sr;
                let n = r.range(-1.0, 1.0);
                out.push(lp.f(n) * (-t / 0.1).exp() * 3.0 + lp2.f(n) * (-t / 0.015).exp() + (t * 65.0 * TAU).sin() * (-t / 0.07).exp());
            }
            echo(&mut out, 0.2, 0.3, 0.4);
        }
    }
    // short fade in/out to avoid clicks
    let n = out.len();
    for i in 0..64.min(n) {
        out[i] *= i as f32 / 64.0;
        out[n - 1 - i] *= i as f32 / 64.0;
    }
    out
}

fn base_vol(s: Snd) -> f32 {
    match s {
        Snd::Rifle => 0.35,
        Snd::Smg | Snd::Pistol => 0.28,
        Snd::Mg => 0.32,
        Snd::Cannon => 0.6,
        Snd::Heavy => 0.75,
        Snd::Boom => 0.6,
        Snd::BigBoom => 0.85,
        Snd::Ping => 0.35,
        Snd::Flame => 0.5,
        Snd::Rocket => 0.45,
        Snd::Whistle => 0.25,
        Snd::Thump => 0.4,
    }
}
fn min_gap(s: Snd) -> f32 {
    match s {
        Snd::Rifle => 0.045,
        Snd::Mg | Snd::Smg => 0.06,
        Snd::Pistol => 0.1,
        Snd::Whistle => 0.4,
        _ => 0.08,
    }
}
/// How far a sound carries, in metres, before it is inaudible
fn reach(s: Snd) -> f32 {
    match s {
        Snd::Rifle | Snd::Mg => 900.0,
        Snd::Smg | Snd::Pistol => 600.0,
        Snd::Ping => 350.0,
        Snd::Whistle => 400.0,
        Snd::Flame => 400.0,
        _ => 1600.0,
    }
}

pub struct Audio {
    sounds: Vec<Vec<Sound>>,
    next: Vec<usize>,
    last: Vec<f64>,
    pub master: f32,
    pub enabled: bool,
}

fn si(s: Snd) -> usize {
    ALL.iter().position(|&x| x == s).unwrap_or(0)
}

impl Audio {
    pub async fn load() -> Audio {
        let mut r = Rng::new(1941);
        let mut sounds = Vec::new();
        let mut ok = true;
        for &s in &ALL {
            let mut v = Vec::new();
            for _ in 0..VARIANTS {
                if !ok {
                    break;
                }
                match load_sound_from_bytes(&wav(&synth(s, &mut r))).await {
                    Ok(snd) => v.push(snd),
                    Err(_) => ok = false,
                }
            }
            sounds.push(v);
        }
        Audio { sounds, next: vec![0; ALL.len()], last: vec![-1.0; ALL.len()], master: 0.8, enabled: ok }
    }

    /// Play a battle sound heard from `listener` (camera centre) at `zoom` px/m
    pub fn play(&mut self, s: Snd, at: Vec2, listener: Vec2, zoom: f32, now: f64) {
        if !self.enabled || self.master <= 0.0 {
            return;
        }
        let k = si(s);
        if self.sounds[k].is_empty() || now - self.last[k] < min_gap(s) as f64 {
            return;
        }
        // distance includes a "height" term: zoomed out = listener further away
        let height = 900.0 / zoom.max(0.3);
        let d = (at.distance(listener).powi(2) + height * height).sqrt();
        let att = (1.0 - d / reach(s)).max(0.0).powf(1.6);
        let vol = base_vol(s) * att * self.master;
        if vol < 0.015 {
            return;
        }
        self.last[k] = now;
        let n = self.sounds[k].len();
        let i = self.next[k] % n;
        self.next[k] = self.next[k].wrapping_add(1);
        play_sound(&self.sounds[k][i], PlaySoundParams { looped: false, volume: vol.min(1.0) });
    }
}
