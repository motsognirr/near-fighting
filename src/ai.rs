//! Computer opponent: deployment, attack by bounds, defence with reserves,
//! and use of off-map support.

use crate::data::*;
use crate::sim::*;
use crate::terrain::Ter;
use crate::util::*;

fn is_support_unit(u: &Unit) -> bool {
    if u.kind != Kind::Inf {
        return true;
    }
    u.sniper || u.lead || u.soldiers.len() <= 3
}

fn view_score(w: &World, p: Vec2, h: f32, toward: Vec2) -> f32 {
    let d = (toward - p).normalize_or_zero();
    let side = vec2(-d.y, d.x);
    let mut s = 0.0;
    for (dist, lat) in [(120.0, 0.0), (250.0, -60.0), (250.0, 60.0), (400.0, 0.0)] {
        let q = w.map.clamp_in(p + d * dist + side * lat);
        let (v, _) = w.map.los(p, h, q, 1.0, &[]);
        s += v;
    }
    s / 4.0
}

/// Place every unit of `side` inside its deployment zone.
pub fn deploy(w: &mut World, side: Side) {
    let scen = w.scen;
    let enemy_c = scen.zone_center(side.other());
    let own_c = scen.zone_center(side);
    let attack = scen.attacker == side;
    let ai_side = w.ai_on[side.idx()];
    // a fresh layout every battle: from the battle's own seed, not the map's
    let salt = (w.rng.next() * 4.0e9) as u32;
    let mut rng = Rng::new(scen.seed ^ salt ^ (side.idx() as u32 * 7919 + 17));
    let my_objs: Vec<(Vec2, u32)> = w.objs.iter().filter(|o| o.owner == Some(side) && scen.in_zone(side, o.p)).map(|o| (o.p, o.value)).collect();
    // weighted list of objective slots for defenders
    let mut slots: Vec<Vec2> = Vec::new();
    for (p, v) in &my_objs {
        for _ in 0..(*v + 1) {
            slots.push(*p);
        }
    }
    let ids: Vec<usize> = (0..w.units.len()).filter(|&i| w.units[i].side == side).collect();
    let mut placed: Vec<Vec2> = Vec::new();
    let zones = scen.zones[side.idx()];
    // front line for attackers: zone points nearest the enemy
    let n_front = ids.iter().filter(|&&i| w.units[i].kind == Kind::Inf).count().max(1);
    let mut k_inf = 0;
    let mut k_veh = 0;
    let mut k_slot = 0;
    for (n, &i) in ids.iter().enumerate() {
        let kind = w.units[i].kind;
        let support = is_support_unit(&w.units[i]);
        let (anchor, radius) = if attack || my_objs.is_empty() {
            // spread across the zone, infantry in front
            let z = &zones[(n * 7) % zones.len()];
            let zone_rect = (z.0, z.1, z.2, z.3);
            let to_enemy = (enemy_c - own_c).normalize_or_zero();
            let horizontal = to_enemy.x.abs() > to_enemy.y.abs();
            let frac = match kind {
                Kind::Veh => {
                    k_veh += 1;
                    (k_veh as f32 - 0.5) / (ids.len() as f32 * 0.4).max(1.0)
                }
                _ => {
                    k_inf += 1;
                    (k_inf as f32 - 0.5) / n_front as f32
                }
            };
            let frac = frac.fract();
            let depth = match kind {
                Kind::Inf => 0.25,
                Kind::Veh => 0.6,
                _ => 0.85,
            };
            let (x0, y0, ww, hh) = zone_rect;
            let p = if horizontal {
                let fx = if to_enemy.x > 0.0 { x0 + ww * (1.0 - depth) } else { x0 + ww * depth };
                vec2(fx, y0 + hh * (0.06 + frac * 0.88))
            } else {
                let fy = if to_enemy.y > 0.0 { y0 + hh * (1.0 - depth) } else { y0 + hh * depth };
                vec2(x0 + ww * (0.06 + frac * 0.88), fy)
            };
            (p, 30.0)
        } else {
            let s = slots[k_slot % slots.len().max(1)];
            k_slot += 1;
            let back = (own_c - s).normalize_or_zero();
            match kind {
                Kind::Veh => (s + back * 45.0, 55.0),
                Kind::Mortar => (s + (own_c - s) * 0.6, 60.0),
                Kind::Gun => (s - back * 15.0, 60.0),
                _ => {
                    if support {
                        (s, 50.0)
                    } else {
                        (s, 38.0)
                    }
                }
            }
        };
        let mut best: Option<(Vec2, f32)> = None;
        for t in 0..60 {
            let p = if t == 0 { anchor } else { anchor + rng.disc(radius) };
            if !scen.in_zone(side, p) || !w.map.inside(p) {
                continue;
            }
            let k = w.map.idxc(p);
            let ok = if kind == Kind::Veh { w.map.veh_ok[k] } else { w.map.t[k].info().inf > 0.0 };
            if !ok {
                continue;
            }
            let crowd: f32 = placed.iter().map(|q| {
                let d = q.distance(p);
                if d < 14.0 {
                    (14.0 - d) * 0.15
                } else {
                    0.0
                }
            }).sum();
            let mut sc = w.map.cover[k] * 2.0 + w.map.conceal[k] - crowd - p.distance(anchor) * 0.01;
            if !attack {
                let hv = if kind == Kind::Veh { 2.4 } else { 1.5 };
                let vw = view_score(w, p, hv, enemy_c);
                sc += vw * match kind {
                    Kind::Gun => 3.0,
                    Kind::Veh => 2.0,
                    Kind::Mortar => 0.0,
                    _ => 1.2,
                };
            }
            if kind == Kind::Mortar {
                sc += w.map.cover[k];
            }
            if best.map_or(true, |b| sc > b.1) {
                best = Some((p, sc));
            }
        }
        let p = best.map(|b| b.0).unwrap_or(anchor);
        // fall back to the nearest passable tile in the zone
        let p = if scen.in_zone(side, p) { p } else { own_c };
        w.place_unit(i, p);
        placed.push(p);
        let u = &mut w.units[i];
        u.ai.home = p;
        if !attack {
            u.order = Order { kind: OrderKind::Defend, at: enemy_c, unit: None };
            u.face_to = Some(enemy_c);
            // fire discipline: let the attack come on, then open up at once
            // (held only once the enemy has left his start line: see World::hold_fire).
            // The player's own units fire as he orders.
            let at = u.at_range.min(150.0);
            u.ai.open_at = ai_side.then_some(match kind {
                Kind::Veh => (200.0, 450.0),
                Kind::Gun => (200.0, 400.0),
                Kind::Mortar => (0.0, 0.0),
                _ if u.sniper || u.soldiers.len() <= 3 => (250.0, at),
                _ => (150.0, at),
            });
            u.settled = false;
            // vehicles and a few rear squads form the reserve
            if kind == Kind::Veh || (kind == Kind::Inf && !support && n % 4 == 3) {
                u.ai.reserve = true;
            }
        }
        u.ai.support = support;
        u.ai.next = rng.range(2.0, 10.0);
    }
    for &i in &ids {
        w.settle(i, true);
    }
    // defenders have had time to dig in: scrape foxholes where there's no better cover
    if !attack {
        let mut holes = Vec::new();
        for &i in &ids {
            if w.units[i].kind == Kind::Veh {
                continue;
            }
            for s in &w.units[i].soldiers {
                let k = w.map.idxc(s.pos);
                if matches!(w.map.t[k], Ter::Grass | Ter::Field | Ter::Dirt | Ter::Brush | Ter::Sand | Ter::Orchard | Ter::Crater) {
                    holes.push(k);
                }
            }
        }
        for k in holes {
            w.map.t[k] = Ter::Trench;
            let (x, y) = (k % w.map.w, k / w.map.w);
            w.map.recompute(x, y, x + 1, y + 1);
        }
    }
}

