//! Battlefield grid: terrain types, heightmap, cover, line of sight and the
//! map-building toolkit used by the scenarios.

use crate::util::*;

/// metres per tile
pub const TS: f32 = 2.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum Ter {
    Grass,
    Field,
    Road,
    Dirt,
    Mud,
    Forest,
    Brush,
    BldWood,
    BldStone,
    Rubble,
    Wall,
    Trench,
    Water,
    Shallow,
    Bridge,
    Wire,
    Crater,
    Rail,
    AtDitch,
    Ice,
    Hedge,
    Paved,
    Hall,
    Sand,
    Orchard,
}

pub struct TInfo {
    pub name: &'static str,
    /// infantry speed multiplier (0 = impassable)
    pub inf: f32,
    /// vehicle speed multiplier (0 = impassable)
    pub veh: f32,
    /// protection vs small arms 0..1
    pub cover: f32,
    /// protection vs blast
    pub hec: f32,
    pub conceal: f32,
    /// obstacle height for line of sight
    pub h: f32,
    /// if >0, obstacle is partial: visibility lost per 2 m crossed
    pub dens: f32,
    /// soldiers can be inside (buildings): the first metres don't block their view
    pub inside: bool,
}
macro_rules! ti {
    ($n:expr, $inf:expr, $veh:expr, $c:expr, $hc:expr, $co:expr, $h:expr, $d:expr, $in:expr) => {
        TInfo { name: $n, inf: $inf, veh: $veh, cover: $c, hec: $hc, conceal: $co, h: $h, dens: $d, inside: $in }
    };
}
pub static TINFO: [TInfo; 25] = [
    ti!("Open ground", 1.0, 1.0, 0.05, 0.05, 0.10, 0.0, 0.0, false),
    ti!("Crops", 0.85, 0.9, 0.05, 0.05, 0.45, 0.9, 0.35, false),
    ti!("Road", 1.1, 1.6, 0.0, 0.0, 0.0, 0.0, 0.0, false),
    ti!("Track", 1.0, 1.25, 0.02, 0.02, 0.05, 0.0, 0.0, false),
    ti!("Marsh", 0.45, 0.0, 0.05, 0.10, 0.30, 0.6, 0.2, false),
    ti!("Woods", 0.7, 0.3, 0.40, 0.30, 0.60, 12.0, 0.08, true),
    ti!("Brush", 0.8, 0.7, 0.15, 0.10, 0.50, 1.6, 0.25, false),
    ti!("Wooden building", 0.7, 0.0, 0.50, 0.35, 0.70, 6.0, 0.0, true),
    ti!("Stone building", 0.7, 0.0, 0.70, 0.60, 0.70, 10.0, 0.0, true),
    ti!("Rubble", 0.55, 0.35, 0.55, 0.50, 0.50, 1.4, 0.3, false),
    ti!("Wall", 0.6, 0.5, 0.60, 0.40, 0.30, 0.9, 0.0, false),
    ti!("Trench", 0.75, 0.4, 0.75, 0.75, 0.60, 0.0, 0.0, false),
    ti!("Deep water", 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, false),
    ti!("Ford", 0.4, 0.3, 0.0, 0.0, 0.0, 0.0, 0.0, false),
    ti!("Bridge", 1.0, 1.2, 0.05, 0.05, 0.0, 0.0, 0.0, false),
    ti!("Barbed wire", 0.25, 0.9, 0.0, 0.0, 0.0, 0.0, 0.0, false),
    ti!("Shell crater", 0.8, 0.6, 0.45, 0.40, 0.30, 0.0, 0.0, false),
    ti!("Railway", 0.8, 0.7, 0.35, 0.30, 0.20, 0.0, 0.0, false),
    ti!("Anti-tank ditch", 0.5, 0.0, 0.70, 0.60, 0.50, 0.0, 0.0, false),
    ti!("Frozen river", 0.7, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, false),
    ti!("Hedgerow", 0.5, 0.4, 0.30, 0.20, 0.60, 2.5, 0.35, false),
    ti!("Paved yard", 1.0, 1.1, 0.03, 0.03, 0.05, 0.0, 0.0, false),
    ti!("Factory hall", 0.8, 0.0, 0.60, 0.50, 0.60, 12.0, 0.0, true),
    ti!("Sand", 0.85, 0.8, 0.02, 0.02, 0.05, 0.0, 0.0, false),
    ti!("Orchard", 0.9, 0.7, 0.15, 0.10, 0.35, 5.0, 0.05, false),
];
impl Ter {
    #[inline]
    pub fn info(self) -> &'static TInfo {
        &TINFO[self as usize]
    }
    pub fn is_building(self) -> bool {
        matches!(self, Ter::BldWood | Ter::BldStone | Ter::Hall)
    }
    pub fn is_water(self) -> bool {
        matches!(self, Ter::Water | Ter::Shallow | Ter::Ice)
    }
    /// Height of a soldier's head when sheltering in a hole of this type
    pub fn dug_height(self) -> Option<f32> {
        match self {
            Ter::Trench => Some(0.4),
            Ter::AtDitch => Some(0.3),
            Ter::Crater => Some(0.6),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Season {
    Summer,
    Autumn,
    Winter,
    Spring,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum BKind {
    Wood,
    Stone,
    Hall,
    Church,
}

pub struct Building {
    pub c: Vec2,
    pub hw: f32,
    pub hh: f32,
    pub ang: f32,
    pub kind: BKind,
    pub tint: f32,
}

pub struct Smoke {
    pub p: Vec2,
    pub r: f32,
    pub dens: f32,
    pub life: f32,
    pub max: f32,
}
impl Smoke {
    pub fn strength(&self) -> f32 {
        let age = self.max - self.life;
        let grow = (age / 4.0).min(1.0);
        let fade = (self.life / 15.0).min(1.0);
        grow * fade
    }
}

pub struct Map {
    pub w: usize,
    pub h: usize,
    pub wm: f32,
    pub hm: f32,
    pub t: Vec<Ter>,
    pub z: Vec<f32>,
    pub cover: Vec<f32>,
    pub hec: Vec<f32>,
    pub conceal: Vec<f32>,
    pub veh_ok: Vec<bool>,
    pub blocked: Vec<bool>,
    pub bid: Vec<u16>,
    pub buildings: Vec<Building>,
    pub rails: Vec<Vec<Vec2>>,
    pub season: Season,
    pub noise: Noise,
    pub seed: u32,
    /// regions changed during battle (tile rect) that need re-rendering
    pub dirty: Vec<(usize, usize, usize, usize)>,
}

impl Map {
    pub fn new(wm: f32, hm: f32, season: Season, seed: u32) -> Map {
        let w = (wm / TS).ceil() as usize;
        let h = (hm / TS).ceil() as usize;
        let n = w * h;
        Map {
            w,
            h,
            wm: w as f32 * TS,
            hm: h as f32 * TS,
            t: vec![Ter::Grass; n],
            z: vec![0.0; n],
            cover: vec![0.0; n],
            hec: vec![0.0; n],
            conceal: vec![0.0; n],
            veh_ok: vec![true; n],
            blocked: vec![false; n],
            bid: vec![0; n],
            buildings: Vec::new(),
            rails: Vec::new(),
            season,
            noise: Noise::new(seed ^ 0x5151),
            seed,
            dirty: Vec::new(),
        }
    }

    #[inline]
    pub fn idx(&self, p: Vec2) -> Option<usize> {
        if p.x < 0.0 || p.y < 0.0 {
            return None;
        }
        let tx = (p.x / TS) as usize;
        let ty = (p.y / TS) as usize;
        if tx >= self.w || ty >= self.h {
            None
        } else {
            Some(ty * self.w + tx)
        }
    }
    #[inline]
    pub fn idxc(&self, p: Vec2) -> usize {
        let tx = ((p.x / TS) as isize).clamp(0, self.w as isize - 1) as usize;
        let ty = ((p.y / TS) as isize).clamp(0, self.h as isize - 1) as usize;
        ty * self.w + tx
    }
    #[inline]
    pub fn ter(&self, p: Vec2) -> Ter {
        self.t[self.idxc(p)]
    }
    #[inline]
    pub fn zc(&self, p: Vec2) -> f32 {
        self.z[self.idxc(p)]
    }
    #[inline]
    pub fn center(&self, i: usize) -> Vec2 {
        vec2(((i % self.w) as f32 + 0.5) * TS, ((i / self.w) as f32 + 0.5) * TS)
    }
    pub fn inside(&self, p: Vec2) -> bool {
        p.x >= 0.0 && p.y >= 0.0 && p.x < self.wm && p.y < self.hm
    }
    pub fn clamp_in(&self, p: Vec2) -> Vec2 {
        vec2(p.x.clamp(1.0, self.wm - 1.0), p.y.clamp(1.0, self.hm - 1.0))
    }

    fn tile_range(&self, x0: f32, y0: f32, x1: f32, y1: f32) -> (usize, usize, usize, usize) {
        let tx0 = ((x0 / TS).floor().max(0.0)) as usize;
        let ty0 = ((y0 / TS).floor().max(0.0)) as usize;
        let tx1 = ((x1 / TS).ceil().max(0.0) as usize).min(self.w);
        let ty1 = ((y1 / TS).ceil().max(0.0) as usize).min(self.h);
        (tx0, ty0, tx1, ty1)
    }

    fn each(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, mut f: impl FnMut(&mut Map, usize, Vec2)) {
        let (tx0, ty0, tx1, ty1) = self.tile_range(x0, y0, x1, y1);
        for ty in ty0..ty1 {
            for tx in tx0..tx1 {
                let i = ty * self.w + tx;
                let c = vec2((tx as f32 + 0.5) * TS, (ty as f32 + 0.5) * TS);
                f(self, i, c);
            }
        }
    }

    // ------------------------------------------------------------ painting
    pub fn fill(&mut self, t: Ter) {
        self.t.iter_mut().for_each(|x| *x = t);
    }
    pub fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, t: Ter) {
        self.each(x, y, x + w, y + h, |m, i, _| m.t[i] = t);
    }
    pub fn rect_over(&mut self, x: f32, y: f32, w: f32, h: f32, t: Ter, only: &[Ter]) {
        self.each(x, y, x + w, y + h, |m, i, _| {
            if only.contains(&m.t[i]) {
                m.t[i] = t
            }
        });
    }
    pub fn circle(&mut self, c: Vec2, r: f32, t: Ter) {
        self.each(c.x - r, c.y - r, c.x + r, c.y + r, |m, i, p| {
            if p.distance(c) <= r {
                m.t[i] = t
            }
        });
    }
    /// Seed-derived noise offset kept small: big f32 offsets lose the fractional
    /// part and turn smooth noise into steps.
    fn seed_off(&self) -> f32 {
        (self.seed % 1009) as f32 + 0.5
    }
    /// Irregular ellipse, edges roughened with noise. `only` restricts what gets replaced.
    pub fn blob(&mut self, c: Vec2, rx: f32, ry: f32, rough: f32, t: Ter, only: &[Ter]) {
        let s = self.seed_off() * 0.013;
        self.each(c.x - rx * 1.4, c.y - ry * 1.4, c.x + rx * 1.4, c.y + ry * 1.4, |m, i, p| {
            let d = (((p.x - c.x) / rx).powi(2) + ((p.y - c.y) / ry).powi(2)).sqrt();
            let n = m.noise.fbm(p.x * 0.04 + s, p.y * 0.04, 3) - 0.5;
            if d + n * rough < 1.0 && (only.is_empty() || only.contains(&m.t[i])) {
                m.t[i] = t
            }
        });
    }
    pub fn poly(&mut self, pts: &[Vec2], t: Ter) {
        let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
        for p in pts {
            x0 = x0.min(p.x);
            y0 = y0.min(p.y);
            x1 = x1.max(p.x);
            y1 = y1.max(p.y);
        }
        let pts = pts.to_vec();
        self.each(x0, y0, x1, y1, |m, i, p| {
            if point_in_poly(p, &pts) {
                m.t[i] = t
            }
        });
    }
    /// Thick polyline
    pub fn line(&mut self, pts: &[Vec2], width: f32, t: Ter) {
        self.line_over(pts, width, t, &[]);
    }
    pub fn line_over(&mut self, pts: &[Vec2], width: f32, t: Ter, only: &[Ter]) {
        let hw = width * 0.5;
        for s in pts.windows(2) {
            let (a, b) = (s[0], s[1]);
            self.each(a.x.min(b.x) - hw - 2.0, a.y.min(b.y) - hw - 2.0, a.x.max(b.x) + hw + 2.0, a.y.max(b.y) + hw + 2.0, |m, i, p| {
                if seg_dist(p, a, b) <= hw && (only.is_empty() || only.contains(&m.t[i])) {
                    m.t[i] = t
                }
            });
        }
    }
    /// Line that doesn't overwrite these types
    pub fn line_except(&mut self, pts: &[Vec2], width: f32, t: Ter, except: &[Ter]) {
        let hw = width * 0.5;
        for s in pts.windows(2) {
            let (a, b) = (s[0], s[1]);
            self.each(a.x.min(b.x) - hw - 2.0, a.y.min(b.y) - hw - 2.0, a.x.max(b.x) + hw + 2.0, a.y.max(b.y) + hw + 2.0, |m, i, p| {
                if seg_dist(p, a, b) <= hw && !except.contains(&m.t[i]) {
                    m.t[i] = t
                }
            });
        }
    }
    /// Road: never overwrites buildings or water (use bridge() over rivers)
    pub fn road(&mut self, pts: &[Vec2], width: f32) {
        self.line_except(pts, width, Ter::Road, &[Ter::BldWood, Ter::BldStone, Ter::Hall, Ter::Water, Ter::Ice, Ter::Shallow, Ter::Bridge]);
    }
    pub fn track(&mut self, pts: &[Vec2], width: f32) {
        self.line_except(pts, width, Ter::Dirt, &[Ter::BldWood, Ter::BldStone, Ter::Hall, Ter::Water, Ter::Ice, Ter::Shallow, Ter::Bridge, Ter::Road]);
    }
    pub fn river(&mut self, pts: &[Vec2], width: f32, t: Ter) {
        self.line(pts, width, t);
        // banks a little lower
        self.ridge(pts, width + 10.0, -1.5);
    }
    pub fn bridge(&mut self, a: Vec2, b: Vec2, width: f32) {
        self.line_over(&[a, b], width, Ter::Bridge, &[Ter::Water, Ter::Ice, Ter::Shallow, Ter::Mud, Ter::AtDitch]);
        self.road(&[a, b], width);
    }
    pub fn rail(&mut self, pts: &[Vec2], embank: f32) {
        self.line_except(pts, 7.0, Ter::Rail, &[Ter::Water, Ter::Bridge]);
        if embank > 0.0 {
            self.ridge(pts, 9.0, embank);
        }
        self.rails.push(pts.to_vec());
    }
    pub fn trench(&mut self, pts: &[Vec2]) {
        // zig-zag fire trench
        let mut zz = Vec::new();
        for s in pts.windows(2) {
            let (a, b) = (s[0], s[1]);
            let len = a.distance(b);
            let d = (b - a) / len.max(0.01);
            let nrm = vec2(-d.y, d.x);
            let steps = (len / 7.0).max(1.0) as usize;
            for k in 0..steps {
                let p = a + d * (k as f32 * len / steps as f32);
                let off = if k % 2 == 0 { 2.0 } else { -2.0 };
                zz.push(p + nrm * off);
            }
        }
        if let Some(l) = pts.last() {
            zz.push(*l);
        }
        self.line_except(&zz, 2.2, Ter::Trench, &[Ter::Water, Ter::BldStone, Ter::BldWood, Ter::Hall]);
    }
    pub fn wire(&mut self, pts: &[Vec2]) {
        self.line_except(pts, 2.0, Ter::Wire, &[Ter::Water, Ter::BldStone, Ter::BldWood, Ter::Hall, Ter::Trench, Ter::Road, Ter::Bridge]);
    }
    pub fn at_ditch(&mut self, pts: &[Vec2]) {
        self.line_except(pts, 5.0, Ter::AtDitch, &[Ter::Water, Ter::Road, Ter::Bridge]);
    }

    /// Noise-driven woods inside a rectangle, replacing only open types
    pub fn woods(&mut self, x: f32, y: f32, w: f32, h: f32, thresh: f32, scale: f32, t: Ter) {
        let s = self.seed_off() * 0.37;
        self.each(x, y, x + w, y + h, |m, i, p| {
            if matches!(m.t[i], Ter::Grass | Ter::Field | Ter::Brush) {
                let n = m.noise.fbm(p.x * scale + s, p.y * scale - s, 4);
                if n > thresh {
                    m.t[i] = t
                }
            }
        });
    }
    pub fn scatter(&mut self, rng: &mut Rng, x: f32, y: f32, w: f32, h: f32, n: usize, rmin: f32, rmax: f32, t: Ter, only: &[Ter]) {
        for _ in 0..n {
            let c = vec2(rng.range(x, x + w), rng.range(y, y + h));
            let r = rng.range(rmin, rmax);
            self.blob(c, r, r * rng.range(0.6, 1.2), 0.6, t, only);
        }
    }
    pub fn craters(&mut self, rng: &mut Rng, x: f32, y: f32, w: f32, h: f32, n: usize, rmin: f32, rmax: f32) {
        for _ in 0..n {
            let c = vec2(rng.range(x, x + w), rng.range(y, y + h));
            let r = rng.range(rmin, rmax);
            self.each(c.x - r, c.y - r, c.x + r, c.y + r, |m, i, p| {
                if p.distance(c) <= r && matches!(m.t[i], Ter::Grass | Ter::Field | Ter::Dirt | Ter::Paved | Ter::Brush | Ter::Sand | Ter::Orchard) {
                    m.t[i] = Ter::Crater
                }
            });
        }
    }

    // ------------------------------------------------------------ buildings
    pub fn building(&mut self, c: Vec2, w: f32, h: f32, ang_deg: f32, kind: BKind, ruin: f32, rng: &mut Rng) {
        let ang = ang_deg * DEG;
        let (hw, hh) = (w * 0.5, h * 0.5);
        let r = (hw * hw + hh * hh).sqrt();
        let (ca, sa) = (ang.cos(), ang.sin());
        let id = (self.buildings.len() + 1) as u16;
        let t = match kind {
            BKind::Wood => Ter::BldWood,
            BKind::Hall => Ter::Hall,
            _ => Ter::BldStone,
        };
        let rs = rng.next() * 100.0;
        let mut any = false;
        self.each(c.x - r, c.y - r, c.x + r, c.y + r, |m, i, p| {
            let d = p - c;
            let u = d.x * ca + d.y * sa;
            let v = -d.x * sa + d.y * ca;
            if u.abs() <= hw && v.abs() <= hh && !m.t[i].is_water() {
                let n = m.noise.noise(p.x * 0.18 + rs, p.y * 0.18);
                if ruin > 0.0 && n < ruin {
                    m.t[i] = Ter::Rubble;
                } else {
                    m.t[i] = t;
                    m.bid[i] = id;
                    any = true;
                }
            }
        });
        if any {
            self.buildings.push(Building { c, hw, hh, ang, kind, tint: rng.next() });
        } else {
            // whole building rubble: keep the id slot consistent
            self.buildings.push(Building { c, hw: 0.0, hh: 0.0, ang, kind, tint: 0.0 });
        }
        // rubble spill around ruins
        if ruin > 0.25 {
            for _ in 0..((w * h) / 120.0) as usize {
                let p = c + rng.disc(r + 3.0);
                let rr = rng.range(1.5, 3.5);
                self.blob(p, rr, rr, 0.5, Ter::Rubble, &[Ter::Grass, Ter::Paved, Ter::Dirt, Ter::Road, Ter::Field, Ter::Brush]);
            }
        }
    }
    /// Village houses along both sides of a road polyline
    pub fn houses_along(&mut self, rng: &mut Rng, pts: &[Vec2], spacing: f32, offset: f32, kind: BKind, ruin: f32, gardens: bool) {
        for s in pts.windows(2) {
            let (a, b) = (s[0], s[1]);
            let len = a.distance(b);
            let d = (b - a) / len.max(0.01);
            let nrm = vec2(-d.y, d.x);
            let ang = d.y.atan2(d.x) / DEG;
            let mut t = rng.range(0.0, spacing * 0.5);
            while t < len {
                for side in [-1.0f32, 1.0] {
                    if rng.chance(0.82) {
                        let w = rng.range(8.0, 12.0);
                        let h = rng.range(6.0, 8.5);
                        let c = a + d * t + nrm * side * (offset + h * 0.5) + rng.disc(1.0);
                        let rr = if ruin > 0.0 { rng.range(0.0, ruin) } else { 0.0 };
                        self.building(c, w, h, ang + rng.range(-4.0, 4.0), kind, rr, rng);
                        if gardens && rng.chance(0.6) {
                            let g = c + nrm * side * (h * 0.5 + 9.0);
                            self.blob(g, 9.0, 6.0, 0.4, Ter::Orchard, &[Ter::Grass, Ter::Field]);
                        }
                        if gardens && rng.chance(0.5) {
                            let f1 = c + nrm * side * (h * 0.5 + 2.0) - d * (w * 0.5 + 1.5);
                            let f2 = f1 + nrm * side * 16.0;
                            self.line_over(&[f1, f2], 1.2, Ter::Hedge, &[Ter::Grass, Ter::Field, Ter::Orchard]);
                        }
                    }
                }
                t += spacing * rng.range(0.85, 1.2);
            }
        }
    }
    /// City block: perimeter of buildings with a courtyard
    pub fn city_block(&mut self, rng: &mut Rng, x: f32, y: f32, w: f32, h: f32, ruin: f32) {
        let depth = rng.range(10.0, 14.0);
        self.rect_over(x, y, w, h, Ter::Paved, &[Ter::Grass, Ter::Dirt, Ter::Field]);
        let mut cx = x;
        while cx < x + w - 6.0 {
            let bw = rng.range(14.0, 26.0).min(x + w - cx);
            for (yy, flip) in [(y, 0.0), (y + h - depth, 180.0)] {
                if rng.chance(0.9) {
                    let r = (ruin * rng.range(0.5, 1.4)).min(0.95);
                    self.building(vec2(cx + bw * 0.5, yy + depth * 0.5), bw - 1.0, depth, flip, BKind::Stone, r, rng);
                }
            }
            cx += bw;
        }
        let mut cy = y + depth;
        while cy < y + h - depth - 6.0 {
            let bh = rng.range(14.0, 22.0).min(y + h - depth - cy);
            for xx in [x, x + w - depth] {
                if rng.chance(0.8) {
                    let r = (ruin * rng.range(0.5, 1.4)).min(0.95);
                    self.building(vec2(xx + depth * 0.5, cy + bh * 0.5), depth, bh - 1.0, 90.0, BKind::Stone, r, rng);
                }
            }
            cy += bh;
        }
    }

    // ------------------------------------------------------------ relief
    pub fn hill(&mut self, c: Vec2, r: f32, height: f32) {
        self.each_all_z(c.x - r, c.y - r, c.x + r, c.y + r, |p, z| {
            let d = p.distance(c) / r;
            if d < 1.0 {
                let s = 0.5 + 0.5 * (d * std::f32::consts::PI).cos();
                *z += height * s;
            }
        });
    }
    pub fn ridge(&mut self, pts: &[Vec2], width: f32, height: f32) {
        let hw = width * 0.5;
        let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
        for p in pts {
            x0 = x0.min(p.x);
            y0 = y0.min(p.y);
            x1 = x1.max(p.x);
            y1 = y1.max(p.y);
        }
        let pts = pts.to_vec();
        self.each_all_z(x0 - hw, y0 - hw, x1 + hw, y1 + hw, |p, z| {
            let mut d = f32::MAX;
            for s in pts.windows(2) {
                d = d.min(seg_dist(p, s[0], s[1]));
            }
            if d < hw {
                let s = 0.5 + 0.5 * (d / hw * std::f32::consts::PI).cos();
                *z += height * s;
            }
        });
    }
    /// Escarpment: height rises from 0 at x=x_low to `height` at x=x_high (smoothstep),
    /// with a noisy edge so it doesn't look ruled.
    pub fn slope_x(&mut self, x_low: f32, x_high: f32, height: f32, wobble: f32) {
        let (a, b) = (x_low, x_high);
        let seed = self.seed_off();
        for ty in 0..self.h {
            for tx in 0..self.w {
                let p = vec2((tx as f32 + 0.5) * TS, (ty as f32 + 0.5) * TS);
                let off = (self.noise.fbm(p.y * 0.01 + seed, 3.7, 3) - 0.5) * wobble * 2.0;
                let t = ((p.x + off - a) / (b - a)).clamp(0.0, 1.0);
                let s = t * t * (3.0 - 2.0 * t);
                self.z[ty * self.w + tx] += height * s;
            }
        }
    }
    /// Gully cut into the terrain along a polyline
    pub fn gully(&mut self, pts: &[Vec2], width: f32, depth: f32) {
        self.ridge(pts, width, -depth);
    }
    pub fn roughen(&mut self, amp: f32, scale: f32) {
        let seed = self.seed_off() * 0.7;
        for ty in 0..self.h {
            for tx in 0..self.w {
                let p = vec2(tx as f32 * TS, ty as f32 * TS);
                self.z[ty * self.w + tx] += (self.noise.fbm(p.x * scale + seed, p.y * scale, 3) - 0.5) * amp;
            }
        }
    }
    fn each_all_z(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, mut f: impl FnMut(Vec2, &mut f32)) {
        let (tx0, ty0, tx1, ty1) = self.tile_range(x0, y0, x1, y1);
        for ty in ty0..ty1 {
            for tx in tx0..tx1 {
                let p = vec2((tx as f32 + 0.5) * TS, (ty as f32 + 0.5) * TS);
                f(p, &mut self.z[ty * self.w + tx]);
            }
        }
    }

    // ------------------------------------------------------------ derived data
    pub fn finalize(&mut self) {
        // water surfaces flat relative to banks
        let (w, h) = (self.w, self.h);
        self.recompute(0, 0, w, h);
    }

    /// Recompute cover / concealment / vehicle clearance for a tile rect.
    pub fn recompute(&mut self, x0: usize, y0: usize, x1: usize, y1: usize) {
        let (w, h) = (self.w, self.h);
        let ex0 = x0.saturating_sub(2);
        let ey0 = y0.saturating_sub(2);
        let ex1 = (x1 + 2).min(w);
        let ey1 = (y1 + 2).min(h);
        for ty in ey0..ey1 {
            for tx in ex0..ex1 {
                let i = ty * w + tx;
                let inf = self.t[i].info();
                let mut c = inf.cover;
                let mut hc = inf.hec;
                let mut co = inf.conceal;
                // shelter from adjacent walls, hedges, rubble and building corners
                for (dx, dy) in [(-1i32, 0i32), (1, 0), (0, -1), (0, 1), (-1, -1), (1, 1), (-1, 1), (1, -1)] {
                    let nx = tx as i32 + dx;
                    let ny = ty as i32 + dy;
                    if nx < 0 || ny < 0 || nx >= w as i32 || ny >= h as i32 {
                        continue;
                    }
                    let nt = self.t[ny as usize * w + nx as usize];
                    let f = match nt {
                        Ter::Wall | Ter::Rubble | Ter::Hedge | Ter::Rail => 0.75,
                        Ter::BldStone | Ter::BldWood | Ter::Hall => 0.5,
                        Ter::Trench | Ter::AtDitch => 0.0,
                        _ => 0.0,
                    };
                    if f > 0.0 {
                        let ni = nt.info();
                        c = c.max(ni.cover * f);
                        hc = hc.max(ni.hec * f * 0.8);
                        co = co.max(ni.conceal * f);
                    }
                }
                self.cover[i] = c;
                self.hec[i] = hc;
                self.conceal[i] = co;
            }
        }
        for ty in ey0..ey1 {
            for tx in ex0..ex1 {
                let i = ty * w + tx;
                let mut ok = self.t[i].info().veh > 0.0 && !self.blocked[i];
                if ok {
                    'n: for dy in -1i32..=1 {
                        for dx in -1i32..=1 {
                            let nx = tx as i32 + dx;
                            let ny = ty as i32 + dy;
                            if nx < 0 || ny < 0 || nx >= w as i32 || ny >= h as i32 {
                                continue;
                            }
                            let j = ny as usize * w + nx as usize;
                            if self.t[j].info().veh <= 0.0 {
                                ok = false;
                                break 'n;
                            }
                        }
                    }
                }
                self.veh_ok[i] = ok;
            }
        }
    }

    /// Heavy blast: collapse building tiles nearby into rubble. Returns true if changed.
    pub fn blast_damage(&mut self, p: Vec2, r: f32, rng: &mut Rng) -> bool {
        let mut changed = false;
        let (tx0, ty0, tx1, ty1) = self.tile_range(p.x - r, p.y - r, p.x + r, p.y + r);
        for ty in ty0..ty1 {
            for tx in tx0..tx1 {
                let i = ty * self.w + tx;
                let c = self.center(i);
                if c.distance(p) <= r && self.t[i].is_building() && rng.chance(0.65) {
                    self.t[i] = Ter::Rubble;
                    self.bid[i] = 0;
                    changed = true;
                }
            }
        }
        if changed {
            self.recompute(tx0, ty0, tx1, ty1);
            self.dirty.push((tx0.saturating_sub(2), ty0.saturating_sub(2), (tx1 + 2).min(self.w), (ty1 + 2).min(self.h)));
        }
        changed
    }

    pub fn set_blocked(&mut self, p: Vec2, r: f32, b: bool) {
        let (tx0, ty0, tx1, ty1) = self.tile_range(p.x - r, p.y - r, p.x + r, p.y + r);
        for ty in ty0..ty1 {
            for tx in tx0..tx1 {
                let i = ty * self.w + tx;
                if self.center(i).distance(p) <= r {
                    self.blocked[i] = b;
                }
            }
        }
        self.recompute(tx0, ty0, tx1, ty1);
    }

    // ------------------------------------------------------------ line of sight
    /// Visibility 0..1 from a (eye `ha` m above ground) to b (`hb` m above ground),
    /// and the fraction of the way at which the view was fully blocked (1.0 if not).
    pub fn los(&self, a: Vec2, ha: f32, b: Vec2, hb: f32, smoke: &[Smoke]) -> (f32, f32) {
        let d = a.distance(b);
        if d < 0.75 {
            return (1.0, 1.0);
        }
        let za = self.zc(a) + ha;
        let zb = self.zc(b) + hb;
        let n = d.ceil() as usize;
        let step = d / n as f32;
        let mut vis = 1.0f32;
        let delta = b - a;
        for k in 1..n {
            let t = k as f32 / n as f32;
            let p = a + delta * t;
            let i = self.idxc(p);
            let ground = self.z[i];
            let line = za + (zb - za) * t;
            if ground > line {
                return (0.0, t);
            }
            let inf = self.t[i].info();
            let mut oh = inf.h;
            if oh > 0.0 {
                let da = t * d;
                let db = d - da;
                if inf.inside && (da < 3.5 || db < 3.5) {
                    oh = 0.0;
                } else if inf.dens == 0.0 && (da < 1.2 || db < 1.2) {
                    // a wall you're leaning on doesn't hide you from yourself
                    oh = 0.0;
                }
                if ground + oh > line {
                    if inf.dens > 0.0 {
                        vis -= inf.dens * step * 0.5;
                        if vis <= 0.0 {
                            return (0.0, t);
                        }
                    } else {
                        return (0.0, t);
                    }
                }
            }
        }
        for s in smoke {
            let st = s.strength();
            if st <= 0.01 {
                continue;
            }
            let chord = chord_len(a, b, s.p, s.r);
            if chord > 0.0 {
                vis -= chord * s.dens * st;
                if vis <= 0.0 {
                    let t = ((s.p - a).dot(delta) / (d * d)).clamp(0.0, 1.0);
                    return (0.0, t);
                }
            }
        }
        (vis.clamp(0.0, 1.0), 1.0)
    }
}

pub fn point_in_poly(p: Vec2, pts: &[Vec2]) -> bool {
    let mut inside = false;
    let n = pts.len();
    let mut j = n - 1;
    for i in 0..n {
        let (a, b) = (pts[i], pts[j]);
        if ((a.y > p.y) != (b.y > p.y)) && (p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x) {
            inside = !inside;
        }
        j = i;
    }
    inside
}

/// Length of segment ab inside circle (c, r)
pub fn chord_len(a: Vec2, b: Vec2, c: Vec2, r: f32) -> f32 {
    let d = b - a;
    let len = d.length();
    if len < 1e-4 {
        return 0.0;
    }
    let u = d / len;
    let t = (c - a).dot(u);
    let closest = a + u * t;
    let h2 = r * r - closest.distance_squared(c);
    if h2 <= 0.0 {
        return 0.0;
    }
    let h = h2.sqrt();
    let t0 = (t - h).max(0.0);
    let t1 = (t + h).min(len);
    (t1 - t0).max(0.0)
}
