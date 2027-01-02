//! Terrain baking (CPU, multi-threaded) and drawing of the battlefield.

use crate::data::*;
use crate::sim::*;
use crate::terrain::*;
use crate::util::*;
use macroquad::prelude::*;
use std::f32::consts::PI;

type Rgb = [f32; 3];

fn mul(c: Rgb, s: f32) -> Rgb {
    [c[0] * s, c[1] * s, c[2] * s]
}
fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}
#[inline]
fn hash(x: u32, y: u32) -> f32 {
    let mut h = x.wrapping_mul(374_761_393) ^ y.wrapping_mul(668_265_263);
    h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    ((h ^ (h >> 16)) & 0xffff) as f32 / 65535.0
}

const SNOW: Rgb = [0.90, 0.92, 0.95];

fn base_col(t: Ter, s: Season) -> Rgb {
    use Season::*;
    use Ter::*;
    match (t, s) {
        (Grass, Summer) => [0.43, 0.50, 0.27],
        (Grass, Spring) => [0.40, 0.50, 0.28],
        (Grass, Autumn) => [0.50, 0.47, 0.31],
        (Grass, Winter) => SNOW,
        (Field, Summer) => [0.80, 0.70, 0.38],
        (Field, Spring) => [0.47, 0.55, 0.30],
        (Field, Autumn) => [0.60, 0.53, 0.35],
        (Field, Winter) => [0.88, 0.89, 0.91],
        (Road, Winter) => [0.72, 0.70, 0.68],
        (Road, _) => [0.56, 0.51, 0.43],
        (Dirt, Winter) => [0.80, 0.79, 0.79],
        (Dirt, _) => [0.53, 0.46, 0.34],
        (Mud, Winter) => [0.80, 0.82, 0.83],
        (Mud, _) => [0.33, 0.35, 0.26],
        (Forest, Winter) => [0.80, 0.83, 0.86],
        (Forest, Autumn) => [0.34, 0.29, 0.18],
        (Forest, _) => [0.22, 0.29, 0.16],
        (Brush, Winter) => [0.84, 0.86, 0.88],
        (Brush, Autumn) => [0.47, 0.43, 0.27],
        (Brush, _) => [0.36, 0.43, 0.23],
        (Rubble, Winter) => [0.66, 0.65, 0.65],
        (Rubble, _) => [0.52, 0.49, 0.45],
        (Wall, _) => [0.60, 0.58, 0.55],
        (Trench, Winter) => [0.48, 0.45, 0.42],
        (Trench, _) => [0.30, 0.25, 0.18],
        (Water, Winter) => [0.28, 0.36, 0.42],
        (Water, _) => [0.20, 0.32, 0.38],
        (Shallow, _) => [0.33, 0.44, 0.45],
        (Bridge, _) => [0.47, 0.40, 0.31],
        (Wire, s) => base_col(Grass, s),
        (Crater, Winter) => [0.55, 0.50, 0.46],
        (Crater, _) => [0.34, 0.28, 0.20],
        (Rail, Winter) => [0.66, 0.64, 0.62],
        (Rail, _) => [0.46, 0.44, 0.41],
        (AtDitch, Winter) => [0.62, 0.60, 0.58],
        (AtDitch, _) => [0.37, 0.30, 0.21],
        (Ice, _) => [0.80, 0.86, 0.90],
        (Hedge, Winter) => [0.75, 0.78, 0.80],
        (Hedge, _) => [0.26, 0.34, 0.17],
        (Paved, Winter) => [0.74, 0.74, 0.75],
        (Paved, _) => [0.50, 0.49, 0.46],
        (Hall, _) | (BldStone, _) | (BldWood, _) => [0.45, 0.42, 0.40],
        (Sand, Winter) => [0.85, 0.85, 0.85],
        (Sand, _) => [0.77, 0.70, 0.54],
        (Orchard, s) => base_col(Grass, s),
    }
}

fn z_at(m: &Map, x: f32, y: f32) -> f32 {
    let fx = (x / TS - 0.5).clamp(0.0, (m.w - 1) as f32);
    let fy = (y / TS - 0.5).clamp(0.0, (m.h - 1) as f32);
    let x0 = fx.floor() as usize;
    let y0 = fy.floor() as usize;
    let x1 = (x0 + 1).min(m.w - 1);
    let y1 = (y0 + 1).min(m.h - 1);
    let tx = fx - x0 as f32;
    let ty = fy - y0 as f32;
    let a = m.z[y0 * m.w + x0];
    let b = m.z[y0 * m.w + x1];
    let c = m.z[y1 * m.w + x0];
    let d = m.z[y1 * m.w + x1];
    let top = a + (b - a) * tx;
    let bot = c + (d - c) * tx;
    top + (bot - top) * ty
}

fn roof(m: &Map, p: Vec2) -> Rgb {
    let i = m.idxc(p);
    let bid = m.bid[i] as usize;
    if bid == 0 || bid > m.buildings.len() {
        return base_col(Ter::Rubble, m.season);
    }
    let b = &m.buildings[bid - 1];
    let d = p - b.c;
    let (ca, sa) = (b.ang.cos(), b.ang.sin());
    let u = d.x * ca + d.y * sa;
    let v = -d.x * sa + d.y * ca;
    let long_u = b.hw >= b.hh;
    let (across, ha, along, hl) = if long_u { (v, b.hh, u, b.hw) } else { (u, b.hw, v, b.hh) };
    let ax_across = if long_u { vec2(-sa, ca) } else { vec2(ca, sa) };
    let ax_along = if long_u { vec2(ca, sa) } else { vec2(-sa, ca) };
    let light = vec2(-0.7071, -0.7071);
    let winter = m.season == Season::Winter;
    let mut base: Rgb = match b.kind {
        BKind::Wood => {
            if b.tint < 0.5 {
                [0.36, 0.30, 0.24]
            } else {
                [0.47, 0.44, 0.38]
            }
        }
        BKind::Stone => {
            if b.tint < 0.45 {
                [0.62, 0.32, 0.24]
            } else if b.tint < 0.75 {
                [0.43, 0.44, 0.47]
            } else {
                [0.55, 0.57, 0.54]
            }
        }
        BKind::Hall => [0.38, 0.38, 0.39],
        BKind::Church => [0.35, 0.52, 0.47],
    };
    if b.kind == BKind::Hall {
        // flat roof with skylight bands
        let mut s = 0.95;
        if (along / 7.0).rem_euclid(1.0) < 0.14 {
            base = [0.50, 0.56, 0.60];
            s = 1.0;
        }
        if ha - across.abs() < 0.5 || hl - along.abs() < 0.5 {
            s *= 0.6;
        }
        if winter {
            base = mix(base, SNOW, 0.55);
        }
        return mul(base, s);
    }
    // hipped (stone, church) or gabled (wood) roof
    let hip = b.kind != BKind::Wood && (hl - along.abs()) < (ha - across.abs());
    let nrm = if hip { ax_along * along.signum() } else { ax_across * across.signum() };
    let lit = nrm.dot(light);
    let mut s = 0.86 + lit * 0.24;
    if !hip && across.abs() < 0.3 {
        s *= 1.1;
    }
    let row = if hip { along.abs() } else { across.abs() };
    if (row * 2.4).rem_euclid(1.0) < 0.16 {
        s *= 0.93;
    }
    // hip lines
    if b.kind != BKind::Wood && ((hl - along.abs()) - (ha - across.abs())).abs() < 0.25 {
        s *= 0.8;
    }
    if ha - across.abs() < 0.35 || hl - along.abs() < 0.35 {
        s *= 0.62;
    }
    if winter {
        base = mix(base, SNOW, if lit > 0.0 { 0.8 } else { 0.65 });
    }
    mul(base, s)
}

