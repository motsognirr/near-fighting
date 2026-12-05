//! Math helpers, seeded RNG and value noise.

pub use macroquad::math::{vec2, Vec2};
use std::f32::consts::PI;

pub const TAU: f32 = PI * 2.0;
pub const DEG: f32 = PI / 180.0;

#[inline]
pub fn ang_norm(mut a: f32) -> f32 {
    while a > PI {
        a -= TAU;
    }
    while a < -PI {
        a += TAU;
    }
    a
}
#[inline]
pub fn ang_diff(a: f32, b: f32) -> f32 {
    ang_norm(b - a)
}
#[inline]
pub fn rot_toward(cur: f32, target: f32, step: f32) -> f32 {
    let d = ang_diff(cur, target);
    if d.abs() <= step {
        target
    } else {
        ang_norm(cur + d.signum() * step)
    }
}
#[inline]
pub fn ang_of(v: Vec2) -> f32 {
    v.y.atan2(v.x)
}
#[inline]
pub fn dir(a: f32) -> Vec2 {
    vec2(a.cos(), a.sin())
}

/// mulberry32
#[derive(Clone)]
pub struct Rng(u32);
impl Rng {
    pub fn new(seed: u32) -> Self {
        Rng(if seed == 0 { 0x9e37_79b9 } else { seed })
    }
    pub fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_add(0x6d2b_79f5);
        let mut t = self.0;
        t = (t ^ (t >> 15)).wrapping_mul(t | 1);
        t ^= t.wrapping_add((t ^ (t >> 7)).wrapping_mul(t | 61));
        ((t ^ (t >> 14)) as f64 / 4294967296.0) as f32
    }
    pub fn range(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.next()
    }
    pub fn int(&mut self, a: i32, b: i32) -> i32 {
        a + ((b - a + 1) as f32 * self.next()).floor() as i32
    }
    pub fn chance(&mut self, p: f32) -> bool {
        self.next() < p
    }
    pub fn pick<'a, T>(&mut self, v: &'a [T]) -> &'a T {
        &v[((self.next() * v.len() as f32) as usize).min(v.len() - 1)]
    }
    pub fn gauss(&mut self) -> f32 {
        let mut u = 0.0;
        while u == 0.0 {
            u = self.next();
        }
        let v = self.next();
        (-2.0 * u.ln()).sqrt() * (TAU * v).cos()
    }
    pub fn disc(&mut self, r: f32) -> Vec2 {
        let a = self.next() * TAU;
        let d = self.next().sqrt() * r;
        vec2(a.cos() * d, a.sin() * d)
    }
}

pub struct Noise {
    perm: [u8; 512],
    vals: [f32; 256],
}
impl Noise {
    pub fn new(seed: u32) -> Self {
        let mut r = Rng::new(seed);
        let mut perm = [0u8; 512];
        let mut vals = [0f32; 256];
        for i in 0..256 {
            perm[i] = i as u8;
            vals[i] = r.next();
        }
        for i in (1..256).rev() {
            let j = (r.next() * (i + 1) as f32) as usize;
            perm.swap(i, j.min(i));
        }
        for i in 0..256 {
            perm[i + 256] = perm[i];
        }
        Noise { perm, vals }
    }
    #[inline]
    fn h(&self, x: i32, y: i32) -> f32 {
        let p = self.perm[(y & 255) as usize] as usize;
        self.vals[self.perm[((x & 255) as usize) + p] as usize]
    }
    pub fn noise(&self, x: f32, y: f32) -> f32 {
        let xi = x.floor() as i32;
        let yi = y.floor() as i32;
        let xf = x - xi as f32;
        let yf = y - yi as f32;
        let u = xf * xf * (3.0 - 2.0 * xf);
        let v = yf * yf * (3.0 - 2.0 * yf);
        let a = self.h(xi, yi);
        let b = self.h(xi + 1, yi);
        let c = self.h(xi, yi + 1);
        let d = self.h(xi + 1, yi + 1);
        let top = a + (b - a) * u;
        let bot = c + (d - c) * u;
        top + (bot - top) * v
    }
    pub fn fbm(&self, x: f32, y: f32, oct: u32) -> f32 {
        let (mut s, mut amp, mut f, mut norm) = (0.0, 0.5, 1.0, 0.0);
        for _ in 0..oct {
            s += self.noise(x * f, y * f) * amp;
            norm += amp;
            amp *= 0.5;
            f *= 2.03;
        }
        s / norm
    }
}

pub fn fmt_time(sec: f32) -> String {
    let s = sec.max(0.0) as u32;
    format!("{}:{:02}", s / 60, s % 60)
}

/// Distance from point p to segment ab
pub fn seg_dist(p: Vec2, a: Vec2, b: Vec2) -> f32 {
    let ab = b - a;
    let l2 = ab.length_squared();
    if l2 < 1e-6 {
        return p.distance(a);
    }
    let t = ((p - a).dot(ab) / l2).clamp(0.0, 1.0);
    p.distance(a + ab * t)
}