/// Can vehicle i's gun pierce target t from where it stands? What counts is
/// the plate t is showing: a Tiger's side is no help to a crew facing its front.
pub fn veh_can_hurt(w: &World, i: usize, t: usize) -> bool {
    let Some(g) = w.units[i].veh.as_ref().and_then(|v| v.gun) else { return false };
    let to = w.units[i].pos - w.units[t].pos;
    let pen = g.pen_at(to.length());
    match &w.units[t].veh {
        Some(tv) => {
            let arm = tv.def.arm;
            let off = ang_diff(tv.hull, ang_of(to)).abs();
            pen >= arm.f * 0.85 || (off > 50.0 * DEG && pen >= arm.s) || (off > 130.0 * DEG && pen >= arm.r)
        }
        None => true,
    }
}

/// Seen enemy tanks that have a clear view of vehicle i, can knock it out and
/// cannot be hurt in return, nearest first.
pub fn outgunners(w: &World, i: usize) -> Vec<usize> {
    let u = &w.units[i];
    let Some(v) = u.veh.as_ref() else { return Vec::new() };
    let mut out: Vec<usize> = seen_enemies(w, u.side)
        .into_iter()
        .filter(|&e| {
            let o = &w.units[e];
            let gun = o.veh.as_ref().filter(|ov| !ov.dead && !ov.gun_dmg).and_then(|ov| ov.gun);
            gun.map_or(false, |g| g.pen_at(o.pos.distance(u.pos)) > v.def.arm.f)
                && !veh_can_hurt(w, i, e)
                && w.map.los(o.pos, o.obs_height(), u.pos, v.def.hgt * 0.7, &w.smoke).0 >= 0.12
        })
        .collect();
    out.sort_by(|&a, &b| w.units[a].pos.distance(u.pos).total_cmp(&w.units[b].pos.distance(u.pos)));
    out
}