/// Terrain at a point by bilinear vote of the four nearest tile centres.
fn smooth_ter(m: &Map, p: Vec2) -> Ter {
    let fx = (p.x / TS - 0.5).clamp(0.0, (m.w - 1) as f32);
    let fy = (p.y / TS - 0.5).clamp(0.0, (m.h - 1) as f32);
    let x0 = fx.floor() as usize;
    let y0 = fy.floor() as usize;
    let x1 = (x0 + 1).min(m.w - 1);
    let y1 = (y0 + 1).min(m.h - 1);
    let tx = fx - x0 as f32;
    let ty = fy - y0 as f32;
    let cand = [
        (m.t[y0 * m.w + x0], (1.0 - tx) * (1.0 - ty)),
        (m.t[y0 * m.w + x1], tx * (1.0 - ty)),
        (m.t[y1 * m.w + x0], (1.0 - tx) * ty),
        (m.t[y1 * m.w + x1], tx * ty),
    ];
    let mut best = cand[0].0;
    let mut best_w = -1.0;
    for (k, &(t, _)) in cand.iter().enumerate() {
        let w: f32 = cand[k..].iter().filter(|c| c.0 == t).map(|c| c.1).sum();
        if w > best_w {
            best_w = w;
            best = t;
        }
    }
    best
}

fn in_building(m: &Map, p: Vec2) -> bool {
    let bid = m.bid[m.idxc(p)] as usize;
    if bid == 0 || bid > m.buildings.len() {
        return true;
    }
    let b = &m.buildings[bid - 1];
    let d = p - b.c;
    let (ca, sa) = (b.ang.cos(), b.ang.sin());
    let u = d.x * ca + d.y * sa;
    let v = -d.x * sa + d.y * ca;
    u.abs() <= b.hw + 0.3 && v.abs() <= b.hh + 0.3
}

fn pixel(m: &Map, ppm: f32, px: usize, py: usize) -> Rgb {
    let wx = (px as f32 + 0.5) / ppm;
    let wy = (py as f32 + 0.5) / ppm;
    let p = vec2(wx, wy);
    let raw = m.ter(p);
    let n = &m.noise;
    let crisp = |t: Ter| t.is_building() || matches!(t, Ter::Wall | Ter::Bridge);
    let mut t = raw;
    let wo = vec2(n.noise(wx * 0.3, wy * 0.3) - 0.5, n.noise(wx * 0.3 + 71.3, wy * 0.3 + 13.7) - 0.5) * 2.0;
    // smoothed, warped terrain lookup: rounds the 2 m tile staircase into organic edges
    let look = |q: Vec2| {
        let s = smooth_ter(m, q + wo);
        if crisp(s) { m.ter(q) } else { s }
    };
    if !crisp(raw) {
        let tw = smooth_ter(m, p + wo);
        if !crisp(tw) {
            t = tw;
        }
    }
    let season = m.season;
    let large = n.fbm(wx * 0.018, wy * 0.018, 3);
    let med = n.noise(wx * 0.22, wy * 0.22);
    let grain = hash(px as u32, py as u32);
    // crisp building footprints: tiles are 2 m, so test the true rectangle
    if raw.is_building() {
        if in_building(m, p) {
            let c = roof(m, p);
            return mul(c, 1.0 + z_at(m, wx, wy) * 0.004);
        }
        t = if raw == Ter::BldWood { Ter::Dirt } else { Ter::Paved };
    }
    let mut c = base_col(t, season);
    if t.is_building() {
        c = mul(base_col(Ter::Paved, season), 0.9);
    } else {
        let var = 0.88 + large * 0.2 + (med - 0.5) * 0.1 + (grain - 0.5) * 0.06;
        c = mul(c, var);
        match t {
            Ter::Field => {
                let a = (n.noise(wx * 0.01, wy * 0.01) * 3.0) as i32 as f32 * 0.9;
                let s = ((wx * a.cos() + wy * a.sin()) * 2.0).sin();
                c = mul(c, 0.94 + 0.06 * s);
            }
            Ter::Grass if season != Season::Winter => {
                if n.noise(wx * 0.6, wy * 0.6) > 0.72 {
                    c = mul(c, 0.9);
                }
            }
            Ter::Road | Ter::Dirt => {
                let edge = [(-1.3f32, 0.0f32), (1.3, 0.0), (0.0, -1.3), (0.0, 1.3)].iter().any(|(dx, dy)| look(vec2(wx + dx, wy + dy)) != t);
                if edge {
                    c = mul(c, 0.86);
                }
                if (med - 0.5).abs() < 0.03 {
                    c = mul(c, 0.92);
                }
            }
            Ter::Water | Ter::Shallow => {
                let shore = [(-3.0f32, 0.0f32), (3.0, 0.0), (0.0, -3.0), (0.0, 3.0)].iter().filter(|(dx, dy)| !look(vec2(wx + dx, wy + dy)).is_water()).count();
                c = mix(c, [0.36, 0.46, 0.44], shore as f32 * 0.12);
                let rip = n.noise(wx * 0.5 + wy * 0.1, wy * 1.6);
                c = mul(c, 0.94 + rip * 0.12);
            }
            Ter::Ice => {
                if (n.noise(wx * 0.15, wy * 0.15) - 0.5).abs() < 0.015 {
                    c = mul(c, 0.82);
                }
            }
            Ter::Mud => {
                if n.noise(wx * 0.2 + 9.0, wy * 0.2) > 0.62 && season != Season::Winter {
                    c = mix(c, [0.25, 0.33, 0.35], 0.6);
                }
            }
            Ter::Rubble => {
                let cell = hash((wx * 2.2) as u32, (wy * 2.2) as u32);
                c = mul(c, 0.7 + cell * 0.5);
                if cell > 0.9 {
                    c = [0.55, 0.36, 0.28]; // brick
                }
            }
            Ter::Trench | Ter::AtDitch => {
                let edge = [(-1.0f32, 0.0f32), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0)].iter().any(|(dx, dy)| look(vec2(wx + dx, wy + dy)) != t);
                c = if edge { mix(c, [0.55, 0.50, 0.40], 0.5) } else { mul(c, 0.75) };
            }
            Ter::Wire => {
                let a = ((wx + wy) * 2.5).rem_euclid(1.0) < 0.12;
                let b = ((wx - wy) * 2.5).rem_euclid(1.0) < 0.12;
                if a || b {
                    c = [0.25, 0.24, 0.22];
                }
            }
            Ter::Crater => {
                c = mul(c, 0.85 + med * 0.2);
            }
            Ter::Wall => {
                c = mul(c, 0.9 + grain * 0.15);
            }
            Ter::Bridge => {
                if (wx * 1.5).rem_euclid(1.0) < 0.1 || (wy * 1.5).rem_euclid(1.0) < 0.1 {
                    c = mul(c, 0.8);
                }
            }
            _ => {}
        }
        // cast shadows (sun from the north-west)
        let sh = m.ter(vec2(wx - 2.4, wy - 2.4));
        let sh2 = m.ter(vec2(wx - 1.4, wy - 1.4));
        let q1 = vec2(wx - 2.4, wy - 2.4);
        let q2 = vec2(wx - 1.4, wy - 1.4);
        if (sh.is_building() && in_building(m, q1)) || (sh2.is_building() && in_building(m, q2)) {
            c = mul(c, 0.66);
        } else if matches!(sh2, Ter::Wall | Ter::Hedge) && !matches!(t, Ter::Wall | Ter::Hedge) {
            c = mul(c, 0.82);
        }
    }
    // hill shading
    let dx = (z_at(m, wx + 2.0, wy) - z_at(m, wx - 2.0, wy) + 0.5 * (z_at(m, wx + 2.0, wy + 2.0) - z_at(m, wx - 2.0, wy + 2.0) + z_at(m, wx + 2.0, wy - 2.0) - z_at(m, wx - 2.0, wy - 2.0))) * 0.125;
    let dy = (z_at(m, wx, wy + 2.0) - z_at(m, wx, wy - 2.0) + 0.5 * (z_at(m, wx + 2.0, wy + 2.0) - z_at(m, wx + 2.0, wy - 2.0) + z_at(m, wx - 2.0, wy + 2.0) - z_at(m, wx - 2.0, wy - 2.0))) * 0.125;
    let shade = (1.0 + (dx + dy) * 0.9).clamp(0.6, 1.35);
    let elev = 1.0 + z_at(m, wx, wy) * 0.004;
    mul(c, shade * elev)
}

