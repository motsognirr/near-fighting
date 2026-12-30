use crate::data::*;
use crate::maps::*;
use crate::sim::*;

#[test]
fn ai_vs_ai_all_maps() {
    for (si, sc) in SCENARIOS.iter().enumerate() {
        let t0 = std::time::Instant::now();
        let mut w = World::new(si, Side::De, 7 + si as u32, true);
        w.begin_battle();
        let mut steps = 0;
        while w.phase == Phase::Battle && steps < 20 * 60 * 40 {
            w.step();
            w.sounds.clear();
            w.decals.clear();
            steps += 1;
            if steps % (20 * 180) == 0 {
                let c = |k: usize| w.stats[k].kia + w.stats[k].wia;
                print!("[{}m De {} Su {} ]", steps / 1200, c(0), c(1));
            }
        }
        if w.result.is_none() {
            w.finish(None, "test end".into());
        }
        let r = w.result.as_ref().unwrap();
        let s = &w.stats;
        println!(
            "{:28} {:>5.0}s sim in {:>5.1}s | winner {:?} ({}) | obj De {} Su {} | De kia {} wia {} cap {} veh {}/{} | Su kia {} wia {} cap {} veh {}/{} | units {} | sa/arty/flame/vmg/cannon/gren/mortar {:?}",
            sc.name, w.time, t0.elapsed().as_secs_f32(), r.winner, r.reason, r.obj_val[0], r.obj_val[1],
            s[0].kia, s[0].wia, s[0].captured, s[0].veh_lost, s[0].start_veh,
            s[1].kia, s[1].wia, s[1].captured, s[1].veh_lost, s[1].start_veh, w.units.len(), w.dbg
        );
    }
}


/// Bakes every map's terrain and writes PPM previews (set NF_PREVIEW_DIR).
#[test]
fn bake_previews() {
    let Ok(dir) = std::env::var("NF_PREVIEW_DIR") else { return };
    let ppm: f32 = std::env::var("NF_PPM").ok().and_then(|s| s.parse().ok()).unwrap_or(2.0);
    for (si, sc) in SCENARIOS.iter().enumerate() {
        let w = World::new(si, Side::De, 7, true);
        let t0 = std::time::Instant::now();
        let img = crate::render::bake(&w.map, ppm);
        println!("{} bake {:?} {}x{}", sc.name, t0.elapsed(), img.width, img.height);
        let mut out = format!("P6\n{} {}\n255\n", img.width, img.height).into_bytes();
        for px in img.bytes.chunks(4) {
            out.extend_from_slice(&px[..3]);
        }
        std::fs::write(format!("{dir}/map{si}.ppm"), out).unwrap();
    }
}

/// Attacker win rate per map over several seeds (NF_SEEDS, default 5; NF_MAP=index to limit).
/// The maps run side by side, one thread each.
#[test]
fn attacker_win_rates() {
    let Ok(n) = std::env::var("NF_SEEDS").map(|s| s.parse::<u32>().unwrap_or(5)) else { return };
    let only: Option<usize> = std::env::var("NF_MAP").ok().and_then(|s| s.parse().ok());
    let maps: Vec<usize> = (0..SCENARIOS.len()).filter(|&si| only.map_or(true, |o| o == si)).collect();
    let rows: Vec<(u32, f32, u32, u32)> = std::thread::scope(|sc| {
        let hs: Vec<_> = maps
            .iter()
            .map(|&si| {
                sc.spawn(move || {
                    let (mut wins, mut secs, mut att, mut def) = (0, 0.0, 0, 0);
                    for seed in 0..n {
                        let mut w = World::new(si, Side::De, 100 + seed * 7919, true);
                        w.begin_battle();
                        while w.phase == Phase::Battle {
                            w.step();
                            w.sounds.clear();
                            w.decals.clear();
                        }
                        secs += w.time;
                        let a = SCENARIOS[si].attacker;
                        if w.result.as_ref().and_then(|r| r.winner) == Some(a) {
                            wins += 1;
                        }
                        let lost = |s: Side| w.stats[s.idx()].kia + w.stats[s.idx()].wia + w.stats[s.idx()].captured;
                        att += lost(a);
                        def += lost(a.other());
                    }
                    (wins, secs, att, def)
                })
            })
            .collect();
        hs.into_iter().map(|h| h.join().unwrap()).collect()
    });
    let mut total = 0;
    for (&si, (wins, secs, att, def)) in maps.iter().zip(&rows) {
        let sc = &SCENARIOS[si];
        total += wins;
        println!("{:<32} attacker {:?} wins {:>2}/{}  avg {:>4.0}s  men lost: attacker {:>3.0} defender {:>3.0}", sc.name, sc.attacker, wins, n, secs / n as f32, *att as f32 / n as f32, *def as f32 / n as f32);
    }
    println!("TOTAL attacker wins {}/{}", total, n as usize * maps.len());
}

