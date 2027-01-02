//! Screens, HUD and input.

use crate::audio::Audio;
use crate::data::*;
use crate::maps::*;
use crate::render::*;
use crate::sim::*;
use crate::util::*;
use macroquad::prelude::*;

const TOP: f32 = 38.0;
const BOT: f32 = 224.0;
const ROSTER_W: f32 = 250.0;
const CARD_H: f32 = 36.0;
const MAX_STEPS: usize = 8;
const MAX_ZOOM: f32 = 14.0;
/// zoom of the Z key's close-up
const CLOSE_ZOOM: f32 = 9.0;
/// how near a click must be, in pixels: orders on an enemy stay precise, selecting is forgiving
const AIM_PX: f32 = 8.0;
const SELECT_PX: f32 = 32.0;
/// mouse travel that turns a click into a box
const DRAG_PX: f32 = 10.0;

// palette
fn c_bg() -> Color {
    Color::from_rgba(22, 24, 21, 238)
}
fn c_panel() -> Color {
    Color::from_rgba(33, 36, 31, 240)
}
fn c_edge() -> Color {
    Color::from_rgba(78, 82, 66, 255)
}
fn c_text() -> Color {
    Color::from_rgba(226, 222, 204, 255)
}
fn c_dim() -> Color {
    Color::from_rgba(150, 148, 128, 255)
}
fn c_accent() -> Color {
    Color::from_rgba(214, 176, 92, 255)
}
fn c_good() -> Color {
    Color::from_rgba(120, 200, 110, 255)
}
fn c_bad() -> Color {
    Color::from_rgba(232, 92, 72, 255)
}

#[derive(Clone, Copy, PartialEq)]
enum Screen {
    Title,
    Loading(u8),
    Battle,
    Debrief,
}

pub struct Game {
    font: Option<Font>,
    bold: Option<Font>,
    audio: Audio,
    screen: Screen,
    scen_i: usize,
    side: Side,
    watch: bool,
    world: Option<World>,
    art: Option<Art>,
    cam: Cam,
    selected: Vec<usize>,
    drag: Option<Vec2>,
    /// own unit under the cursor when the button went down
    press: Option<usize>,
    /// zoom being glided to, and the screen point that stays put
    zoom_goal: Option<(f32, Vec2)>,
    /// ground the glide ends centred on, for the close-up of a unit
    zoom_focus: Option<Vec2>,
    /// zoom to return to from the close-up
    wide_zoom: f32,
    pan: Option<Vec2>,
    labels: bool,
    speed: u32,
    paused: bool,
    acc: f32,
    pending: Option<OrderKind>,
    support_sel: Option<usize>,
    menu: bool,
    help: bool,
    t: f32,
    clicked: bool,
    roster_scroll: f32,
    last_card_click: (usize, f64),
    records: Vec<(usize, Side, String)>,
    recorded: bool,
    hist_scroll: f32,
    flash: Option<(String, f32)>,
    fullscreen: bool,
    fps_log: Option<(f64, u32, f32)>,
    start_zoom: Option<f32>,
}

impl Game {
    pub async fn new() -> Game {
        let load = |p: &str| std::fs::read(p).ok().and_then(|b| load_ttf_font_from_bytes(&b).ok());
        let font = load("/usr/share/fonts/noto/NotoSans-Regular.ttf").or_else(|| load("/usr/share/fonts/liberation/LiberationSans-Regular.ttf"));
        let bold = load("/usr/share/fonts/noto/NotoSans-Bold.ttf").or_else(|| load("/usr/share/fonts/liberation/LiberationSans-Bold.ttf")).or_else(|| font.clone());
        let audio = Audio::load().await;
        Game {
            font,
            bold,
            audio,
            screen: Screen::Title,
            scen_i: 0,
            side: Side::De,
            watch: false,
            world: None,
            art: None,
            cam: Cam { pos: Vec2::ZERO, zoom: 2.0, vp: Rect::new(0.0, TOP, 1920.0, 1080.0 - TOP - BOT) },
            selected: Vec::new(),
            drag: None,
            press: None,
            zoom_goal: None,
            zoom_focus: None,
            wide_zoom: 3.0,
            pan: None,
            labels: true,
            speed: 1,
            paused: false,
            acc: 0.0,
            pending: None,
            support_sel: None,
            menu: false,
            help: false,
            t: 0.0,
            clicked: false,
            roster_scroll: 0.0,
            last_card_click: (usize::MAX, 0.0),
            records: load_records(),
            recorded: false,
            hist_scroll: 0.0,
            flash: None,
            fullscreen: true,
            fps_log: None,
            start_zoom: None,
        }
    }

    /// `--battle N` (1-10) `--side de|su` `--watch` jump straight into a battle.
    pub fn apply_args(&mut self, args: &[String]) {
        let mut it = args.iter();
        while let Some(a) = it.next() {
            match a.as_str() {
                "--battle" => {
                    if let Some(n) = it.next().and_then(|v| v.parse::<usize>().ok()) {
                        self.scen_i = n.clamp(1, SCENARIOS.len()) - 1;
                        self.screen = Screen::Loading(0);
                    }
                }
                "--side" => match it.next().map(|s| s.to_lowercase()).as_deref() {
                    Some("su") | Some("soviet") | Some("ru") => self.side = Side::Su,
                    _ => self.side = Side::De,
                },
                "--watch" => {
                    self.watch = true;
                    self.screen = Screen::Loading(0);
                }
                "--windowed" => self.fullscreen = false,
                "--zoom" => self.start_zoom = it.next().and_then(|v| v.parse().ok()),
                "--fps" => self.fps_log = Some((get_time(), 0, 0.0)),
                _ => {}
            }
        }
    }

    fn f(&self) -> Option<&Font> {
        self.font.as_ref()
    }
    fn b(&self) -> Option<&Font> {
        self.bold.as_ref()
    }

    pub fn frame(&mut self) {
        let dt = get_frame_time().min(0.1);
        self.t += dt;
        if let Some((t0, n, worst)) = self.fps_log.as_mut() {
            *n += 1;
            *worst = worst.max(get_frame_time());
            let now = get_time();
            if now - *t0 >= 5.0 {
                let units = self.world.as_ref().map_or(0, |w| w.units.len());
                println!("fps {:.1}  worst frame {:.1} ms  units {}", *n as f64 / (now - *t0), *worst * 1000.0, units);
                *t0 = now;
                *n = 0;
                *worst = 0.0;
            }
        }
        self.clicked = false;
        if is_key_pressed(KeyCode::F11) {
            self.fullscreen = !self.fullscreen;
            set_fullscreen(self.fullscreen);
        }
        clear_background(Color::from_rgba(16, 17, 15, 255));
        match self.screen {
            Screen::Title => self.title(),
            Screen::Loading(n) => self.loading(n),
            Screen::Battle => self.battle(dt),
            Screen::Debrief => self.debrief(),
        }
    }

    // ================================================================ widgets

    fn button(&mut self, r: Rect, label: &str, on: bool, enabled: bool) -> bool {
        let m: Vec2 = mouse_position().into();
        let hover = enabled && r.contains(m);
        let bg = if on {
            Color::from_rgba(112, 92, 46, 255)
        } else if hover {
            Color::from_rgba(64, 68, 54, 255)
        } else {
            Color::from_rgba(44, 47, 40, 255)
        };
        draw_rectangle(r.x, r.y, r.w, r.h, bg);
        draw_rectangle_lines(r.x, r.y, r.w, r.h, 1.0, if on { c_accent() } else { c_edge() });
        let mut size = if r.h >= 40.0 { 18 } else { 14 };
        let mut tw = measure(label, self.b(), size);
        while tw > r.w - 12.0 && size > 10 {
            size -= 1;
            tw = measure(label, self.b(), size);
        }
        let col = if enabled { c_text() } else { Color::from_rgba(100, 100, 90, 255) };
        text(label, r.x + (r.w - tw) * 0.5, r.y + r.h * 0.5 + size as f32 * 0.36, size, col, self.b());
        if hover && is_mouse_button_pressed(MouseButton::Left) && !self.clicked {
            self.clicked = true;
            return true;
        }
        false
    }

    fn wrap(&self, s: &str, x: f32, mut y: f32, w: f32, size: u16, lh: f32, col: Color, max_y: f32) -> f32 {
        for para in s.split('\n') {
            let mut line = String::new();
            for word in para.split_whitespace() {
                let test = if line.is_empty() { word.to_string() } else { format!("{line} {word}") };
                if measure(&test, self.f(), size) > w && !line.is_empty() {
                    if y <= max_y && y > 0.0 {
                        text(&line, x, y, size, col, self.f());
                    }
                    y += lh;
                    line = word.to_string();
                } else {
                    line = test;
                }
            }
            if !line.is_empty() {
                if y <= max_y && y > 0.0 {
                    text(&line, x, y, size, col, self.f());
                }
                y += lh;
            }
            y += lh * 0.4;
        }
        y
    }

    // ================================================================ title / battle list