#[inline]
fn put(buf: &mut [u8], w: usize, h: usize, x: i32, y: i32, c: Rgb, a: f32) {
    if x < 0 || y < 0 || x as usize >= w || y as usize >= h {
        return;
    }
    let i = (y as usize * w + x as usize) * 4;
    for k in 0..3 {
        let o = buf[i + k] as f32 / 255.0;
        let v = o + (c[k].clamp(0.0, 1.0) - o) * a;
        buf[i + k] = (v * 255.0) as u8;
    }
}

/// Filled disc in pixel space with a per-pixel shader returning (colour, alpha)
fn disc(buf: &mut [u8], w: usize, h: usize, cx: f32, cy: f32, r: f32, mut f: impl FnMut(f32, f32, f32) -> (Rgb, f32)) {
    let x0 = (cx - r).floor() as i32;
    let x1 = (cx + r).ceil() as i32;
    let y0 = (cy - r).floor() as i32;
    let y1 = (cy + r).ceil() as i32;
    for y in y0..=y1 {
        for x in x0..=x1 {
            let dx = x as f32 + 0.5 - cx;
            let dy = y as f32 + 0.5 - cy;
            let d = (dx * dx + dy * dy).sqrt() / r;
            if d <= 1.0 {
                let (c, a) = f(dx / r, dy / r, d);
                if a > 0.0 {
                    put(buf, w, h, x, y, c, a);
                }
            }
        }
    }
}

fn line_px(buf: &mut [u8], w: usize, h: usize, a: Vec2, b: Vec2, width: f32, c: Rgb, alpha: f32) {
    let len = a.distance(b);
    let steps = (len / 0.5).ceil().max(1.0) as usize;
    let r = (width * 0.5).max(0.5);
    for k in 0..=steps {
        let p = a + (b - a) * (k as f32 / steps as f32);
        disc(buf, w, h, p.x, p.y, r, |_, _, d| (c, alpha * (1.0 - d * d * 0.3)));
    }
}

struct Tree {
    p: Vec2,
    r: f32,
    kind: u8, // 0 forest, 1 orchard, 2 hedge, 3 brush, 4 reed
    tint: f32,
}

fn vector_pass(m: &Map, ppm: f32, buf: &mut [u8], w: usize, h: usize) {
    let mut rng = Rng::new(m.seed ^ 0xbeef);
    let mut trees = Vec::new();
    for ty in 0..m.h {
        for tx in 0..m.w {
            let i = ty * m.w + tx;
            let c = m.center(i);
            let (kind, prob, r0, r1) = match m.t[i] {
                Ter::Forest => (0u8, 0.5, 2.3, 3.8),
                Ter::Orchard => (1, if tx % 3 == 0 && ty % 3 == 0 { 1.0 } else { 0.0 }, 1.5, 2.2),
                Ter::Hedge => (2, 0.7, 0.9, 1.4),
                Ter::Brush => (3, 0.3, 0.8, 1.5),
                Ter::Mud => (4, 0.12, 0.4, 0.7),
                _ => continue,
            };
            if rng.chance(prob) {
                trees.push(Tree { p: c + rng.disc(1.0), r: rng.range(r0, r1), kind, tint: rng.next() });
            }
        }
    }
    trees.sort_by(|a, b| a.p.y.total_cmp(&b.p.y));
    let winter = m.season == Season::Winter;
    let autumn = m.season == Season::Autumn;
    // shadows
    for t in &trees {
        if t.kind == 4 {
            continue;
        }
        let off = t.r * 0.45 + 0.6;
        disc(buf, w, h, (t.p.x + off) * ppm, (t.p.y + off) * ppm, t.r * ppm, |_, _, d| ([0.0, 0.0, 0.0], 0.28 * (1.0 - d * d)));
    }
    for t in &trees {
        let conifer = t.kind == 0 && (winter || t.tint < 0.35);
        let base: Rgb = match t.kind {
            0 if conifer => [0.15, 0.24, 0.17],
            0 if winter => [0.42, 0.38, 0.34],
            0 if autumn => {
                if t.tint < 0.6 {
                    [0.62, 0.43, 0.18]
                } else if t.tint < 0.8 {
                    [0.55, 0.52, 0.22]
                } else {
                    [0.33, 0.38, 0.18]
                }
            }
            0 => [0.21 + t.tint * 0.06, 0.33 + t.tint * 0.05, 0.15],
            1 if winter => [0.45, 0.41, 0.36],
            1 => [0.30, 0.42, 0.19],
            2 if winter => [0.5, 0.5, 0.48],
            2 => [0.22, 0.32, 0.14],
            3 if winter => [0.62, 0.62, 0.6],
            3 if autumn => [0.50, 0.42, 0.22],
            3 => [0.30, 0.38, 0.18],
            _ => [0.40, 0.45, 0.30],
        };
        let seed = (t.p.x * 13.0) as u32 ^ (t.p.y * 7.0) as u32;
        let bare = winter && !conifer && t.kind <= 1;
        disc(buf, w, h, t.p.x * ppm, t.p.y * ppm, t.r * ppm, |dx, dy, d| {
            let l = -(dx + dy) * 0.7071;
            let g = hash(seed.wrapping_add(((dx + 2.0) * 9.0) as u32), ((dy + 2.0) * 9.0) as u32);
            let mut s = 0.78 + l * 0.32 * (0.4 + d) + (g - 0.5) * 0.22;
            s *= 1.0 - d.powi(4) * 0.35;
            let mut c = mul(base, s);
            if winter && conifer && g > 0.72 {
                c = mix(c, SNOW, 0.75);
            }
            let a = if d > 0.85 { (1.0 - d) / 0.15 } else { 1.0 };
            (c, if bare { a * 0.55 } else { a })
        });
    }
    // railway: sleepers and rails
    for line in &m.rails {
        for s in line.windows(2) {
            let (a, b) = (s[0], s[1]);
            let len = a.distance(b);
            let d = (b - a) / len.max(0.01);
            let nrm = vec2(-d.y, d.x);
            let mut t = 0.0;
            while t < len {
                let p = a + d * t;
                line_px(buf, w, h, (p - nrm * 1.3) * ppm, (p + nrm * 1.3) * ppm, 0.25 * ppm, [0.30, 0.22, 0.16], 0.9);
                t += 0.75;
            }
            for off in [-0.72f32, 0.72] {
                line_px(buf, w, h, (a + nrm * off) * ppm, (b + nrm * off) * ppm, (0.14 * ppm).max(1.0), [0.62, 0.62, 0.64], 1.0);
            }
        }
    }
}