fn seen_enemies(w: &World, side: Side) -> Vec<usize> {
    (0..w.units.len()).filter(|&j| w.units[j].side != side && w.units[j].alive && w.seen[side.idx()][j] && w.units[j].state != UState::Surrendered).collect()
}

/// A tank in trouble backs away, front to the enemy, to ground he cannot see:
/// one with its gun wrecked or half its crew gone for good, one that has been
/// hit hard or faces a tank it cannot hurt until things settle. A tank already
/// on the move past a stronger one keeps going unless it is hit. Returns true
/// while pulling back.
fn pull_back(w: &mut World, i: usize) -> bool {
    let t = w.time;
    let u = &w.units[i];
    let (pos, side) = (u.pos, u.side);
    let Some(v) = u.veh.as_ref() else { return false };
    if v.immobile {
        return false;
    }
    if u.order.kind == OrderKind::Reverse && (u.path_pending || u.path_i < u.path.len()) {
        return true;
    }
    let crippled = (v.gun.is_some() && v.gun_dmg) || v.crew * 2 <= v.def.crew && v.crew < v.def.crew;
    let hit = v.hit_from.filter(|h| t - h.1 < 12.0);
    let hurt = hit.is_some() && matches!(u.state, UState::Pinned | UState::Cowering);
    // the nearest enemy that can knock this tank out from where he stands
    let danger = seen_enemies(w, side)
        .into_iter()
        .filter(|&e| {
            let o = &w.units[e];
            let g = o.veh.as_ref().and_then(|ov| ov.gun).or(o.gun.as_ref().filter(|g| !g.dead).map(|g| g.gun));
            g.map_or(false, |g| g.pen_at(o.pos.distance(pos)) > v.def.arm.f)
        })
        .min_by(|&a, &b| w.units[a].pos.distance(pos).total_cmp(&w.units[b].pos.distance(pos)));
    let stronger = outgunners(w, i);
    let halted = !u.order.kind.is_move();
    let outmatched = !stronger.is_empty() && (halted || hit.is_some());
    if !crippled && (!(hurt || outmatched) || t < u.fallback_next) {
        return false;
    }
    // everyone to get out of sight of, the worst first
    let mut src: Vec<Vec2> = hit.map(|h| h.0).into_iter().chain(danger.map(|e| w.units[e].pos)).chain(stronger.iter().map(|&e| w.units[e].pos)).collect();
    if crippled {
        let mut near: Vec<Vec2> = seen_enemies(w, side).into_iter().filter(|&e| w.units[e].effective()).map(|e| w.units[e].pos).collect();
        near.sort_by(|a, b| a.distance(pos).total_cmp(&b.distance(pos)));
        src.extend(near.into_iter().take(5));
    }
    let hgt = v.def.hgt * 0.7;
    let rev = v.def.spd * 0.35;
    let exposed = |w: &World, q: Vec2| src.iter().filter(|f| w.map.los(**f, 2.0, q, hgt, &w.smoke).0 >= 0.12).count();
    let now = exposed(w, pos);
    if now == 0 {
        if crippled && w.units[i].order.kind.is_move() {
            w.command(i, OrderKind::None, pos, None);
        }
        return crippled; // out of it, and stays there
    }
    let away = src.iter().fold(Vec2::ZERO, |s, f| s + (pos - *f).normalize_or_zero() / f.distance(pos).max(30.0)).normalize_or_zero();
    let mut best: Option<(Vec2, f32)> = None;
    for n in 0..60 {
        // near cover first; further off only if there is none
        if n >= 40 && best.is_some() {
            break;
        }
        let r = if n < 40 { w.rng.range(15.0, 110.0) } else { w.rng.range(80.0, 220.0) };
        let q = w.map.clamp_in(pos + rotate(away, w.rng.range(-1.2, 1.2)) * r);
        if !w.map.veh_ok[w.map.idxc(q)] {
            continue;
        }
        let open = exposed(w, q);
        if open > 0 && !crippled {
            continue;
        }
        let sc = if open == 0 { 2.0 - r / 110.0 } else { (now as f32 - open as f32) / now as f32 + r / 110.0 };
        if best.map_or(true, |b| sc > b.1) {
            best = Some((q, sc));
        }
    }
    let Some((q, _)) = best else { return crippled };
    w.command(i, OrderKind::Reverse, q, None);
    let u = &mut w.units[i];
    u.ai.hold_until = t + q.distance(pos) / rev + 12.0;
    u.fallback_next = t + if crippled || hurt { 90.0 } else { 45.0 };
    true
}