    fn title(&mut self) {
        let (sw, sh) = (screen_width(), screen_height());
        // backdrop: faint contour lines
        for k in 0..28 {
            let y = sh * 0.1 + k as f32 * 34.0;
            let mut prev = vec2(0.0, y);
            for x in (0..=(sw as i32)).step_by(24) {
                let xf = x as f32;
                let p = vec2(xf, y + ((xf * 0.004 + k as f32 * 0.7).sin() * 14.0) + ((xf * 0.011 + k as f32).cos() * 6.0));
                draw_line(prev.x, prev.y, p.x, p.y, 1.0, Color::from_rgba(40, 44, 36, 255));
                prev = p;
            }
        }
        text("NEAR FIGHTING", 60.0, 92.0, 64, c_accent(), self.b());
        text("Eastern Front 1941–1945  ·  real-time squad tactics", 64.0, 128.0, 22, c_dim(), self.f());

        // battle list
        let lx = 60.0;
        let mut y = 170.0;
        let n = SCENARIOS.len();
        for i in 0..n {
            let s = &SCENARIOS[i];
            let r = Rect::new(lx, y, 560.0, 74.0);
            let m: Vec2 = mouse_position().into();
            let on = i == self.scen_i;
            let hover = r.contains(m);
            draw_rectangle(r.x, r.y, r.w, r.h, if on { Color::from_rgba(70, 60, 34, 240) } else if hover { Color::from_rgba(46, 50, 40, 240) } else { c_panel() });
            draw_rectangle(r.x, r.y, 4.0, r.h, if on { c_accent() } else { c_edge() });
            text(&format!("{:>2}", i + 1), r.x + 16.0, r.y + 44.0, 28, if on { c_accent() } else { c_dim() }, self.b());
            text(s.name, r.x + 66.0, r.y + 30.0, 21, c_text(), self.b());
            text(&format!("{}  ·  {}", s.date, s.place), r.x + 66.0, r.y + 56.0, 15, c_dim(), self.f());
            // records
            let mut rx = r.x + r.w - 14.0;
            for side in [Side::Su, Side::De] {
                if let Some(rec) = self.records.iter().rev().find(|(si, sd, _)| *si == i && *sd == side) {
                    let won = rec.2.contains("Victory");
                    let lab = format!("{} {}", if side == Side::De { "DE" } else { "SU" }, if won { "won" } else { "lost" });
                    let tw = measure(&lab, self.f(), 14);
                    rx -= tw + 12.0;
                    text(&lab, rx, r.y + 30.0, 14, if won { c_good() } else { c_bad() }, self.f());
                }
            }
            if hover && is_mouse_button_pressed(MouseButton::Left) {
                if self.scen_i != i {
                    self.hist_scroll = 0.0;
                }
                self.scen_i = i;
            }
            y += 80.0;
        }
        if is_key_pressed(KeyCode::Down) {
            self.scen_i = (self.scen_i + 1) % n;
            self.hist_scroll = 0.0;
        }
        if is_key_pressed(KeyCode::Up) {
            self.scen_i = (self.scen_i + n - 1) % n;
            self.hist_scroll = 0.0;
        }

        // detail panel
        let s = &SCENARIOS[self.scen_i];
        let px = 660.0;
        let pw = sw - px - 60.0;
        draw_rectangle(px, 170.0, pw, 794.0, c_panel());
        draw_rectangle_lines(px, 170.0, pw, 794.0, 1.0, c_edge());
        text(s.name, px + 28.0, 214.0, 34, c_text(), self.b());
        let att = s.attacker;
        text(
            &format!("{}  ·  {}  ·  {:?}  ·  {} min  ·  map {:.0} × {:.0} m  ·  {} attacks", s.date, s.place, s.season, s.minutes as i32, s.w, s.h, att.army()),
            px + 30.0,
            244.0,
            16,
            c_dim(),
            self.f(),
        );
        // two columns: history | your side
        let colw = (pw - 84.0) * 0.5;
        let hx = px + 28.0;
        let top = 290.0;
        text("HISTORY", hx, top, 15, c_accent(), self.b());
        let wheel = mouse_wheel().1;
        let m: Vec2 = mouse_position().into();
        if Rect::new(hx, top, colw, 600.0).contains(m) && wheel != 0.0 {
            self.hist_scroll = (self.hist_scroll - wheel.signum() * 40.0).max(0.0);
        }
        self.wrap(s.history, hx, top + 30.0 - self.hist_scroll, colw, 17, 25.0, c_text(), 900.0);
        // clip overflow from scrolling
        draw_rectangle(hx - 4.0, 170.0, colw + 8.0, top - 170.0 - 18.0, c_panel());
        text(s.name, px + 28.0, 214.0, 34, c_text(), self.b());
        text(
            &format!("{}  ·  {}  ·  {:?}  ·  {} min  ·  map {:.0} × {:.0} m  ·  {} attacks", s.date, s.place, s.season, s.minutes as i32, s.w, s.h, att.army()),
            px + 30.0,
            244.0,
            16,
            c_dim(),
            self.f(),
        );
        text("HISTORY", hx, top, 15, c_accent(), self.b());
        draw_rectangle(hx - 4.0, 905.0, colw + 8.0, 58.0, c_panel());

        let bx = hx + colw + 28.0;
        text("COMMAND", bx, top, 15, c_accent(), self.b());
        let bw = (colw - 12.0) * 0.5;
        for (k, side) in [Side::De, Side::Su].into_iter().enumerate() {
            let role = if side == att { "attack" } else { "defend" };
            let lab = format!("{} — {}", side.army(), role);
            if self.button(Rect::new(bx + k as f32 * (bw + 12.0), top + 16.0, bw, 44.0), &lab, self.side == side && !self.watch, true) {
                self.side = side;
                self.watch = false;
            }
        }
        let side = self.side;
        let brief = if side == Side::De { s.brief_de } else { s.brief_su };
        let mut y = self.wrap(brief, bx, top + 92.0, colw, 16, 23.0, c_text(), 2000.0);
        y += 6.0;
        text("Your force", bx, y, 15, c_accent(), self.b());
        y += 22.0;
        for f in s.forces[side.idx()] {
            let name = team(f.0).map(|t| t.name).or_else(|| vehicle(f.0).map(|v| v.name)).unwrap_or(f.0);
            let line = if f.2 > 1 { format!("{} × {}  ({})", f.2, name, f.1.name()) } else { format!("{}  ({})", name, f.1.name()) };
            text(&line, bx + 8.0, y, 15, c_text(), self.f());
            y += 19.0;
        }
        let sup = s.support[side.idx()];
        if !sup.is_empty() {
            y += 4.0;
            let line = sup.iter().map(|(id, n)| format!("{} ×{}", support(id).name, n)).collect::<Vec<_>>().join(",  ");
            y = self.wrap(&format!("Support: {line}"), bx + 8.0, y, colw - 8.0, 15, 19.0, c_dim(), 2000.0);
        }
        let _ = y;
        // start buttons
        let by = 896.0;
        if self.button(Rect::new(bx, by, colw * 0.62, 48.0), &format!("Command the {} ›", side.army()), true, true) || is_key_pressed(KeyCode::Enter) {
            self.watch = false;
            self.screen = Screen::Loading(0);
        }
        if self.button(Rect::new(bx + colw * 0.62 + 12.0, by, colw * 0.38 - 12.0, 48.0), "Watch AI vs AI", false, true) {
            self.watch = true;
            self.screen = Screen::Loading(0);
        }
        text("Up/Down choose battle  ·  Enter start  ·  F11 fullscreen  ·  Esc quit", 60.0, sh - 24.0, 15, c_dim(), self.f());
        if is_key_pressed(KeyCode::Escape) {
            std::process::exit(0);
        }
    }