pub fn bake(m: &Map, ppm: f32) -> Image {
    let w = (m.wm * ppm) as usize;
    let h = (m.hm * ppm) as usize;
    let mut bytes = vec![255u8; w * h * 4];
    let threads = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4).max(1);
    let rows_per = h.div_ceil(threads);
    std::thread::scope(|sc| {
        for (ci, chunk) in bytes.chunks_mut(rows_per * w * 4).enumerate() {
            sc.spawn(move || {
                let y0 = ci * rows_per;
                for (ry, row) in chunk.chunks_mut(w * 4).enumerate() {
                    let py = y0 + ry;
                    for px in 0..w {
                        let c = pixel(m, ppm, px, py);
                        let o = px * 4;
                        row[o] = (c[0].clamp(0.0, 1.0) * 255.0) as u8;
                        row[o + 1] = (c[1].clamp(0.0, 1.0) * 255.0) as u8;
                        row[o + 2] = (c[2].clamp(0.0, 1.0) * 255.0) as u8;
                        row[o + 3] = 255;
                    }
                }
            });
        }
    });
    vector_pass(m, ppm, &mut bytes, w, h);
    Image { bytes, width: w as u16, height: h as u16 }
}

pub struct Art {
    pub img: Image,
    pub tex: Texture2D,
    pub ppm: f32,
}

impl Art {
    pub fn new(m: &Map, ppm: f32) -> Art {
        let img = bake(m, ppm);
        let tex = Texture2D::from_image(&img);
        tex.set_filter(FilterMode::Linear);
        Art { img, tex, ppm }
    }

    fn upload(&mut self, x0: i32, y0: i32, x1: i32, y1: i32) {
        let w = self.img.width as i32;
        let h = self.img.height as i32;
        let (x0, y0, x1, y1) = (x0.clamp(0, w), y0.clamp(0, h), x1.clamp(0, w), y1.clamp(0, h));
        if x1 <= x0 || y1 <= y0 {
            return;
        }
        let rw = (x1 - x0) as usize;
        let rh = (y1 - y0) as usize;
        let mut sub = Vec::with_capacity(rw * rh * 4);
        for y in y0..y1 {
            let s = ((y * w + x0) * 4) as usize;
            sub.extend_from_slice(&self.img.bytes[s..s + rw * 4]);
        }
        let si = Image { bytes: sub, width: rw as u16, height: rh as u16 };
        self.tex.update_part(&si, x0, y0, rw as i32, rh as i32);
    }

    /// Paint persistent marks (craters, scorch, the fallen) into the terrain.
    pub fn stamp(&mut self, d: &Decal, season: Season) {
        let ppm = self.ppm;
        let (w, h) = (self.img.width as usize, self.img.height as usize);
        let buf = &mut self.img.bytes;
        let (p, r) = match *d {
            Decal::Crater(p, r) => {
                let rim: Rgb = if season == Season::Winter { [0.42, 0.38, 0.34] } else { [0.46, 0.39, 0.29] };
                disc(buf, w, h, p.x * ppm, p.y * ppm, r * 1.35 * ppm, |_, _, d| (rim, 0.45 * (1.0 - d)));
                disc(buf, w, h, p.x * ppm, p.y * ppm, r * ppm, |dx, dy, d| {
                    let l = (dx + dy) * 0.3;
                    (mul([0.22, 0.18, 0.13], 0.9 + l), 0.85 * (1.0 - d * d * 0.5))
                });
                (p, r * 1.4)
            }
            Decal::Scorch(p, r) => {
                disc(buf, w, h, p.x * ppm, p.y * ppm, r * ppm, |_, _, d| ([0.06, 0.05, 0.04], 0.55 * (1.0 - d)));
                (p, r)
            }
            Decal::Body(p, side, ang) => {
                let c: Rgb = uniform_rgb(side, season);
                let dvec = dir(ang);
                for k in 0..4 {
                    let q = p + dvec * (k as f32 * 0.35 - 0.5);
                    disc(buf, w, h, q.x * ppm, q.y * ppm, (0.32 * ppm).max(1.2), |_, _, _| (mul(c, 0.7), 0.95));
                }
                let hp = p + dvec * 0.75;
                disc(buf, w, h, hp.x * ppm, hp.y * ppm, (0.2 * ppm).max(1.0), |_, _, _| ([0.2, 0.2, 0.18], 1.0));
                disc(buf, w, h, (p.x - 0.4) * ppm, (p.y + 0.3) * ppm, (0.45 * ppm).max(1.0), |_, _, d| ([0.3, 0.05, 0.03], 0.35 * (1.0 - d)));
                (p, 1.5)
            }
        };
        let pad = r * ppm + 3.0;
        self.upload((p.x * ppm - pad) as i32, (p.y * ppm - pad) as i32, (p.x * ppm + pad) as i32 + 1, (p.y * ppm + pad) as i32 + 1);
    }