/// Rout diagnostics: where do broken squads run? (NF_ROUT=seeds per map)
#[test]
fn rout_behaviour() {
    use macroquad::math::Vec2;
    let Ok(n) = std::env::var("NF_ROUT").map(|s| s.parse::<u32>().unwrap_or(2)) else { return };
    struct Ep {
        start: f32,
        p0: Vec2,
        threat: Option<Vec2>,
        fire: Option<Vec2>,
        came: Option<Vec2>,
        d_enemy0: f32,
        d_enemy_min: f32,
        travel: f32,
        last: Vec2,
        last_dir: Option<Vec2>,
        reversals: u32,
        targets: u32,
        last_target: Option<Vec2>,
        trail_avail: bool,
        trail_used: bool,
    }
    #[derive(Default)]
    struct Agg {
        n: u32,
        fire: f32,
        fire_n: u32,
        fire_toward: u32,
        away: f32,
        came: f32,
        came_n: u32,
        toward_threat: u32,
        tort: f32,
        tort_n: u32,
        targets: u32,
        reversals: u32,
        closer: u32,
        rallied: u32,
        surrendered: u32,
        died: u32,
        open: u32,
        dur: f32,
        trail_avail: u32,
        trail_used: u32,
    }
    fn report(name: &str, a: &Agg) {
        let f = a.n.max(1) as f32;
        println!(
            "{:<30} routs {:>4} | away from shooters {:>5.2} ({:>2.0}% toward) | away from seen enemies {:>5.2} | cos(back the way it came) {:>5.2} | own trail available {:>3.0}% used {:>3.0}% | net move toward fire {:>3.0}% | path/net {:>4.1} | destinations {:>4.1} | 90° turns {:>4.1} | ran closer to enemy {:>3.0}% | {:>4.0}s | rallied {} surr {} dead {} open {}",
            name, a.n, a.fire / a.fire_n.max(1) as f32, a.fire_toward as f32 * 100.0 / a.fire_n.max(1) as f32, a.away / f, a.came / a.came_n.max(1) as f32, a.trail_avail as f32 * 100.0 / f, a.trail_used as f32 * 100.0 / f, a.toward_threat as f32 * 100.0 / f, a.tort / a.tort_n.max(1) as f32,
            a.targets as f32 / f, a.reversals as f32 / f, a.closer as f32 * 100.0 / f, a.dur / f, a.rallied, a.surrendered, a.died, a.open
        );
    }
    let dump: Option<usize> = std::env::var("NF_ROUT_DUMP").ok().and_then(|s| s.parse().ok());
    let mut total = Agg::default();
    for (si, sc) in SCENARIOS.iter().enumerate() {
        let mut agg = Agg::default();
        for seed in 0..n {
            let mut w = World::new(si, Side::De, 300 + seed * 7919, true);
            w.begin_battle();
            let nu = w.units.len();
            let mut hist: Vec<Vec<Vec2>> = vec![Vec::new(); nu];
            let mut eps: Vec<Option<Ep>> = (0..nu).map(|_| None).collect();
            let mut steps = 0u32;
            let nearest_enemy = |w: &World, i: usize| -> f32 {
                let u = &w.units[i];
                w.units.iter().filter(|e| e.side != u.side && e.alive && !e.captured).map(|e| e.pos.distance(u.pos)).fold(1e9, f32::min)
            };
            let finish = |ep: Ep, w: &World, i: usize, agg: &mut Agg| {
                let u = &w.units[i];
                let net = ep.last - ep.p0;
                agg.n += 1;
                agg.dur += w.time - ep.start;
                if let Some(th) = ep.threat {
                    let away = (ep.p0 - th).normalize_or_zero();
                    let c = net.normalize_or_zero().dot(away);
                    agg.away += c;
                    if c < -0.2 {
                        agg.toward_threat += 1;
                    }
                }
                if let Some(fd) = ep.fire {
                    let c = net.normalize_or_zero().dot(fd);
                    agg.fire += c;
                    agg.fire_n += 1;
                    if c < -0.2 {
                        agg.fire_toward += 1;
                        if dump == Some(si) {
                            println!(
                                "  t{:>5.0} {:?} {:<24} from ({:.0},{:.0}) to ({:.0},{:.0}) fire dir ({:.2},{:.2}) seen-enemy ctr {:?} threats {:?} trail {}",
                                ep.start, u.side, u.name(), ep.p0.x, ep.p0.y, ep.last.x, ep.last.y, fd.x, fd.y,
                                ep.threat.map(|t| (t.x as i32, t.y as i32)),
                                u.threats.iter().map(|t| (t.p.x as i32, t.p.y as i32, t.w as i32)).collect::<Vec<_>>(), u.trail.len()
                            );
                        }
                    }
                }
                if let Some(cm) = ep.came {
                    agg.came += net.normalize_or_zero().dot(cm.normalize_or_zero());
                    agg.came_n += 1;
                }
                if net.length() > 5.0 {
                    agg.tort += ep.travel / net.length();
                    agg.tort_n += 1;
                }
                agg.targets += ep.targets;
                agg.trail_avail += ep.trail_avail as u32;
                agg.trail_used += ep.trail_used as u32;
                agg.reversals += ep.reversals;
                if ep.d_enemy_min < ep.d_enemy0 - 15.0 {
                    agg.closer += 1;
                }
                if !u.alive {
                    agg.died += 1;
                } else if u.state == UState::Surrendered {
                    agg.surrendered += 1;
                } else if u.state == UState::Routing {
                    agg.open += 1;
                } else {
                    agg.rallied += 1;
                }
            };
            while w.phase == Phase::Battle {
                w.step();
                w.sounds.clear();
                w.decals.clear();
                steps += 1;
                for i in 0..nu {
                    let routing = w.units[i].alive && w.units[i].state == UState::Routing;
                    if let Some(ep) = eps[i].as_mut() {
                        let p = w.units[i].pos;
                        ep.travel += p.distance(ep.last);
                        if let Some(&tg) = w.units[i].path.last() {
                            if ep.last_target.is_none() && w.units[i].trail.iter().any(|c| *c == tg) {
                                ep.trail_used = true;
                            }
                            if ep.last_target.map_or(true, |o| o.distance(tg) > 5.0) {
                                ep.targets += 1;
                                ep.last_target = Some(tg);
                            }
                        }
                        if steps % 20 == 0 {
                            ep.d_enemy_min = ep.d_enemy_min.min(nearest_enemy(&w, i));
                            let seg = p - hist[i].last().copied().unwrap_or(p);
                            if seg.length() > 1.0 {
                                if let Some(ld) = ep.last_dir {
                                    if ld.dot(seg.normalize()) < 0.0 {
                                        ep.reversals += 1;
                                    }
                                }
                                ep.last_dir = Some(seg.normalize());
                            }
                        }
                        ep.last = p;
                        if !routing {
                            let ep = eps[i].take().unwrap();
                            finish(ep, &w, i, &mut agg);
                        }
                    } else if routing {
                        let u = &w.units[i];
                        let side = u.side.idx();
                        let mut acc = Vec2::ZERO;
                        let mut wsum = 0.0;
                        for (j, e) in w.units.iter().enumerate() {
                            if e.side == u.side || !e.alive {
                                continue;
                            }
                            if let Some((p, ts)) = w.last_seen[side][j] {
                                let d = p.distance(u.pos);
                                if w.time - ts < 30.0 && d < 350.0 {
                                    let wt = 1.0 / d.max(20.0);
                                    acc += p * wt;
                                    wsum += wt;
                                }
                            }
                        }
                        let came = u.trail.iter().rev().find(|q| q.distance(u.pos) > 40.0).map(|q| *q - u.pos);
                        let d0 = nearest_enemy(&w, i);
                        let mut fa = Vec2::ZERO;
                        for th in &u.threats {
                            let wt = th.w * 0.5f32.powf((w.time - th.t) / 15.0);
                            fa += (u.pos - th.p).normalize_or_zero() * wt / th.p.distance(u.pos).max(30.0);
                        }
                        let fire = (fa.length() > 1e-4).then(|| fa.normalize());
                        eps[i] = Some(Ep {
                            start: w.time, p0: u.pos, threat: (wsum > 0.0).then(|| acc / wsum), fire, came, d_enemy0: d0, d_enemy_min: d0,
                            travel: 0.0, last: u.pos, last_dir: None, reversals: 0, targets: 0, last_target: None,
                            trail_avail: u.trail.iter().any(|c| (35.0..=220.0).contains(&c.distance(u.pos))), trail_used: false,
                        });
                    }
                    if steps % 20 == 0 {
                        hist[i].push(w.units[i].pos);
                    }
                }
            }
            for i in 0..nu {
                if let Some(ep) = eps[i].take() {
                    finish(ep, &w, i, &mut agg);
                }
            }
        }
        report(sc.name, &agg);
        total.fire += agg.fire; total.fire_n += agg.fire_n; total.fire_toward += agg.fire_toward;
        total.n += agg.n; total.away += agg.away; total.came += agg.came; total.came_n += agg.came_n;
        total.toward_threat += agg.toward_threat; total.tort += agg.tort; total.tort_n += agg.tort_n; total.targets += agg.targets; total.trail_avail += agg.trail_avail; total.trail_used += agg.trail_used;
        total.reversals += agg.reversals; total.closer += agg.closer; total.rallied += agg.rallied; total.surrendered += agg.surrendered;
        total.died += agg.died; total.open += agg.open; total.dur += agg.dur;
    }
    report("ALL", &total);
}

