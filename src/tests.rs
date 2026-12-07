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

/// Attacker win rate per map over several seeds (NF_SEEDS, default 5).
#[test]
fn attacker_win_rates() {
    let Ok(n) = std::env::var("NF_SEEDS").map(|s| s.parse::<u32>().unwrap_or(5)) else { return };
    let only: Option<usize> = std::env::var("NF_MAP").ok().and_then(|s| s.parse().ok());
    let mut total = 0;
    for (si, sc) in SCENARIOS.iter().enumerate() {
        if only.map_or(false, |o| o != si) {
            continue;
        }
        let mut wins = 0;
        let mut secs = 0.0;
        for seed in 0..n {
            let mut w = World::new(si, Side::De, 100 + seed * 7919, true);
            w.begin_battle();
            while w.phase == Phase::Battle {
                w.step();
                w.sounds.clear();
                w.decals.clear();
            }
            secs += w.time;
            if w.result.as_ref().and_then(|r| r.winner) == Some(sc.attacker) {
                wins += 1;
            }
        }
        total += wins;
        println!("{:<32} attacker {:?} wins {}/{}  avg {:.0}s", sc.name, sc.attacker, wins, n, secs / n as f32);
    }
    println!("TOTAL attacker wins {}/{}", total, n as usize * SCENARIOS.len());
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
                    u.name(), u.pos.x, u.pos.y, u.state.name(), u.order.kind, u.order.at.x, u.order.at.y, u.path_i, u.path.len(), tgt, u.supp, u.morale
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