    /// Re-render tiles changed by blast damage
    pub fn rerender(&mut self, m: &Map, x0: usize, y0: usize, x1: usize, y1: usize) {
        let ppm = self.ppm;
        let (w, h) = (self.img.width as usize, self.img.height as usize);
        let px0 = (x0 as f32 * TS * ppm) as usize;
        let py0 = (y0 as f32 * TS * ppm) as usize;
        let px1 = ((x1 as f32 * TS * ppm) as usize).min(w);
        let py1 = ((y1 as f32 * TS * ppm) as usize).min(h);
        for py in py0..py1 {
            for px in px0..px1 {
                let c = pixel(m, ppm, px, py);
                let o = (py * w + px) * 4;
                self.img.bytes[o] = (c[0].clamp(0.0, 1.0) * 255.0) as u8;
                self.img.bytes[o + 1] = (c[1].clamp(0.0, 1.0) * 255.0) as u8;
                self.img.bytes[o + 2] = (c[2].clamp(0.0, 1.0) * 255.0) as u8;
            }
        }
        self.upload(px0 as i32, py0 as i32, px1 as i32, py1 as i32);
    }
}

pub fn uniform_rgb(side: Side, season: Season) -> Rgb {
    match (side, season) {
        (Side::Su, Season::Winter) => [0.84, 0.85, 0.82],
        (Side::Su, _) => [0.56, 0.50, 0.32],
        (Side::De, _) => [0.40, 0.43, 0.35],
    }
}
pub fn rgb(c: Rgb, a: f32) -> Color {
    Color::new(c[0], c[1], c[2], a)
}
pub fn side_color(s: Side) -> Color {
    match s {
        Side::De => Color::from_rgba(150, 170, 196, 255),
        Side::Su => Color::from_rgba(214, 72, 58, 255),
    }
}

// ====================================================================== camera

pub struct Cam {
    pub pos: Vec2,
    pub zoom: f32,
    /// screen-space viewport (x, y, w, h)
    pub vp: Rect,
}
impl Cam {
    pub fn w2s(&self, p: Vec2) -> Vec2 {
        (p - self.pos) * self.zoom + vec2(self.vp.x + self.vp.w * 0.5, self.vp.y + self.vp.h * 0.5)
    }
    pub fn s2w(&self, s: Vec2) -> Vec2 {
        (s - vec2(self.vp.x + self.vp.w * 0.5, self.vp.y + self.vp.h * 0.5)) / self.zoom + self.pos
    }
    pub fn clamp_to(&mut self, wm: f32, hm: f32) {
        let hw = self.vp.w * 0.5 / self.zoom;
        let hh = self.vp.h * 0.5 / self.zoom;
        self.pos.x = if hw * 2.0 >= wm { wm * 0.5 } else { self.pos.x.clamp(hw - 20.0, wm - hw + 20.0) };
        self.pos.y = if hh * 2.0 >= hm { hm * 0.5 } else { self.pos.y.clamp(hh - 20.0, hm - hh + 20.0) };
    }
}

impl Cam {
    /// Scale vehicles and guns are drawn at, px/m: true to the map close in, larger than life zoomed out
    pub fn piece_zoom(&self) -> f32 {
        self.zoom.max(3.6 + 0.35 * self.zoom)
    }
    /// Radius of a soldier's figure in pixels, likewise
    fn man_radius(&self) -> f32 {
        (0.46 * self.zoom).max(3.6 + 0.1 * self.zoom)
    }
}

fn quad(c: Vec2, len: f32, wid: f32, ang: f32, col: Color) {
    let f = dir(ang) * len * 0.5;
    let s = dir(ang + PI / 2.0) * wid * 0.5;
    let (a, b, cc, d) = (c + f + s, c + f - s, c - f - s, c - f + s);
    draw_triangle(a, b, cc, col);
    draw_triangle(a, cc, d, col);
}

fn camo_rgb(v: &VehDef, season: Season) -> Rgb {
    let base = match v.camo {
        Camo::Grey => [0.33, 0.36, 0.36],
        Camo::Yellow => [0.70, 0.62, 0.40],
        Camo::Green => [0.31, 0.36, 0.22],
    };
    if season == Season::Winter {
        mix(base, [0.86, 0.87, 0.85], 0.72)
    } else {
        base
    }
}

pub struct DrawOpts<'a> {
    pub player: Side,
    pub selected: &'a [usize],
    /// units under the cursor: the one a left click selects, the one a right click fires at
    pub hover: &'a [usize],
    pub tags: &'a [Tag],
    pub font: Option<&'a Font>,
    pub t: f32,
    pub reveal_all: bool,
}

impl DrawOpts<'_> {
    /// Strength of the white edge round a unit's figures
    fn highlight(&self, j: usize) -> f32 {
        if self.selected.contains(&j) {
            0.75
        } else if self.hover.contains(&j) {
            0.4
        } else {
            0.0
        }
    }
}

pub fn visible_to(w: &World, side: Side, j: usize, reveal: bool) -> bool {
    reveal || w.units[j].side == side || w.seen[side.idx()][j]
}