/// Minute-by-minute trace of one battle (NF_TRACE=map index, NF_SEED=seed).
#[test]
fn trace_battle() {
    let Ok(si) = std::env::var("NF_TRACE").map(|s| s.parse::<usize>().unwrap()) else { return };
    let seed: u32 = std::env::var("NF_SEED").ok().and_then(|s| s.parse().ok()).unwrap_or(100);
    let mut w = World::new(si, Side::De, seed, true);
    w.begin_battle();
    let mut next = 0.0;
    let mut logged = 0;
    while w.phase == Phase::Battle {
        w.step();
        w.sounds.clear();
        w.decals.clear();
        if w.time >= next {
            next += std::env::var("NF_EVERY").ok().and_then(|s| s.parse().ok()).unwrap_or(60.0);
            println!("--- t={:.0}s", w.time);
            for u in w.units.iter().filter(|u| u.alive && (u.side == w.scen.attacker || std::env::var("NF_ALL").is_ok())) {
                let tgt = u.path.last().map(|p| format!("({:.0},{:.0})", p.x, p.y)).unwrap_or("-".into());
                println!(
                    "  {:<26} ({:>3.0},{:>3.0}) {:<11} order {:?}->({:.0},{:.0}) path {}/{} to {} supp {:.0} mor {:.0}",
                    u.name(), u.pos.x, u.pos.y, u.state_name(), u.order.kind, u.order.at.x, u.order.at.y, u.path_i, u.path.len(), tgt, u.supp, u.morale
                );
                if u.state == UState::Routing && std::env::var("NF_THREATS").is_ok() {
                    println!("      fire from {:?}", u.threats.iter().map(|t| (t.p.x as i32, t.p.y as i32, t.w as i32)).collect::<Vec<_>>());
                }
                if u.kind == Kind::Gun {
                    let other = u.side.other().idx();
                    let g = u.gun.as_ref().unwrap();
                    println!("      crew {} seen by enemy {} gun dead {} apr {} her {} reload {:.1}", u.active_count(), w.seen[other][u.id], g.dead, g.apr, g.her, g.reload);
                }
                if u.kind == Kind::Veh {
                    let side = u.side.idx();
                    let seen: Vec<_> = (0..w.units.len()).filter(|&j| w.units[j].side != u.side && w.units[j].alive && w.seen[side][j]).collect();
                    let nv = seen.iter().filter(|&&j| w.units[j].veh_alive()).map(|&j| w.units[j].pos.distance(u.pos)).fold(f32::MAX, f32::min);
                    let ni = seen.iter().filter(|&&j| w.units[j].kind != Kind::Veh).map(|&j| w.units[j].pos.distance(u.pos)).fold(f32::MAX, f32::min);
                    let front = w.units.iter().filter(|q| q.side == u.side && q.kind == Kind::Inf && q.effective()).map(|q| q.pos.x).fold(f32::MAX, f32::min);
                    println!("      tgt {:?} tgt_veh {:?} hold_until {:.0} nearest seen veh {:.0} inf {:.0} | westmost effective own inf x {:.0}", u.tgt, u.tgt_veh, u.ai.hold_until, nv, ni, front);
                }
            }
        }
        while logged < w.log.len() {
            let m = &w.log[logged];
            if std::env::var("NF_LOG").is_ok() {
                println!("  {:>5.0} {}", m.t, m.text);
            }
            logged += 1;
        }
    }
    let r = w.result.as_ref().unwrap();
    println!("winner {:?} ({}) at {:.0}s", r.winner, r.reason, w.time);
}