    fn loading(&mut self, n: u8) {
        let (sw, sh) = (screen_width(), screen_height());
        let s = &SCENARIOS[self.scen_i];
        let t = format!("{} — {}", s.name, s.date);
        let tw = measure(&t, self.b(), 34);
        text(&t, (sw - tw) * 0.5, sh * 0.45, 34, c_text(), self.b());
        let l = "Surveying the battlefield…";
        let lw = measure(l, self.f(), 18);
        text(l, (sw - lw) * 0.5, sh * 0.45 + 40.0, 18, c_dim(), self.f());
        if n < 2 {
            // let the message reach the screen before the heavy work
            self.screen = Screen::Loading(n + 1);
            return;
        }
        let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u32).unwrap_or(1941);
        let w = World::new(self.scen_i, self.side, seed, self.watch);
        let ppm = (5.0f32).min(4096.0 / w.map.wm.max(w.map.hm)).floor().max(2.0);
        let art = Art::new(&w.map, ppm);
        self.cam.vp = self.viewport();
        self.cam.zoom = 3.0;
        self.cam.pos = w.scen.zone_center(self.side);
        self.cam.clamp_to(w.map.wm, w.map.hm);
        self.world = Some(w);
        self.art = Some(art);
        self.selected.clear();
        self.drag = None;
        self.press = None;
        self.zoom_goal = None;
        self.zoom_focus = None;
        self.wide_zoom = 3.0;
        self.pending = None;
        self.support_sel = None;
        self.menu = false;
        self.speed = 1;
        self.paused = false;
        self.acc = 0.0;
        self.recorded = false;
        self.roster_scroll = 0.0;
        if self.watch {
            if let Some(w) = self.world.as_mut() {
                w.begin_battle();
            }
            let m = &self.world.as_ref().unwrap().map;
            self.cam.zoom = (self.cam.vp.w / m.wm).min(self.cam.vp.h / m.hm) * 1.6;
            let mid = self.world.as_ref().unwrap().objs.iter().map(|o| o.p).fold(Vec2::ZERO, |a, b| a + b) / self.world.as_ref().unwrap().objs.len().max(1) as f32;
            self.cam.pos = mid;
            self.cam.clamp_to(m.wm, m.hm);
        }
        if let Some(z) = self.start_zoom {
            self.cam.zoom = z;
        }
        self.screen = Screen::Battle;
    }

    // ================================================================ battle

    fn battle(&mut self, dt: f32) {
        let mut w = self.world.take().unwrap();
        let mut art = self.art.take().unwrap();
        self.cam.vp = self.viewport();
        self.selected.retain(|&i| w.units[i].alive && w.units[i].side == self.side);

        self.keys(&mut w);
        self.camera(&w, dt);

        // simulation
        if w.phase == Phase::Battle && !self.paused && !self.menu {
            self.acc += dt * self.speed as f32;
            let mut n = 0;
            while self.acc >= DT && n < MAX_STEPS {
                w.step();
                self.acc -= DT;
                n += 1;
            }
            if n == MAX_STEPS {
                self.acc = 0.0;
            }
        }
        // presentation side-effects
        let now = get_time();
        let listener = self.cam.pos;
        for (s, p) in std::mem::take(&mut w.sounds) {
            self.audio.play(s, p, listener, self.cam.zoom, now);
        }
        for d in std::mem::take(&mut w.decals) {
            art.stamp(&d, w.map.season);
        }
        for (x0, y0, x1, y1) in std::mem::take(&mut w.map.dirty) {
            art.rerender(&w.map, x0, y0, x1, y1);
        }

        let mouse: Vec2 = mouse_position().into();
        let (me, watch) = (self.side, self.watch);
        let shown = |j: usize| w.units[j].alive && visible_to(&w, me, j, watch);
        let all = self.labels && self.cam.zoom >= 1.6;
        let mut tags = Vec::new();
        lay_tags(&w, &self.cam, me, self.font.as_ref(), (0..w.units.len()).filter(|j| shown(*j) && (all || self.selected.contains(j))), &mut tags);
        let (mut own, mut foe) = (None, None);
        if self.cam.vp.contains(mouse) && !self.over_ui(mouse) {
            foe = unit_at(&w, &self.cam, &tags, mouse, AIM_PX, |j| shown(j) && (watch || w.units[j].side != me));
            if !watch && self.pending.is_none() && self.support_sel.is_none() {
                own = unit_at(&w, &self.cam, &tags, mouse, SELECT_PX, |j| shown(j) && w.units[j].side == me);
            }
        }
        let hover: Vec<usize> = own.into_iter().chain(foe).collect();
        lay_tags(&w, &self.cam, me, self.font.as_ref(), hover.iter().copied(), &mut tags);

        let opts = DrawOpts { player: me, selected: &self.selected, hover: &hover, tags: &tags, font: self.font.as_ref(), t: self.t, reveal_all: watch };
        draw_world(&w, &art, &self.cam, &opts);
        self.overlays(&w, foe);
        self.hud(&mut w, &art);
        if !self.clicked && !self.menu {
            self.mouse(&mut w, own, foe);
        }
        if self.help {
            self.help_overlay();
        }
        if self.menu {
            self.pause_menu(&mut w);
        }
        if w.phase == Phase::Over && self.screen == Screen::Battle {
            self.over_banner(&w);
        }
        self.world = Some(w);
        self.art = Some(art);
    }

    fn viewport(&self) -> Rect {
        let x = if self.watch { 0.0 } else { ROSTER_W };
        Rect::new(x, TOP, screen_width() - x, screen_height() - TOP - BOT)
    }

    fn over_ui(&self, m: Vec2) -> bool {
        let sh = screen_height();
        m.y < TOP || m.y > sh - BOT || (m.x < ROSTER_W && !self.watch) || self.menu
    }

    fn keys(&mut self, w: &mut World) {
        let shift = is_key_down(KeyCode::LeftShift) || is_key_down(KeyCode::RightShift);
        if is_key_pressed(KeyCode::Escape) {
            if self.pending.is_some() || self.support_sel.is_some() {
                self.pending = None;
                self.support_sel = None;
            } else if self.help {
                self.help = false;
            } else {
                self.menu = !self.menu;
            }
        }
        if self.menu {
            return;
        }
        if is_key_pressed(KeyCode::F1) {
            self.help = !self.help;
        }
        if is_key_pressed(KeyCode::Space) {
            self.paused = !self.paused;
        }
        if is_key_pressed(KeyCode::Equal) || is_key_pressed(KeyCode::KpAdd) {
            self.speed = (self.speed + 1).min(4);
        }
        if is_key_pressed(KeyCode::Minus) || is_key_pressed(KeyCode::KpSubtract) {
            self.speed = self.speed.saturating_sub(1).max(1);
        }
        if is_key_pressed(KeyCode::H) {
            self.labels = !self.labels;
        }
        if w.phase == Phase::Deploy && is_key_pressed(KeyCode::Enter) {
            w.begin_battle();
        }
        if is_key_pressed(KeyCode::Tab) {
            let own: Vec<usize> = (0..w.units.len()).filter(|&i| w.units[i].side == self.side && w.units[i].alive).collect();
            if !own.is_empty() {
                let cur = self.selected.first().and_then(|s| own.iter().position(|x| x == s));
                let next = match cur {
                    Some(k) => own[if shift { (k + own.len() - 1) % own.len() } else { (k + 1) % own.len() }],
                    None => own[0],
                };
                self.selected = vec![next];
                self.cam.pos = w.units[next].pos;
            }
        }
        if is_key_pressed(KeyCode::Home) || is_key_pressed(KeyCode::G) {
            if let Some(&i) = self.selected.first() {
                self.cam.pos = w.units[i].pos;
            }
        }
        if self.watch || self.selected.is_empty() {
            return;
        }
        let keymap = [
            (KeyCode::M, OrderKind::Move),
            (KeyCode::F, OrderKind::Fast),
            (KeyCode::C, OrderKind::Sneak),
            (KeyCode::T, OrderKind::Fire),
            (KeyCode::K, OrderKind::Smoke),
            (KeyCode::D, OrderKind::Defend),
            (KeyCode::A, OrderKind::Ambush),
            (KeyCode::R, OrderKind::Reverse),
        ];
        for (k, o) in keymap {
            if is_key_pressed(k) {
                self.pending = Some(o);
                self.support_sel = None;
            }
        }
        if is_key_pressed(KeyCode::X) || is_key_pressed(KeyCode::S) {
            for &i in &self.selected {
                w.command(i, OrderKind::None, Vec2::ZERO, None);
            }
            self.pending = None;
        }
    }

    fn camera(&mut self, w: &World, dt: f32) {
        if self.menu {
            return;
        }
        let mut mv = Vec2::ZERO;
        if is_key_down(KeyCode::Left) {
            mv.x -= 1.0;
        }
        if is_key_down(KeyCode::Right) {
            mv.x += 1.0;
        }
        if is_key_down(KeyCode::Up) {
            mv.y -= 1.0;
        }
        if is_key_down(KeyCode::Down) {
            mv.y += 1.0;
        }
        let m: Vec2 = mouse_position().into();
        let (sw, sh) = (screen_width(), screen_height());
        if self.fullscreen && self.drag.is_none() {
            if m.x <= 2.0 {
                mv.x -= 1.0;
            }
            if m.x >= sw - 3.0 {
                mv.x += 1.0;
            }
            if m.y <= 2.0 {
                mv.y -= 1.0;
            }
            if m.y >= sh - 3.0 {
                mv.y += 1.0;
            }
        }
        self.cam.pos += mv * 900.0 * dt / self.cam.zoom;
        // middle-drag pan
        if is_mouse_button_pressed(MouseButton::Middle) {
            self.pan = Some(m);
        }
        if let Some(p) = self.pan {
            self.cam.pos -= (m - p) / self.cam.zoom;
            self.pan = Some(m);
            if !is_mouse_button_down(MouseButton::Middle) {
                self.pan = None;
            }
        }
        // wheel zoom around the cursor
        let wheel = mouse_wheel().1;
        if wheel != 0.0 && self.cam.vp.contains(m) && !self.over_ui(m) {
            self.zoom_goal = None;
            self.zoom_focus = None;
            self.zoom_at(w, self.cam.zoom * if wheel > 0.0 { 1.18 } else { 1.0 / 1.18 }, m);
        }
        self.zoom_keys(w, m, dt);
        self.cam.clamp_to(w.map.wm, w.map.hm);
    }

    /// Change the zoom, keeping the ground under screen point `at` in place
    fn zoom_at(&mut self, w: &World, zoom: f32, at: Vec2) {
        let before = self.cam.s2w(at);
        self.cam.zoom = zoom.clamp(self.min_zoom(w), MAX_ZOOM);
        self.cam.pos += before - self.cam.s2w(at);
    }

    fn min_zoom(&self, w: &World) -> f32 {
        (self.cam.vp.w / w.map.wm).min(self.cam.vp.h / w.map.hm) * 0.95
    }

    /// E / Q zoom in and out (tap for a step, hold to keep going), Z jumps to a close-up and back
    fn zoom_keys(&mut self, w: &World, m: Vec2, dt: f32) {
        let vp = self.cam.vp;
        let mid = vec2(vp.x + vp.w * 0.5, vp.y + vp.h * 0.5);
        let at = if vp.contains(m) && !self.over_ui(m) { m } else { mid };
        let mut f = 1.0;
        for (keys, sign) in [([KeyCode::E, KeyCode::PageUp], 1.0f32), ([KeyCode::Q, KeyCode::PageDown], -1.0)] {
            if keys.iter().any(|&k| is_key_pressed(k)) {
                f *= 1.3f32.powf(sign);
            }
            if keys.iter().any(|&k| is_key_down(k)) {
                f *= (sign * 1.6 * dt).exp();
            }
        }
        if f != 1.0 {
            self.zoom_focus = None;
            let from = self.zoom_goal.map_or(self.cam.zoom, |g| g.0);
            self.zoom_goal = Some(((from * f).clamp(self.min_zoom(w), MAX_ZOOM), at));
        }
        if is_key_pressed(KeyCode::Z) {
            let now = self.zoom_goal.map_or(self.cam.zoom, |g| g.0);
            let wide = now < CLOSE_ZOOM * 0.8;
            let away = self.selected.first().is_some_and(|&i| !vp.contains(self.cam.w2s(w.units[i].pos)));
            if wide || away {
                if wide {
                    self.wide_zoom = now;
                }
                // the map edge holds the camera back while zoomed out, so aim at the unit all the way in
                self.zoom_focus = self.selected.first().map(|&i| w.units[i].pos);
                self.zoom_goal = Some((CLOSE_ZOOM, if self.zoom_focus.is_some() { mid } else { at }));
            } else {
                self.zoom_focus = None;
                self.zoom_goal = Some((self.wide_zoom.max(self.min_zoom(w)), mid));
            }
        }
        if let Some((goal, at)) = self.zoom_goal {
            let z = self.cam.zoom * (goal / self.cam.zoom).powf(1.0 - (-14.0 * dt).exp());
            let done = (z / goal - 1.0).abs() < 0.004;
            self.zoom_at(w, if done { goal } else { z }, at);
            if let Some(p) = self.zoom_focus {
                self.cam.pos = p;
            }
            if done {
                self.zoom_goal = None;
                self.zoom_focus = None;
            }
        }
    }

    fn formation_targets(&self, w: &World, at: Vec2) -> Vec<(usize, Vec2)> {
        if self.selected.is_empty() {
            return vec![];
        }
        let n = self.selected.len() as f32;
        let centroid = self.selected.iter().map(|&i| w.units[i].pos).fold(Vec2::ZERO, |a, b| a + b) / n;
        self.selected
            .iter()
            .map(|&i| {
                let off = w.units[i].pos - centroid;
                let l = off.length();
                let off = if l > 28.0 { off / l * 28.0 } else { off };
                (i, at + if self.selected.len() > 1 { off } else { Vec2::ZERO })
            })
            .collect()
    }

    fn issue(&mut self, w: &mut World, kind: OrderKind, at: Vec2, target: Option<usize>) {
        if kind == OrderKind::Fire || kind == OrderKind::Smoke || kind == OrderKind::Defend || kind == OrderKind::Ambush {
            for &i in &self.selected {
                if kind == OrderKind::Smoke && !has_smoke(&w.units[i]) {
                    continue;
                }
                w.command(i, kind, at, target);
            }
        } else {
            for (i, p) in self.formation_targets(w, at) {
                w.command(i, kind, w.map.clamp_in(p), None);
            }
        }
    }

    fn mouse(&mut self, w: &mut World, own: Option<usize>, foe: Option<usize>) {
        let m: Vec2 = mouse_position().into();
        let wp = self.cam.s2w(m);
        let in_view = self.cam.vp.contains(m) && !self.over_ui(m);
        let shift = is_key_down(KeyCode::LeftShift) || is_key_down(KeyCode::RightShift);
        let ctrl = is_key_down(KeyCode::LeftControl) || is_key_down(KeyCode::RightControl);
        let me = self.side;
        if is_mouse_button_pressed(MouseButton::Left) && in_view {
            if let Some(k) = self.support_sel {
                if w.phase == Phase::Battle && w.call_support(me, k, wp) {
                    self.support_sel = None;
                } else {
                    self.flash = Some(("Support can only be called once the battle has begun.".into(), self.t));
                }
                return;
            }
            if let Some(kind) = self.pending {
                if w.phase == Phase::Deploy && kind.is_move() {
                    self.redeploy(w, wp);
                } else {
                    self.issue(w, kind, wp, foe);
                }
                if !shift {
                    self.pending = None;
                }
                return;
            }
            self.drag = Some(m);
            self.press = own;
        }
        if let Some(start) = self.drag {
            if !is_mouse_button_down(MouseButton::Left) {
                self.drag = None;
                if start.distance(m) < DRAG_PX {
                    // click select: the unit that was under the cursor at the press, it may have moved since
                    match self.press.filter(|&j| w.units[j].alive) {
                        Some(j) => {
                            if shift {
                                if let Some(k) = self.selected.iter().position(|&x| x == j) {
                                    self.selected.remove(k);
                                } else {
                                    self.selected.push(j);
                                }
                            } else {
                                self.selected = vec![j];
                            }
                        }
                        None => {
                            if !shift {
                                self.selected.clear();
                            }
                        }
                    }
                } else if !self.watch {
                    let a = self.cam.s2w(start);
                    let r = Rect::new(a.x.min(wp.x), a.y.min(wp.y), (a.x - wp.x).abs(), (a.y - wp.y).abs());
                    if !shift {
                        self.selected.clear();
                    }
                    for (i, u) in w.units.iter().enumerate() {
                        if u.side == me && u.alive && in_box(u, r) && !self.selected.contains(&i) {
                            self.selected.push(i);
                        }
                    }
                }
            }
        }
        if is_mouse_button_pressed(MouseButton::Right) && in_view {
            if self.pending.is_some() || self.support_sel.is_some() {
                self.pending = None;
                self.support_sel = None;
                return;
            }
            if self.selected.is_empty() || self.watch {
                return;
            }
            if w.phase == Phase::Deploy {
                self.redeploy(w, wp);
                return;
            }
            if let Some(j) = foe {
                self.issue(w, OrderKind::Fire, w.units[j].pos, Some(j));
                return;
            }
            let kind = if shift {
                OrderKind::Fast
            } else if ctrl {
                OrderKind::Sneak
            } else if is_key_down(KeyCode::LeftAlt) {
                OrderKind::Reverse
            } else {
                OrderKind::Move
            };
            self.issue(w, kind, wp, None);
        }
    }

    fn redeploy(&mut self, w: &mut World, at: Vec2) {
        let mut failed = 0;
        for (i, p) in self.formation_targets(w, at) {
            if !w.redeploy(i, p) {
                failed += 1;
            }
        }
        if failed > 0 {
            self.flash = Some((format!("{failed} unit(s) can't deploy there — stay inside your deployment zone, on passable ground."), self.t));
        }
    }

    // ---------------------------------------------------------------- overlays in world space

    fn overlays(&mut self, w: &World, foe: Option<usize>) {
        let cam = &self.cam;
        let me = self.side;
        // deployment zone
        if w.phase == Phase::Deploy && !self.watch {
            let pulse = 0.5 + 0.2 * (self.t * 3.0).sin();
            for z in w.scen.zones[me.idx()] {
                let a = cam.w2s(vec2(z.0, z.1));
                let b = cam.w2s(vec2(z.0 + z.2, z.1 + z.3));
                draw_rectangle(a.x, a.y, b.x - a.x, b.y - a.y, Color::new(0.95, 0.8, 0.35, 0.13));
                draw_rectangle_lines(a.x, a.y, b.x - a.x, b.y - a.y, 3.0, Color::new(1.0, 0.85, 0.4, pulse + 0.25));
            }
        }
        // orders of selected units
        for &i in &self.selected {
            let u = &w.units[i];
            let s = cam.w2s(u.pos);
            if u.order.kind.is_move() && !u.path.is_empty() {
                let col = match u.order.kind {
                    OrderKind::Fast => Color::new(1.0, 0.85, 0.3, 0.8),
                    OrderKind::Sneak => Color::new(0.4, 0.85, 1.0, 0.8),
                    OrderKind::Reverse => Color::new(1.0, 0.6, 0.3, 0.8),
                    _ => Color::new(0.5, 0.95, 0.45, 0.8),
                };
                let mut prev = s;
                for p in &u.path[u.path_i.min(u.path.len())..] {
                    let q = cam.w2s(*p);
                    draw_line(prev.x, prev.y, q.x, q.y, 2.0, col);
                    prev = q;
                }
                draw_circle_lines(prev.x, prev.y, 5.0, 2.0, col);
            } else if u.order.kind.is_move() && u.path_pending {
                let q = cam.w2s(u.order.at);
                draw_line(s.x, s.y, q.x, q.y, 1.0, Color::new(1.0, 1.0, 1.0, 0.3));
            }
            match u.order.kind {
                OrderKind::Fire | OrderKind::Smoke => {
                    let tp = u.order.unit.filter(|&j| w.units[j].alive && w.seen[me.idx()][j]).map(|j| w.units[j].pos).unwrap_or(u.order.at);
                    let q = cam.w2s(tp);
                    let col = if u.order.kind == OrderKind::Smoke { Color::new(0.85, 0.85, 0.85, 0.7) } else { Color::new(1.0, 0.35, 0.25, 0.7) };
                    draw_line(s.x, s.y, q.x, q.y, 1.5, col);
                    draw_circle_lines(q.x, q.y, 9.0, 1.5, col);
                }
                OrderKind::Defend | OrderKind::Ambush => {
                    let a = ang_of(u.order.at - u.pos);
                    let col = if u.order.kind == OrderKind::Ambush { Color::new(0.6, 0.4, 0.9, 0.7) } else { Color::new(0.4, 0.7, 1.0, 0.7) };
                    let r = 40.0;
                    for k in -6..6 {
                        let a0 = a + k as f32 * 0.1;
                        let a1 = a0 + 0.1;
                        let p0 = s + dir(a0) * r;
                        let p1 = s + dir(a1) * r;
                        draw_line(p0.x, p0.y, p1.x, p1.y, 2.0, col);
                    }
                }
                _ => {}
            }
            if let Some(t) = u.tgt.or(u.tgt_veh) {
                if t < w.units.len() && w.units[t].alive && w.seen[me.idx()][t] && u.order.kind != OrderKind::Fire {
                    let q = cam.w2s(w.units[t].pos);
                    draw_line(s.x, s.y, q.x, q.y, 1.0, Color::new(1.0, 0.4, 0.3, 0.25));
                }
            }
        }
        // LOS / range line from the selection to the cursor
        let m: Vec2 = mouse_position().into();
        let show_los = !self.selected.is_empty() && (self.pending.is_some() || is_key_down(KeyCode::L) || foe.is_some());
        if show_los && cam.vp.contains(m) && !self.over_ui(m) {
            let u = &w.units[self.selected[0]];
            let from = u.pos;
            let to = cam.s2w(m);
            let (vis, bt) = w.map.los(from, u.obs_height(), to, 1.0, &w.smoke);
            let d = from.distance(to);
            let a = cam.w2s(from);
            let b = cam.w2s(to);
            let mid = a.lerp(b, bt);
            let ok = if vis > 0.5 { c_good() } else if vis > 0.0 { Color::from_rgba(230, 210, 90, 255) } else { c_good() };
            draw_line(a.x, a.y, mid.x, mid.y, 2.0, Color::new(ok.r, ok.g, ok.b, 0.85));
            if bt < 1.0 {
                draw_line(mid.x, mid.y, b.x, b.y, 2.0, Color::new(0.9, 0.3, 0.25, 0.85));
                draw_circle(mid.x, mid.y, 3.0, c_bad());
            }
            let range_ok = d <= u.max_range.max(1.0);
            let label = format!(
                "{:.0} m{}{}",
                d,
                if vis <= 0.0 { " · no line of sight" } else if vis < 0.5 { " · obscured" } else { "" },
                if !range_ok { " · out of range" } else { "" }
            );
            text_shadow(&label, m.x + 16.0, m.y - 8.0, 15, if vis > 0.0 && range_ok { WHITE } else { Color::from_rgba(255, 170, 150, 255) }, self.f());
            if self.pending == Some(OrderKind::Fire) && u.max_range > 0.0 {
                draw_circle_lines(a.x, a.y, u.max_range * cam.zoom, 1.0, Color::new(1.0, 0.5, 0.4, 0.3));
            }
        }
        // support targeting
        if let Some(k) = self.support_sel {
            if let Some(su) = w.support[me.idx()].get(k) {
                let r = su.def.spread * cam.zoom;
                draw_circle_lines(m.x, m.y, r, 2.0, Color::new(1.0, 0.4, 0.2, 0.8));
                draw_circle_lines(m.x, m.y, r + su.def.he.r * cam.zoom, 1.0, Color::new(1.0, 0.4, 0.2, 0.35));
                text_shadow(su.def.name, m.x + r + 6.0, m.y, 15, WHITE, self.f());
            }
        }
        // drag box
        if let Some(start) = self.drag {
            if start.distance(m) >= DRAG_PX {
                let (x, y) = (start.x.min(m.x), start.y.min(m.y));
                draw_rectangle(x, y, (start.x - m.x).abs(), (start.y - m.y).abs(), Color::new(0.8, 0.9, 0.7, 0.08));
                draw_rectangle_lines(x, y, (start.x - m.x).abs(), (start.y - m.y).abs(), 1.0, Color::new(0.8, 0.9, 0.7, 0.8));
            }
        }
        // pending command cursor hint
        if let Some(p) = self.pending {
            text_shadow(&format!("{} — click target (right-click cancels)", p.name()), m.x + 16.0, m.y + 22.0, 14, c_accent(), self.f());
        }
    }

    // ---------------------------------------------------------------- HUD

    fn hud(&mut self, w: &mut World, art: &Art) {
        let (sw, sh) = (screen_width(), screen_height());
        // ---- top bar
        draw_rectangle(0.0, 0.0, sw, TOP, c_bg());
        draw_line(0.0, TOP, sw, TOP, 1.0, c_edge());
        text(w.scen.name, 14.0, 26.0, 19, c_text(), self.b());
        let nw = measure(w.scen.name, self.b(), 19);
        text(&format!("{}  ·  {}", w.scen.date, w.scen.place), 26.0 + nw, 26.0, 15, c_dim(), self.f());
        // clock
        let left = (w.limit - w.time).max(0.0);
        let clock = match w.phase {
            Phase::Deploy => "DEPLOYMENT".to_string(),
            _ => format!("{}  /  {} left", fmt_time(w.time), fmt_time(left)),
        };
        let cw = measure(&clock, self.b(), 20);
        text(&clock, sw * 0.5 - cw * 0.5, 26.0, 20, if left < 120.0 && w.phase == Phase::Battle { c_bad() } else { c_text() }, self.b());
        let sp = if self.paused { "PAUSED".to_string() } else { format!("{}×", self.speed) };
        text(&sp, sw * 0.5 + cw * 0.5 + 18.0, 26.0, 16, if self.paused { c_accent() } else { c_dim() }, self.b());
        // strength & objectives
        let mut x = sw - 560.0;
        for side in [Side::De, Side::Su] {
            let st = w.strength(side) / w.start_str[side.idx()].max(1.0);
            let col = side_color(side);
            text(if side == Side::De { "DE" } else { "SU" }, x, 25.0, 15, col, self.b());
            draw_rectangle(x + 28.0, 14.0, 110.0, 12.0, Color::from_rgba(50, 50, 44, 255));
            draw_rectangle(x + 28.0, 14.0, 110.0 * st.clamp(0.0, 1.0), 12.0, col);
            draw_line(x + 28.0 + 110.0 * 0.25, 11.0, x + 28.0 + 110.0 * 0.25, 29.0, 1.0, Color::from_rgba(240, 220, 160, 160));
            let ov = w.obj_value(side);
            text(&format!("{ov}"), x + 146.0, 25.0, 15, c_text(), self.b());
            x += 190.0;
        }
        let tot: u32 = w.objs.iter().map(|o| o.value).sum();
        text(&format!("of {tot} obj."), x - 6.0, 25.0, 14, c_dim(), self.f());
        if self.watch {
            text("OBSERVER", sw - 560.0 - 100.0, 25.0, 15, c_accent(), self.b());
        }

        // ---- roster
        if !self.watch {
            self.roster(w);
        }

        // ---- bottom panel
        let y0 = sh - BOT;
        draw_rectangle(0.0, y0, sw, BOT, c_bg());
        draw_line(0.0, y0, sw, y0, 1.0, c_edge());
        let unit_w = 470.0;
        self.unit_panel(w, Rect::new(10.0, y0 + 10.0, unit_w, BOT - 20.0));
        let cx = 10.0 + unit_w + 12.0;
        let cmd_w = 300.0;
        self.commands(w, Rect::new(cx, y0 + 10.0, cmd_w, BOT - 20.0));
        let mm_w = 300.0f32;
        let sup_w = 260.0;
        let lx = cx + cmd_w + 12.0;
        let log_w = sw - lx - sup_w - mm_w - 36.0;
        self.log_panel(w, Rect::new(lx, y0 + 10.0, log_w, BOT - 20.0));
        self.support_panel(w, Rect::new(lx + log_w + 12.0, y0 + 10.0, sup_w, BOT - 20.0));
        self.minimap(w, art, Rect::new(sw - mm_w - 10.0, y0 + 10.0, mm_w, BOT - 20.0));

        // deploy banner
        if w.phase == Phase::Deploy && !self.watch {
            let msg = "DEPLOYMENT — select units, right-click inside the highlighted zone to place them. D/A to set facing.";
            let tw = measure(msg, self.f(), 17);
            let bx = (sw - tw) * 0.5 - 20.0;
            draw_rectangle(bx, TOP + 12.0, tw + 40.0 + 200.0, 44.0, c_bg());
            draw_rectangle_lines(bx, TOP + 12.0, tw + 40.0 + 200.0, 44.0, 1.0, c_accent());
            text(msg, bx + 20.0, TOP + 40.0, 17, c_text(), self.f());
            if self.button(Rect::new(bx + tw + 52.0, TOP + 18.0, 180.0, 32.0), "Begin battle (Enter)", true, true) {
                w.begin_battle();
            }
        }
        if let Some((m, t0)) = &self.flash {
            let age = self.t - t0;
            if age < 4.0 {
                let a = (4.0 - age).min(1.0);
                let tw = measure(m, self.f(), 16);
                draw_rectangle((sw - tw) * 0.5 - 14.0, sh - BOT - 52.0, tw + 28.0, 32.0, Color::new(0.1, 0.05, 0.04, 0.85 * a));
                text(m, (sw - tw) * 0.5, sh - BOT - 30.0, 16, Color::new(1.0, 0.75, 0.6, a), self.f());
            } else {
                self.flash = None;
            }
        }
        if self.paused && !self.menu {
            let t = "PAUSED — Space to resume";
            let tw = measure(t, self.b(), 26);
            text_shadow(t, (sw - tw) * 0.5, TOP + 90.0, 26, c_accent(), self.b());
        }
    }

    fn roster(&mut self, w: &World) {
        let sh = screen_height();
        let me = self.side;
        let x = 0.0;
        let y0 = TOP;
        let h = sh - TOP - BOT;
        draw_rectangle(x, y0, ROSTER_W, h, Color::from_rgba(22, 24, 21, 215));
        draw_line(ROSTER_W, y0, ROSTER_W, y0 + h, 1.0, c_edge());
        let own: Vec<usize> = (0..w.units.len()).filter(|&i| w.units[i].side == me).collect();
        let m: Vec2 = mouse_position().into();
        let total = own.len() as f32 * CARD_H + 10.0;
        if Rect::new(x, y0, ROSTER_W, h).contains(m) {
            let wh = mouse_wheel().1;
            if wh != 0.0 {
                self.roster_scroll = (self.roster_scroll - wh.signum() * CARD_H * 2.0).clamp(0.0, (total - h).max(0.0));
            }
        }
        let mut y = y0 + 6.0 - self.roster_scroll;
        for &i in &own {
            let u = &w.units[i];
            if y + CARD_H < y0 || y > y0 + h {
                y += CARD_H;
                continue;
            }
            let r = Rect::new(x + 6.0, y, ROSTER_W - 12.0, CARD_H - 3.0);
            let sel = self.selected.contains(&i);
            let hover = r.contains(m);
            let alive = u.alive && !matches!(u.state, UState::Surrendered | UState::Destroyed);
            draw_rectangle(r.x, r.y, r.w, r.h, if sel { Color::from_rgba(70, 64, 40, 240) } else if hover { Color::from_rgba(48, 52, 42, 240) } else { Color::from_rgba(34, 37, 32, 230) });
            draw_rectangle(r.x, r.y, 4.0, r.h, if alive { state_color(u) } else { Color::from_rgba(70, 70, 66, 255) });
            let tc = if alive { c_text() } else { Color::from_rgba(110, 110, 100, 255) };
            let name = u.name();
            text(&name, r.x + 12.0, r.y + 15.0, 14, tc, self.b());
            let status = if !alive {
                if u.state == UState::Surrendered { "Captured".to_string() } else { "Lost".to_string() }
            } else if u.kind == Kind::Veh {
                let v = u.veh.as_ref().unwrap();
                let mut s = u.state_name().to_string();
                if v.immobile {
                    s += " · immobile";
                }
                if v.gun_dmg {
                    s += " · gun dmg";
                }
                s
            } else {
                format!("{} · {}/{}", u.state_name(), u.active_count(), u.soldiers.len())
            };
            text(&status, r.x + 12.0, r.y + 29.0, 12, if alive { c_dim() } else { tc }, self.f());
            // strength pips
            if alive && u.kind != Kind::Veh {
                let n = u.soldiers.len();
                let px = r.x + r.w - 6.0 - n as f32 * 6.0;
                for (k, s) in u.soldiers.iter().enumerate() {
                    let c = match s.hp {
                        Health::Ok => c_good(),
                        Health::Wounded => Color::from_rgba(220, 180, 70, 255),
                        _ => Color::from_rgba(90, 40, 36, 255),
                    };
                    draw_rectangle(px + k as f32 * 6.0, r.y + 22.0, 4.0, 6.0, c);
                }
            }
            if hover && is_mouse_button_pressed(MouseButton::Left) {
                self.clicked = true;
                let now = get_time();
                if self.last_card_click.0 == i && now - self.last_card_click.1 < 0.35 {
                    self.cam.pos = u.pos;
                }
                self.last_card_click = (i, now);
                if !alive {
                } else if is_key_down(KeyCode::LeftShift) {
                    if let Some(k) = self.selected.iter().position(|&s| s == i) {
                        self.selected.remove(k);
                    } else {
                        self.selected.push(i);
                    }
                } else {
                    self.selected = vec![i];
                }
            }
            y += CARD_H;
        }
    }

    fn unit_panel(&mut self, w: &World, r: Rect) {
        draw_rectangle(r.x, r.y, r.w, r.h, c_panel());
        draw_rectangle_lines(r.x, r.y, r.w, r.h, 1.0, c_edge());
        let Some(&i) = self.selected.first() else {
            let hint = if self.watch { "Observer mode — the AI commands both sides." } else { "No unit selected. Click a unit or a roster card." };
            text(hint, r.x + 14.0, r.y + 28.0, 15, c_dim(), self.f());
            if !self.watch {
                text("F1: controls & keys", r.x + 14.0, r.y + 52.0, 14, c_dim(), self.f());
            }
            return;
        };
        if self.selected.len() > 1 {
            text(&format!("{} units selected", self.selected.len()), r.x + r.w - 140.0, r.y + 20.0, 13, c_accent(), self.f());
        }
        let u = &w.units[i];
        text(&u.name(), r.x + 12.0, r.y + 22.0, 18, c_text(), self.b());
        let sub = match u.team {
            Some(t) => format!("{} · {}", t.name, u.exp.name()),
            None => format!("{} · {}", u.type_name, u.exp.name()),
        };
        text(&sub, r.x + 12.0, r.y + 40.0, 13, c_dim(), self.f());
        let order = if u.order.kind == OrderKind::None { "Idle".to_string() } else { u.order.kind.name().to_string() };
        text(&format!("{}  ·  order: {}", u.state_name(), order), r.x + 12.0, r.y + 57.0, 13, state_color(u), self.f());
        // morale / suppression bars
        let bx = r.x + r.w - 170.0;
        let bars = [("Morale", u.morale / 100.0, c_good()), ("Suppression", u.supp / 100.0, c_bad())];
        for (k, (lab, v, col)) in bars.iter().enumerate() {
            let y = r.y + 34.0 + k as f32 * 16.0;
            text(lab, bx - 78.0, y + 9.0, 12, c_dim(), self.f());
            draw_rectangle(bx, y, 156.0, 9.0, Color::from_rgba(52, 52, 46, 255));
            draw_rectangle(bx, y, 156.0 * v.clamp(0.0, 1.0), 9.0, *col);
        }
        let mut y = r.y + 80.0;
        if let Some(v) = &u.veh {
            let d = v.def;
            let gun = v.gun.map(|g| g.name).unwrap_or("no main gun");
            text(&format!("{}  ·  {}", d.name, gun), r.x + 12.0, y, 14, c_text(), self.f());
            y += 20.0;
            text(&format!("Armour (mm)  front {:.0} · side {:.0} · rear {:.0} · top {:.0}", d.arm.f, d.arm.s, d.arm.r, d.arm.t), r.x + 12.0, y, 13, c_dim(), self.f());
            y += 19.0;
            let ammo = if v.gun.is_some() { format!("AP {}  HE {}  ·  ", v.apr, v.her) } else { String::new() };
            text(&format!("{}MG {}  ·  crew {}/{}", ammo, v.mg_ammo, v.crew, d.crew), r.x + 12.0, y, 13, c_text(), self.f());
            y += 19.0;
            let mut flags = vec![];
            if v.immobile {
                flags.push("IMMOBILISED");
            }
            if v.gun_dmg {
                flags.push("GUN DAMAGED");
            }
            if v.shaken > 0.0 {
                flags.push("crew shaken");
            }
            if v.burning > 0.0 {
                flags.push("ON FIRE");
            }
            if d.open {
                flags.push("open-topped");
            }
            let spd = d.spd * 3.6;
            text(&format!("Speed {:.0} km/h off-road · {:.0} road   {}", spd, d.rspd * 3.6, flags.join(" · ")), r.x + 12.0, y, 13, if flags.iter().any(|f| f.chars().all(|c| !c.is_lowercase())) { c_bad() } else { c_dim() }, self.f());
            return;
        }
        if let Some(g) = &u.gun {
            text(&format!("{} · AP {}  HE {}{}", g.def.name, g.apr, g.her, if g.dead { " · DESTROYED" } else { "" }), r.x + 12.0, y, 14, c_text(), self.f());
            y += 18.0;
        }
        if let Some(mo) = &u.mortar {
            text(&format!("{} · HE {}  smoke {}  · range {:.0} m", mo.def.name, mo.ammo, mo.smoke, mo.def.range), r.x + 12.0, y, 14, c_text(), self.f());
            y += 18.0;
        }
        // soldiers
        let n = u.soldiers.len();
        let two = n > ((r.y + r.h - y) / 15.0) as usize;
        let colw = if two { r.w * 0.5 } else { r.w };
        let rows = if two { n.div_ceil(2) } else { n };
        for (k, s) in u.soldiers.iter().enumerate() {
            let (cx, cy) = if two && k >= rows { (r.x + colw, y + (k - rows) as f32 * 15.0) } else { (r.x, y + k as f32 * 15.0) };
            let col = match s.hp {
                Health::Ok => c_text(),
                Health::Wounded => Color::from_rgba(230, 190, 90, 255),
                _ => Color::from_rgba(120, 90, 84, 255),
            };
            let hp = match s.hp {
                Health::Ok => "",
                Health::Wounded => " (wnd)",
                Health::Down => " — down",
                Health::Dead => " — KIA",
            };
            let mut line = if two { format!("{} · {}", s.w.name, s.ammo) } else { format!("{:<10} {} · {} rds", s.role, s.w.name, s.ammo) };
            if !two {
                if let Some(a) = s.at {
                    if s.at_n > 0 {
                        line += &format!(" · {} ×{}", a.name, s.at_n);
                    }
                }
                if s.gren > 0 {
                    line += &format!(" · gren {}", s.gren);
                }
            }
            let nm = if two { s.name.split(' ').last().unwrap_or(&s.name).to_string() } else { s.name.clone() };
            text(&format!("{nm}{hp}"), cx + 12.0, cy + 11.0, 12, col, self.f());
            text(&line, cx + if two { 110.0 } else { 150.0 }, cy + 11.0, 12, if s.active() { c_dim() } else { col }, self.f());
        }
    }

    fn commands(&mut self, w: &mut World, r: Rect) {
        draw_rectangle(r.x, r.y, r.w, r.h, c_panel());
        draw_rectangle_lines(r.x, r.y, r.w, r.h, 1.0, c_edge());
        let enabled = !self.selected.is_empty() && !self.watch;
        let any_veh = self.selected.iter().any(|&i| w.units[i].kind == Kind::Veh);
        let any_smoke = self.selected.iter().any(|&i| has_smoke(&w.units[i]));
        let deploy = w.phase == Phase::Deploy;
        let items = [
            ("Move", "M", OrderKind::Move, true),
            ("Move fast", "F", OrderKind::Fast, true),
            ("Sneak", "C", OrderKind::Sneak, true),
            ("Fire", "T", OrderKind::Fire, !deploy),
            ("Smoke", "K", OrderKind::Smoke, any_smoke && !deploy),
            ("Defend", "D", OrderKind::Defend, true),
            ("Ambush", "A", OrderKind::Ambush, true),
            ("Reverse", "R", OrderKind::Reverse, any_veh && !deploy),
        ];
        let bw = (r.w - 30.0) / 2.0;
        let bh = 36.0;
        for (k, (lab, key, kind, ok)) in items.iter().enumerate() {
            let col = (k % 2) as f32;
            let row = (k / 2) as f32;
            let br = Rect::new(r.x + 10.0 + col * (bw + 10.0), r.y + 10.0 + row * (bh + 6.0), bw, bh);
            if self.button(br, &format!("{lab}  [{key}]"), self.pending == Some(*kind), enabled && *ok) && enabled && *ok {
                self.pending = Some(*kind);
                self.support_sel = None;
            }
        }
        let br = Rect::new(r.x + 10.0, r.y + 10.0 + 4.0 * (bh + 6.0), r.w - 20.0, bh - 6.0);
        if self.button(br, "Stop / cancel orders  [X]", false, enabled) && enabled {
            for &i in &self.selected {
                w.command(i, OrderKind::None, Vec2::ZERO, None);
            }
            self.pending = None;
        }
    }

    fn log_panel(&self, w: &World, r: Rect) {
        draw_rectangle(r.x, r.y, r.w, r.h, c_panel());
        draw_rectangle_lines(r.x, r.y, r.w, r.h, 1.0, c_edge());
        let me = self.side;
        let lines: Vec<&LogMsg> = w.log.iter().filter(|m| self.watch || m.to.is_none() || m.to == Some(me)).collect();
        let n = ((r.h - 14.0) / 18.0) as usize;
        let start = lines.len().saturating_sub(n);
        for (k, m) in lines[start..].iter().enumerate() {
            let y = r.y + 20.0 + k as f32 * 18.0;
            let col = match m.good_for {
                Some(s) if self.watch => side_color(s),
                Some(s) if s == me => c_good(),
                Some(_) => Color::from_rgba(240, 130, 110, 255),
                None => c_text(),
            };
            text(&fmt_time(m.t), r.x + 10.0, y, 13, c_dim(), self.f());
            let mut s = m.text.clone();
            let maxw = r.w - 70.0;
            if measure(&s, self.f(), 14) > maxw {
                while !s.is_empty() && measure(&s, self.f(), 14) > maxw - 12.0 {
                    s.pop();
                }
                s.push('…');
            }
            text(&s, r.x + 58.0, y, 14, col, self.f());
        }
    }

    fn support_panel(&mut self, w: &World, r: Rect) {
        draw_rectangle(r.x, r.y, r.w, r.h, c_panel());
        draw_rectangle_lines(r.x, r.y, r.w, r.h, 1.0, c_edge());
        text("FIRE SUPPORT", r.x + 10.0, r.y + 20.0, 13, c_accent(), self.b());
        let me = self.side;
        let n = w.support[me.idx()].len();
        if n == 0 {
            text("None available", r.x + 10.0, r.y + 44.0, 14, c_dim(), self.f());
            return;
        }
        for k in 0..n {
            let su = &w.support[me.idx()][k];
            let name = su.def.name;
            let left = su.left;
            let br = Rect::new(r.x + 8.0, r.y + 30.0 + k as f32 * 38.0, r.w - 16.0, 32.0);
            let ok = left > 0 && !self.watch && w.phase == Phase::Battle;
            let label = format!("{name}  ({left})");
            if self.button(br, &label, self.support_sel == Some(k), ok) && ok {
                self.support_sel = Some(k);
                self.pending = None;
            }
        }
        let cooldown = w.shells.iter().any(|s| s.side == me && matches!(s.kind, ShellKind::Arty | ShellKind::Air));
        if cooldown {
            text("Fire mission in progress…", r.x + 10.0, r.y + r.h - 10.0, 12, c_dim(), self.f());
        }
    }

    fn minimap(&mut self, w: &World, art: &Art, r: Rect) {
        let s = (r.w / w.map.wm).min(r.h / w.map.hm);
        let mw = w.map.wm * s;
        let mh = w.map.hm * s;
        let ox = r.x + (r.w - mw) * 0.5;
        let oy = r.y + (r.h - mh) * 0.5;
        draw_rectangle(r.x, r.y, r.w, r.h, Color::from_rgba(12, 13, 11, 255));
        draw_texture_ex(&art.tex, ox, oy, WHITE, DrawTextureParams { dest_size: Some(vec2(mw, mh)), ..Default::default() });
        let to = |p: Vec2| vec2(ox + p.x * s, oy + p.y * s);
        for o in &w.objs {
            let p = to(o.p);
            let col = o.owner.map(side_color).unwrap_or(WHITE);
            draw_circle_lines(p.x, p.y, (OBJ_R * s).max(4.0), 1.5, col);
        }
        for (j, u) in w.units.iter().enumerate() {
            if !u.alive || !visible_to(w, self.side, j, self.watch) {
                continue;
            }
            let p = to(u.pos);
            let col = side_color(u.side);
            let sz = if u.kind == Kind::Veh { 3.5 } else { 2.5 };
            if self.selected.contains(&j) {
                draw_rectangle(p.x - sz - 1.5, p.y - sz - 1.5, sz * 2.0 + 3.0, sz * 2.0 + 3.0, WHITE);
            }
            draw_rectangle(p.x - sz, p.y - sz, sz * 2.0, sz * 2.0, col);
        }
        // camera rectangle
        let a = to(self.cam.s2w(vec2(self.cam.vp.x, self.cam.vp.y)));
        let b = to(self.cam.s2w(vec2(self.cam.vp.x + self.cam.vp.w, self.cam.vp.y + self.cam.vp.h)));
        let (ax, ay) = (a.x.max(ox), a.y.max(oy));
        let (bx, by) = (b.x.min(ox + mw), b.y.min(oy + mh));
        draw_rectangle_lines(ax, ay, bx - ax, by - ay, 1.5, WHITE);
        draw_rectangle_lines(r.x, r.y, r.w, r.h, 1.0, c_edge());
        let m: Vec2 = mouse_position().into();
        if Rect::new(ox, oy, mw, mh).contains(m) && is_mouse_button_down(MouseButton::Left) && self.drag.is_none() {
            self.cam.pos = vec2((m.x - ox) / s, (m.y - oy) / s);
            self.clicked = true;
        }
    }

    fn help_overlay(&mut self) {
        let (sw, sh) = (screen_width(), screen_height());
        let r = Rect::new(sw * 0.5 - 380.0, sh * 0.5 - 340.0, 780.0, 680.0);
        draw_rectangle(r.x, r.y, r.w, r.h, c_bg());
        draw_rectangle_lines(r.x, r.y, r.w, r.h, 1.0, c_accent());
        text("CONTROLS", r.x + 24.0, r.y + 38.0, 22, c_accent(), self.b());
        let rows = [
            ("Left click / drag", "Select the nearest unit, or click its label / box-select (Shift adds)"),
            ("Right click", "Move to point · on a seen enemy: fire at it"),
            ("Shift / Ctrl + right click", "Move fast / sneak (crawl, stays concealed)"),
            ("M F C", "Move · Move fast · Sneak, then click"),
            ("T / K", "Fire at unit or area · Smoke (mortars, smoke grenades)"),
            ("D / A", "Defend facing point · Ambush (hold fire until close)"),
            ("R", "Reverse (vehicles keep frontal armour to the enemy)"),
            ("X or S", "Stop and cancel orders"),
            ("L (hold)", "Line of sight & range from selected unit to cursor"),
            ("Tab / Shift+Tab, G", "Cycle units · centre on selection"),
            ("E / Q, wheel", "Zoom in / out (tap or hold; also Page Up / Page Down)"),
            ("Z", "Close-up of the selected unit, and back"),
            ("Arrows, screen edge, middle drag", "Scroll"),
            ("Space, + / −", "Pause · game speed 1–4×"),
            ("H", "Toggle unit labels"),
            ("Esc", "Cancel command · pause menu"),
            ("F11", "Toggle fullscreen"),
        ];
        let mut y = r.y + 76.0;
        for (k, v) in rows {
            text(k, r.x + 24.0, y, 15, c_text(), self.b());
            text(v, r.x + 300.0, y, 15, c_dim(), self.f());
            y += 27.0;
        }
        y += 8.0;
        self.wrap(
            "Victory: a side whose strength falls below 25% (the tick on the strength bar) breaks. The attacker wins outright by holding every objective for 90 seconds. Otherwise the battle is scored at the time limit on objectives held and losses inflicted.",
            r.x + 24.0,
            y,
            r.w - 48.0,
            14,
            20.0,
            c_dim(),
            2000.0,
        );
        if self.button(Rect::new(r.x + r.w - 130.0, r.y + 14.0, 110.0, 32.0), "Close", false, true) {
            self.help = false;
        }
    }

    fn pause_menu(&mut self, w: &mut World) {
        let (sw, sh) = (screen_width(), screen_height());
        draw_rectangle(0.0, 0.0, sw, sh, Color::new(0.0, 0.0, 0.0, 0.55));
        let r = Rect::new(sw * 0.5 - 200.0, sh * 0.5 - 220.0, 400.0, 420.0);
        draw_rectangle(r.x, r.y, r.w, r.h, c_bg());
        draw_rectangle_lines(r.x, r.y, r.w, r.h, 1.0, c_accent());
        text("PAUSED", r.x + 24.0, r.y + 40.0, 24, c_accent(), self.b());
        let bx = r.x + 40.0;
        let bw = r.w - 80.0;
        let mut y = r.y + 70.0;
        if self.button(Rect::new(bx, y, bw, 44.0), "Resume", false, true) {
            self.menu = false;
        }
        y += 54.0;
        if self.button(Rect::new(bx, y, bw, 44.0), "Controls", false, true) {
            self.menu = false;
            self.help = true;
        }
        y += 54.0;
        let vol = format!("Sound: {}", if self.audio.master > 0.0 { format!("{:.0}%", self.audio.master * 100.0) } else { "off".into() });
        if self.button(Rect::new(bx, y, bw, 44.0), &vol, false, true) {
            self.audio.master = match (self.audio.master * 10.0).round() as i32 {
                0 => 0.4,
                4 => 0.8,
                8 => 1.0,
                _ => 0.0,
            };
        }
        y += 54.0;
        let can_concede = w.phase == Phase::Battle && !self.watch;
        if self.button(Rect::new(bx, y, bw, 44.0), "Withdraw (concede)", false, can_concede) && can_concede {
            w.finish(Some(self.side.other()), format!("The {} withdrew from the field.", self.side.army()));
            self.menu = false;
        }
        y += 54.0;
        if self.button(Rect::new(bx, y, bw, 44.0), "Restart battle", false, true) {
            self.menu = false;
            self.screen = Screen::Loading(0);
        }
        y += 54.0;
        if self.button(Rect::new(bx, y, bw, 44.0), "Quit to battle list", false, true) {
            self.menu = false;
            self.screen = Screen::Title;
        }
    }

    fn over_banner(&mut self, w: &World) {
        let Some(res) = &w.result else { return };
        let sw = screen_width();
        let label = if self.watch {
            match res.winner {
                Some(s) => format!("{} victory", s.army()),
                None => "Stalemate".to_string(),
            }
        } else {
            result_label(res, self.side).to_string()
        };
        let r = Rect::new(sw * 0.5 - 320.0, TOP + 70.0, 640.0, 150.0);
        draw_rectangle(r.x, r.y, r.w, r.h, c_bg());
        draw_rectangle_lines(r.x, r.y, r.w, r.h, 2.0, c_accent());
        let tw = measure(&label, self.b(), 36);
        let won = label.contains("Victory") || label.contains("victory");
        text(&label, r.x + (r.w - tw) * 0.5, r.y + 52.0, 36, if won { c_good() } else { c_bad() }, self.b());
        let rw = measure(&res.reason, self.f(), 16);
        text(&res.reason, r.x + (r.w - rw).max(0.0) * 0.5, r.y + 82.0, 16, c_text(), self.f());
        if self.button(Rect::new(r.x + r.w * 0.5 - 110.0, r.y + 100.0, 220.0, 38.0), "After-action report ›", true, true) {
            self.screen = Screen::Debrief;
        }
    }

    // ================================================================ debrief

    fn debrief(&mut self) {
        let Some(w) = self.world.take() else {
            self.screen = Screen::Title;
            return;
        };
        let (sw, sh) = (screen_width(), screen_height());
        let res = w.result.as_ref();
        let me = self.side;
        let label = match res {
            Some(r) if !self.watch => result_label(r, me).to_string(),
            Some(r) => r.winner.map(|s| format!("{} victory", s.army())).unwrap_or("Stalemate".into()),
            None => "Battle abandoned".into(),
        };
        if !self.recorded && !self.watch {
            self.recorded = true;
            self.records.push((self.scen_i, me, label.clone()));
            save_records(&self.records);
        }
        text("AFTER-ACTION REPORT", 80.0, 90.0, 20, c_accent(), self.b());
        text(&format!("{} — {}", w.scen.name, w.scen.date), 80.0, 134.0, 34, c_text(), self.b());
        let won = label.contains("ictory");
        text(&label, 80.0, 196.0, 48, if won { c_good() } else { c_bad() }, self.b());
        if let Some(r) = res {
            text(&r.reason, 82.0, 232.0, 18, c_text(), self.f());
        }
        text(&format!("Battle time {}", fmt_time(w.time)), 82.0, 262.0, 16, c_dim(), self.f());

        // stats table
        let tx = 80.0;
        let mut y = 330.0;
        let cols = [tx + 360.0, tx + 600.0];
        text(w.scen.attacker.army(), cols[if w.scen.attacker == Side::De { 0 } else { 1 }], y, 18, side_color(w.scen.attacker), self.b());
        let def = w.scen.attacker.other();
        text(def.army(), cols[if def == Side::De { 0 } else { 1 }], y, 18, side_color(def), self.b());
        y += 12.0;
        draw_line(tx, y, tx + 820.0, y, 1.0, c_edge());
        y += 30.0;
        let st = &w.stats;
        let res_val = |s: Side| res.map(|r| r.obj_val[s.idx()]).unwrap_or(w.obj_value(s));
        let rows: Vec<(&str, [String; 2])> = vec![
            ("Men engaged", [st[0].start_men.to_string(), st[1].start_men.to_string()]),
            ("Killed", [st[0].kia.to_string(), st[1].kia.to_string()]),
            ("Wounded", [st[0].wia.to_string(), st[1].wia.to_string()]),
            ("Captured", [st[0].captured.to_string(), st[1].captured.to_string()]),
            ("Vehicles engaged", [st[0].start_veh.to_string(), st[1].start_veh.to_string()]),
            ("Vehicles lost", [st[0].veh_lost.to_string(), st[1].veh_lost.to_string()]),
            ("Guns lost", [st[0].guns_lost.to_string(), st[1].guns_lost.to_string()]),
            ("Objective value held", [res_val(Side::De).to_string(), res_val(Side::Su).to_string()]),
            (
                "Final score",
                [res.map(|r| format!("{:.0}", r.score[0] * 100.0)).unwrap_or("-".into()), res.map(|r| format!("{:.0}", r.score[1] * 100.0)).unwrap_or("-".into())],
            ),
        ];
        for (lab, v) in rows {
            text(lab, tx, y, 18, c_dim(), self.f());
            text(&v[0], cols[0], y, 18, c_text(), self.b());
            text(&v[1], cols[1], y, 18, c_text(), self.b());
            y += 34.0;
        }
        // top units
        let rx = 1000.0;
        text("DISTINGUISHED UNITS", rx, 330.0, 16, c_accent(), self.b());
        let mut list: Vec<&Unit> = w.units.iter().filter(|u| self.watch || u.side == me).collect();
        list.sort_by(|a, b| b.kills.cmp(&a.kills));
        let mut y = 372.0;
        for u in list.iter().take(10) {
            if u.kills == 0 {
                break;
            }
            let status = if u.alive && u.effective() { "" } else { "  (lost)" };
            text(&format!("{}{}", u.name(), status), rx, y, 17, side_color(u.side), self.f());
            text(&format!("{} kills", u.kills), rx + 420.0, y, 17, c_text(), self.b());
            y += 30.0;
        }
        if y == 372.0 {
            text("No confirmed kills.", rx, y, 16, c_dim(), self.f());
        }
        let by = sh - 120.0;
        if self.button(Rect::new(80.0, by, 260.0, 52.0), "Battle list", true, true) || is_key_pressed(KeyCode::Enter) || is_key_pressed(KeyCode::Escape) {
            self.screen = Screen::Title;
        }
        if self.button(Rect::new(360.0, by, 260.0, 52.0), "Fight again", false, true) {
            self.screen = Screen::Loading(0);
        }
        let _ = sw;
        self.world = Some(w);
    }
}

