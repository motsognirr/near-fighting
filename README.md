# Near Fighting — Eastern Front 1941–1945

Real-time squad tactics in Rust (macroquad). Each soldier, gun and vehicle is simulated,
with morale, suppression, line of sight and armour penetration. The game covers ten battles
on the Eastern Front, and you can play either the Wehrmacht or the Red Army.

Built for this machine: i5-10210U (AVX2, `target-cpu=native`), Intel UHD 620, 1920×1080.
It runs fullscreen with vsync and 4× MSAA. Terrain is baked on all CPU threads into a
single texture, and the simulation ticks at a fixed 20 Hz.

## Run

    cargo run --release
    # or straight into a battle:
    ./target/release/near-fighting --battle 6 --side su     # Prokhorovka as the Red Army
    ./target/release/near-fighting --battle 3 --watch       # AI vs AI at Pavlov's House
    # other flags: --windowed  --zoom N  --fps

There is also a launcher entry, "Near Fighting", in `~/.local/share/applications`.
Win/loss records are kept in `~/.local/share/near-fighting/records.txt`.

## Controls

| Input | Action |
|---|---|
| Left click / drag | Select the nearest unit, or click its label / box-select (Shift adds) |
| E / Q, wheel, Page Up / Down | Zoom in / out (tap or hold) |
| Z | Close-up of the selected unit, and back |
| Right click | Move; on a seen enemy: fire at it |
| Shift / Ctrl + right click | Move fast / sneak |
| M F C T K D A R | Move, Fast, Sneak, Fire, Smoke, Defend, Ambush, Reverse (then click) |
| X or S | Stop |
| L (hold) | Line of sight and range to the cursor |
| Tab, G | Cycle units, centre on the selection |
| Arrows, screen edge, middle-drag | Scroll |
| Space, + / − | Pause, speed 1–4× |
| H, F1, Esc, F11 | Labels, help, menu, fullscreen |

During deployment, right-click inside the highlighted zone to place the selected units,
then press Enter to begin.

## Battles

1. Brest Fortress (22 Jun 1941)
2. Dubosekovo Junction (16 Nov 1941)
3. Pavlov's House (Oct 1942)
4. The Tractor Factory (14 Oct 1942)
5. Rzhev: Operation Mars (25 Nov 1942)
6. Prokhorovka (12 Jul 1943)
7. Dnieper: Bukrin Bridgehead (24 Sep 1943)
8. Bobruisk: Operation Bagration (24 Jun 1944)
9. Seelow Heights (16 Apr 1945)
10. The Reichstag (30 Apr 1945)

## Development

    cargo test --release -- --nocapture                    # AI vs AI on every map
    NF_SEEDS=40 cargo test --release attacker_win -- --nocapture   # attacker win rate per map (NF_MAP=index for one map)
    NF_ROUT=2 cargo test --release rout_behaviour -- --nocapture   # where broken squads run (NF_ROUT_DUMP=map index lists bad cases)
    NF_FIRE=4 cargo test --release under_fire -- --nocapture       # what infantry does while shot at: states, flicker, facing, flights
    NF_STORY=4 cargo test --release squad_story -- --nocapture     # one battle, squad by squad, every change of state (NF_SEED, NF_UNITS=17,19, NF_UNTIL=300)
    NF_REAL=4 cargo test --release realism -- --nocapture          # tanks, bailed-out crews, single men, spent squads: share of unrealistic moments
    NF_STUCK=4 cargo test --release stuck_vehicles -- --nocapture  # vehicles that have a route but get nowhere (prints nothing when all is well)
    NF_PREVIEW_DIR=/some/dir cargo test --release bake_previews   # terrain PPMs

Source layout: `sim.rs` (combat model), `ai.rs`, `maps.rs` (the battles), `terrain.rs`,
`path.rs`, `data.rs` (weapons, vehicles, units), `render.rs`, `ui.rs`, `audio.rs`
(procedurally synthesised sounds).