/// How fast does the attacker get forward? (NF_PROGRESS=seeds, NF_MAP=index to limit)
#[test]
fn attack_progress() {
    let Ok(n) = std::env::var("NF_PROGRESS").map(|s| s.parse::<u32>().unwrap_or(4)) else { return };
    let only: Option<usize> = std::env::var("NF_MAP").ok().and_then(|s| s.parse().ok());
    for (si, sc) in SCENARIOS.iter().enumerate() {
        if only.map_or(false, |o| o != si) {
            continue;
        }
        let mins = [2usize, 4, 6, 8, 10];
        let mut dist = [0.0f32; 5];
        let mut rout = [0.0f32; 5];
        let mut veh = [0.0f32; 5];
        let mut wins = 0;
        for seed in 0..n {
            let mut w = World::new(si, Side::De, 100 + seed * 7919, true);
            w.begin_battle();
            let start: Vec<_> = w.units.iter().map(|u| u.pos).collect();
            let mut mi = 0;
            let (mut routing_steps, mut inf_steps) = (0u32, 0u32);
            while w.phase == Phase::Battle {
                w.step();
                w.sounds.clear();
                w.decals.clear();
                for u in w.units.iter().filter(|u| u.alive && u.side == sc.attacker && u.kind == Kind::Inf && !u.captured) {
                    inf_steps += 1;
                    routing_steps += (u.state == UState::Routing) as u32;
                }
                if mi < mins.len() && w.time >= mins[mi] as f32 * 60.0 {
                    let goals: Vec<_> = w.objs.iter().filter(|o| o.owner != Some(sc.attacker)).map(|o| o.p).collect();
                    let inf: Vec<f32> = w.units.iter().filter(|u| u.alive && u.side == sc.attacker && u.kind == Kind::Inf && !u.captured)
                        .map(|u| goals.iter().map(|g| g.distance(u.pos)).fold(0.0f32, |a, b| if a == 0.0 { b } else { a.min(b) })).collect();
                    dist[mi] += inf.iter().sum::<f32>() / inf.len().max(1) as f32;
                    rout[mi] += routing_steps as f32 / inf_steps.max(1) as f32;
                    let vs: Vec<f32> = w.units.iter().filter(|u| u.side == sc.attacker && u.kind == Kind::Veh).map(|u| u.pos.distance(start[u.id])).collect();
                    veh[mi] += vs.iter().sum::<f32>() / vs.len().max(1) as f32;
                    mi += 1;
                }
            }
            // battles that ended early keep their last values
            while mi < mins.len() {
                dist[mi] += dist[mi - 1] / (seed + 1) as f32;
                rout[mi] += rout[mi - 1] / (seed + 1) as f32;
                veh[mi] += veh[mi - 1] / (seed + 1) as f32;
                mi += 1;
            }
            if w.result.as_ref().and_then(|r| r.winner) == Some(sc.attacker) {
                wins += 1;
            }
        }
        let f = n as f32;
        let fmt = |a: &[f32; 5], k: f32| a.iter().map(|x| format!("{:>4.0}", x / f * k)).collect::<Vec<_>>().join(" ");
        println!("{:<30} wins {}/{} | inf m to objective @2,4,6,8,10min {} | % time routing {} | tanks moved m {}", sc.name, wins, n, fmt(&dist, 1.0), fmt(&rout, 100.0), fmt(&veh, 1.0));
    }
}