fn has_smoke(u: &Unit) -> bool {
    u.mortar.as_ref().map_or(false, |m| m.smoke > 0) || u.soldiers.iter().any(|s| s.active() && s.smoke > 0)
}

/// Unit at screen point `m` among those `want` accepts: its label, else the nearest within `reach` pixels
fn unit_at(w: &World, cam: &Cam, tags: &[Tag], m: Vec2, reach: f32, want: impl Fn(usize) -> bool) -> Option<usize> {
    if let Some(t) = tags.iter().rev().find(|t| t.r.contains(m) && want(t.unit)) {
        return Some(t.unit);
    }
    let p = cam.s2w(m);
    let reach = (reach / cam.zoom).max(1.0);
    let dist = |u: &Unit| {
        if let Some(v) = &u.veh {
            // distance to the hull as drawn, zero inside it
            let k = cam.piece_zoom() / cam.zoom * 0.5;
            let local = p - u.pos;
            let f = dir(v.hull);
            let along = (local.dot(f).abs() - v.def.len * k).max(0.0);
            let across = (local.dot(vec2(-f.y, f.x)).abs() - v.def.wid * k).max(0.0);
            return vec2(along, across).length();
        }
        let men = u.soldiers.iter().filter(|s| s.active()).map(|s| s.pos.distance(p)).fold(f32::MAX, f32::min);
        if u.gun.is_some() || u.mortar.is_some() { men.min(u.pos.distance(p)) } else { men }
    };
    (0..w.units.len())
        .filter(|&j| want(j))
        .map(|j| (j, dist(&w.units[j])))
        .filter(|&(_, d)| d <= reach)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(j, _)| j)
}

