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
    let mut total = 0;
    for (si, sc) in SCENARIOS.iter().enumerate() {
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