/// What infantry does while it is being shot at (NF_FIRE=seeds per map, NF_MAP=index to limit).
#[test]
fn under_fire() {
    use macroquad::math::Vec2;
    let Ok(n) = std::env::var("NF_FIRE").map(|s| s.parse::<u32>().unwrap_or(2)) else { return };
    let only: Option<usize> = std::env::var("NF_MAP").ok().and_then(|s| s.parse().ok());
    #[derive(Default, Clone)]
    struct Agg {
        secs: f32,
        by_state: [f32; 6],
        changes: u32,
        flickers: u32,
        posture: u32,
        man_secs: f32,
        toggles: u32,
        shuffles: u32,
        face_n: u32,
        face_back: u32,
        face_side: u32,
        moves: [u32; 3],
        rout_moves: [u32; 3],
        routs: u32,
        units: u32,
        units_routed: u32,
        units_routed3: u32,
        rerout30: u32,
        rallies: u32,
        silent: f32,
        could_fire: f32,
        /// routs by [attacker, defender] x [unhurt and steady, shaken] x [in the open, in cover]
        why: [[[u32; 2]; 2]; 2],
        /// all infantry time by [attacker, defender] x state, and the total
        role: [[f32; 6]; 2],
        role_secs: [f32; 2],
    }
    fn sidx(s: UState) -> usize {
        match s {
            UState::Ready => 0,
            UState::Moving => 1,
            UState::Suppressed => 2,
            UState::Pinned => 3,
            UState::Cowering => 4,
            _ => 5,
        }
    }
    fn report(name: &str, a: &Agg) {
        let m = (a.secs / 60.0).max(0.01);
        let pct = |x: f32| x * 100.0 / a.secs.max(0.01);
        let mv = |v: &[u32; 3]| {
            let s = (v[0] + v[1] + v[2]).max(1) as f32;
            format!("{:>3.0}/{:>3.0}/{:>3.0}% of {:>4}", v[0] as f32 * 100.0 / s, v[1] as f32 * 100.0 / s, v[2] as f32 * 100.0 / s, v[0] + v[1] + v[2])
        };
        println!(
            "{:<30} {:>5.0} unit-min under fire | ready {:>2.0} moving {:>2.0} under-fire {:>2.0} pinned {:>2.0} cowering {:>2.0} routing {:>2.0}% | per unit-min: state changes {:>4.1} (flickers {:>4.1}) start/stops {:>4.1} reshuffles {:>4.1} | posture changes per man-min {:>4.1} | halted: back to the fire {:>2.0}% side-on {:>2.0}% | moves toward/across/away {} | routs t/x/a {} | routs {} by {}/{} units ({} 3+ times), again within 30s of rallying {}/{} | able to shoot but silent >5s {:>2.0}%",
            name, m, pct(a.by_state[0]), pct(a.by_state[1]), pct(a.by_state[2]), pct(a.by_state[3]), pct(a.by_state[4]), pct(a.by_state[5]),
            a.changes as f32 / m, a.flickers as f32 / m, a.toggles as f32 / m, a.shuffles as f32 / m, a.posture as f32 / (a.man_secs / 60.0).max(0.01),
            a.face_back as f32 * 100.0 / a.face_n.max(1) as f32, a.face_side as f32 * 100.0 / a.face_n.max(1) as f32,
            mv(&a.moves), mv(&a.rout_moves), a.routs, a.units_routed, a.units, a.units_routed3, a.rerout30, a.rallies,
            a.silent * 100.0 / a.could_fire.max(0.01)
        );
        for (k, who) in ["attacker", "defender"].iter().enumerate() {
            let p = |i: usize| a.role[k][i] * 100.0 / a.role_secs[k].max(0.01);
            println!("{:<30} {} infantry, share of the whole battle: ready {:>2.0} moving {:>2.0} under fire {:>2.0} pinned {:>2.0} cowering {:>2.0} routing or falling back {:>2.0}%", "", who, p(0), p(1), p(2), p(3), p(4), p(5));
        }
        println!("{:<30} routs [open, cover]: attacker steady {:?} shaken {:?} | defender steady {:?} shaken {:?}", "", a.why[0][0], a.why[0][1], a.why[1][0], a.why[1][1]);
    }
    let mut total = Agg::default();
    for (si, sc) in SCENARIOS.iter().enumerate() {
        if only.map_or(false, |o| o != si) {
            continue;
        }
        let mut agg = Agg::default();
        for seed in 0..n {
            let mut w = World::new(si, Side::De, 500 + seed * 7919, true);
            w.begin_battle();
            let nu = w.units.len();
            let mut prev_state: Vec<UState> = w.units.iter().map(|u| u.state).collect();
            let mut before: Vec<(UState, f32)> = w.units.iter().map(|u| (u.state, -100.0)).collect();
            let mut prev_moving: Vec<bool> = vec![false; nu];
            let mut prev_post: Vec<Vec<Posture>> = w.units.iter().map(|u| u.soldiers.iter().map(|s| s.posture).collect()).collect();
            let mut prev_slot: Vec<Vec<Vec2>> = w.units.iter().map(|u| u.soldiers.iter().map(|s| s.slot).collect()).collect();
            let mut prev_pos: Vec<Vec2> = w.units.iter().map(|u| u.pos).collect();
            let mut routs: Vec<u32> = vec![0; nu];
            let mut rallied_at: Vec<f32> = vec![-1000.0; nu];
            let mut steps = 0u32;
            while w.phase == Phase::Battle {
                w.step();
                w.sounds.clear();
                w.decals.clear();
                steps += 1;
                let t = w.time;
                for i in 0..nu {
                    let u = &w.units[i];
                    if u.kind != Kind::Inf || !u.alive || u.state == UState::Surrendered {
                        continue;
                    }
                    let ro = (u.side != sc.attacker) as usize;
                    agg.role[ro][sidx(u.state)] += DT;
                    agg.role_secs[ro] += DT;
                    // the heaviest fire lately
                    let threat = u.threats.iter().map(|th| (th.p, th.w * 0.5f32.powf((t - th.t) / 15.0))).filter(|x| x.1 > 0.5).max_by(|a, b| a.1.total_cmp(&b.1)).map(|x| x.0);
                    let hot = u.supp > 15.0 || matches!(u.state, UState::Pinned | UState::Cowering | UState::Routing);
                    if u.state != prev_state[i] {
                        if u.state == UState::Routing {
                            agg.routs += 1;
                            routs[i] += 1;
                            let role = (u.side != sc.attacker) as usize;
                            let shaken = (u.morale < 50.0) as usize;
                            let cov = (w.map.cover[w.map.idxc(u.pos)] >= 0.35) as usize;
                            agg.why[role][shaken][cov] += 1;
                            if t - rallied_at[i] < 30.0 {
                                agg.rerout30 += 1;
                            }
                        }
                        if prev_state[i] == UState::Routing {
                            agg.rallies += 1;
                            rallied_at[i] = t;
                        }
                        if hot {
                            agg.changes += 1;
                            if before[i].0 == u.state && t - before[i].1 < 3.0 {
                                agg.flickers += 1;
                            }
                        }
                        before[i] = (prev_state[i], t);
                        prev_state[i] = u.state;
                    }
                    if u.moving != prev_moving[i] {
                        if hot {
                            agg.toggles += 1;
                        }
                        if u.moving {
                            if let (Some(th), Some(&dest)) = (threat, u.path.last()) {
                                let d = dest - u.pos;
                                if d.length() > 4.0 && hot {
                                    let c = d.normalize().dot((th - u.pos).normalize_or_zero());
                                    let k = if c > 0.5 { 0 } else if c < -0.5 { 2 } else { 1 };
                                    if u.state == UState::Routing {
                                        agg.rout_moves[k] += 1;
                                    } else {
                                        agg.moves[k] += 1;
                                    }
                                }
                            }
                        }
                        prev_moving[i] = u.moving;
                    }
                    let mut reshuffled = false;
                    for (k, s) in u.soldiers.iter().enumerate() {
                        if !s.active() {
                            continue;
                        }
                        if hot {
                            agg.man_secs += DT;
                            if s.posture != prev_post[i][k] {
                                agg.posture += 1;
                            }
                        }
                        if !u.moving && u.pos == prev_pos[i] && s.slot.distance(prev_slot[i][k]) > 1.0 {
                            reshuffled = true;
                        }
                        prev_post[i][k] = s.posture;
                        prev_slot[i][k] = s.slot;
                    }
                    prev_pos[i] = u.pos;
                    if !hot {
                        continue;
                    }
                    if reshuffled {
                        agg.shuffles += 1;
                    }
                    agg.secs += DT;
                    agg.by_state[sidx(u.state)] += DT;
                    if !matches!(u.state, UState::Cowering | UState::Routing) && u.tgt.is_some() {
                        agg.could_fire += DT;
                        if t - u.last_fired > 5.0 {
                            agg.silent += DT;
                        }
                    }
                    if steps % 20 == 0 && !u.moving && u.state != UState::Routing {
                        if let Some(th) = threat {
                            let to = (th - u.pos).normalize_or_zero();
                            let mut f = Vec2::ZERO;
                            for s in u.soldiers.iter().filter(|s| s.active()) {
                                f += Vec2::new(s.facing.cos(), s.facing.sin());
                            }
                            let c = f.normalize_or_zero().dot(to);
                            agg.face_n += 1;
                            if c < -0.3 {
                                agg.face_back += 1;
                            } else if c < 0.5 {
                                agg.face_side += 1;
                            }
                        }
                    }
                }
            }
            for i in 0..nu {
                if w.units[i].kind == Kind::Inf {
                    agg.units += 1;
                    agg.units_routed += (routs[i] > 0) as u32;
                    agg.units_routed3 += (routs[i] >= 3) as u32;
                }
            }
        }
        report(sc.name, &agg);
        total.secs += agg.secs; total.changes += agg.changes; total.flickers += agg.flickers; total.posture += agg.posture; total.man_secs += agg.man_secs;
        total.toggles += agg.toggles; total.shuffles += agg.shuffles; total.face_n += agg.face_n; total.face_back += agg.face_back; total.face_side += agg.face_side;
        total.routs += agg.routs; total.units += agg.units; total.units_routed += agg.units_routed; total.units_routed3 += agg.units_routed3;
        total.rerout30 += agg.rerout30; total.rallies += agg.rallies; total.silent += agg.silent; total.could_fire += agg.could_fire;
        for k in 0..6 { total.by_state[k] += agg.by_state[k]; }
        for a in 0..2 { for b in 0..2 { for c in 0..2 { total.why[a][b][c] += agg.why[a][b][c]; } } }
        for a in 0..2 { total.role_secs[a] += agg.role_secs[a]; for b in 0..6 { total.role[a][b] += agg.role[a][b]; } }
        for k in 0..3 { total.moves[k] += agg.moves[k]; total.rout_moves[k] += agg.rout_moves[k]; }
    }
    report("ALL", &total);
}