/// How a tank gets to `g`: a short move away from an enemy who could hurt it
/// from behind is made in reverse, not with the thin rear plate towards him.
fn drive(w: &World, i: usize, g: Vec2, ord: OrderKind) -> OrderKind {
    let u = &w.units[i];
    let Some(v) = u.veh.as_ref() else { return ord };
    let go = g - u.pos;
    if go.length() > 60.0 {
        return ord;
    }
    let shown = seen_enemies(w, u.side).into_iter().any(|e| {
        let o = &w.units[e];
        let to = o.pos - u.pos;
        let d = to.length();
        let gun = o.veh.as_ref().and_then(|ov| ov.gun).or(o.gun.as_ref().filter(|g| !g.dead).map(|g| g.gun));
        (gun.map_or(false, |g| g.pen_at(d) > v.def.arm.r) || (o.has_at() && d < 150.0)) && go.normalize_or_zero().dot(to / d.max(1.0)) < -0.4
    });
    if shown { OrderKind::Reverse } else { ord }
}

fn rotate(v: Vec2, a: f32) -> Vec2 {
    let (s, c) = a.sin_cos();
    vec2(v.x * c - v.y * s, v.x * s + v.y * c)
}

/// Pick a covered spot near `p` reachable by this unit class, for unit `i`.
/// Squads leave each other room.
fn cover_spot(w: &mut World, i: usize, p: Vec2, r: f32, veh: bool) -> Vec2 {
    let mut best = (w.map.clamp_in(p), -1.0f32);
    for _ in 0..20 {
        let q = w.map.clamp_in(p + w.rng.disc(r));
        let k = w.map.idxc(q);
        let ok = if veh { w.map.veh_ok[k] } else { w.map.t[k].info().inf > 0.0 };
        if !ok {
            continue;
        }
        let sc = if veh { w.map.conceal[k] * 0.5 + 0.5 - if w.parked(i, q, 16.0) { 0.8 } else { 0.0 } } else { w.map.cover[k] * 1.5 + w.map.conceal[k] - if w.crowded(i, q, 11.0) { 0.7 } else { 0.0 } } - q.distance(p) * 0.01;
        if sc > best.1 {
            best = (q, sc);
        }
    }
    best.0
}

