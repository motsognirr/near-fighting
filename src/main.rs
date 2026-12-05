//! Near Fighting — real-time squad tactics on the Eastern Front, 1941–1945.
//!
//! Tuned for an i5-10210U / UHD 620 laptop panel: 1920×1080 fullscreen, vsync,
//! 4× MSAA, terrain pre-baked on all CPU threads into one texture, fixed 20 Hz sim.

mod ai;
mod audio;
mod data;
mod maps;
mod path;
mod render;
mod sim;
mod terrain;
mod ui;
mod util;
#[cfg(test)]
mod tests;

use macroquad::miniquad::conf::{LinuxBackend, Platform};
use macroquad::prelude::*;

fn window_conf() -> Conf {
    let windowed = std::env::args().any(|a| a == "--windowed");
    Conf {
        window_title: "Near Fighting — Eastern Front 1941–1945".to_owned(),
        window_width: 1920,
        window_height: 1080,
        high_dpi: false,
        fullscreen: !windowed,
        sample_count: 4,
        window_resizable: true,
        platform: Platform {
            linux_backend: LinuxBackend::X11WithWaylandFallback,
            swap_interval: Some(1),
            linux_wm_class: "near-fighting",
            ..Default::default()
        },
        ..Default::default()
    }
}

#[macroquad::main(window_conf)]
async fn main() {
    let mut game = ui::Game::new().await;
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "--help" || a == "-h") {
        println!("near-fighting [--battle 1-10] [--side de|su] [--watch] [--windowed]");
        return;
    }
    game.apply_args(&args);
    loop {
        game.frame();
        next_frame().await;
    }
}