/// Second-by-second story of single squads (NF_STORY=map, NF_SEED, NF_UNITS=comma list or count).
#[test]
fn squad_story() {
    let Ok(si) = std::env::var("NF_STORY").map(|s| s.parse::<usize>().unwrap()) else { return };
    let seed: u32 = std::env::var("NF_SEED").ok().and_then(|s| s.parse().ok()).unwrap_or(500);
    let mut w = World::new(si, Side::De, seed, true);
    w.begin_battle();
    let pick: Vec<usize> = match std::env::var("NF_UNITS") {
        Ok(s) => s.split(',').filter_map(|x| x.parse().ok()).collect(),
        Err(_) => (0..w.units.len()).filter(|&i| w.units[i].kind == Kind::Inf && w.units[i].side == w.scen.attacker).take(3).collect(),
    };
    let until: f32 = std::env::var("NF_UNTIL").ok().and_then(|s| s.parse().ok()).unwrap_or(300.0);
    let mut prev: Vec<(UState, bool, OrderKind, Posture, usize)> = pick.iter().map(|&i| (w.units[i].state, false, w.units[i].order.kind, Posture::Crouch, 0)).collect();
    while w.phase == Phase::Battle && w.time < until {
        w.step();
        w.sounds.clear();
        w.decals.clear();
        for (n, &i) in pick.iter().enumerate() {
            let u = &w.units[i];
            if !u.alive {
                continue;
            }
            let post = u.soldiers.iter().find(|s| s.active()).map(|s| s.posture).unwrap_or(Posture::Prone);
            let now = (u.state, u.moving, u.order.kind, post, u.active_count());
            if now != prev[n] {
                let th = u.threats.iter().max_by(|a, b| a.w.total_cmp(&b.w)).map(|t| (t.p - u.pos).length()).unwrap_or(0.0);
                println!(
                    "{:>6.1} #{:<2} {:<22} {:<10} {:<6} order {:<7?} lead man {:<6?} men {} supp {:>3.0} mor {:>3.0} at ({:.0},{:.0}) fire from {:.0} m",
                    w.time, i, u.name(), u.state_name(), if u.moving { "moving" } else { "halted" }, u.order.kind, post, u.active_count(), u.supp, u.morale, u.pos.x, u.pos.y, th
                );
                prev[n] = now;
            }
        }
    }
}