/// A selection box takes a unit if it catches its centre or any one man
fn in_box(u: &Unit, r: Rect) -> bool {
    r.contains(u.pos) || u.soldiers.iter().any(|s| s.active() && r.contains(s.pos))
}

fn records_path() -> Option<std::path::PathBuf> {
    let base = std::env::var_os("XDG_DATA_HOME").map(std::path::PathBuf::from).or_else(|| std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".local/share")))?;
    Some(base.join("near-fighting").join("records.txt"))
}

fn load_records() -> Vec<(usize, Side, String)> {
    let Some(p) = records_path() else { return vec![] };
    let Ok(s) = std::fs::read_to_string(p) else { return vec![] };
    s.lines()
        .filter_map(|l| {
            let mut it = l.splitn(3, '\t');
            let i = it.next()?.parse().ok()?;
            let side = match it.next()? {
                "DE" => Side::De,
                "SU" => Side::Su,
                _ => return None,
            };
            Some((i, side, it.next()?.to_string()))
        })
        .collect()
}

fn save_records(r: &[(usize, Side, String)]) {
    let Some(p) = records_path() else { return };
    if let Some(d) = p.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    let s: String = r.iter().map(|(i, s, l)| format!("{}\t{}\t{}\n", i, if *s == Side::De { "DE" } else { "SU" }, l)).collect();
    let _ = std::fs::write(p, s);
}