pub fn draw_world(w: &World, art: &Art, cam: &Cam, o: &DrawOpts) {
    let z = cam.zoom;
    let tl = cam.w2s(Vec2::ZERO);
    draw_texture_ex(&art.tex, tl.x, tl.y, WHITE, DrawTextureParams { dest_size: Some(vec2(w.map.wm * z, w.map.hm * z)), ..Default::default() });
    // objectives
    for ob in &w.objs {
        let c = cam.w2s(ob.p);
        let col = match ob.owner {
            Some(s) => side_color(s),
            None => Color::from_rgba(220, 220, 210, 255),
        };
        let r = OBJ_R * z;
        draw_circle(c.x, c.y, r, Color::new(col.r, col.g, col.b, 0.07));
        let segs = 28;
        for k in 0..segs {
            if k % 2 == 0 {
                let a0 = k as f32 / segs as f32 * TAU;
                let a1 = (k + 1) as f32 / segs as f32 * TAU;
                let p0 = c + dir(a0) * r;
                let p1 = c + dir(a1) * r;
                draw_line(p0.x, p0.y, p1.x, p1.y, 2.0, Color::new(col.r, col.g, col.b, if ob.contested { 0.9 } else { 0.55 }));
            }
        }
        // flag
        let pole = (14.0f32).max(z * 5.0).min(34.0);
        draw_line(c.x, c.y, c.x, c.y - pole, 2.0, Color::from_rgba(40, 36, 30, 255));
        let wave = (o.t * 3.0).sin() * 1.5;
        draw_triangle(vec2(c.x, c.y - pole), vec2(c.x + pole * 0.7, c.y - pole * 0.8 + wave), vec2(c.x, c.y - pole * 0.55), col);
        if ob.contested && (o.t * 4.0).sin() > 0.0 {
            draw_circle_lines(c.x, c.y, r + 3.0, 2.0, YELLOW);
        }
        let label = format!("{} ({})", ob.name, ob.value);
        text_shadow(&label, c.x + 6.0, c.y + 16.0, 15, WHITE, o.font);
    }
    // smoke screens drawn under units
    // units: wrecks first, then guns/infantry, then vehicles
    for (j, u) in w.units.iter().enumerate() {
        if u.kind == Kind::Veh && !u.alive && (u.side == o.player || w.last_seen[o.player.idx()][j].is_some() || o.reveal_all) {
            draw_vehicle(w, cam, u, o, 0.0);
        }
    }
    for (j, u) in w.units.iter().enumerate() {
        if !u.alive || u.kind == Kind::Veh || !visible_to(w, o.player, j, o.reveal_all) {
            continue;
        }
        draw_infantry(w, cam, j, u, o);
    }
    for (j, u) in w.units.iter().enumerate() {
        if !u.alive || u.kind != Kind::Veh || !visible_to(w, o.player, j, o.reveal_all) {
            continue;
        }
        draw_vehicle(w, cam, u, o, o.highlight(j));
    }
    // last known positions of enemies out of sight
    for (j, u) in w.units.iter().enumerate() {
        if u.side == o.player || !u.alive || w.seen[o.player.idx()][j] || o.reveal_all {
            continue;
        }
        if let Some((p, t)) = w.last_seen[o.player.idx()][j] {
            let age = w.time - t;
            if age < 45.0 {
                let a = 0.55 * (1.0 - age / 45.0);
                let c = cam.w2s(p);
                let col = Color::new(0.9, 0.3, 0.25, a);
                draw_circle_lines(c.x, c.y, 7.0, 1.5, col);
                text_shadow("?", c.x - 3.0, c.y + 5.0, 14, col, o.font);
            }
        }
    }
    draw_fx(w, cam, o);
    // unit tags
    for tag in o.tags {
        let u = &w.units[tag.unit];
        let sel = o.selected.contains(&tag.unit);
        let hov = o.hover.contains(&tag.unit);
        let own = u.side == o.player;
        let b = tag.r;
        if tag.moved {
            let c = cam.w2s(u.pos);
            draw_line(c.x, b.y + b.h, c.x, c.y, 1.0, Color::new(1.0, 1.0, 1.0, 0.35));
        }
        draw_rectangle(b.x, b.y, b.w, b.h, Color::new(0.08, 0.09, 0.08, if sel || hov { 0.9 } else { 0.65 }));
        draw_rectangle(b.x, b.y, 4.0, b.h, if own { state_color(u) } else { side_color(u.side) });
        if sel || hov {
            draw_rectangle_lines(b.x, b.y, b.w, b.h, 2.0, Color::new(1.0, 1.0, 1.0, if sel { 0.9 } else { 0.5 }));
        }
        text(&tag.txt, b.x + 9.0, b.y + 15.0, TAG_FONT, if own { WHITE } else { Color::from_rgba(255, 190, 180, 255) }, o.font);
    }
}

const TAG_FONT: u16 = 15;

/// A unit's name label on screen. Labels can be clicked in place of the unit.
pub struct Tag {
    pub unit: usize,
    pub r: Rect,
    txt: String,
    /// pushed up from its usual place to clear another label
    moved: bool,
}

/// Lay out the labels of `units`, stacking those that would cover each other.
pub fn lay_tags(w: &World, cam: &Cam, player: Side, font: Option<&Font>, units: impl Iterator<Item = usize>, tags: &mut Vec<Tag>) {
    for j in units {
        let u = &w.units[j];
        let c = cam.w2s(u.pos);
        if !cam.vp.contains(c) || tags.iter().any(|t| t.unit == j) {
            continue;
        }
        let txt = if u.side == player { u.name() } else { u.type_name.to_string() };
        let up = match &u.veh {
            Some(v) => v.def.len * 0.5 * cam.piece_zoom() + 12.0,
            None => 14.0f32.max(cam.zoom * 3.0),
        };
        let bw = measure(&txt, font, TAG_FONT) + 16.0;
        let mut r = Rect::new(c.x - bw * 0.5, c.y - up - 16.0, bw, 20.0);
        let mut moved = false;
        for _ in 0..8 {
            let Some(hit) = tags.iter().find(|t| t.r.overlaps(&r)) else { break };
            r.y = hit.r.y - r.h - 1.0;
            moved = true;
        }
        tags.push(Tag { unit: j, r, txt, moved });
    }
}

pub fn state_color(u: &Unit) -> Color {
    if u.falling_back() {
        return Color::from_rgba(240, 150, 60, 255);
    }
    match u.state {
        UState::Ready | UState::Moving => Color::from_rgba(120, 200, 110, 255),
        UState::Suppressed => Color::from_rgba(230, 210, 90, 255),
        UState::Pinned => Color::from_rgba(240, 150, 60, 255),
        UState::Cowering | UState::Routing => Color::from_rgba(235, 70, 60, 255),
        UState::Surrendered | UState::Destroyed => Color::from_rgba(130, 130, 130, 255),
    }
}