/// Does the fighting look right, in attack and in retreat? Covers what the other
/// diagnostics leave out: tanks, bailed-out crews, the single men of a squad,
/// covering fire and spent squads (NF_REAL=seeds per map, NF_MAP=index to limit).
#[test]
fn realism() {
    use macroquad::math::Vec2;
    let Ok(n) = std::env::var("NF_REAL").map(|s| s.parse::<u32>().unwrap_or(4)) else { return };
    let only: Option<usize> = std::env::var("NF_MAP").ok().and_then(|s| s.parse().ok());
    const NAMES: [&str; 13] = [
        "attack: squads going forward under fire with no friend firing nearby",
        "attack: squads below 35% strength leading the way forward",
        "attack: halted squads crowded within 8 m of another",
        "attack: tanks moving up >60 m ahead of all infantry",
        "retreat: men running toward the fire, first 4 s",
        "retreat: men running toward the fire, later",
        "retreat: runners ending in the shooters' sight",
        "retreat: squads stopping within 8 m of another squad",
        "crews: bailed-out men going toward the enemy",
        "tanks: crippled gun, seen by the enemy, not pulling back",
        "tanks: moving away with the rear to a gun that can pierce it",
        "tanks: hit hard (pinned or worse) and sitting still",
        "tanks: halted in plain view of a tank that outguns them",
    ];
    type Tally = [[f32; 2]; NAMES.len()];
    let maps: Vec<usize> = (0..SCENARIOS.len()).filter(|&si| only.map_or(true, |o| o == si)).collect();
    let rows: Vec<Tally> = std::thread::scope(|sc| {
        let hs: Vec<_> = maps.iter().map(|&si| sc.spawn(move || {
            let mut a: Tally = [[0.0; 2]; NAMES.len()];
            let att = SCENARIOS[si].attacker;
            for seed in 0..n {
                let mut w = World::new(si, Side::De, 500 + seed * 7919, true);
                w.begin_battle();
                let mut men: Vec<Vec<Vec2>> = Vec::new();
                let mut pos: Vec<Vec2> = Vec::new();
                let mut was: Vec<(UState, f32)> = Vec::new();
                let mut steps = 0u32;
                while w.phase == Phase::Battle {
                    w.step();
                    w.sounds.clear();
                    w.decals.clear();
                    steps += 1;
                    if steps % 10 != 0 {
                        continue;
                    }
                    let t = w.time;
                    let mut hit = |k: usize, bad: bool| {
                        a[k][0] += bad as u32 as f32;
                        a[k][1] += 1.0;
                    };
                    for i in 0..w.units.len() {
                        let u = &w.units[i];
                        if i >= pos.len() {
                            men.push(u.soldiers.iter().map(|s| s.pos).collect());
                            pos.push(u.pos);
                            was.push((u.state, t));
                            continue;
                        }
                        if !u.alive || u.state == UState::Surrendered {
                            continue;
                        }
                        let step = u.pos - pos[i];
                        let fire = u.threats.iter().map(|th| (th.p, th.w * 0.5f32.powf((t - th.t) / 15.0))).filter(|x| x.1 > 0.5).max_by(|a, b| a.1.total_cmp(&b.1)).map(|x| x.0);
                        let foe = (0..w.units.len()).filter(|&j| w.units[j].side != u.side && w.units[j].effective() && w.seen[u.side.idx()][j])
                            .min_by(|&x, &y| w.units[x].pos.distance(u.pos).total_cmp(&w.units[y].pos.distance(u.pos)));
                        let crew = u.team.map_or(false, |t| t.id.ends_with("_crew"));
                        let crowded = || w.units.iter().any(|o| o.id != i && o.side == u.side && o.kind == Kind::Inf && o.alive && !o.moving && o.pos.distance(u.pos) < 8.0);
                        if u.kind == Kind::Inf {
                            let rout = u.state == UState::Routing;
                            if was[i].0 != u.state {
                                if was[i].0 == UState::Routing {
                                    if let Some(f) = fire {
                                        hit(6, w.map.los(f, 1.6, u.pos, 1.0, &w.smoke).0 >= 0.15);
                                    }
                                    hit(7, crowded());
                                }
                                was[i] = (u.state, t);
                            }
                            if rout {
                                if let Some(f) = fire {
                                    for (k, s) in u.soldiers.iter().enumerate().filter(|(_, s)| s.active()) {
                                        let d = s.pos - men[i][k];
                                        if d.length() > 0.4 {
                                            hit(if t - was[i].1 < 4.0 { 4 } else { 5 }, d.normalize().dot((f - s.pos).normalize_or_zero()) > 0.5);
                                        }
                                    }
                                }
                            } else if crew {
                                if step.length() > 0.2 {
                                    let to = foe.map(|j| w.units[j].pos).unwrap_or(w.scen.zone_center(u.side.other()));
                                    hit(8, step.normalize().dot((to - u.pos).normalize_or_zero()) > 0.3);
                                }
                            } else if u.side == att {
                                if !u.moving {
                                    hit(2, crowded());
                                }
                                if let Some(f) = fire.filter(|_| step.length() > 0.1) {
                                    if step.normalize().dot((f - u.pos).normalize_or_zero()) > 0.5 {
                                        hit(0, !w.units.iter().any(|o| o.id != i && o.side == att && o.alive && t - o.last_fired < 6.0 && o.pos.distance(u.pos) < 200.0));
                                    }
                                }
                                if step.length() > 0.1 {
                                    let to = w.objs.iter().map(|o| o.p).min_by(|x, y| x.distance(u.pos).total_cmp(&y.distance(u.pos))).unwrap();
                                    if step.normalize().dot((to - u.pos).normalize_or_zero()) > 0.3 {
                                        let led = w.units.iter().any(|o| o.id != i && o.side == att && o.kind == Kind::Inf && o.effective() && o.strength_frac() >= 0.35 && o.pos.distance(to) < to.distance(u.pos));
                                        hit(1, u.strength_frac() < 0.35 && !led);
                                    }
                                }
                            }
                        } else if let (Kind::Veh, Some(v)) = (u.kind, u.veh.as_ref()) {
                            if let Some(j) = foe {
                                let fp = w.units[j].pos;
                                let to = (fp - u.pos).normalize_or_zero();
                                let seen = w.seen[u.side.other().idx()][i];
                                let going = if step.length() > 0.15 { step.normalize().dot(to) } else { 0.0 };
                                if !v.immobile && seen {
                                    if v.gun_dmg {
                                        hit(9, going > -0.3);
                                    }
                                    let e = &w.units[j];
                                    let ed = fp.distance(u.pos);
                                    let gun = e.veh.as_ref().and_then(|x| x.gun).or(e.gun.as_ref().filter(|g| !g.dead).map(|g| g.gun));
                                    let bites = gun.map_or(false, |g| g.pen_at(ed) > v.def.arm.r) || (e.has_at() && ed < 150.0);
                                    if going < -0.5 && bites && ed < 500.0 {
                                        hit(10, Vec2::new(v.hull.cos(), v.hull.sin()).dot(to) < -0.3);
                                    }
                                    if matches!(u.state, UState::Pinned | UState::Cowering) {
                                        hit(11, step.length() < 0.1);
                                    }
                                    let me = v.def.arm;
                                    let over = (0..w.units.len()).any(|j| {
                                        let e = &w.units[j];
                                        let d = e.pos.distance(u.pos);
                                        e.side != u.side && e.veh_alive() && w.seen[u.side.idx()][j]
                                            && e.veh.as_ref().unwrap().gun.map_or(false, |g| g.pen_at(d) > me.f)
                                            && !crate::ai::veh_can_hurt(&w, i, j)
                                            && w.map.los(e.pos, e.obs_height(), u.pos, v.def.hgt * 0.7, &w.smoke).0 >= 0.12
                                    });
                                    if over {
                                        hit(12, step.length() < 0.1);
                                    }
                                }
                                if u.side == att && going > 0.5 {
                                    let lead = w.units.iter().filter(|o| o.side == att && o.kind == Kind::Inf && o.effective()).map(|o| (o.pos - u.pos).dot(to)).fold(f32::MIN, f32::max);
                                    hit(3, lead < -60.0);
                                }
                            }
                        }
                        men[i] = u.soldiers.iter().map(|s| s.pos).collect();
                        pos[i] = u.pos;
                    }
                }
            }
            a
        })).collect();
        hs.into_iter().map(|h| h.join().unwrap()).collect()
    });
    println!("{:<70}{}    ALL (samples)", "share of samples, % by map", maps.iter().map(|m| format!("{:>5}", m + 1)).collect::<String>());
    for (k, name) in NAMES.iter().enumerate() {
        let per: String = rows.iter().map(|r| if r[k][1] < 1.0 { "    -".into() } else { format!("{:>5.0}", r[k][0] * 100.0 / r[k][1]) }).collect();
        let (b, c) = rows.iter().fold((0.0, 0.0), |s, r| (s.0 + r[k][0], s.1 + r[k][1]));
        println!("{name:<70}{per}  {:>5.1} ({c:.0})", b * 100.0 / c.max(1.0));
    }
}