pub fn think(w: &mut World, side: Side) {
    let si = side.idx();
    if w.time < w.ai[si].next {
        return;
    }
    w.ai[si].next = w.time + 1.0;
    let attack = w.scen.attacker == side;
    use_support(w, side, attack);
    let ids: Vec<usize> = (0..w.units.len()).filter(|&i| w.units[i].side == side && w.units[i].alive).collect();
    let enemies = seen_enemies(w, side);
    let enemy_c = w.scen.zone_center(side.other());
    // objectives we want
    let mut targets: Vec<usize> = (0..w.objs.len()).filter(|&k| w.objs[k].owner != Some(side) || w.objs[k].contested).collect();
    let own_c = {
        let mut c = Vec2::ZERO;
        let mut n = 0.0;
        for &i in &ids {
            if w.units[i].kind == Kind::Inf {
                c += w.units[i].pos;
                n += 1.0;
            }
        }
        if n > 0.0 {
            c / n
        } else {
            w.scen.zone_center(side)
        }
    };
    targets.sort_by(|&a, &b| {
        let da = w.objs[a].p.distance(own_c) / (w.objs[a].value as f32 + 1.0).sqrt();
        let db = w.objs[b].p.distance(own_c) / (w.objs[b].value as f32 + 1.0).sqrt();
        da.total_cmp(&db)
    });
    let t = w.time;
    let mut k_assign = 0usize;
    for &i in &ids {
        let u = &w.units[i];
        if t < u.ai.next || matches!(u.state, UState::Routing | UState::Surrendered) || (u.state == UState::Cowering && u.kind != Kind::Veh) {
            continue;
        }
        // tank crews watch for armour and act on it faster than squads do
        let jitter = if u.kind == Kind::Veh { w.rng.range(1.5, 3.0) } else { w.rng.range(3.0, 6.0) };
        w.units[i].ai.next = t + jitter;
        let u = &w.units[i];
        let pos = u.pos;
        let kind = u.kind;
        // nearest seen enemy
        let mut near_d = f32::MAX;
        let mut near_veh_d = f32::MAX;
        for &e in &enemies {
            let d = w.units[e].pos.distance(pos);
            if w.units[e].kind == Kind::Veh {
                if w.units[e].veh_alive() {
                    near_veh_d = near_veh_d.min(d);
                }
            } else {
                near_d = near_d.min(d);
            }
        }
        let moving = u.order.kind.is_move() && (u.path_pending || u.path_i < u.path.len());
        // stuck on a move for too long
        if moving && u.pos.distance(u.ai.last_pos) < 1.0 && t - u.ai.last_moved > 25.0 {
            w.command(i, OrderKind::None, pos, None);
            continue;
        }
        if !moving || u.pos.distance(u.ai.last_pos) > 1.0 {
            let u = &mut w.units[i];
            u.ai.last_pos = u.pos;
            u.ai.last_moved = t;
        }
        let u = &w.units[i];
        if kind == Kind::Mortar || kind == Kind::Gun {
            continue; // static fire support
        }
        if kind == Kind::Veh && pull_back(w, i) {
            continue;
        }
        if w.units[i].state == UState::Cowering {
            continue;
        }
        // bailed-out crews are no infantry: they make their way to the rear
        if w.units[i].team.map_or(false, |tm| tm.id.ends_with("_crew")) {
            if !moving && near_d < 250.0 {
                // enemy about: out of his sight first
                if w.seen[side.other().idx()][i] {
                    if let Some((g, _)) = w.rally_point(i) {
                        w.command(i, OrderKind::Fast, g, None);
                    }
                }
            } else if !moving && !w.scen.in_zone(side, pos) {
                let back = w.scen.zone_center(side) - pos;
                let g = cover_spot(w, i, pos + back.clamp_length_max(90.0), 15.0, false);
                w.command(i, OrderKind::Fast, g, None);
            } else if !moving && w.units[i].order.kind == OrderKind::None {
                w.command(i, OrderKind::Defend, enemy_c, None);
            }
            continue;
        }
        let u = &w.units[i];
        // vehicles stop to shoot when they can actually hurt what they see
        let can_hurt = kind == Kind::Veh && u.tgt_veh.map_or(false, |tv| veh_can_hurt(w, i, tv));
        if kind == Kind::Veh && moving && (can_hurt || (near_veh_d < 300.0 && u.tgt_veh.is_none())) && outgunners(w, i).is_empty() && t > u.ai.hold_until && t > u.ai.bound_until {
            w.command(i, OrderKind::None, pos, None);
            w.units[i].ai.hold_until = t + 10.0;
            continue;
        }
        if t < u.ai.hold_until {
            continue;
        }
        if attack {
            if targets.is_empty() {
                if !moving && u.order.kind == OrderKind::None {
                    w.command(i, OrderKind::Defend, enemy_c, None);
                }
                continue;
            }
            // keep the existing assignment if still valid
            let obj = match u.ai.obj {
                Some(o) if targets.contains(&o) => o,
                _ => {
                    let pick = if targets.len() > 1 && k_assign % 3 == 2 { targets[1] } else { targets[0] };
                    k_assign += 1;
                    w.units[i].ai.obj = Some(pick);
                    pick
                }
            };
            let op = w.objs[obj].p;
            let d = op.distance(pos);
            let u = &w.units[i];
            let pinned = u.kind != Kind::Veh && (u.state == UState::Pinned || u.gone_to_ground);
            if moving && u.supp < 45.0 && !pinned {
                continue;
            }
            if moving {
                // under heavy fire: stop and return fire
                w.command(i, OrderKind::None, pos, None);
                w.units[i].ai.hold_until = t + 10.0;
                continue;
            }
            match kind {
                Kind::Veh => {
                    // stay behind the leading infantry
                    let inf_front = ids.iter().filter(|&&q| w.units[q].kind == Kind::Inf && w.units[q].effective()).map(|&q| w.units[q].pos.distance(op)).fold(f32::MAX, f32::min);
                    let heavy = u.veh.as_ref().map_or(false, |v| v.def.arm.f >= 100.0);
                    let lead = if heavy { 10.0 } else { -25.0 };
                    let want = if inf_front == f32::MAX { OBJ_R } else { (inf_front - lead).max(25.0).min(d) };
                    // outgunned: no trading shots at a front that cannot be
                    // pierced, but close in fast and round to his flank
                    let foe = outgunners(w, i).first().copied().or(u.tgt_veh.filter(|_| !can_hurt));
                    let outranged = foe.is_some();
                    let flank = foe.map(|e| {
                        let q = &w.units[e];
                        let side = dir(q.facing + 90.0 * DEG);
                        q.pos + side * if side.dot(pos - q.pos) >= 0.0 { 90.0 } else { -90.0 }
                    }).filter(|f| f.distance(pos) > 40.0);
                    // a firefight from a halt that settles nothing: bound forward,
                    // leading pinned infantry if need be
                    let stalled = t - u.ai.engaged_since > 30.0 && t - u.ai.last_hold < 12.0;
                    if !outranged && !stalled && (can_hurt || near_veh_d < 300.0 || (u.tgt.is_some() && near_d < 250.0)) {
                        let a = &mut w.units[i].ai;
                        if t - a.last_hold > 12.0 {
                            a.engaged_since = t;
                        }
                        a.last_hold = t;
                        a.hold_until = t + 8.0;
                        continue;
                    }
                    let want = if stalled { (want - 40.0).max(25.0).min(d) } else { want };
                    if stalled {
                        let a = &mut w.units[i].ai;
                        a.engaged_since = t;
                        a.last_hold = -100.0;
                        a.bound_until = t + 15.0;
                    }
                    if d > want + 25.0 || outranged || (stalled && d > want) {
                        let step = (d - want).clamp(30.0, if outranged { 140.0 } else { 90.0 });
                        let goal = match flank {
                            Some(f) => pos + (f - pos).clamp_length_max(140.0),
                            None => pos + (op - pos) / d * step.min(d),
                        };
                        let g = cover_spot(w, i, goal, 18.0, true);
                        let ord = if outranged || near_veh_d > 600.0 { OrderKind::Fast } else { OrderKind::Move };
                        let ord = drive(w, i, g, ord);
                        w.command(i, ord, g, None);
                    }
                }
                _ => {
                    let support = u.ai.support;
                    if support {
                        // overwatch from ~200 m
                        let ov = op + (own_c - op).normalize_or_zero() * 200.0;
                        if pos.distance(ov) > 40.0 && d > 180.0 {
                            let g = cover_spot(w, i, ov, 30.0, false);
                            w.command(i, OrderKind::Move, g, None);
                        } else if w.units[i].order.kind == OrderKind::None {
                            w.command(i, OrderKind::Defend, op, None);
                        }
                        continue;
                    }
                    if d < OBJ_R * 0.6 {
                        if w.units[i].order.kind != OrderKind::Defend {
                            w.command(i, OrderKind::Defend, enemy_c, None);
                        }
                        continue;
                    }
                    // A squad shot down to a remnant leads no attack: it holds
                    // where it is, and follows once a stronger one is ahead.
                    if u.strength_frac() < 0.35 {
                        let led = ids.iter().any(|&q| {
                            let o = &w.units[q];
                            q != i && o.kind == Kind::Inf && o.effective() && o.strength_frac() >= 0.35 && o.pos.distance(op) + 30.0 < d
                        });
                        if !led {
                            if u.order.kind == OrderKind::None {
                                w.command(i, OrderKind::Defend, op, None);
                            }
                            continue;
                        }
                    }
                    let supp = u.supp;
                    if near_d < 160.0 && supp > 25.0 {
                        w.units[i].ai.hold_until = t + 12.0;
                        continue;
                    }
                    // Fire has come this way lately: no strolling. The squad goes
                    // forward in short rushes from cover to cover, and gets its
                    // breath back between them.
                    let shot_at = supp > 8.0 || u.threats.iter().any(|th| t - th.t < 25.0 && th.w > 4.0);
                    if shot_at && u.fatigue > 45.0 {
                        w.units[i].ai.hold_until = t + 6.0;
                        continue;
                    }
                    let bound = if shot_at { 40.0 } else if near_d < 220.0 { 55.0 } else { 95.0 };
                    let final_leg = d <= bound + 10.0;
                    let g = if final_leg {
                        let q = op + w.rng.disc(10.0);
                        cover_spot(w, i, q, 8.0, false)
                    } else {
                        cover_spot(w, i, pos + (op - pos) / d * bound, if shot_at { 16.0 } else { 22.0 }, false)
                    };
                    let ord = if final_leg && supp < 30.0 {
                        OrderKind::Fast
                    } else if near_d < 130.0 && supp > 10.0 {
                        OrderKind::Sneak
                    } else if shot_at {
                        OrderKind::Fast
                    } else {
                        OrderKind::Move
                    };
                    w.command(i, ord, g, None);
                }
            }
        } else {
            // ---------------- defence
            let u = &w.units[i];
            if moving {
                continue;
            }
            // reserves counter-attack threatened objectives
            if u.ai.reserve {
                let threatened = (0..w.objs.len())
                    .filter(|&k| {
                        let o = &w.objs[k];
                        (o.owner != Some(side) || o.contested) && enemies.iter().any(|&e| w.units[e].pos.distance(o.p) < 120.0) || o.owner != Some(side)
                    })
                    .min_by(|&a, &b| w.objs[a].p.distance(pos).total_cmp(&w.objs[b].p.distance(pos)));
                if let Some(k) = threatened {
                    let op = w.objs[k].p;
                    let d = op.distance(pos);
                    if kind == Kind::Veh {
                        let stand = op + (pos - op).normalize_or_zero() * 70.0;
                        if pos.distance(stand) > 30.0 && u.tgt_veh.is_none() {
                            let g = cover_spot(w, i, stand, 25.0, true);
                            let ord = drive(w, i, g, OrderKind::Move);
                            w.command(i, ord, g, None);
                        }
                    } else if d > OBJ_R * 0.6 {
                        let g = cover_spot(w, i, op, 12.0, false);
                        w.command(i, if d > 100.0 { OrderKind::Fast } else { OrderKind::Move }, g, None);
                    }
                    continue;
                }
            }
            // badly hurt units fall back toward friendly ground
            let frac = u.strength_frac();
            if kind == Kind::Inf && frac < 0.35 && u.supp > 30.0 && near_d < 120.0 {
                let fb = w.scen.zone_center(side);
                let g = cover_spot(w, i, pos + (fb - pos).normalize_or_zero() * 80.0, 25.0, false);
                w.command(i, OrderKind::Move, g, None);
                continue;
            }
            // drift back to the assigned position once things are quiet
            let home = u.ai.home;
            if pos.distance(home) > 25.0 && near_d > 200.0 && u.supp < 10.0 && !u.ai.reserve {
                let ord = drive(w, i, home, OrderKind::Move);
                w.command(i, ord, home, None);
                continue;
            }
            if w.units[i].order.kind == OrderKind::None && pos.distance(home) <= 25.0 {
                w.command(i, OrderKind::Defend, enemy_c, None);
            }
        }
    }
}