fn draw_infantry(w: &World, cam: &Cam, j: usize, u: &Unit, o: &DrawOpts) {
    let z = cam.piece_zoom();
    let hl = o.highlight(j);
    let season = w.map.season;
    let body = rgb(uniform_rgb(u.side, season), 1.0);
    let helmet = match (u.side, season) {
        (Side::De, _) => Color::from_rgba(62, 66, 56, 255),
        (Side::Su, Season::Winter) => Color::from_rgba(200, 202, 198, 255),
        (Side::Su, _) => Color::from_rgba(78, 90, 52, 255),
    };
    let outline = if u.side == Side::De { Color::from_rgba(24, 28, 34, 255) } else { Color::from_rgba(70, 22, 16, 255) };
    // gun or mortar piece
    if let Some(g) = &u.gun {
        let c = cam.w2s(u.pos);
        let s = g.def.size;
        let a = g.angle;
        let col = if g.dead { Color::from_rgba(50, 48, 45, 255) } else if u.side == Side::De { Color::from_rgba(78, 82, 74, 255) } else { Color::from_rgba(70, 82, 50, 255) };
        quad(c - dir(a) * s * 0.3 * z + vec2(1.5, 1.5), s * 0.5 * z, 1.6 * z, a, Color::new(0.0, 0.0, 0.0, 0.25));
        // trails
        for k in [-1.0f32, 1.0] {
            let p0 = c;
            let p1 = c - dir(a + k * 0.35) * s * 0.55 * z;
            draw_line(p0.x, p0.y, p1.x, p1.y, (0.18 * z).max(1.5), col);
        }
        // shield
        let sh = dir(a + PI / 2.0) * 1.0 * z;
        draw_line(c.x - sh.x, c.y - sh.y, c.x + sh.x, c.y + sh.y, (0.25 * z).max(2.0), col);
        // wheels
        for k in [-1.0f32, 1.0] {
            let p = c + dir(a + PI / 2.0) * 0.9 * k * z;
            draw_circle(p.x, p.y, (0.35 * z).max(1.5), Color::from_rgba(30, 30, 28, 255));
        }
        let tip = c + dir(a) * s * 0.55 * z;
        draw_line(c.x, c.y, tip.x, tip.y, (0.14 * z).max(1.5), col);
    }
    if u.mortar.is_some() {
        let c = cam.w2s(u.pos);
        draw_circle(c.x, c.y, (0.4 * z).max(2.0), Color::from_rgba(50, 52, 48, 255));
        let tip = c + dir(u.facing) * (0.8 * z).max(3.0);
        draw_line(c.x, c.y, tip.x, tip.y, (0.15 * z).max(1.5), Color::from_rgba(40, 40, 38, 255));
    }
    let r = cam.man_radius();
    for s in &u.soldiers {
        if !s.active() {
            continue;
        }
        let c = cam.w2s(s.pos);
        let f = dir(s.facing);
        if hl > 0.0 {
            draw_circle(c.x, c.y, r + 2.5, Color::new(1.0, 1.0, 1.0, hl));
        }
        draw_circle(c.x + 1.0, c.y + 1.0, r, Color::new(0.0, 0.0, 0.0, 0.3));
        match s.posture {
            Posture::Prone => {
                let b = c - f * r * 0.8;
                draw_circle(b.x, b.y, r * 0.85, outline);
                draw_circle(b.x, b.y, r * 0.7, body);
                draw_circle(c.x, c.y, r * 0.95, outline);
                draw_circle(c.x, c.y, r * 0.8, body);
            }
            _ => {
                draw_circle(c.x, c.y, r, outline);
                draw_circle(c.x, c.y, r * 0.82, body);
            }
        }
        let hpos = c + f * r * 0.25;
        draw_circle(hpos.x, hpos.y, r * 0.5, helmet);
        let gl = (0.9 * z).max(r * 1.6);
        let g0 = c + f * r * 0.5 + dir(s.facing + PI / 2.0) * r * 0.45;
        let g1 = g0 + f * gl;
        let gw = match s.w.class {
            WClass::Lmg | WClass::Hmg | WClass::Atr | WClass::Rocket => 2.0,
            _ => 1.2,
        };
        draw_line(g0.x, g0.y, g1.x, g1.y, gw, Color::from_rgba(28, 24, 20, 255));
        if s.hp == Health::Wounded {
            draw_circle(c.x - r * 0.6, c.y - r * 0.6, (r * 0.35).max(1.2), Color::from_rgba(200, 40, 30, 255));
        }
    }
    if u.state == UState::Surrendered {
        let c = cam.w2s(u.pos);
        draw_rectangle(c.x - 4.0, c.y - 22.0, 9.0, 7.0, WHITE);
        draw_line(c.x - 4.0, c.y - 22.0, c.x - 4.0, c.y - 8.0, 1.5, Color::from_rgba(80, 60, 40, 255));
    }
}

fn draw_vehicle(w: &World, cam: &Cam, u: &Unit, o: &DrawOpts, hl: f32) {
    let z = cam.piece_zoom();
    let v = u.veh.as_ref().unwrap();
    let d = v.def;
    let c = cam.w2s(u.pos);
    let len = d.len * z;
    let wid = d.wid * z;
    let dead = v.dead;
    let mut base = camo_rgb(d, w.map.season);
    if dead {
        base = mul(base, if v.brewed { 0.3 } else { 0.55 });
    }
    let hull = v.hull;
    if hl > 0.0 {
        quad(c, len + 6.0, wid + 6.0, hull, Color::new(1.0, 1.0, 1.0, hl));
    }
    quad(c + vec2(0.8, 0.8) * z.max(2.0), len, wid, hull, Color::new(0.0, 0.0, 0.0, 0.32));
    // tracks
    let side = dir(hull + PI / 2.0);
    let track_w = wid * 0.2;
    let tc = if dead { Color::from_rgba(25, 23, 20, 255) } else { Color::from_rgba(38, 36, 32, 255) };
    let half_track = d.id == "sdkfz251";
    for k in [-1.0f32, 1.0] {
        let tp = c + side * k * (wid * 0.5 - track_w * 0.5);
        if half_track {
            quad(tp - dir(hull) * len * 0.12, len * 0.7, track_w, hull, tc);
            let wp = c + dir(hull) * len * 0.36 + side * k * wid * 0.42;
            quad(wp, len * 0.14, track_w * 0.8, hull, tc);
        } else {
            quad(tp, len, track_w, hull, tc);
        }
    }
    let body = rgb(base, 1.0);
    quad(c, len * 0.98 + 2.0, wid * 0.8 + 2.0, hull, Color::from_rgba(20, 20, 18, 200));
    quad(c, len * 0.98, wid * 0.8, hull, body);
    // camouflage stripes
    if !dead && d.camo == Camo::Yellow && w.map.season != Season::Winter {
        for k in 0..3 {
            let off = dir(hull) * len * (k as f32 * 0.3 - 0.3);
            quad(c + off, len * 0.08, wid * 0.6, hull + 0.5, Color::from_rgba(80, 92, 52, 200));
        }
    }
    if d.open {
        quad(c - dir(hull) * len * 0.15, len * 0.45, wid * 0.45, hull, Color::from_rgba(40, 38, 34, 255));
    }
    let lit = rgb(mul(base, 1.15), 1.0);
    let ghl = rgb(mul(base, 0.85), 1.0);
    let barrel_len = match v.gun {
        Some(g) => (g.ap.0 / 230.0 * 0.5 + 0.35).min(0.9) * d.len,
        None => 0.0,
    };
    if d.tt > 0.0 {
        let tpos = c - dir(hull) * len * 0.05;
        let tr = wid * 0.33;
        draw_circle(tpos.x + 1.0, tpos.y + 1.0, tr, Color::new(0.0, 0.0, 0.0, 0.3));
        quad(tpos, tr * 2.1, tr * 1.8, v.turret, ghl);
        draw_circle(tpos.x, tpos.y, tr * 0.9, lit);
        let tip = tpos + dir(v.turret) * barrel_len * z;
        draw_line(tpos.x, tpos.y, tip.x, tip.y, (0.2 * z).max(2.0), ghl);
        if !dead {
            draw_circle(tpos.x - dir(v.turret).x * tr * 0.4, tpos.y - dir(v.turret).y * tr * 0.4, tr * 0.28, rgb(mul(base, 0.7), 1.0));
        }
        if u.side == Side::Su && z > 2.5 && !dead {
            draw_poly(tpos.x, tpos.y, 5, tr * 0.25, 0.0, Color::from_rgba(230, 230, 220, 220));
        }
    } else if v.gun.is_some() {
        let front = c + dir(hull) * len * 0.15;
        quad(c, len * 0.55, wid * 0.55, hull, ghl);
        let tip = front + dir(v.turret) * barrel_len * z;
        draw_line(front.x, front.y, tip.x, tip.y, (0.2 * z).max(2.0), ghl);
    }
    if u.side == Side::De && z > 2.5 && !dead {
        let mk = c - dir(hull) * len * 0.35;
        let s = (0.35 * z).max(3.0);
        draw_rectangle(mk.x - s * 0.5, mk.y - s * 0.15, s, s * 0.3, WHITE);
        draw_rectangle(mk.x - s * 0.15, mk.y - s * 0.5, s * 0.3, s, WHITE);
        draw_rectangle(mk.x - s * 0.35, mk.y - s * 0.08, s * 0.7, s * 0.16, BLACK);
        draw_rectangle(mk.x - s * 0.08, mk.y - s * 0.35, s * 0.16, s * 0.7, BLACK);
    }
    if dead && v.burning > 0.0 {
        let fl = ((o.t * 13.0 + u.pos.x).sin() * 0.5 + 0.5) * 0.4 + 0.6;
        let p = c - dir(hull) * len * 0.25;
        draw_circle(p.x, p.y, wid * 0.28 * fl, Color::new(1.0, 0.55, 0.1, 0.85));
        draw_circle(p.x, p.y, wid * 0.16 * fl, Color::new(1.0, 0.9, 0.4, 0.9));
    }
    if !dead && (v.immobile || v.gun_dmg) {
        draw_circle(c.x + len * 0.3, c.y - wid * 0.3, 3.5, Color::from_rgba(240, 150, 40, 255));
    }
}