/// Vehicles that have a route but get nowhere, standing or milling about: who, for how long, and what is in the way (NF_STUCK=seeds).
#[test]
fn stuck_vehicles() {
    let Ok(n) = std::env::var("NF_STUCK").map(|s| s.parse::<u32>().unwrap_or(4)) else { return };
    std::thread::scope(|sc| {
        for si in 0..SCENARIOS.len() {
            sc.spawn(move || {
                for seed in 0..n {
                    let mut w = World::new(si, Side::De, 500 + seed * 7919, true);
                    w.begin_battle();
                    let mut at: Vec<(macroquad::math::Vec2, f32)> = Vec::new();
                    let mut leg: Vec<(macroquad::math::Vec2, f32)> = Vec::new();
                    while w.phase == Phase::Battle {
                        w.step();
                        w.sounds.clear();
                        w.decals.clear();
                        for i in 0..w.units.len() {
                            let u = &w.units[i];
                            if i >= at.len() {
                                at.push((u.pos, w.time));
                                leg.push((u.order.at, w.time));
                            }
                            let Some(v) = u.veh.as_ref() else { continue };
                            // one and the same order, going on for minutes over a short distance
                            if !u.alive || !u.order.kind.is_move() || v.immobile || u.order.at != leg[i].0 || u.order.at.distance(u.pos) > 60.0 {
                                leg[i] = (u.order.at, w.time);
                            } else if w.time - leg[i].1 >= 150.0 {
                                println!("map {} seed {seed} t {:.0} {} {:?} milling about for 150 s, {:.0} m from its goal", si + 1, w.time, u.name(), u.order.kind, u.order.at.distance(u.pos));
                                leg[i].1 = w.time;
                            }
                            let going = u.alive && u.order.kind.is_move() && (u.path_pending || u.path_i < u.path.len()) && !v.immobile && v.shaken <= 0.0;
                            if !going || u.pos.distance(at[i].0) > 2.0 {
                                at[i] = (u.pos, w.time);
                            } else if w.time - at[i].1 >= 40.0 && w.time - at[i].1 < 40.0 + DT * 0.9 {
                                let near: Vec<String> = w.units.iter().filter(|o| o.id != i && o.kind == Kind::Veh && o.pos.distance(u.pos) < 14.0)
                                    .map(|o| format!("{} {} at {:.1} m going {}", if o.alive { "live" } else { "wreck" }, o.name(), o.pos.distance(u.pos), o.order.kind.is_move())).collect();
                                let k = w.map.idxc(u.pos);
                                println!("map {} seed {seed} t {:.0} {} {:?} stuck 40 s at ({:.0},{:.0}) on {:?} veh_ok {} next ({:.0},{:.0}) {}/{} pending {} state {:?} | {}", si + 1, w.time, u.name(), u.order.kind, u.pos.x, u.pos.y, w.map.t[k], w.map.veh_ok[k],
                                    u.path.get(u.path_i).map_or(0.0, |p| p.x), u.path.get(u.path_i).map_or(0.0, |p| p.y), u.path_i, u.path.len(), u.path_pending, u.state, near.join("; "));
                            }
                        }
                    }
                }
            });
        }
    });
}
