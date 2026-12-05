//! A* on the tile grid with per-class costs and string-pulling.

use crate::terrain::*;
use crate::util::*;
use std::cmp::Ordering;
use std::collections::BinaryHeap;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MoveClass {
    Inf,
    Sneak,
    Veh,
}

#[derive(PartialEq)]
struct Node(f32, u32);
impl Eq for Node {}
impl Ord for Node {
    fn cmp(&self, o: &Self) -> Ordering {
        o.0.total_cmp(&self.0)
    }
}
impl PartialOrd for Node {
    fn partial_cmp(&self, o: &Self) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}

pub struct Pathfinder {
    g: Vec<f32>,
    par: Vec<u32>,
    stamp: Vec<u32>,
    closed: Vec<u32>,
    cur: u32,
    heap: BinaryHeap<Node>,
}

#[inline]
pub fn tile_cost(m: &Map, i: usize, class: MoveClass) -> f32 {
    let inf = m.t[i].info();
    match class {
        MoveClass::Inf => {
            if inf.inf <= 0.0 {
                f32::INFINITY
            } else {
                1.0 / inf.inf
            }
        }
        MoveClass::Sneak => {
            if inf.inf <= 0.0 {
                f32::INFINITY
            } else {
                1.0 / inf.inf + (1.0 - m.conceal[i]) * 0.9 + (1.0 - m.cover[i]) * 0.5
            }
        }
        MoveClass::Veh => {
            if !m.veh_ok[i] {
                f32::INFINITY
            } else {
                1.0 / inf.veh
            }
        }
    }
}

impl Pathfinder {
    pub fn new(n: usize) -> Self {
        Pathfinder { g: vec![0.0; n], par: vec![0; n], stamp: vec![0; n], closed: vec![0; n], cur: 0, heap: BinaryHeap::with_capacity(4096) }
    }

    pub fn nearest_ok(m: &Map, p: Vec2, class: MoveClass) -> Option<usize> {
        let c = m.idxc(p);
        if tile_cost(m, c, class).is_finite() {
            return Some(c);
        }
        let (cx, cy) = ((c % m.w) as i32, (c / m.w) as i32);
        for r in 1..25i32 {
            let mut best: Option<(usize, i32)> = None;
            for dy in -r..=r {
                for dx in -r..=r {
                    if dx.abs() != r && dy.abs() != r {
                        continue;
                    }
                    let (x, y) = (cx + dx, cy + dy);
                    if x < 0 || y < 0 || x >= m.w as i32 || y >= m.h as i32 {
                        continue;
                    }
                    let i = y as usize * m.w + x as usize;
                    if tile_cost(m, i, class).is_finite() {
                        let d = dx * dx + dy * dy;
                        if best.map_or(true, |b| d < b.1) {
                            best = Some((i, d));
                        }
                    }
                }
            }
            if let Some(b) = best {
                return Some(b.0);
            }
        }
        None
    }