fn draw_fx(w: &World, cam: &Cam, o: &DrawOpts) {
    let z = cam.zoom;
    // smoke screens
    for s in &w.smoke {
        let st = s.strength();
        let c = cam.w2s(s.p);
        for k in 0..6 {
            let a = k as f32 * 1.7 + s.p.x * 0.1;
            let off = dir(a) * s.r * 0.45 * z;
            let rr = s.r * (0.55 + (k % 3) as f32 * 0.12) * z;
            draw_circle(c.x + off.x, c.y + off.y, rr, Color::new(0.86, 0.86, 0.84, 0.16 * st));
        }
        draw_circle(c.x, c.y, s.r * 0.7 * z, Color::new(0.9, 0.9, 0.88, 0.25 * st));
    }
    for f in &w.fx {
        let t = f.age / f.life;
        match f.k {
            FxK::Tracer { a, b, heavy } => {
                let p = a.lerp(b, (t * 1.3).min(1.0));
                let q = a.lerp(b, ((t * 1.3) - 0.25).max(0.0));
                let (sp, sq) = (cam.w2s(p), cam.w2s(q));
                let col = if heavy { Color::new(1.0, 0.8, 0.45, 0.95) } else { Color::new(1.0, 0.92, 0.55, 0.85) };
                draw_line(sq.x, sq.y, sp.x, sp.y, if heavy { 2.2 } else { 1.4 }, col);
            }
            FxK::Shot { a, b } => {
                let (sa, sb) = (cam.w2s(a), cam.w2s(b));
                draw_line(sa.x, sa.y, sb.x, sb.y, 1.0, Color::new(1.0, 1.0, 0.85, 0.25 * (1.0 - t)));
            }
            FxK::Muzzle { p, ang, size } => {
                let c = cam.w2s(p + dir(ang) * 0.6);
                let r = (size * 0.45 * z).max(2.0) * (1.0 - t * 0.5);
                draw_circle(c.x, c.y, r, Color::new(1.0, 0.85, 0.4, 0.9 * (1.0 - t)));
            }
            FxK::Boom { p, r } => {
                let c = cam.w2s(p);
                let rr = r * z * (0.5 + t * 0.9);
                draw_circle(c.x, c.y, rr, Color::new(1.0, 0.55 + 0.3 * (1.0 - t), 0.15, 0.85 * (1.0 - t)));
                draw_circle(c.x, c.y, rr * 0.55, Color::new(1.0, 0.95, 0.7, 0.9 * (1.0 - t).powi(2)));
            }
            FxK::Puff { p, r, dark } => {
                let c = cam.w2s(p + vec2(t * 3.0, -t * 2.0));
                let rr = r * z * (0.6 + t * 1.2);
                let g = if dark { 0.18 } else { 0.75 };
                draw_circle(c.x, c.y, rr, Color::new(g, g, g * 0.95, 0.45 * (1.0 - t)));
            }
            FxK::Spark { p } => {
                let c = cam.w2s(p);
                for k in 0..5 {
                    let a = k as f32 * 1.3 + p.x;
                    let e = c + dir(a) * (4.0 + 10.0 * t);
                    draw_line(c.x, c.y, e.x, e.y, 1.2, Color::new(1.0, 0.9, 0.5, 1.0 - t));
                }
            }
            FxK::Flame { a, b } => {
                let (sa, sb) = (cam.w2s(a), cam.w2s(b));
                let n = 8;
                for k in 0..n {
                    let q = sa.lerp(sb, k as f32 / n as f32);
                    let jitter = ((o.t * 30.0 + k as f32).sin()) * 2.0;
                    draw_circle(q.x + jitter, q.y - jitter, (1.0 + k as f32 * 0.5) * z.max(2.0) * 0.5, Color::new(1.0, 0.5 + 0.04 * k as f32, 0.1, 0.8 * (1.0 - t)));
                }
            }
            FxK::Dust { p } => {
                let c = cam.w2s(p);
                draw_circle(c.x, c.y, (2.0 + t * 3.0) * z, Color::new(0.55, 0.47, 0.35, 0.5 * (1.0 - t)));
            }
            FxK::Rocket { a, b } => {
                let p = cam.w2s(a.lerp(b, t));
                let q = cam.w2s(a.lerp(b, (t - 0.2).max(0.0)));
                draw_line(q.x, q.y, p.x, p.y, 2.0, Color::new(0.8, 0.8, 0.8, 0.6));
                draw_circle(p.x, p.y, 2.5, Color::new(1.0, 0.8, 0.3, 1.0));
            }
        }
    }
}

// ====================================================================== text helpers

pub fn text(s: &str, x: f32, y: f32, size: u16, col: Color, font: Option<&Font>) {
    draw_text_ex(s, x.round(), y.round(), TextParams { font, font_size: size, color: col, ..Default::default() });
}
pub fn text_shadow(s: &str, x: f32, y: f32, size: u16, col: Color, font: Option<&Font>) {
    text(s, x + 1.0, y + 1.0, size, Color::new(0.0, 0.0, 0.0, 0.7 * col.a), font);
    text(s, x, y, size, col, font);
}
pub fn measure(s: &str, font: Option<&Font>, size: u16) -> f32 {
    measure_text(s, font, size, 1.0).width
}