fn use_support(w: &mut World, side: Side, attack: bool) {
    let si = side.idx();
    if w.support[si].iter().all(|s| s.left == 0) {
        return;
    }
    let t = w.time;
    if t < w.ai[si].sup_cd {
        return;
    }
    // attacker opens with a preparation on the nearest enemy objective
    if attack && !w.ai[si].prep_done && t > 8.0 {
        w.ai[si].prep_done = true;
        let own = w.scen.zone_center(side);
        let spread = w.support[si].iter().filter(|s| s.left > 0).map(|s| s.def.spread).fold(0.0, f32::max);
        let clear = |w: &World, p: Vec2| !w.units.iter().any(|u| u.side == side && u.alive && u.pos.distance(p) < spread + 85.0);
        let tgt = (0..w.objs.len()).filter(|&k| w.objs[k].owner != Some(side) && clear(w, w.objs[k].p)).min_by(|&a, &b| w.objs[a].p.distance(own).total_cmp(&w.objs[b].p.distance(own)));
        if let Some(k) = tgt {
            let best = (0..w.support[si].len()).filter(|&s| w.support[si][s].left > 0).max_by(|&a, &b| {
                let ea = w.support[si][a].def.shells as f32 * w.support[si][a].def.he.r;
                let eb = w.support[si][b].def.shells as f32 * w.support[si][b].def.he.r;
                ea.total_cmp(&eb)
            });
            if let Some(s) = best {
                let p = w.objs[k].p;
                w.call_support(side, s, p);
                w.ai[si].sup_cd = t + 60.0;
                return;
            }
        }
    }
    // otherwise strike clusters of spotted enemies, keeping clear of our own men
    let enemies = seen_enemies(w, side);
    let mut best: Option<(Vec2, f32)> = None;
    for &e in &enemies {
        let p = w.units[e].pos;
        let mut val = 0.0;
        for &f in &enemies {
            let d = w.units[f].pos.distance(p);
            if d < 50.0 {
                val += if w.units[f].kind == Kind::Veh { 2.0 } else { 1.0 };
            }
        }
        // defenders keep their guns quiet until the attack has come on: then
        // the defensive fire plan comes down on anyone off his start line
        if !attack && (w.scen.in_zone(side.other(), p) || !w.units.iter().any(|u| u.side == side && u.ai.sprung)) {
            continue;
        }
        let max_spread = w.support[si].iter().filter(|s| s.left > 0).map(|s| s.def.spread).fold(0.0, f32::max);
        let friendly_close = w.units.iter().any(|u| u.side == side && u.alive && u.pos.distance(p) < max_spread + 70.0);
        if friendly_close {
            continue;
        }
        if best.map_or(true, |b| val > b.1) {
            best = Some((p, val));
        }
    }
    if let Some((p, val)) = best {
        if val >= 2.0 || (!attack && t > 240.0 && val >= 1.0) {
            let has_veh = enemies.iter().any(|&e| w.units[e].kind == Kind::Veh && w.units[e].pos.distance(p) < 50.0);
            let pick = (0..w.support[si].len()).filter(|&s| w.support[si][s].left > 0).max_by(|&a, &b| {
                let sa = if w.support[si][a].def.ptab && has_veh { 10.0 } else { 0.0 } + w.support[si][a].def.he.r;
                let sb = if w.support[si][b].def.ptab && has_veh { 10.0 } else { 0.0 } + w.support[si][b].def.he.r;
                sa.total_cmp(&sb)
            });
            if let Some(s) = pick {
                w.call_support(side, s, p);
                w.ai[si].sup_cd = t + 90.0;
            }
        }
    }
}