    /// Returns waypoints in metres (excluding the start), or None.
    pub fn find(&mut self, m: &Map, from: Vec2, to: Vec2, class: MoveClass) -> Option<Vec<Vec2>> {
        let s = Self::nearest_ok(m, from, class)?;
        let goal = Self::nearest_ok(m, to, class)?;
        let exact_goal = m.idxc(to) == goal;
        if s == goal {
            return Some(vec![if exact_goal { to } else { m.center(goal) }]);
        }
        self.cur = self.cur.wrapping_add(1);
        if self.cur == 0 {
            self.stamp.iter_mut().for_each(|x| *x = 0);
            self.closed.iter_mut().for_each(|x| *x = 0);
            self.cur = 1;
        }
        let cur = self.cur;
        let w = m.w as i32;
        let (gx, gy) = ((goal % m.w) as i32, (goal / m.w) as i32);
        let hmin = match class {
            MoveClass::Veh => 0.625,
            _ => 0.9,
        };
        let heur = |i: usize| {
            let dx = ((i % m.w) as i32 - gx).abs() as f32;
            let dy = ((i / m.w) as i32 - gy).abs() as f32;
            (dx.max(dy) + 0.4142 * dx.min(dy)) * hmin * 1.15
        };
        let slope_k = if class == MoveClass::Veh { 3.0 } else { 1.2 };
        self.heap.clear();
        self.g[s] = 0.0;
        self.stamp[s] = cur;
        self.par[s] = s as u32;
        self.heap.push(Node(heur(s), s as u32));
        let mut expanded = 0;
        let mut found = false;
        while let Some(Node(_, ci)) = self.heap.pop() {
            let ci = ci as usize;
            if self.closed[ci] == cur {
                continue;
            }
            self.closed[ci] = cur;
            if ci == goal {
                found = true;
                break;
            }
            expanded += 1;
            if expanded > 160_000 {
                break;
            }
            let (cx, cy) = ((ci % m.w) as i32, (ci / m.w) as i32);
            let gc = self.g[ci];
            let zc = m.z[ci];
            for (dx, dy, dd) in [(1, 0, 1.0f32), (-1, 0, 1.0), (0, 1, 1.0), (0, -1, 1.0), (1, 1, 1.4142), (-1, 1, 1.4142), (1, -1, 1.4142), (-1, -1, 1.4142)] {
                let (nx, ny) = (cx + dx, cy + dy);
                if nx < 0 || ny < 0 || nx >= w || ny >= m.h as i32 {
                    continue;
                }
                let ni = (ny * w + nx) as usize;
                if self.closed[ni] == cur {
                    continue;
                }
                let c = tile_cost(m, ni, class);
                if !c.is_finite() {
                    continue;
                }
                if dd > 1.0 {
                    // no corner cutting through impassable tiles
                    let a = (cy * w + nx) as usize;
                    let b = (ny * w + cx) as usize;
                    if !tile_cost(m, a, class).is_finite() || !tile_cost(m, b, class).is_finite() {
                        continue;
                    }
                }
                let slope = ((m.z[ni] - zc).abs() / (dd * TS)) * slope_k;
                let ng = gc + c * dd * (1.0 + slope);
                if self.stamp[ni] != cur || ng < self.g[ni] {
                    self.stamp[ni] = cur;
                    self.g[ni] = ng;
                    self.par[ni] = ci as u32;
                    self.heap.push(Node(ng + heur(ni), ni as u32));
                }
            }
        }
        if !found {
            return None;
        }
        let mut tiles = vec![goal];
        let mut c = goal;
        while c != s {
            c = self.par[c] as usize;
            tiles.push(c);
        }
        tiles.reverse();
        // string pulling: skip waypoints when the straight line is no worse
        let costs: Vec<f32> = tiles.iter().map(|&i| tile_cost(m, i, class)).collect();
        let mut out = Vec::new();
        let mut a = 0;
        while a < tiles.len() - 1 {
            let mut best = a + 1;
            let mut maxc = costs[a].max(costs[a + 1]);
            let mut b = a + 2;
            while b < tiles.len() && b - a < 60 {
                maxc = maxc.max(costs[b]);
                if line_ok(m, m.center(tiles[a]), m.center(tiles[b]), class, maxc * 1.02 + 0.01) {
                    best = b;
                }
                b += 1;
            }
            out.push(m.center(tiles[best]));
            a = best;
        }
        if exact_goal {
            if let Some(l) = out.last_mut() {
                *l = to;
            }
        }
        Some(out)
    }
}

fn line_ok(m: &Map, a: Vec2, b: Vec2, class: MoveClass, maxc: f32) -> bool {
    let d = a.distance(b);
    let n = (d / 0.9).ceil() as usize;
    for k in 0..=n {
        let p = a + (b - a) * (k as f32 / n.max(1) as f32);
        // check a small footprint for vehicles
        let c = tile_cost(m, m.idxc(p), class);
        if !c.is_finite() || c > maxc {
            return false;
        }
    }
    true
}
