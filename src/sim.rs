//! The battle simulation. Fixed 20 Hz tick, no rendering here.

use crate::data::*;
use crate::maps::*;
use crate::path::*;
use crate::terrain::*;
use crate::util::*;
use std::collections::VecDeque;
use std::f32::consts::PI;

pub const DT: f32 = 0.05;
pub const OBJ_R: f32 = 30.0;
/// practical rate of fire vs. nominal aimed rate
pub const ROF: f32 = 0.7;
/// overall small-arms hit scaling (combat stress, dispersion)
pub const SA_ACC: f32 = 0.6;
/// chance of each follow-up round in a burst relative to the first
pub const BURST_F: f32 = 0.2;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Health {
    Ok,
    Wounded,
    Down,
    Dead,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Posture {
    Stand,
    Crouch,
    Prone,
}
impl Posture {
    pub fn height(self) -> f32 {
        match self {
            Posture::Stand => 1.7,
            Posture::Crouch => 1.15,
            Posture::Prone => 0.45,
        }
    }
}

pub struct Soldier {
    pub name: String,
    pub role: &'static str,
    pub w: &'static Weapon,
    pub ammo: i32,
    pub gren: u8,
    pub smoke: u8,
    pub at: Option<&'static AtItem>,
    pub at_n: u8,
    pub pos: Vec2,
    pub slot: Vec2,
    pub facing: f32,
    pub hp: Health,
    pub cool: f32,
    pub posture: Posture,
    pub kills: u16,
}
impl Soldier {
    #[inline]
    pub fn active(&self) -> bool {
        matches!(self.hp, Health::Ok | Health::Wounded)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum OrderKind {
    None,
    Move,
    Fast,
    Sneak,
    Fire,
    Smoke,
    Defend,
    Ambush,
    Reverse,
}
impl OrderKind {
    pub fn name(self) -> &'static str {
        match self {
            OrderKind::None => "Hold",
            OrderKind::Move => "Move",
            OrderKind::Fast => "Move fast",
            OrderKind::Sneak => "Sneak",
            OrderKind::Fire => "Fire",
            OrderKind::Smoke => "Smoke",
            OrderKind::Defend => "Defend",
            OrderKind::Ambush => "Ambush",
            OrderKind::Reverse => "Reverse",
        }
    }
    pub fn is_move(self) -> bool {
        matches!(self, OrderKind::Move | OrderKind::Fast | OrderKind::Sneak | OrderKind::Reverse)
    }
}

#[derive(Clone, Copy)]
pub struct Order {
    pub kind: OrderKind,
    pub at: Vec2,
    pub unit: Option<usize>,
}
impl Order {
    pub fn none() -> Order {
        Order { kind: OrderKind::None, at: Vec2::ZERO, unit: None }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum UState {
    Ready,
    Moving,
    Suppressed,
    Pinned,
    Cowering,
    Routing,
    Surrendered,
    Destroyed,
}
impl UState {
    pub fn name(self) -> &'static str {
        match self {
            UState::Ready => "Ready",
            UState::Moving => "Moving",
            UState::Suppressed => "Under fire",
            UState::Pinned => "Pinned",
            UState::Cowering => "Cowering",
            UState::Routing => "Routing",
            UState::Surrendered => "Surrendered",
            UState::Destroyed => "Eliminated",
        }
    }
}

pub struct VehState {
    pub def: &'static VehDef,
    pub gun: Option<&'static Gun>,
    pub mgw: &'static Weapon,
    pub hull: f32,
    pub turret: f32,
    pub speed: f32,
    pub reload: f32,
    pub mg_cool: f32,
    pub mg_ammo: i32,
    pub apr: i32,
    pub her: i32,
    pub crew: u8,
    pub immobile: bool,
    pub gun_dmg: bool,
    pub burning: f32,
    pub dead: bool,
    pub brewed: bool,
    pub shaken: f32,
    pub range_tgt: Option<usize>,
    pub range_bonus: f32,
    pub stuck: f32,
    /// where the last shell to strike the armour came from, and when
    pub hit_from: Option<(Vec2, f32)>,
    /// times it has had to go round a friend on its present order
    pub detours: u8,
}

pub struct GunState {
    pub def: &'static TowedGun,
    pub gun: &'static Gun,
    pub angle: f32,
    pub reload: f32,
    pub apr: i32,
    pub her: i32,
    pub dead: bool,
    pub range_tgt: Option<usize>,
    pub range_bonus: f32,
}

pub struct MortarState {
    pub def: &'static Mortar,
    pub ammo: i32,
    pub smoke: i32,
    pub cool: f32,
    pub last_aim: Vec2,
    pub adj: f32,
    pub smoke_left: u8,
}

#[derive(Clone, Copy, Default)]
pub struct AiMem {
    pub obj: Option<usize>,
    pub next: f32,
    pub hold_until: f32,
    pub reserve: bool,
    pub support: bool,
    pub home: Vec2,
    pub last_pos: Vec2,
    pub last_moved: f32,
    pub cover_next: f32,
    /// when a vehicle began its current firefight from a halt
    pub engaged_since: f32,
    pub last_hold: f32,
    /// a vehicle bounding forward does not stop to shoot until this time
    pub bound_until: f32,
    /// fire discipline: hold fire until enemy infantry / vehicles come this close
    pub open_at: Option<(f32, f32)>,
    /// fire discipline broken: this unit has opened fire
    pub sprung: bool,
}

/// Where fire has come from lately: a shooter, or the burst of a shell.
#[derive(Clone, Copy)]
pub struct Threat {
    pub p: Vec2,
    pub w: f32,
    pub t: f32,
}

pub struct Unit {
    pub id: usize,
    pub side: Side,
    pub callsign: String,
    pub type_name: &'static str,
    pub team: Option<&'static TeamDef>,
    pub kind: Kind,
    pub exp: Exp,
    pub soldiers: Vec<Soldier>,
    pub pos: Vec2,
    pub facing: f32,
    pub order: Order,
    pub path: Vec<Vec2>,
    pub path_i: usize,
    pub path_pending: bool,
    pub state: UState,
    pub morale: f32,
    pub base_morale: f32,
    pub supp: f32,
    pub fatigue: f32,
    pub tgt: Option<usize>,
    pub tgt_veh: Option<usize>,
    pub retarget: f32,
    pub area: Option<Vec2>,
    pub area_t: f32,
    pub last_fired: f32,
    pub rout_t: f32,
    /// last time a routing unit set off on a new leg
    pub rout_leg_t: f32,
    /// a Routing unit whose nerve has gone. When false it is only falling back
    /// out of fire it could not stand, and is itself again once it reaches cover.
    pub broken: bool,
    /// when the fire last called for the state the unit is in (or a worse one)
    pub state_t: f32,
    /// how long the unit has cowered, counting time under the heaviest fire for more
    pub ordeal: f32,
    /// no falling back again before this time
    pub fallback_next: f32,
    /// pinned on the way somewhere: the men stay down until the fire lifts
    /// or they are ordered on, and do not pop up between bursts
    pub gone_to_ground: bool,
    /// breadcrumbs of the ground this unit has crossed, oldest first
    pub trail: Vec<Vec2>,
    pub threats: Vec<Threat>,
    pub lead: bool,
    pub sniper: bool,
    pub max_range: f32,
    pub at_range: f32,
    pub veh: Option<VehState>,
    pub gun: Option<GunState>,
    pub mortar: Option<MortarState>,
    pub settled: bool,
    pub alive: bool,
    pub kills: u32,
    pub ai: AiMem,
    pub moving: bool,
    pub speed_now: f32,
    pub start_str: u32,
    pub face_to: Option<Vec2>,
    pub captured: bool,
}
impl Unit {
    pub fn active_count(&self) -> usize {
        self.soldiers.iter().filter(|s| s.active()).count()
    }
    pub fn is_vehicle(&self) -> bool {
        self.kind == Kind::Veh
    }
    pub fn veh_alive(&self) -> bool {
        self.veh.as_ref().map_or(false, |v| !v.dead)
    }
    pub fn effective(&self) -> bool {
        self.alive && !matches!(self.state, UState::Routing | UState::Surrendered | UState::Destroyed)
    }
    /// Pulling back out of fire it could not stand, but still in hand.
    pub fn falling_back(&self) -> bool {
        self.state == UState::Routing && !self.broken
    }
    pub fn state_name(&self) -> &'static str {
        if self.falling_back() { "Falling back" } else { self.state.name() }
    }
    pub fn name(&self) -> String {
        match self.kind {
            Kind::Veh => format!("{} {}", short_veh(self.type_name), self.callsign),
            _ => format!("{} {}", self.type_name, self.callsign),
        }
    }
    pub fn has_at(&self) -> bool {
        self.at_range > 0.0
    }
    pub fn strength_frac(&self) -> f32 {
        if self.kind == Kind::Veh {
            return if self.veh_alive() { 1.0 } else { 0.0 };
        }
        self.active_count() as f32 / self.soldiers.len().max(1) as f32
    }
    pub fn moving_fast(&self) -> bool {
        self.moving && self.order.kind == OrderKind::Fast
    }
    pub fn obs_height(&self) -> f32 {
        match &self.veh {
            Some(v) => v.def.hgt,
            None => 1.5,
        }
    }
}

pub fn short_veh(n: &str) -> String {
    // "Panzer IV Ausf. H" -> "Pz IV", "T-34 Model 1943" -> "T-34"
    let n = n.replace("Panzer ", "Pz ").replace("Jagdpanzer 38(t) ", "");
    let parts: Vec<&str> = n.split(' ').collect();
    if parts[0] == "Pz" && parts.len() > 1 {
        return format!("Pz {}", parts[1]);
    }
    if parts[0].starts_with("Sd.Kfz.") {
        return "SdKfz 251".to_string();
    }
    if parts.len() > 1 && (parts[1] == "I" || parts[1] == "II" || parts[1] == "III") {
        return format!("{} {}", parts[0], parts[1]);
    }
    parts[0].to_string()
}

#[derive(Clone, Copy)]
pub enum FxK {
    Tracer { a: Vec2, b: Vec2, heavy: bool },
    Shot { a: Vec2, b: Vec2 },
    Muzzle { p: Vec2, ang: f32, size: f32 },
    Boom { p: Vec2, r: f32 },
    Spark { p: Vec2 },
    Flame { a: Vec2, b: Vec2 },
    Dust { p: Vec2 },
    Puff { p: Vec2, r: f32, dark: bool },
    Rocket { a: Vec2, b: Vec2 },
}
#[derive(Clone, Copy)]
pub struct Fx {
    pub k: FxK,
    pub age: f32,
    pub life: f32,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Snd {
    Rifle,
    Smg,
    Mg,
    Pistol,
    Cannon,
    Heavy,
    Boom,
    BigBoom,
    Ping,
    Flame,
    Rocket,
    Whistle,
    Thump,
}

#[derive(Clone, Copy)]
pub enum Decal {
    Crater(Vec2, f32),
    Scorch(Vec2, f32),
    Body(Vec2, Side, f32),
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ShellKind {
    Grenade,
    Mortar,
    Arty,
    Air,
}
pub struct Shell {
    pub p: Vec2,
    pub t: f32,
    pub he: He,
    pub side: Side,
    pub heavy: bool,
    pub ptab: bool,
    pub smoke: bool,
    pub kind: ShellKind,
    pub whistled: bool,
    pub src: Option<usize>,
}

pub struct SupportUse {
    pub def: &'static SupportDef,
    pub left: u8,
}

#[derive(Clone, Copy, Default)]
pub struct Stats {
    pub kia: u32,
    pub wia: u32,
    pub captured: u32,
    pub veh_lost: u32,
    pub guns_lost: u32,
    pub start_men: u32,
    pub start_veh: u32,
}

pub struct LogMsg {
    pub t: f32,
    pub text: String,
    /// which side's commander would know this (None = both)
    pub to: Option<Side>,
    pub good_for: Option<Side>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Phase {
    Deploy,
    Battle,
    Over,
}

pub struct BattleResult {
    pub winner: Option<Side>,
    pub reason: String,
    pub obj_val: [u32; 2],
    pub score: [f32; 2],
}

pub struct Objective {
    pub name: &'static str,
    pub p: Vec2,
    pub value: u32,
    pub owner: Option<Side>,
    pub contested: bool,
}

#[derive(Default, Clone, Copy)]
pub struct AiState {
    pub prep_done: bool,
    pub sup_cd: f32,
    pub next: f32,
}

pub struct World {
    pub scen: &'static Scenario,
    pub map: Map,
    pub units: Vec<Unit>,
    pub time: f32,
    pub limit: f32,
    pub objs: Vec<Objective>,
    pub seen: [Vec<bool>; 2],
    pub last_seen: [Vec<Option<(Vec2, f32)>>; 2],
    pub fx: Vec<Fx>,
    pub sounds: Vec<(Snd, Vec2)>,
    pub decals: Vec<Decal>,
    pub shells: Vec<Shell>,
    pub smoke: Vec<Smoke>,
    pub log: Vec<LogMsg>,
    pub stats: [Stats; 2],
    pub support: [Vec<SupportUse>; 2],
    pub player: Side,
    pub ai_on: [bool; 2],
    pub ai: [AiState; 2],
    pub pf: Pathfinder,
    pub rng: Rng,
    pub phase: Phase,
    pub result: Option<BattleResult>,
    pub spot_t: f32,
    pub obj_t: f32,
    pub hold_all: [f32; 2],
    pub path_q: VecDeque<usize>,
    pub start_str: [f32; 2],
    pub wind: Vec2,
    pub name_i: [usize; 2],
    pub veh_num: [u32; 2],
    /// casualties by cause: small arms, blast, flame, vehicle MG, cannon HE
    pub dbg: [u32; 8],
    pub cause: usize,
}

/// Fire suppresses by how close it comes, and the cone of fire spreads with
/// range: well past a weapon's effective range, fewer rounds pass close to any
/// one man. (A tripod MG keeps 87 % at 400 m, a bipod MG 64 %, a rifle 49 %.)
fn supp_falloff(w: &Weapon, r: f32) -> f32 {
    1.0 / (1.0 + (r / (w.eff * 1.5)).powi(2))
}

const TRAIL_STEP: f32 = 8.0;
const TRAIL_MAX: usize = 64;

/// Stress at which men come under fire, are pinned, and cower.
const STRESS: [f32; 4] = [0.0, 34.0, 60.0, 82.0];
/// Going to ground is instant, getting up is not: seconds a unit stays in each
/// of those states after the fire last called for it...
const STAY_DOWN: [f32; 4] = [0.0, 5.0, 6.0, 6.0];
/// ...and how far the stress must have eased below the threshold by then.
const CALM: f32 = 8.0;
/// Seconds men cower before they pull back to somewhere better: on open
/// ground, and in a trench. Under the heaviest fire the seconds count for more.
const FALL_BACK_OPEN: f32 = 8.0;
const FALL_BACK_DUG_IN: f32 = 38.0;
const HEAVY: f32 = 6.0;
/// A squad that has fallen back or rallied gets its breath back before the
/// computer sends it forward again.
const REORGANISE: f32 = 25.0;

/// Seconds for suppression in the open to fade to about a third.
const SUPP_FADE: f32 = 9.0;

const FIRE_STATES: [UState; 4] = [UState::Ready, UState::Suppressed, UState::Pinned, UState::Cowering];

fn fire_level(s: UState) -> usize {
    FIRE_STATES.iter().position(|&f| f == s).unwrap_or(0)
}

/// How hard the fire presses on a unit: 0 not at all, 1 under fire, 2 pinned,
/// 3 cowering. It rises at once but eases only after a pause, so men do not
/// bob up and down with every burst. `since` is when the fire last called for
/// the level the unit is at.
fn settle_level(cur: usize, stress: f32, t: f32, since: &mut f32) -> usize {
    let want = STRESS.iter().rposition(|&s| stress > s).unwrap_or(0);
    if want >= cur {
        *since = t;
        return want;
    }
    // the fire has slackened: once it has stayed that way a while, the men
    // come up as far as it now allows
    let eased = STRESS.iter().rposition(|&s| stress > s - CALM).unwrap_or(0).min(cur);
    if eased < cur && t - *since >= STAY_DOWN[cur] {
        *since = t;
        eased
    } else {
        cur
    }
}

fn terror(e: Exp) -> f32 {
    match e {
        Exp::Green => 9.0,
        Exp::Regular => 5.5,
        Exp::Veteran => 3.0,
        Exp::Elite => 1.5,
    }
}

impl World {
    pub fn new(si: usize, player: Side, seed: u32, ai_both: bool) -> World {
        let scen = &SCENARIOS[si];
        let map = scen.make_map();
        let n = map.w * map.h;
        let objs = scen.objs.iter().map(|o| Objective { name: o.0, p: vec2(o.1, o.2), value: o.3, owner: o.4, contested: false }).collect();
        let mut rng = Rng::new(seed);
        let wind = dir(rng.range(0.0, TAU)) * rng.range(0.3, 1.2);
        let mut w = World {
            scen,
            map,
            units: Vec::new(),
            time: 0.0,
            limit: scen.minutes * 60.0,
            objs,
            seen: [Vec::new(), Vec::new()],
            last_seen: [Vec::new(), Vec::new()],
            fx: Vec::new(),
            sounds: Vec::new(),
            decals: Vec::new(),
            shells: Vec::new(),
            smoke: Vec::new(),
            log: Vec::new(),
            stats: [Stats::default(); 2],
            support: [Vec::new(), Vec::new()],
            player,
            ai_on: [ai_both || player != Side::De, ai_both || player != Side::Su],
            ai: [AiState::default(); 2],
            pf: Pathfinder::new(n),
            rng,
            phase: Phase::Deploy,
            result: None,
            spot_t: 0.0,
            obj_t: 0.0,
            hold_all: [0.0; 2],
            path_q: VecDeque::new(),
            start_str: [0.0; 2],
            wind,
            name_i: [0; 2],
            veh_num: [0; 2],
            dbg: [0; 8],
            cause: 0,
        };
        for side in [Side::De, Side::Su] {
            let c = scen.zone_center(side);
            for f in scen.forces[side.idx()] {
                for _ in 0..f.2 {
                    w.spawn(side, f.0, f.1, c);
                }
            }
            for (sid, n) in scen.support[side.idx()] {
                w.support[side.idx()].push(SupportUse { def: support(sid), left: *n });
            }
        }
        for side in [Side::De, Side::Su] {
            crate::ai::deploy(&mut w, side);
        }
        for s in 0..2 {
            w.start_str[s] = w.strength(if s == 0 { Side::De } else { Side::Su });
        }
        for u in &w.units {
            let st = &mut w.stats[u.side.idx()];
            if u.kind == Kind::Veh {
                st.start_veh += 1;
            } else {
                st.start_men += u.soldiers.len() as u32;
            }
        }
        w
    }

    fn next_name(&mut self, side: Side) -> String {
        let list = names(side);
        let k = self.name_i[side.idx()];
        self.name_i[side.idx()] += 1;
        // stride through the list so a squad doesn't share surnames
        list[(k * 37 + self.scen.seed as usize) % list.len()].to_string()
    }

    fn push_unit(&mut self, u: Unit) -> usize {
        let id = self.units.len();
        self.units.push(u);
        for s in 0..2 {
            self.seen[s].push(false);
            self.last_seen[s].push(None);
        }
        id
    }

    pub fn spawn(&mut self, side: Side, id: &str, exp: Exp, pos: Vec2) -> usize {
        let mut soldiers = Vec::new();
        let mut team_def = None;
        let mut veh = None;
        let mut gunst = None;
        let mut mortar = None;
        let kind;
        let type_name: &'static str;
        let callsign;
        let mut lead = false;
        let mut sniper = false;
        if let Some(vd) = vehicle(id) {
            kind = Kind::Veh;
            type_name = vd.name;
            self.veh_num[side.idx()] += 1;
            let n = self.veh_num[side.idx()];
            callsign = match side {
                Side::De => format!("{}{}{}", 1 + (n - 1) / 4, (n - 1) % 4 + 1, ((self.scen.seed + n) % 3) + 1),
                Side::Su => format!("{}", 100 + ((self.scen.seed / 7 + n * 37) % 300)),
            };
            veh = Some(VehState {
                def: vd,
                gun: vd.gun.map(gun),
                mgw: weapon(if side == Side::De { "vmg_de" } else { "vmg_su" }),
                hull: 0.0,
                turret: 0.0,
                speed: 0.0,
                reload: 0.0,
                mg_cool: 0.0,
                mg_ammo: if vd.mg > 0 { 3000 } else { 0 },
                apr: vd.apr,
                her: vd.her,
                crew: vd.crew,
                immobile: false,
                gun_dmg: false,
                burning: 0.0,
                dead: false,
                brewed: false,
                shaken: 0.0,
                range_tgt: None,
                range_bonus: 0.0,
                stuck: 0.0, hit_from: None, detours: 0,
            });
        } else {
            let t = team(id).unwrap_or_else(|| panic!("team {id}"));
            team_def = Some(t);
            kind = t.kind;
            type_name = t.short;
            lead = t.lead;
            sniper = t.sniper;
            let mut men: Vec<(&'static str, &'static str)> = t.men.to_vec();
            if let Some(tg) = t.tgun {
                let tgd = towed(tg);
                for k in 0..tgd.crew {
                    let wpn = match (side, k) {
                        (Side::De, 0) => "p08",
                        (Side::Su, 0) => "tt33",
                        (Side::De, _) => "kar98k",
                        (Side::Su, _) => "mosin",
                    };
                    let role = match k {
                        0 => "Gun commander",
                        1 => "Gunner",
                        2 => "Loader",
                        _ => "Ammunition",
                    };
                    men.push((wpn, role));
                }
                gunst = Some(GunState { def: tgd, gun: gun(tgd.gun), angle: 0.0, reload: 0.0, apr: tgd.apr, her: tgd.her, dead: false, range_tgt: None, range_bonus: 0.0 });
            }
            if let Some(mid) = t.mortar {
                let md = mortar_def(mid);
                mortar = Some(MortarState { def: md, ammo: md.ammo, smoke: md.smoke, cool: 0.0, last_aim: Vec2::ZERO, adj: 0.0, smoke_left: 0 });
            }
            let at_n = t.at.map(|a| a.1).unwrap_or(0) as usize;
            for (k, (wid, role)) in men.iter().enumerate() {
                let w = weapon(wid);
                let name = self.next_name(side);
                // the leader carries the smoke grenades; AT items go to riflemen from the back of the squad
                let carries_at = at_n > 0 && k >= men.len().saturating_sub(at_n + 1) && k < men.len() - 0 && !matches!(w.class, WClass::Lmg | WClass::Hmg | WClass::Flame);
                soldiers.push(Soldier {
                    name,
                    role,
                    w,
                    ammo: w.ammo,
                    gren: t.gren,
                    smoke: if k == 0 { t.smoke } else { 0 },
                    at: if carries_at { t.at.map(|a| at_item(a.0)) } else { None },
                    at_n: if carries_at { 1 } else { 0 },
                    pos,
                    slot: pos,
                    facing: 0.0,
                    hp: Health::Ok,
                    cool: 0.0,
                    posture: Posture::Crouch,
                    kills: 0,
                });
            }
            callsign = soldiers.first().map(|s| s.name.clone()).unwrap_or_default();
        }
        let mut max_range: f32 = 0.0;
        let mut at_range: f32 = 0.0;
        for s in &soldiers {
            if !matches!(s.w.class, WClass::Atr | WClass::Rocket) {
                max_range = max_range.max(s.w.range.min(900.0));
            } else {
                at_range = at_range.max(s.w.range);
                max_range = max_range.max(s.w.range.min(400.0));
            }
            if let Some(a) = s.at {
                at_range = at_range.max(a.range);
            }
        }
        if let Some(g) = &gunst {
            if g.apr > 0 {
                at_range = at_range.max(1500.0);
            }
            max_range = max_range.max(1500.0);
        }
        if veh.is_some() {
            max_range = 1500.0;
            at_range = 1500.0;
        }
        let morale = exp.morale();
        let start_str = if kind == Kind::Veh { 1 } else { soldiers.len() as u32 };
        let id = self.units.len();
        let u = Unit {
            id,
            side,
            callsign,
            type_name,
            team: team_def,
            kind,
            exp,
            soldiers,
            pos,
            facing: 0.0,
            order: Order::none(),
            path: Vec::new(),
            path_i: 0,
            path_pending: false,
            state: UState::Ready,
            morale,
            base_morale: morale,
            supp: 0.0,
            fatigue: 0.0,
            tgt: None,
            tgt_veh: None,
            retarget: 0.0,
            area: None,
            area_t: 0.0,
            last_fired: -100.0,
            rout_t: 0.0,
            rout_leg_t: -100.0,
            broken: false,
            state_t: 0.0,
            ordeal: 0.0,
            fallback_next: 0.0,
            gone_to_ground: false,
            trail: Vec::new(),
            threats: Vec::new(),
            lead,
            sniper,
            max_range,
            at_range,
            veh,
            gun: gunst,
            mortar,
            settled: false,
            alive: true,
            kills: 0,
            ai: AiMem::default(),
            moving: false,
            speed_now: 0.0,
            start_str,
            face_to: None,
            captured: false,
        };
        self.push_unit(u)
    }

    pub fn msg(&mut self, text: String, to: Option<Side>, good_for: Option<Side>) {
        self.log.push(LogMsg { t: self.time, text, to, good_for });
    }

    // ================================================================ orders
    pub fn command(&mut self, i: usize, kind: OrderKind, at: Vec2, unit: Option<usize>) {
        if !self.units[i].alive {
            return;
        }
        let deploy = self.phase == Phase::Deploy;
        let u = &mut self.units[i];
        if matches!(u.state, UState::Routing | UState::Surrendered) {
            return;
        }
        if deploy {
            // during deployment movement means teleporting within the zone
            if kind.is_move() {
                return;
            }
        }
        match kind {
            OrderKind::Move | OrderKind::Fast | OrderKind::Sneak | OrderKind::Reverse => {
                let mut kind = kind;
                if u.kind != Kind::Veh && kind == OrderKind::Reverse {
                    kind = OrderKind::Move;
                }
                if u.kind == Kind::Veh && kind == OrderKind::Sneak {
                    kind = OrderKind::Move;
                }
                if u.kind == Kind::Gun && u.gun.as_ref().map_or(true, |g| g.def.mv <= 0.0) {
                    return;
                }
                u.order = Order { kind, at, unit: None };
                u.path.clear();
                u.path_i = 0;
                u.path_pending = true;
                u.area = None;
                u.face_to = None;
                u.gone_to_ground = false;
                if let Some(v) = &mut u.veh {
                    v.detours = 0;
                }
                self.path_q.push_back(i);
            }
            OrderKind::Fire => {
                u.order = Order { kind, at, unit };
                u.area = if unit.is_none() { Some(at) } else { None };
                u.area_t = 45.0;
                u.retarget = 0.0;
                if unit.is_some() {
                    if u.kind == Kind::Veh || u.kind == Kind::Gun {
                        u.tgt_veh = None;
                    }
                }
            }
            OrderKind::Smoke => {
                u.order = Order { kind, at, unit: None };
                if let Some(m) = &mut u.mortar {
                    m.smoke_left = 3;
                }
            }
            OrderKind::Defend | OrderKind::Ambush => {
                if !u.order.kind.is_move() || deploy {
                    u.path.clear();
                }
                u.order = Order { kind, at, unit: None };
                u.face_to = Some(at);
                u.settled = false;
                u.area = None;
            }
            OrderKind::None => {
                u.order = Order::none();
                u.path.clear();
                u.path_pending = false;
                u.area = None;
            }
        }
    }

    /// Deployment-phase relocation. Returns false if the spot isn't allowed.
    pub fn redeploy(&mut self, i: usize, p: Vec2) -> bool {
        let side = self.units[i].side;
        if !self.scen.in_zone(side, p) {
            return false;
        }
        let idx = self.map.idxc(p);
        let ok = if self.units[i].kind == Kind::Veh { self.map.veh_ok[idx] } else { self.map.t[idx].info().inf > 0.0 };
        if !ok {
            return false;
        }
        self.place_unit(i, p);
        true
    }

    pub fn place_unit(&mut self, i: usize, p: Vec2) {
        let enemy = self.scen.zone_center(self.units[i].side.other());
        let u = &mut self.units[i];
        u.pos = p;
        let f = ang_of(enemy - p);
        u.facing = f;
        u.ai.home = p;
        u.ai.last_pos = p;
        if let Some(v) = &mut u.veh {
            v.hull = f;
            v.turret = f;
        }
        if let Some(g) = &mut u.gun {
            g.angle = f;
        }
        for s in &mut u.soldiers {
            s.pos = p;
            s.slot = p;
            s.facing = f;
        }
        u.settled = false;
        self.settle(i, true);
    }

    pub fn begin_battle(&mut self) {
        self.phase = Phase::Battle;
        // nobody fires on the same tick: stagger first shots over a few seconds
        for u in &mut self.units {
            u.trail.clear();
            u.trail.push(u.pos);
            for s in &mut u.soldiers {
                s.cool = self.rng.range(0.5, 4.0);
            }
            if let Some(v) = &mut u.veh {
                v.reload = v.reload.max(self.rng.range(1.0, 4.0));
                v.mg_cool = self.rng.range(0.5, 3.0);
            }
            if let Some(g) = &mut u.gun {
                g.reload = g.reload.max(self.rng.range(1.0, 4.0));
            }
        }
        self.msg(format!("{} — {}. The battle has begun.", self.scen.name, self.scen.date), None, None);
    }

    // ================================================================ main tick
    pub fn step(&mut self) {
        if self.phase != Phase::Battle {
            return;
        }
        let dt = DT;
        self.time += dt;
        // paths
        let mut budget = 6;
        while budget > 0 {
            let Some(i) = self.path_q.pop_front() else { break };
            budget -= 1;
            self.compute_path(i);
        }
        let n = self.units.len();
        for i in 0..n {
            if !self.units[i].alive {
                if self.units[i].kind == Kind::Veh {
                    self.update_wreck(i, dt);
                }
                continue;
            }
            match self.units[i].kind {
                Kind::Veh => self.update_veh(i, dt),
                _ => self.update_inf(i, dt),
            }
        }
        self.update_shells(dt);
        // smoke
        let wind = self.wind;
        for s in &mut self.smoke {
            s.life -= dt;
            s.p += wind * dt * 0.6;
            s.r += dt * 0.15;
        }
        self.smoke.retain(|s| s.life > 0.0);
        for f in &mut self.fx {
            f.age += dt;
        }
        self.fx.retain(|f| f.age < f.life);
        self.spot_t -= dt;
        if self.spot_t <= 0.0 {
            self.spot_t = 0.5;
            self.spotting();
        }
        self.obj_t -= dt;
        if self.obj_t <= 0.0 {
            self.obj_t = 1.0;
            self.update_objectives();
            self.check_end();
        }
        for s in [Side::De, Side::Su] {
            if self.ai_on[s.idx()] {
                crate::ai::think(self, s);
            }
        }
        if self.log.len() > 400 {
            self.log.drain(0..100);
        }
        if self.fx.len() > 3000 {
            self.fx.drain(0..1000);
        }
    }

    fn compute_path(&mut self, i: usize) {
        let u = &self.units[i];
        if !u.alive || !u.path_pending {
            return;
        }
        let class = match u.kind {
            Kind::Veh => MoveClass::Veh,
            _ => {
                if u.order.kind == OrderKind::Sneak {
                    MoveClass::Sneak
                } else {
                    MoveClass::Inf
                }
            }
        };
        let from = u.pos;
        let (to, direct) = if u.state == UState::Routing {
            match self.rally_point(i) {
                Some(r) => r,
                None => {
                    let u = &mut self.units[i];
                    u.path_pending = false;
                    u.path.clear();
                    u.path_i = 0;
                    return;
                }
            }
        } else {
            (u.order.at, None)
        };
        let res = direct.or_else(|| {
            if class != MoveClass::Veh {
                return self.pf.find(&self.map, from, to, class);
            }
            // plan round friends standing nearby; if they close the
            // only way, plan as if they were not there
            let len = self.units[i].veh.as_ref().map_or(6.0, |v| v.def.len);
            let mut shut: Vec<usize> = Vec::new();
            for o in &self.units {
                let Some(ov) = o.veh.as_ref().filter(|v| o.id != i && !v.dead && !o.moving && !o.order.kind.is_move()) else { continue };
                if o.side != self.units[i].side || o.pos.distance(from) > 100.0 {
                    continue;
                }
                let r = (len + ov.def.len) * 0.45 + 1.0;
                let n = (r / TS).ceil() as i32;
                for dy in -n..=n {
                    for dx in -n..=n {
                        let q = o.pos + vec2(dx as f32, dy as f32) * TS;
                        let k = self.map.idxc(q);
                        if self.map.inside(q) && self.map.veh_ok[k] && self.map.center(k).distance(o.pos) < r {
                            self.map.veh_ok[k] = false;
                            shut.push(k);
                        }
                    }
                }
            }
            let round = self.pf.find(&self.map, from, to, class);
            for &k in &shut {
                self.map.veh_ok[k] = true;
            }
            if round.is_none() && !shut.is_empty() { self.pf.find(&self.map, from, to, class) } else { round }
        });
        let side = self.units[i].side;
        let name = self.units[i].name();
        let u = &mut self.units[i];
        u.path_pending = false;
        match res {
            Some(p) => {
                u.path = p;
                u.path_i = 0;
            }
            None => {
                u.path.clear();
                if u.order.kind.is_move() {
                    u.order = Order::none();
                }
                if !self.ai_on[side.idx()] {
                    self.msg(format!("{name}: no route to that position."), Some(side), None);
                }
            }
        }
    }

    /// Where a broken unit runs to. Men who break get away from the fire, back
    /// over ground they know, into cover, out of the shooters' sight and in
    /// among friends. They do not run at the enemy: when every way out leads
    /// there they stay down instead. Returns the destination and, when it lies
    /// back along the unit's own trail, that trail as the path.
    pub fn rally_point(&mut self, i: usize) -> Option<(Vec2, Option<Vec<Vec2>>)> {
        let t = self.time;
        let (pos, side, trail) = {
            let u = &self.units[i];
            (u.pos, u.side, u.trail.clone())
        };
        let si = side.idx();
        // where the fire came from, heaviest first
        let mut src: Vec<(Vec2, f32)> = self.units[i]
            .threats
            .iter()
            .map(|th| (th.p, th.w * 0.5f32.powf((t - th.t) / 15.0)))
            .filter(|s| s.1 > 0.5)
            .collect();
        let enemies: Vec<Vec2> = (0..self.units.len())
            .filter(|&j| {
                let e = &self.units[j];
                e.side != side && e.alive && !e.captured
            })
            .filter_map(|j| self.last_seen[si][j].filter(|ls| t - ls.1 < 60.0).map(|ls| ls.0))
            .collect();
        if src.is_empty() {
            src = enemies.iter().filter(|e| e.distance(pos) < 300.0).map(|e| (*e, 1.0)).collect();
        }
        src.sort_by(|a, b| b.1.total_cmp(&a.1));
        let to_home = (self.scen.zone_center(side) - pos).normalize_or_zero();
        let mut away = Vec2::ZERO;
        for (p, w) in &src {
            away += (pos - *p).normalize_or_zero() * *w / p.distance(pos).max(30.0);
        }
        let away = if away.length() > 1e-4 { away.normalize() } else { to_home };

        // candidates: back along our own trail, and a fan away from the fire
        let mut cands: Vec<(Vec2, Option<usize>)> = Vec::new();
        if let Some(&last) = trail.last() {
            let mut along = pos.distance(last);
            for k in (0..trail.len()).rev() {
                if k + 1 < trail.len() {
                    along += trail[k].distance(trail[k + 1]);
                }
                if along > 200.0 {
                    break;
                }
                let d = trail[k].distance(pos);
                if (25.0..=130.0).contains(&d) {
                    cands.push((trail[k], Some(k)));
                }
            }
        }
        let base = ang_of(away);
        for a in [-75.0f32, -50.0, -25.0, 0.0, 25.0, 50.0, 75.0] {
            for r in [30.0, 55.0, 85.0, 120.0] {
                let q = self.map.clamp_in(pos + dir(base + a * DEG) * r + self.rng.disc(10.0));
                cands.push((q, None));
            }
        }

        let mut best: Option<(Vec2, Option<usize>, f32)> = None;
        for (q, tk) in cands {
            let k = self.map.idxc(q);
            if self.map.t[k].info().inf <= 0.0 {
                continue;
            }
            let dq = q - pos;
            let dist = dq.length().max(1.0);
            let dn = dq / dist;
            // the nearest safe spot will do: broken men go to ground, they don't run to the rear edge
            let mut sc = 1.5 * dn.dot(away) + 0.4 * dn.dot(to_home) - 0.3 * dist / 120.0;
            if tk.is_some() {
                sc += 0.4 + 0.8 * dn.dot(away).max(0.0); // known ground, the more so leading away from the fire
            }
            sc += self.map.cover[k] + self.map.conceal[k] * 0.4;
            // out of the shooters' sight
            let looked = src.len().min(3);
            if looked > 0 {
                let hidden = src.iter().take(3).filter(|(p, _)| self.map.los(*p, 1.6, q, 1.0, &self.smoke).0 < 0.15).count();
                sc += 1.2 * hidden as f32 / looked as f32;
            }
            if self.crowded(i, q, 10.0) {
                sc -= 0.8;
            }
            // friends, and better still an officer
            let mut friends = 0.0f32;
            for o in &self.units {
                if o.side == side && o.id != i && o.effective() && o.pos.distance(q) < 40.0 {
                    friends = friends.max(if o.lead { 0.6 } else { 0.4 });
                }
            }
            sc += friends;
            // never towards the enemy, nor past him
            for e in enemies.iter().chain(src.iter().map(|s| &s.0)) {
                let before = e.distance(pos);
                let after = e.distance(q);
                if after < 60.0 && after < before {
                    sc -= 1.0 + 2.0 * (1.0 - after / 60.0);
                }
                let tt = ((*e - pos).dot(dq) / (dist * dist)).clamp(0.0, 1.0);
                if before > 30.0 && (pos + dq * tt).distance(*e) < 30.0 {
                    sc -= 1.0;
                }
            }
            let edge = q.x.min(q.y).min(self.map.wm - q.x).min(self.map.hm - q.y);
            if edge < 30.0 {
                sc -= 1.2 * (1.0 - edge / 30.0);
            }
            if best.map_or(true, |b| sc > b.2) {
                best = Some((q, tk, sc));
            }
        }
        let (q, tk, sc) = best?;
        if sc < -0.3 {
            return None; // nowhere to go: stay down
        }
        // back the way we came, step for step, if we are still on our trail
        let path = tk.filter(|_| trail.last().map_or(false, |l| l.distance(pos) < 12.0)).map(|k| trail[k..].iter().rev().copied().collect());
        Some((q, path))
    }

    /// Is another friendly squad at `p`, or on its way there?
    pub fn crowded(&self, i: usize, p: Vec2, r: f32) -> bool {
        let side = self.units[i].side;
        self.units.iter().any(|o| {
            o.id != i && o.side == side && o.alive && o.kind != Kind::Veh && o.state != UState::Surrendered && o.path.last().map_or(o.pos, |e| *e).distance(p) < r
        })
    }

    /// Is another vehicle at `p`, or on its way there?
    pub fn parked(&self, i: usize, p: Vec2, r: f32) -> bool {
        self.units.iter().any(|o| o.id != i && o.kind == Kind::Veh && o.path.last().map_or(o.pos, |e| *e).distance(p) < r)
    }

    /// Which way a halted squad looks: at what it is shooting at, else at the
    /// fire coming in, else where it was told to face, else the way it came.
    fn watch_dir(&self, i: usize) -> f32 {
        let u = &self.units[i];
        let ordered = u.face_to.map(|f| ang_of(f - u.pos)).unwrap_or(u.facing);
        if u.kind != Kind::Inf {
            return ordered;
        }
        let t = self.time;
        let si = u.side.idx();
        let fighting = !matches!(u.state, UState::Cowering | UState::Routing);
        if let Some(e) = u.tgt.filter(|&e| fighting && self.units[e].alive && self.seen[si][e]) {
            return ang_of(self.units[e].pos - u.pos);
        }
        let fire = u.threats.iter().map(|th| (th.p, th.w * 0.5f32.powf((t - th.t) / 15.0))).filter(|f| f.1 > 0.5).max_by(|a, b| a.1.total_cmp(&b.1));
        match fire {
            Some((p, _)) if p.distance(u.pos) > 1.0 => ang_of(p - u.pos),
            _ => ordered,
        }
    }

    // ================================================================ infantry
    fn lead_aura(&self, i: usize) -> bool {
        let u = &self.units[i];
        self.units.iter().any(|o| o.alive && o.lead && o.side == u.side && o.id != i && o.effective() && o.pos.distance(u.pos) < 60.0) || u.lead
    }

    fn update_inf(&mut self, i: usize, dt: f32) {
        let active = self.units[i].active_count();
        if active == 0 {
            self.eliminate(i);
            return;
        }
        let here = self.map.idxc(self.units[i].pos);
        let cover_here = self.map.cover[here];
        let aura = self.lead_aura(i);
        {
            let u = &mut self.units[i];
            let frac = active as f32 / u.soldiers.len() as f32;
            // Fear fades fastest when it is greatest, so fire that keeps coming
            // holds men down in proportion to its weight: a lone rifle squad
            // worries them, one machine gun pins them, several make them cower.
            let quick = 1.0 + cover_here + if aura { 0.5 } else { 0.0 };
            u.supp = (u.supp - (u.supp / SUPP_FADE + 0.5) * quick * dt).max(0.0);
            if u.supp < 25.0 {
                let cap = u.base_morale * (0.55 + 0.45 * frac);
                if u.morale < cap {
                    u.morale = (u.morale + (0.45 + if aura { 0.6 } else { 0.0 }) * dt).min(cap);
                }
            }
            let fat = if u.moving {
                match u.order.kind {
                    OrderKind::Fast => 3.5,
                    OrderKind::Sneak => 1.2,
                    _ => 0.3,
                }
            } else {
                -2.5
            };
            u.fatigue = (u.fatigue + fat * dt).clamp(0.0, 100.0);
            if u.area.is_some() {
                u.area_t -= dt;
                if u.area_t <= 0.0 {
                    u.area = None;
                    if u.order.kind == OrderKind::Fire {
                        u.order = Order::none();
                    }
                }
            }
        }
        self.update_state(i, cover_here);
        if self.units[i].state == UState::Surrendered {
            self.units[i].moving = false;
            return;
        }
        self.auto_cover(i, cover_here);
        self.move_inf(i, dt);
        self.soldiers_move(i, dt);
        match self.units[i].kind {
            Kind::Gun => self.gun_update(i, dt),
            Kind::Mortar => self.mortar_update(i, dt),
            _ => {}
        }
        self.inf_fire(i, dt);
        self.check_surrender(i);
    }

    fn update_state(&mut self, i: usize, cover_here: f32) {
        let t = self.time;
        let u = &mut self.units[i];
        if matches!(u.state, UState::Surrendered | UState::Destroyed) {
            return;
        }
        let stress = u.supp + (100.0 - u.morale) * 0.45;
        // Only shaken men break. Steady ones go to ground under any weight of
        // fire, and stay a squad.
        let breaks = u.morale < 12.0 || (stress > 100.0 && u.morale < 50.0);
        if u.state == UState::Routing {
            if !u.broken {
                if breaks {
                    u.broken = true;
                    u.rout_t = t;
                    u.rout_leg_t = t;
                    let n = u.name();
                    let side = u.side;
                    self.msg(format!("{n} is routing!"), Some(side), Some(side.other()));
                } else if (u.path.is_empty() && !u.path_pending) || t - u.rout_t > 60.0 {
                    // in cover, or with nowhere better to go: the squad is in hand again
                    u.path.clear();
                    u.path_i = 0;
                    u.state = FIRE_STATES[STRESS.iter().rposition(|&s| stress > s).unwrap_or(0)];
                    u.state_t = t;
                    u.ordeal = 0.0;
                    u.fallback_next = t + 10.0;
                    u.order = Order::none();
                    u.settled = false;
                    u.ai.hold_until = u.ai.hold_until.max(t + REORGANISE);
                }
                return;
            }
            if t - u.rout_t > 20.0 && stress < 42.0 && u.morale > 22.0 {
                u.state = UState::Ready;
                u.broken = false;
                u.state_t = t;
                u.morale += 8.0;
                u.order = Order::none();
                u.path.clear();
                u.settled = false;
                u.ai.hold_until = u.ai.hold_until.max(t + REORGANISE);
                let n = u.name();
                let side = u.side;
                self.msg(format!("{n} has rallied."), Some(side), Some(side));
            } else if u.path.is_empty() && !u.path_pending && t - u.rout_leg_t > 5.0 && u.supp > 45.0 {
                // gone to ground, but still being shot at: keep going
                u.rout_leg_t = t;
                u.path_pending = true;
                self.path_q.push_back(i);
            }
            return;
        }
        let cur = fire_level(u.state);
        let lvl = settle_level(cur, stress, t, &mut u.state_t);
        // how long, and under what weight of fire, the men have lain helpless
        u.ordeal = if lvl == 3 { u.ordeal + DT * (1.0 + (HEAVY - 1.0) * ((stress - 100.0) / 25.0).clamp(0.0, 1.0)) } else { 0.0 };
        // Nobody lies helpless under fire for ever. A squad that can do nothing
        // but hug the ground pulls back to the nearest cover out of the enemy's
        // sight: soon if it is caught in the open or the fire is overwhelming,
        // only after a long hammering if it is dug in. Gun crews stay with the piece.
        let patience = FALL_BACK_OPEN + (FALL_BACK_DUG_IN - FALL_BACK_OPEN) * (cover_here / 0.75).min(1.0);
        let falls_back = u.kind != Kind::Gun && u.ordeal > patience && t >= u.fallback_next;
        if falls_back && !breaks && self.rally_point(i).is_none() {
            // nowhere better to go: stay down, and think again in a while
            let u = &mut self.units[i];
            u.fallback_next = t + 10.0;
            u.state = FIRE_STATES[lvl];
            return;
        }
        let u = &mut self.units[i];
        if breaks || falls_back {
            self.run_for_it(i, breaks);
            return;
        }
        if lvl != 1 {
            u.gone_to_ground = lvl >= 2;
        }
        u.state = match lvl {
            0 if u.moving => UState::Moving,
            l => FIRE_STATES[l],
        };
    }

    /// The unit leaves where it is for the nearest safe ground: broken and in
    /// flight, or (`broken` false) falling back as a squad.
    fn run_for_it(&mut self, i: usize, broken: bool) {
        let t = self.time;
        let u = &mut self.units[i];
        u.state = UState::Routing;
        u.broken = broken;
        u.rout_t = t;
        u.rout_leg_t = t;
        u.ordeal = 0.0;
        u.gone_to_ground = false;
        u.order = Order { kind: OrderKind::Fast, at: u.pos, unit: None };
        u.path.clear();
        u.path_i = 0;
        u.path_pending = true;
        let n = u.name();
        let side = u.side;
        self.path_q.push_back(i);
        self.msg(if broken { format!("{n} is routing!") } else { format!("{n} is falling back.") }, Some(side), Some(side.other()));
    }

    fn check_surrender(&mut self, i: usize) {
        let u = &self.units[i];
        if !matches!(u.state, UState::Routing | UState::Cowering) || u.morale > 30.0 {
            return;
        }
        let side = u.side;
        let pos = u.pos;
        let close = self.units.iter().any(|e| e.side != side && e.effective() && e.kind == Kind::Inf && e.pos.distance(pos) < 28.0 && e.active_count() >= 2);
        if close && self.rng.chance(0.012) {
            let n = self.units[i].name();
            let cnt = self.units[i].active_count() as u32;
            let u = &mut self.units[i];
            u.state = UState::Surrendered;
            u.captured = true;
            u.order = Order::none();
            u.path.clear();
            self.stats[side.idx()].captured += cnt;
            self.msg(format!("{n} has surrendered ({cnt} men)."), None, Some(side.other()));
        }
    }

    fn auto_cover(&mut self, i: usize, cover_here: f32) {
        let t = self.time;
        let u = &self.units[i];
        if u.kind != Kind::Inf || u.moving || u.path_pending || t < u.ai.cover_next {
            return;
        }
        if !matches!(u.state, UState::Suppressed | UState::Pinned) || cover_here > 0.35 {
            return;
        }
        // player units only take cover on their own when idle
        let ai = self.ai_on[u.side.idx()];
        if !ai && u.order.kind != OrderKind::None {
            return;
        }
        if ai && matches!(u.order.kind, OrderKind::Defend | OrderKind::Ambush) && cover_here > 0.2 {
            return;
        }
        let pos = u.pos;
        let pinned = u.state == UState::Pinned;
        self.units[i].ai.cover_next = t + 6.0;
        let mut best: Option<(Vec2, f32)> = None;
        for _ in 0..24 {
            let p = pos + self.rng.disc(14.0);
            if !self.map.inside(p) {
                continue;
            }
            let k = self.map.idxc(p);
            if self.map.t[k].info().inf <= 0.0 {
                continue;
            }
            let sc = self.map.cover[k] + self.map.conceal[k] * 0.3 - p.distance(pos) * 0.01 - if self.crowded(i, p, 9.0) { 0.4 } else { 0.0 };
            if self.map.cover[k] >= (cover_here + 0.2).max(0.45) && best.map_or(true, |b| sc > b.1) {
                best = Some((self.map.center(k), sc));
            }
        }
        if let Some((p, _)) = best {
            let ord = if pinned { OrderKind::Sneak } else { OrderKind::Fast };
            let keep = self.units[i].order;
            self.command(i, ord, p, None);
            if matches!(keep.kind, OrderKind::Defend | OrderKind::Ambush) {
                self.units[i].face_to = Some(keep.at);
            }
        }
    }

    fn move_inf(&mut self, i: usize, dt: f32) {
        let u = &self.units[i];
        let routing = u.state == UState::Routing;
        let can = match u.state {
            UState::Routing => true,
            UState::Cowering => false,
            UState::Pinned => u.order.kind == OrderKind::Sneak,
            UState::Suppressed => !u.gone_to_ground || u.order.kind == OrderKind::Sneak,
            _ => true,
        };
        if !can || !(u.order.kind.is_move() || routing) || u.path_pending || u.path_i >= u.path.len() {
            let u = &mut self.units[i];
            if u.moving {
                u.moving = false;
                u.settled = false;
            }
            u.speed_now = 0.0;
            if !routing && u.order.kind.is_move() && !u.path_pending && u.path_i >= u.path.len() && !u.path.is_empty() {
                // arrived
                u.order = Order::none();
                u.path.clear();
                u.path_i = 0;
            }
            if routing && !u.path_pending && u.path_i >= u.path.len() && !u.path.is_empty() {
                u.path.clear();
                u.path_i = 0;
            }
            return;
        }
        let k = self.map.idxc(u.pos);
        let terr = self.map.t[k].info().inf.max(0.25);
        let wounded = u.soldiers.iter().any(|s| s.hp == Health::Wounded);
        let mut spd = if routing {
            3.0
        } else {
            match u.order.kind {
                OrderKind::Fast if u.fatigue < 75.0 => 3.4,
                OrderKind::Sneak => 0.55,
                _ => 1.45,
            }
        };
        match u.kind {
            Kind::Gun => {
                let g = u.gun.as_ref().unwrap();
                let crew = u.active_count() as f32 / g.def.crew as f32;
                spd = g.def.mv * crew.min(1.0);
            }
            Kind::Mortar => spd = spd.min(2.4),
            _ => {}
        }
        spd *= terr;
        if wounded {
            spd *= 0.8;
        }
        if u.state == UState::Suppressed {
            spd *= 0.85;
        }
        let u = &mut self.units[i];
        let mut step = spd * dt;
        u.speed_now = spd;
        u.moving = true;
        while step > 0.0 && u.path_i < u.path.len() {
            let tgt = u.path[u.path_i];
            let d = tgt - u.pos;
            let dl = d.length();
            if dl <= step {
                u.pos = tgt;
                step -= dl;
                u.path_i += 1;
            } else {
                u.pos += d / dl * step;
                u.facing = ang_of(d);
                step = 0.0;
            }
        }
        u.settled = false;
        // remember the ground we came over (not the flight itself)
        if !routing && u.trail.last().map_or(true, |l| l.distance(u.pos) >= TRAIL_STEP) {
            if u.trail.len() >= TRAIL_MAX {
                u.trail.remove(0);
            }
            u.trail.push(u.pos);
        }
    }

    /// Spread soldiers into the best cover around the unit position.
    pub fn settle(&mut self, i: usize, teleport: bool) {
        let face = self.watch_dir(i);
        let World { units, map, .. } = self;
        let u = &mut units[i];
        let n = u.soldiers.iter().filter(|s| s.active()).count();
        if n == 0 {
            return;
        }
        let fd = dir(face);
        let mut cands: Vec<(Vec2, f32)> = Vec::new();
        let rad: f32 = if u.kind == Kind::Gun || u.kind == Kind::Mortar { 4.0 } else { 9.0 };
        let r_t = (rad / TS).ceil() as i32;
        let c = map.idxc(u.pos);
        let (cx, cy) = ((c % map.w) as i32, (c / map.w) as i32);
        for dy in -r_t..=r_t {
            for dx in -r_t..=r_t {
                let (x, y) = (cx + dx, cy + dy);
                if x < 0 || y < 0 || x >= map.w as i32 || y >= map.h as i32 {
                    continue;
                }
                let k = y as usize * map.w + x as usize;
                if map.t[k].info().inf <= 0.0 {
                    continue;
                }
                let p = map.center(k);
                let d = p.distance(u.pos);
                if d > rad {
                    continue;
                }
                // prefer cover, the side facing the enemy, and staying close
                let fwd = (p - u.pos).dot(fd) / rad;
                let sc = map.cover[k] * 2.0 + map.conceal[k] * 0.6 - d * 0.05 + fwd * 0.25;
                cands.push((p, sc));
            }
        }
        cands.sort_by(|a, b| b.1.total_cmp(&a.1));
        let mut chosen: Vec<Vec2> = Vec::new();
        for (p, _) in &cands {
            if chosen.iter().all(|q| q.distance(*p) >= 1.9) {
                chosen.push(*p);
                if chosen.len() >= n {
                    break;
                }
            }
        }
        while chosen.len() < n {
            chosen.push(u.pos);
        }
        // assign: gun crews cluster behind the gun
        let mut k = 0;
        for s in u.soldiers.iter_mut() {
            if !s.active() {
                continue;
            }
            // each man takes the nearest place left, so nobody crosses the squad
            let near = (0..chosen.len()).min_by(|&a, &b| chosen[a].distance(s.pos).total_cmp(&chosen[b].distance(s.pos))).unwrap();
            let mut slot = chosen.swap_remove(near);
            if u.kind == Kind::Gun || u.kind == Kind::Mortar {
                let a = face + PI + (k as f32 - (n as f32 - 1.0) * 0.5) * 0.55;
                slot = u.pos + dir(a) * if u.kind == Kind::Gun { 2.6 } else { 1.6 };
            }
            s.slot = slot;
            if teleport {
                s.pos = slot;
            }
            k += 1;
        }
        u.settled = true;
    }

    fn soldiers_move(&mut self, i: usize, dt: f32) {
        if !self.units[i].moving && !self.units[i].settled {
            self.settle(i, false);
        }
        let face = self.watch_dir(i);
        let World { units, map, .. } = self;
        let u = &mut units[i];
        let moving = u.moving;
        let fd = dir(u.facing);
        let perp = vec2(-fd.y, fd.x);
        let base_speed = if moving { (u.speed_now * 1.3).max(1.0) } else { 1.6 };
        let pinned = matches!(u.state, UState::Pinned | UState::Cowering);
        // nobody walks upright through fire: men under fire move at a stoop
        let stooped = u.state == UState::Suppressed;
        let sneaking = u.order.kind == OrderKind::Sneak && moving;
        let mut k = 0;
        let pos = u.pos;
        for s in u.soldiers.iter_mut() {
            if !s.active() {
                continue;
            }
            if moving {
                let back = k as f32 * 1.9;
                let lat = if k == 0 { 0.0 } else if k % 2 == 0 { 1.3 } else { -1.3 };
                let mut slot = pos - fd * back + perp * lat;
                let si = map.idxc(slot);
                if map.t[si].info().inf <= 0.0 || !map.inside(slot) {
                    slot = pos;
                }
                s.slot = slot;
            }
            let mut d = s.slot - s.pos;
            let mut pace = base_speed;
            let ahead = -d.dot(fd);
            if moving && ahead > 0.5 {
                // The squad has turned about and this man is already in front:
                // he does not run back to his place in the file, he goes on
                // slowly until the others come up.
                let on = s.pos + fd * 1.5;
                if map.inside(on) && map.t[map.idxc(on)].info().inf > 0.0 {
                    d = fd * 1.5 + perp * d.dot(perp).clamp(-0.7, 0.7);
                    pace *= if ahead > 12.0 { 0.25 } else { 0.55 };
                }
            }
            let dl = d.length();
            if dl > 0.05 {
                let st = (pace * dt).min(dl);
                s.pos += d / dl * st;
                if dl > 0.3 {
                    s.facing = ang_of(d);
                }
            } else if !moving {
                s.facing = rot_toward(s.facing, face, 2.0 * dt);
            }
            s.posture = if pinned || sneaking {
                Posture::Prone
            } else if (moving || dl > 0.6) && !stooped {
                Posture::Stand
            } else {
                Posture::Crouch
            };
            k += 1;
        }
    }

    pub fn soldier_height(&self, s: &Soldier) -> f32 {
        let t = self.map.ter(s.pos);
        let h = s.posture.height();
        match t.dug_height() {
            Some(d) => h.min(d),
            None => h,
        }
    }

    fn eliminate(&mut self, i: usize) {
        let u = &mut self.units[i];
        if !u.alive {
            return;
        }
        u.alive = false;
        u.state = UState::Destroyed;
        u.moving = false;
        let side = u.side;
        let n = u.name();
        let was_gun = u.kind == Kind::Gun;
        if was_gun {
            self.stats[side.idx()].guns_lost += 1;
        }
        self.msg(format!("{n} has been wiped out."), None, Some(side.other()));
    }

    // ================================================================ targeting
    fn pick_targets(&mut self, i: usize) {
        let u = &self.units[i];
        let side = u.side;
        let si = side.idx();
        let pos = u.pos;
        let oh = u.obs_height();
        let is_veh = u.kind == Kind::Veh || (u.kind == Kind::Gun && u.gun.as_ref().map_or(false, |g| g.apr > 0));
        let my_arm = u.veh.as_ref().map(|v| v.def.arm.f).unwrap_or(0.0);
        let gun_pen = u.veh.as_ref().and_then(|v| v.gun).or(u.gun.as_ref().map(|g| g.gun));
        let forced = if u.order.kind == OrderKind::Fire { u.order.unit } else { None };
        let mut best_inf: Option<(usize, f32)> = None;
        let mut best_veh: Option<(usize, f32)> = None;
        for (j, e) in self.units.iter().enumerate() {
            if e.side == side || !e.alive || !self.seen[si][j] || e.state == UState::Surrendered {
                continue;
            }
            let d = e.pos.distance(pos);
            if e.kind == Kind::Veh {
                let Some(ev) = &e.veh else { continue };
                if ev.dead || d > u.at_range * 1.05 {
                    continue;
                }
                let threat = ev.gun.map(|g| (g.pen_at(d) / my_arm.max(20.0)).min(3.0)).unwrap_or(0.3) + 0.5;
                let can_kill = match gun_pen {
                    Some(g) => (g.pen_at(d) / ev.def.arm.s.max(5.0)).min(2.0),
                    None => 1.0,
                };
                let mut sc = threat * can_kill / (d + 60.0);
                if forced == Some(j) {
                    sc += 100.0;
                }
                if best_veh.map_or(true, |b| sc > b.1) {
                    best_veh = Some((j, sc));
                }
            } else {
                if d > u.max_range {
                    continue;
                }
                let mut sc = 1.0 / (d + 25.0);
                if e.kind == Kind::Gun && is_veh {
                    sc *= 4.0;
                }
                if e.has_at() && is_veh && d < 200.0 {
                    sc *= 2.5;
                }
                if self.time - e.last_fired < 3.0 {
                    sc *= 1.6;
                }
                if e.state == UState::Routing {
                    sc *= 0.4;
                }
                let (vis, _) = self.map.los(pos, oh, e.pos, 1.0, &self.smoke);
                if vis < 0.2 {
                    sc *= 0.15;
                }
                if forced == Some(j) {
                    sc += 100.0;
                }
                if best_inf.map_or(true, |b| sc > b.1) {
                    best_inf = Some((j, sc));
                }
            }
        }
        let u = &mut self.units[i];
        u.tgt = best_inf.map(|b| b.0);
        u.tgt_veh = best_veh.map(|b| b.0);
        // forced target lost from view: fire at its last known position
        if let Some(f) = forced {
            if u.tgt != Some(f) && u.tgt_veh != Some(f) {
                if let Some((p, _)) = self.last_seen[si][f] {
                    u.area = Some(p);
                    u.area_t = 15.0;
                }
                u.order = Order::none();
            }
        }
    }

    fn inf_fire(&mut self, i: usize, dt: f32) {
        let u = &mut self.units[i];
        if matches!(u.state, UState::Cowering | UState::Routing | UState::Surrendered) {
            return;
        }
        u.retarget -= dt;
        if u.retarget <= 0.0 {
            u.retarget = 0.8 + self.rng.next() * 0.6;
            self.pick_targets(i);
        }
        let u = &self.units[i];
        // order constraints
        let (tg, tv) = (u.tgt, u.tgt_veh);
        if self.hold_fire(i, tg, tv, 20.0) {
            return;
        }
        let u = &self.units[i];
        if u.order.kind == OrderKind::Sneak && u.moving && u.supp < 15.0 {
            return;
        }
        if u.order.kind == OrderKind::Smoke {
            self.do_smoke(i);
        }
        let n = self.units[i].soldiers.len();
        for si in 0..n {
            let s = &mut self.units[i].soldiers[si];
            if !s.active() {
                continue;
            }
            s.cool -= dt;
            if s.cool > 0.0 {
                continue;
            }
            self.soldier_act(i, si);
        }
    }

    fn do_smoke(&mut self, i: usize) {
        let at = self.units[i].order.at;
        let pos = self.units[i].pos;
        let side = self.units[i].side;
        if self.units[i].kind == Kind::Mortar {
            return; // handled by the mortar
        }
        let thrower = self.units[i].soldiers.iter().position(|s| s.active() && s.smoke > 0);
        if let Some(k) = thrower {
            let sp = self.units[i].soldiers[k].pos;
            let d = sp.distance(at);
            let tp = if d > 35.0 { sp + (at - sp) / d * 35.0 } else { at };
            self.units[i].soldiers[k].smoke -= 1;
            self.shells.push(Shell { p: tp + self.rng.disc(2.0), t: 1.3, he: He { r: 0.0, l: 0.0 }, side, heavy: false, ptab: false, smoke: true, kind: ShellKind::Grenade, whistled: true, src: Some(i) });
        } else {
            let n = self.units[i].name();
            self.msg(format!("{n} has no smoke."), Some(side), None);
        }
        let _ = pos;
        self.units[i].order = Order::none();
    }

    fn soldier_act(&mut self, i: usize, si: usize) {
        let (w, spos, at, at_n, gren) = {
            let s = &self.units[i].soldiers[si];
            (s.w, s.pos, s.at, s.at_n, s.gren)
        };
        let u = &self.units[i];
        let tgt = u.tgt;
        let tgt_veh = u.tgt_veh;
        let moving = u.moving;
        // crew-served weapons and guns: crews don't shoot rifles while serving the piece
        if (u.kind == Kind::Gun || u.kind == Kind::Mortar) && si < 3 && (u.tgt.is_some() || u.tgt_veh.is_some()) {
            let gun_ok = u.gun.as_ref().map_or(false, |g| !g.dead) || u.mortar.is_some();
            if gun_ok && tgt.map_or(true, |t| self.units[t].pos.distance(spos) > 60.0) {
                self.units[i].soldiers[si].cool = 1.0;
                return;
            }
        }
        // 1. anti-tank weapons
        if matches!(w.class, WClass::Atr | WClass::Rocket) {
            if let Some(v) = tgt_veh {
                if self.units[v].pos.distance(spos) <= w.range && self.soldier_ammo(i, si) > 0 {
                    self.fire_at_weapon(i, si, v);
                    return;
                }
            }
            if w.class == WClass::Rocket {
                self.units[i].soldiers[si].cool = 0.7;
                return;
            }
        }
        // 2. close-range AT items
        if let (Some(item), Some(v)) = (at, tgt_veh) {
            if at_n > 0 && self.units[v].pos.distance(spos) <= item.range && self.rng.chance(0.5) {
                self.throw_at_item(i, si, v);
                return;
            }
        }
        // 3. flamethrower
        if w.class == WClass::Flame {
            let t = tgt.or(tgt_veh);
            if let Some(t) = t {
                if self.units[t].pos.distance(spos) <= w.range + 4.0 && self.soldier_ammo(i, si) > 0 {
                    self.flame(i, si, t);
                    return;
                }
            }
            self.units[i].soldiers[si].cool = 0.6;
            return;
        }
        // MGs can't fire on the move (LMGs can, badly)
        if w.class == WClass::Hmg && moving {
            self.units[i].soldiers[si].cool = 0.5;
            return;
        }
        // 4. grenades
        if gren > 0 {
            if let Some(t) = tgt {
                if let Some(tp) = self.nearest_enemy_soldier(t, spos) {
                    let d = tp.distance(spos);
                    if d > 8.0 && d < 32.0 && self.rng.chance(0.3) {
                        self.throw_grenade(i, si, tp);
                        return;
                    }
                }
            }
        }
        // 5. small arms
        if self.soldier_ammo(i, si) <= 0 {
            self.units[i].soldiers[si].cool = 2.0;
            return;
        }
        if let Some(t) = tgt {
            self.shoot(i, si, t);
        } else if let Some(p) = self.units[i].area {
            self.area_shoot(i, si, p);
        } else {
            self.units[i].soldiers[si].cool = 0.4;
        }
    }

    fn soldier_ammo(&self, i: usize, si: usize) -> i32 {
        self.units[i].soldiers[si].ammo
    }

    fn nearest_enemy_soldier(&self, j: usize, from: Vec2) -> Option<Vec2> {
        self.units[j].soldiers.iter().filter(|s| s.active()).map(|s| s.pos).min_by(|a, b| a.distance(from).total_cmp(&b.distance(from)))
    }

    fn shooter_mods(&self, i: usize) -> f32 {
        let u = &self.units[i];
        let st = match u.state {
            UState::Suppressed => 0.7,
            UState::Pinned => 0.4,
            _ => 1.0,
        };
        u.exp.acc() * (1.0 - u.fatigue / 250.0) * st
    }

    fn shoot(&mut self, i: usize, si: usize, j: usize) {
        let (w, spos, sh, wounded) = {
            let s = &self.units[i].soldiers[si];
            (s.w, s.pos, self.soldier_height(s), s.hp == Health::Wounded)
        };
        let u = &self.units[i];
        let moving = u.moving;
        let fast = u.moving_fast();
        let mut mods = self.shooter_mods(i);
        if moving {
            mods *= match w.class {
                WClass::Smg | WClass::Assault | WClass::Pistol => 0.6,
                _ => 0.3,
            };
        }
        if wounded {
            mods *= 0.7;
        }
        let state = u.state;
        // pick a target soldier we can see
        let mut victim = None;
        let mut vis = 0.0;
        for _ in 0..2 {
            let act: Vec<usize> = self.units[j].soldiers.iter().enumerate().filter(|(_, s)| s.active()).map(|(k, _)| k).collect();
            if act.is_empty() {
                break;
            }
            let k = act[(self.rng.next() * act.len() as f32) as usize % act.len()];
            let ts = &self.units[j].soldiers[k];
            let th = self.soldier_height(ts).max(0.35);
            let (v, _) = self.map.los(spos, sh, ts.pos, th, &self.smoke);
            if v > 0.15 {
                victim = Some(k);
                vis = v;
                break;
            }
        }
        let Some(k) = victim else {
            // can't see anyone: suppress where they were
            let p = self.units[j].pos;
            self.area_shoot(i, si, p);
            return;
        };
        let tpos = self.units[j].soldiers[k].pos;
        let r = spos.distance(tpos);
        if r > w.range {
            self.units[i].soldiers[si].cool = 1.0;
            return;
        }
        let ti = self.map.idxc(tpos);
        let cover = self.map.cover[ti];
        let tpost = match self.units[j].soldiers[k].posture {
            Posture::Prone => 0.5,
            Posture::Crouch => 0.75,
            Posture::Stand => 1.0,
        };
        let tmov = if self.units[j].moving_fast() { 0.8 } else { 1.0 };
        let p = w.acc * SA_ACC / (1.0 + (r / w.eff).powi(2)) * mods * (1.0 - cover) * tpost * tmov * vis;
        let rounds = (w.burst as i32).min(self.units[i].soldiers[si].ammo).max(1);
        self.units[i].soldiers[si].ammo -= rounds;
        let mut hit_any = false;
        for b in 0..rounds {
            let pb = if b == 0 { p } else { p * BURST_F };
            if self.rng.chance(pb) {
                let vk = if b == 0 { k } else { self.near_soldier(j, tpos, 4.0).unwrap_or(k) };
                self.cause = 0;
                self.hit_soldier(j, vk, w.lethal, Some(i), Some(si));
                hit_any = true;
            }
        }
        let act = self.units[j].active_count().max(1) as f32;
        let near = if r < 60.0 { 1.3 } else { 1.0 };
        let sup = w.supp * rounds as f32 * (1.0 - cover * 0.4) * near * supp_falloff(w, r) / (1.0 + 0.12 * act);
        self.add_supp_from(j, sup, spos);
        // effects
        let heavy = matches!(w.class, WClass::Lmg | WClass::Hmg);
        let end = if hit_any { tpos } else { tpos + self.rng.disc(1.5 + r * 0.02) };
        if heavy || self.rng.chance(0.5) {
            self.fx.push(Fx { k: if heavy { FxK::Tracer { a: spos, b: end, heavy: w.class == WClass::Hmg } } else { FxK::Shot { a: spos, b: end } }, age: 0.0, life: if heavy { 0.35 } else { 0.12 } });
        }
        let ang = ang_of(tpos - spos);
        self.fx.push(Fx { k: FxK::Muzzle { p: spos, ang, size: if heavy { 1.2 } else { 0.8 } }, age: 0.0, life: 0.08 });
        let snd = match w.class {
            WClass::Lmg | WClass::Hmg => Snd::Mg,
            WClass::Smg | WClass::Assault => Snd::Smg,
            WClass::Pistol => Snd::Pistol,
            _ => Snd::Rifle,
        };
        self.sounds.push((snd, spos));
        let t = self.time;
        let rng_f = self.rng.range(0.8, 1.25);
        let u = &mut self.units[i];
        u.last_fired = t;
        let s = &mut u.soldiers[si];
        s.facing = ang;
        let mut cool = 60.0 / (w.rpm * ROF) * rng_f;
        cool *= match state {
            UState::Pinned => 3.0,
            UState::Suppressed => 1.4,
            _ => 1.0,
        };
        if fast {
            cool *= 2.0;
        }
        s.cool = cool;
    }

    fn near_soldier(&mut self, j: usize, p: Vec2, r: f32) -> Option<usize> {
        let c: Vec<usize> = self.units[j].soldiers.iter().enumerate().filter(|(_, s)| s.active() && s.pos.distance(p) < r).map(|(k, _)| k).collect();
        if c.is_empty() {
            None
        } else {
            Some(*self.rng.pick(&c))
        }
    }

    fn area_shoot(&mut self, i: usize, si: usize, p: Vec2) {
        let (w, spos) = {
            let s = &self.units[i].soldiers[si];
            (s.w, s.pos)
        };
        let r = spos.distance(p);
        if r > w.range || matches!(w.class, WClass::Atr | WClass::Rocket | WClass::Flame) {
            self.units[i].soldiers[si].cool = 1.0;
            return;
        }
        let rounds = (w.burst as i32).min(self.units[i].soldiers[si].ammo).max(1);
        self.units[i].soldiers[si].ammo -= rounds;
        let side = self.units[i].side;
        let mods = self.shooter_mods(i);
        let n = self.units.len();
        for j in 0..n {
            let e = &self.units[j];
            if e.side == side || !e.alive || e.kind == Kind::Veh {
                continue;
            }
            let d = e.pos.distance(p);
            if d < 12.0 {
                let sup = w.supp * rounds as f32 * 0.6 * (1.0 - d / 12.0) * supp_falloff(w, r);
                self.add_supp_from(j, sup, spos);
                if let Some(k) = self.near_soldier(j, p, 6.0) {
                    let ti = self.map.idxc(self.units[j].soldiers[k].pos);
                    let pc = w.acc * SA_ACC / (1.0 + (r / w.eff).powi(2)) * 0.25 * mods * (1.0 - self.map.cover[ti]) * rounds as f32;
                    if self.rng.chance(pc) {
                        self.cause = 0;
                        self.hit_soldier(j, k, w.lethal, Some(i), Some(si));
                    }
                }
            }
        }
        let end = p + self.rng.disc(5.0);
        let heavy = matches!(w.class, WClass::Lmg | WClass::Hmg);
        if heavy || self.rng.chance(0.5) {
            self.fx.push(Fx { k: if heavy { FxK::Tracer { a: spos, b: end, heavy: false } } else { FxK::Shot { a: spos, b: end } }, age: 0.0, life: 0.3 });
        }
        self.sounds.push((if heavy { Snd::Mg } else { Snd::Rifle }, spos));
        let t = self.time;
        let rf = self.rng.range(0.9, 1.3);
        let u = &mut self.units[i];
        u.last_fired = t;
        u.soldiers[si].facing = ang_of(p - spos);
        u.soldiers[si].cool = 60.0 / (w.rpm * ROF) * rf;
    }

    pub fn add_supp(&mut self, j: usize, amt: f32) {
        let u = &mut self.units[j];
        u.supp = (u.supp + amt * u.exp.supp()).min(120.0);
    }

    /// Is this unit holding its fire (an ambush, or a defender's fire discipline)?
    pub fn holding_fire(&self, i: usize) -> bool {
        let u = &self.units[i];
        u.order.kind == OrderKind::Ambush || (u.ai.open_at.is_some() && !u.ai.sprung)
    }

    /// Ranges at which a unit holding its fire opens up on infantry and on vehicles.
    fn open_ranges(&self, i: usize) -> (f32, f32) {
        let u = &self.units[i];
        if let Some(r) = u.ai.open_at.filter(|_| !u.ai.sprung) {
            return r;
        }
        match u.kind {
            Kind::Veh => (120.0, 350.0),
            Kind::Gun => (120.0, 300.0),
            _ => (60.0, u.at_range.min(150.0)),
        }
    }

    /// A unit holding its fire checks whether to open up. Returns true while it holds.
    fn hold_fire(&mut self, i: usize, tgt: Option<usize>, tgt_veh: Option<usize>, supp_limit: f32) -> bool {
        if !self.holding_fire(i) {
            return false;
        }
        let (ri, rv) = self.open_ranges(i);
        let pos = self.units[i].pos;
        let disciplined = self.units[i].ai.open_at.is_some() && self.units[i].order.kind != OrderKind::Ambush;
        // defenders let the attack come on: nobody gives his position away to
        // men still on their start line, unless they are right on top of him
        let close = |t: Option<usize>, r: f32| {
            t.map_or(false, |t| {
                let e = &self.units[t];
                let d = e.pos.distance(pos);
                d < r && (d < 60.0 || !disciplined || !self.scen.in_zone(e.side, e.pos))
            })
        };
        let in_range = close(tgt, ri) || close(tgt_veh, rv);
        if !in_range && self.units[i].supp < supp_limit {
            return true;
        }
        self.open_fire(i, true);
        false
    }

    /// Break fire discipline; neighbours holding their fire open up with it.
    fn open_fire(&mut self, i: usize, announce: bool) {
        let (pos, side) = (self.units[i].pos, self.units[i].side);
        let u = &mut self.units[i];
        u.ai.sprung = true;
        let ambush = u.order.kind == OrderKind::Ambush;
        if ambush {
            u.order = Order { kind: OrderKind::Defend, at: u.order.at, unit: None };
        }
        if announce {
            let n = self.units[i].name();
            self.msg(if ambush { format!("{n} springs its ambush!") } else { format!("{n} opens fire!") }, Some(side), None);
        }
        // the computer's disciplined line opens up together; a player's
        // ambushes stay his to spring
        let near: Vec<usize> = (0..self.units.len())
            .filter(|&j| {
                let o = &self.units[j];
                j != i && o.alive && o.side == side && o.pos.distance(pos) < 120.0 && o.ai.open_at.is_some() && !o.ai.sprung
            })
            .collect();
        for j in near {
            self.open_fire(j, false);
        }
    }

    /// Is the fight already on near `p` (a friendly unit there has opened fire)?
    pub fn fight_near(&self, side: Side, p: Vec2, r: f32) -> bool {
        self.units.iter().any(|u| u.side == side && u.alive && u.ai.sprung && u.kind != Kind::Mortar && u.pos.distance(p) < r)
    }

    /// Suppression that the men can place: they remember where it came from.
    pub fn add_supp_from(&mut self, j: usize, amt: f32, from: Vec2) {
        self.add_supp(j, amt);
        self.note_threat(j, amt, from);
    }

    fn note_threat(&mut self, j: usize, amt: f32, from: Vec2) {
        let t = self.time;
        let u = &mut self.units[j];
        if u.kind == Kind::Veh || amt <= 0.0 {
            return;
        }
        u.threats.retain(|th| t - th.t < 45.0);
        if let Some(th) = u.threats.iter_mut().find(|th| th.p.distance(from) < 15.0) {
            th.w = th.w * 0.5f32.powf((t - th.t) / 15.0) + amt;
            th.p = th.p.lerp(from, 0.3);
            th.t = t;
        } else {
            if u.threats.len() >= 8 {
                let k = (0..u.threats.len()).min_by(|&a, &b| u.threats[a].t.total_cmp(&u.threats[b].t)).unwrap();
                u.threats.swap_remove(k);
            }
            u.threats.push(Threat { p: from, w: amt, t });
        }
    }

    pub fn hit_soldier(&mut self, j: usize, k: usize, lethal: f32, shooter: Option<usize>, ssi: Option<usize>) {
        if !self.units[j].soldiers[k].active() {
            return;
        }
        let roll = self.rng.next();
        let r2 = self.rng.next();
        let side = self.units[j].side;
        let s = &mut self.units[j].soldiers[k];
        let was = s.hp;
        s.hp = if roll < lethal {
            Health::Dead
        } else if was == Health::Wounded || r2 < 0.45 {
            Health::Down
        } else {
            Health::Wounded
        };
        let pos = s.pos;
        let facing = s.facing;
        let hp = s.hp;
        match hp {
            Health::Wounded => {
                let u = &mut self.units[j];
                u.morale -= 3.0;
                u.supp += 8.0;
            }
            Health::Dead | Health::Down => {
                self.dbg[self.cause.min(7)] += 1;
                if hp == Health::Dead {
                    self.stats[side.idx()].kia += 1;
                } else {
                    self.stats[side.idx()].wia += 1;
                }
                self.decals.push(Decal::Body(pos, side, facing));
                let leader = k == 0;
                let u = &mut self.units[j];
                u.morale -= 8.0 + if leader { 10.0 } else { 0.0 };
                u.supp += 12.0;
                let upos = u.pos;
                for o in self.units.iter_mut() {
                    if o.side == side && o.alive && o.id != j && o.pos.distance(upos) < 40.0 {
                        o.morale -= 1.2;
                    }
                }
                if let Some(si) = shooter {
                    self.units[si].kills += 1;
                    if let Some(sk) = ssi {
                        if sk < self.units[si].soldiers.len() {
                            self.units[si].soldiers[sk].kills += 1;
                        }
                    }
                }
            }
            _ => {}
        }
    }

    fn throw_grenade(&mut self, i: usize, si: usize, tp: Vec2) {
        let side = self.units[i].side;
        let spos = self.units[i].soldiers[si].pos;
        let d = spos.distance(tp);
        let land = tp + self.rng.disc(2.0 + d * 0.08);
        self.shells.push(Shell { p: land, t: 1.2 + d * 0.02, he: GRENADE_HE, side, heavy: false, ptab: false, smoke: false, kind: ShellKind::Grenade, whistled: true, src: Some(i) });
        let s = &mut self.units[i].soldiers[si];
        s.gren -= 1;
        s.cool = 4.0;
        s.facing = ang_of(tp - spos);
        self.units[i].last_fired = self.time;
    }

    fn throw_at_item(&mut self, i: usize, si: usize, v: usize) {
        let (item, spos) = {
            let s = &self.units[i].soldiers[si];
            (s.at.unwrap(), s.pos)
        };
        let vpos = self.units[v].pos;
        let r = spos.distance(vpos);
        let tmov = if self.units[v].veh.as_ref().map_or(false, |x| x.speed > 1.0) { 0.75 } else { 1.0 };
        let p = item.acc * (1.0 - r / (item.range * 1.6)).max(0.1) * self.units[i].exp.acc() * tmov;
        {
            let s = &mut self.units[i].soldiers[si];
            s.at_n -= 1;
            s.cool = 5.0;
            s.facing = ang_of(vpos - spos);
        }
        self.units[i].last_fired = self.time;
        let hit = self.rng.chance(p);
        let end = if hit { vpos } else { vpos + self.rng.disc(4.0) };
        if item.id.starts_with("pf") {
            self.fx.push(Fx { k: FxK::Rocket { a: spos, b: end }, age: 0.0, life: 0.35 });
            self.fx.push(Fx { k: FxK::Puff { p: spos - dir(ang_of(vpos - spos)) * 3.0, r: 3.0, dark: false }, age: 0.0, life: 2.0 });
            self.sounds.push((Snd::Rocket, spos));
        }
        if hit {
            let name = item.name;
            self.hit_vehicle(v, item.pen, spos, item.deck, item.fire, false, false, Some(i), name);
            if !item.id.starts_with("pf") {
                self.fx.push(Fx { k: FxK::Boom { p: vpos, r: 3.0 }, age: 0.0, life: 0.6 });
                self.sounds.push((Snd::Boom, vpos));
            }
        } else {
            self.fx.push(Fx { k: FxK::Boom { p: end, r: 2.5 }, age: 0.0, life: 0.5 });
            self.sounds.push((Snd::Boom, end));
        }
    }

    fn fire_at_weapon(&mut self, i: usize, si: usize, v: usize) {
        let (w, spos, sh) = {
            let s = &self.units[i].soldiers[si];
            (s.w, s.pos, self.soldier_height(s))
        };
        let vpos = self.units[v].pos;
        let vh = self.units[v].veh.as_ref().map_or(2.0, |x| x.def.hgt) * 0.6;
        let (vis, _) = self.map.los(spos, sh.max(0.9), vpos, vh, &self.smoke);
        if vis < 0.2 {
            self.units[i].soldiers[si].cool = 0.8;
            return;
        }
        let r = spos.distance(vpos);
        let tmov = if self.units[v].veh.as_ref().map_or(false, |x| x.speed > 1.0) { 0.75 } else { 1.0 };
        let smov = if self.units[i].moving { 0.3 } else { 1.0 };
        let p = w.acc / (1.0 + (r / w.eff).powi(2)) * self.shooter_mods(i) * vis * tmov * smov;
        self.units[i].soldiers[si].ammo -= 1;
        let hit = self.rng.chance(p);
        let end = if hit { vpos } else { vpos + self.rng.disc(3.0 + r * 0.03) };
        if w.class == WClass::Rocket {
            self.fx.push(Fx { k: FxK::Rocket { a: spos, b: end }, age: 0.0, life: 0.4 });
            self.fx.push(Fx { k: FxK::Puff { p: spos - dir(ang_of(vpos - spos)) * 3.0, r: 3.0, dark: false }, age: 0.0, life: 2.0 });
            self.sounds.push((Snd::Rocket, spos));
        } else {
            self.fx.push(Fx { k: FxK::Tracer { a: spos, b: end, heavy: true }, age: 0.0, life: 0.2 });
            self.sounds.push((Snd::Rifle, spos));
        }
        if hit {
            self.hit_vehicle(v, w.pen_at(r), spos, false, false, false, false, Some(i), w.name);
        } else if w.class == WClass::Rocket {
            self.fx.push(Fx { k: FxK::Boom { p: end, r: 3.0 }, age: 0.0, life: 0.5 });
        }
        let rf = self.rng.range(0.9, 1.3);
        let u = &mut self.units[i];
        u.last_fired = self.time;
        u.soldiers[si].facing = ang_of(vpos - spos);
        u.soldiers[si].cool = 60.0 / w.rpm * rf;
    }

    fn flame(&mut self, i: usize, si: usize, t: usize) {
        let (w, spos) = {
            let s = &self.units[i].soldiers[si];
            (s.w, s.pos)
        };
        let tp = self.units[t].pos;
        self.units[i].soldiers[si].ammo -= 1;
        self.fx.push(Fx { k: FxK::Flame { a: spos, b: tp }, age: 0.0, life: 1.2 });
        self.sounds.push((Snd::Flame, spos));
        if self.units[t].kind == Kind::Veh {
            if self.rng.chance(0.35) {
                self.hit_vehicle(t, 30.0, spos, true, true, false, false, Some(i), w.name);
            } else {
                self.add_supp(t, 30.0);
            }
        } else {
            let n = self.units[t].soldiers.len();
            for k in 0..n {
                let s = &self.units[t].soldiers[k];
                if !s.active() || s.pos.distance(tp) > 7.0 {
                    continue;
                }
                let c = self.map.cover[self.map.idxc(s.pos)];
                if self.rng.chance(0.55 * (1.0 - c * 0.3)) {
                    self.cause = 2;
                    self.hit_soldier(t, k, 0.8, Some(i), Some(si));
                }
            }
            self.add_supp_from(t, 60.0, spos);
            self.units[t].morale -= 8.0;
            self.decals.push(Decal::Scorch(tp, 4.0));
        }
        let rf = self.rng.range(0.9, 1.2);
        let u = &mut self.units[i];
        u.last_fired = self.time;
        u.soldiers[si].facing = ang_of(tp - spos);
        u.soldiers[si].cool = 60.0 / w.rpm * rf;
    }

    // ================================================================ mortars & guns
    fn mortar_update(&mut self, i: usize, dt: f32) {
        let u = &self.units[i];
        if u.active_count() < 2 || matches!(u.state, UState::Pinned | UState::Cowering | UState::Routing) || u.moving {
            return;
        }
        let side = u.side;
        let pos = u.pos;
        let order = u.order;
        let area = u.area;
        let accm = u.exp.acc();
        let ms = u.mortar.as_ref().unwrap();
        let def = ms.def;
        let (m_smoke, m_smoke_left, m_last, m_adj, m_ammo) = (ms.smoke, ms.smoke_left, ms.last_aim, ms.adj, ms.ammo);
        let mut cool = ms.cool - dt;
        if cool > 0.0 {
            self.units[i].mortar.as_mut().unwrap().cool = cool;
            return;
        }
        // an ambush, or a defender's mortar that only fires into a fight already begun
        let holding = self.holding_fire(i) || self.units[i].ai.open_at.is_some();
        let smoke_mode = order.kind == OrderKind::Smoke && m_smoke > 0 && m_smoke_left > 0;
        let aim: Option<Vec2> = if smoke_mode {
            Some(order.at)
        } else if order.kind == OrderKind::Fire {
            match order.unit {
                Some(t) if self.seen[side.idx()][t] => Some(self.units[t].pos),
                _ => area,
            }
        } else {
            // auto: closest visible enemy infantry or gun in range
            let mut best: Option<(Vec2, f32)> = None;
            for (j, e) in self.units.iter().enumerate() {
                if e.side == side || !e.alive || !self.seen[side.idx()][j] || e.state == UState::Surrendered {
                    continue;
                }
                let d = e.pos.distance(pos);
                if d < def.min || d > def.range {
                    continue;
                }
                if holding && !self.fight_near(side, e.pos, 150.0) {
                    continue;
                }
                let mut sc = 1.0 / (d + 100.0);
                if e.kind == Kind::Veh {
                    if e.veh.as_ref().map_or(true, |v| !v.def.open) {
                        continue;
                    }
                    sc *= 0.5;
                }
                if e.kind == Kind::Gun || e.kind == Kind::Mortar {
                    sc *= 2.0;
                }
                if self.map.t[self.map.idxc(e.pos)].is_building() {
                    sc *= 0.7;
                }
                if best.map_or(true, |b| sc > b.1) {
                    best = Some((e.pos, sc));
                }
            }
            best.map(|b| b.0)
        };
        let Some(aim) = aim else {
            self.units[i].mortar.as_mut().unwrap().cool = 0.5;
            return;
        };
        let d = aim.distance(pos);
        if d < def.min || d > def.range || (m_ammo <= 0 && !smoke_mode) {
            self.units[i].mortar.as_mut().unwrap().cool = 1.0;
            if order.kind == OrderKind::Smoke {
                self.units[i].order = Order::none();
            }
            return;
        }
        let same = m_last.distance(aim) < 20.0;
        let adj = if same { (m_adj + 1.0).min(4.0) } else { 0.0 };
        let scatter = (6.0 + d * 0.025) * (1.0 - adj * 0.15) / accm;
        let land = aim + self.rng.disc(scatter);
        let flight = def.flight * 0.5 + d / 180.0;
        self.shells.push(Shell { p: land, t: flight, he: def.he, side, heavy: false, ptab: false, smoke: smoke_mode, kind: ShellKind::Mortar, whistled: false, src: Some(i) });
        self.sounds.push((Snd::Thump, pos));
        self.fx.push(Fx { k: FxK::Puff { p: pos, r: 1.5, dark: false }, age: 0.0, life: 1.0 });
        cool = 60.0 / def.rpm * self.rng.range(0.9, 1.2);
        let t = self.time;
        let u = &mut self.units[i];
        u.last_fired = t;
        let ms = u.mortar.as_mut().unwrap();
        ms.cool = cool;
        ms.last_aim = aim;
        ms.adj = adj;
        if smoke_mode {
            ms.smoke -= 1;
            ms.smoke_left -= 1;
            if ms.smoke_left == 0 || ms.smoke == 0 {
                u.order = Order::none();
            }
        } else {
            ms.ammo -= 1;
        }
    }

    fn gun_update(&mut self, i: usize, dt: f32) {
        let u = &self.units[i];
        let crew = u.active_count();
        let Some(g) = u.gun.as_ref() else { return };
        if g.dead || crew < 2 || matches!(u.state, UState::Cowering | UState::Routing) || u.moving {
            return;
        }
        let (tg, tv) = (u.tgt, u.tgt_veh);
        if self.hold_fire(i, tg, tv, 20.0) {
            return;
        }
        let u = &self.units[i];
        let Some(g) = u.gun.as_ref() else { return };
        let pos = u.pos;
        let gun = g.gun;
        let heavy_mount = g.def.id == "flak36";
        let pinned = u.state == UState::Pinned;
        // target: vehicles first if we have AP, then infantry/guns with HE
        let tgt = if g.apr > 0 && u.tgt_veh.is_some() {
            u.tgt_veh
        } else if g.her > 0 {
            u.tgt
        } else {
            None
        };
        let area = if tgt.is_none() && u.order.kind == OrderKind::Fire { u.area } else { None };
        let aim_p = tgt.map(|t| self.units[t].pos).or(area);
        let rate = (if heavy_mount { 25.0 } else { 14.0 }) * DEG * (crew as f32 / g.def.crew as f32).min(1.0);
        let reload_mul = if crew < 3 { 1.8 } else { 1.0 } * if pinned { 2.0 } else { 1.0 };
        let gm = self.units[i].gun.as_mut().unwrap();
        gm.reload -= dt / reload_mul;
        let Some(ap) = aim_p else { return };
        let want = ang_of(ap - pos);
        gm.angle = rot_toward(gm.angle, want, rate * dt);
        let aligned = ang_diff(gm.angle, want).abs() < 2.0 * DEG;
        if gm.reload > 0.0 || !aligned {
            return;
        }
        let fired = match tgt {
            Some(t) => self.cannon_fire(i, gun, pos, 1.2, t, false),
            None => self.cannon_area(i, gun, pos, ap),
        };
        if fired {
            let he_mul = if tgt.map_or(true, |t| !self.units[t].veh_alive()) { 2.2 } else { 1.0 };
            let rl = gun.reload * he_mul * self.rng.range(0.9, 1.15);
            let u = &mut self.units[i];
            u.gun.as_mut().unwrap().reload = rl;
            u.last_fired = self.time;
            u.facing = want;
        }
    }

    fn ammo(&mut self, i: usize) -> (&mut i32, &mut i32) {
        let u = &mut self.units[i];
        if let Some(v) = &mut u.veh {
            (&mut v.apr, &mut v.her)
        } else {
            let g = u.gun.as_mut().unwrap();
            (&mut g.apr, &mut g.her)
        }
    }

    /// Fire a cannon at unit j. Returns true if a round was fired.
    fn cannon_fire(&mut self, i: usize, g: &'static Gun, from: Vec2, h: f32, j: usize, moving: bool) -> bool {
        let tpos = self.units[j].pos;
        let r = from.distance(tpos);
        let accm = self.units[i].exp.acc();
        let ang = ang_of(tpos - from);
        let tgt_is_veh = self.units[j].veh_alive();
        if tgt_is_veh {
            let (apr, _) = self.ammo(i);
            if *apr <= 0 {
                return false;
            }
            let tv = self.units[j].veh.as_ref().unwrap();
            let th = tv.def.hgt * 0.6;
            let tlen = tv.def.len;
            let tmov = if tv.speed > 1.0 { 0.75 } else { 1.0 };
            let (vis, _) = self.map.los(from, h, tpos, th, &self.smoke);
            if vis < 0.2 {
                return false;
            }
            let (rt, rb) = match (&self.units[i].veh, &self.units[i].gun) {
                (Some(v), _) => (v.range_tgt, v.range_bonus),
                (_, Some(gs)) => (gs.range_tgt, gs.range_bonus),
                _ => (None, 0.0),
            };
            let bonus = if rt == Some(j) { rb } else { 0.0 };
            let size = (tlen / 7.0).clamp(0.65, 1.25);
            let p = (0.9 / (1.0 + (r / g.eff).powi(2)) + bonus) * accm * if moving { 0.25 } else { 1.0 } * tmov * vis * size;
            {
                let (apr, _) = self.ammo(i);
                *apr -= 1;
            }
            let hit = self.rng.chance(p.min(0.97));
            let end = if hit { tpos } else { tpos + self.rng.disc(3.0 + r * 0.015) };
            self.gun_fx(from, end, ang, g);
            if hit {
                let src = g.name;
                self.hit_vehicle(j, g.pen_at(r), from, false, false, g.heavy, false, Some(i), src);
            } else {
                self.fx.push(Fx { k: FxK::Dust { p: end }, age: 0.0, life: 1.2 });
            }
            let nb = if rt == Some(j) { (rb + 0.12).min(0.36) } else { 0.0 };
            let uu = &mut self.units[i];
            match (&mut uu.veh, &mut uu.gun) {
                (Some(v), _) => {
                    v.range_tgt = Some(j);
                    v.range_bonus = nb;
                }
                (_, Some(gs)) => {
                    gs.range_tgt = Some(j);
                    gs.range_bonus = nb;
                }
                _ => {}
            }
            true
        } else {
            // HE at infantry / guns
            let (_, her) = self.ammo(i);
            if *her <= 0 || r < 25.0 {
                return false;
            }
            let aimp = self.units[j].soldiers.iter().filter(|s| s.active()).map(|s| s.pos).next().unwrap_or(tpos);
            let (vis, _) = self.map.los(from, h, aimp, 1.0, &self.smoke);
            if vis < 0.15 && r > 40.0 {
                return false;
            }
            {
                let (_, her) = self.ammo(i);
                *her -= 1;
            }
            let scatter = 3.0 + r * 0.03 * (1.6 - accm.min(1.25));
            let impact = aimp + self.rng.disc(scatter);
            self.gun_fx(from, impact, ang, g);
            let side = self.units[i].side;
            self.cause = 4;
            self.explode(impact, g.he, Some(side), g.heavy, false, Some(i));
            // direct hit on a gun
            if self.units[j].kind == Kind::Gun && impact.distance(tpos) < 2.5 && self.rng.chance(0.5) {
                self.gun_destroyed(j, Some(i));
            }
            true
        }
    }

    fn cannon_area(&mut self, i: usize, g: &'static Gun, from: Vec2, p: Vec2) -> bool {
        let (_, her) = self.ammo(i);
        if *her <= 0 {
            return false;
        }
        *her -= 1;
        let r = from.distance(p);
        let impact = p + self.rng.disc(3.0 + r * 0.03);
        let ang = ang_of(p - from);
        self.gun_fx(from, impact, ang, g);
        let side = self.units[i].side;
        self.cause = 4;
        self.explode(impact, g.he, Some(side), g.heavy, false, Some(i));
        true
    }

    fn gun_fx(&mut self, from: Vec2, to: Vec2, ang: f32, g: &Gun) {
        self.fx.push(Fx { k: FxK::Muzzle { p: from + dir(ang) * 3.0, ang, size: 3.0 + g.he.r * 0.2 }, age: 0.0, life: 0.15 });
        self.fx.push(Fx { k: FxK::Puff { p: from + dir(ang) * 4.0, r: 3.0 + g.he.r * 0.15, dark: false }, age: 0.0, life: 1.8 });
        self.fx.push(Fx { k: FxK::Tracer { a: from + dir(ang) * 3.0, b: to, heavy: true }, age: 0.0, life: 0.18 });
        self.sounds.push((if g.heavy || g.he.r >= 12.0 { Snd::Heavy } else { Snd::Cannon }, from));
    }

    fn gun_destroyed(&mut self, j: usize, by: Option<usize>) {
        let Some(g) = self.units[j].gun.as_mut() else { return };
        if g.dead {
            return;
        }
        g.dead = true;
        let side = self.units[j].side;
        let n = self.units[j].name();
        self.stats[side.idx()].guns_lost += 1;
        if let Some(b) = by {
            self.units[b].kills += 1;
        }
        self.msg(format!("{n}: the gun has been knocked out."), None, Some(side.other()));
        self.add_supp(j, 50.0);
        self.units[j].morale -= 20.0;
        self.units[j].kind = Kind::Inf; // crew fights on as infantry
        self.units[j].max_range = 800.0;
        self.units[j].at_range = 0.0;
    }

    // ================================================================ vehicles
    fn update_wreck(&mut self, i: usize, dt: f32) {
        let Some(v) = self.units[i].veh.as_mut() else { return };
        if v.burning > 0.0 {
            v.burning -= dt;
            let p = self.units[i].pos;
            if self.rng.chance(dt * 3.0) {
                let off = self.rng.disc(1.5);
                self.fx.push(Fx { k: FxK::Puff { p: p + off, r: 2.5, dark: true }, age: 0.0, life: 6.0 });
            }
        }
    }

    fn update_veh(&mut self, i: usize, dt: f32) {
        // morale
        {
            let u = &mut self.units[i];
            u.supp = (u.supp - 7.0 * dt).max(0.0);
            if u.supp < 20.0 && u.morale < u.base_morale {
                u.morale += 0.4 * dt;
            }
            let v = u.veh.as_mut().unwrap();
            v.shaken = (v.shaken - dt).max(0.0);
            if u.area.is_some() {
                u.area_t -= dt;
                if u.area_t <= 0.0 {
                    u.area = None;
                    if u.order.kind == OrderKind::Fire {
                        u.order = Order::none();
                    }
                }
            }
            let stress = u.supp + (100.0 - u.morale) * 0.45;
            u.state = if stress > 82.0 {
                UState::Cowering
            } else if stress > 60.0 {
                UState::Pinned
            } else if stress > 34.0 {
                UState::Suppressed
            } else if u.moving {
                UState::Moving
            } else {
                UState::Ready
            };
            let v = u.veh.as_ref().unwrap();
            // crews abandon hopeless vehicles
            if (v.immobile && v.gun_dmg) || u.morale < 8.0 || v.crew == 0 {
                self.vehicle_lost(i, false, None, "abandoned");
                return;
            }
        }
        self.veh_move(i, dt);
        // targeting
        {
            let u = &mut self.units[i];
            u.retarget -= dt;
            if u.retarget <= 0.0 {
                u.retarget = 0.7 + self.rng.next() * 0.5;
                self.pick_targets(i);
            }
        }
        let u = &self.units[i];
        let v = u.veh.as_ref().unwrap();
        let pos = u.pos;
        let casemate = v.def.tt <= 0.0;
        let main_tgt = if v.apr > 0 && u.tgt_veh.is_some() { u.tgt_veh } else if v.her > 0 { u.tgt.or(u.tgt_veh) } else { u.tgt_veh };
        let (tg, tv) = (u.tgt, u.tgt_veh);
        if self.hold_fire(i, tg, tv, 15.0) {
            return;
        }
        let u = &self.units[i];
        let v = u.veh.as_ref().unwrap();
        let aim_p = main_tgt.map(|t| self.units[t].pos).or(if u.order.kind == OrderKind::Fire { u.area } else { None });
        let moving = v.speed.abs() > 0.4;
        let crew_ok = v.crew as f32 / v.def.crew as f32;
        let tt = v.def.tt * DEG * crew_ok.max(0.4);
        let turn = v.def.turn * DEG;
        let shaken = v.shaken > 0.0 || u.state == UState::Cowering;
        let gun = v.gun;
        let gun_dmg = v.gun_dmg;
        let mg_tgt = u.tgt;
        let mut aligned = false;
        let mut want = 0.0;
        {
            let pathing = !u.path.is_empty() && u.path_i < u.path.len();
            let u = &mut self.units[i];
            let v = u.veh.as_mut().unwrap();
            if let Some(ap) = aim_p {
                want = ang_of(ap - pos);
                if casemate {
                    if !pathing && !v.immobile {
                        v.hull = rot_toward(v.hull, want, turn * dt);
                    }
                    v.turret = v.hull;
                    aligned = ang_diff(v.hull, want).abs() < 9.0 * DEG;
                } else {
                    v.turret = rot_toward(v.turret, want, tt * dt);
                    aligned = ang_diff(v.turret, want).abs() < 2.0 * DEG;
                }
            } else {
                v.turret = rot_toward(v.turret, v.hull, tt * dt * 0.5);
            }
            let loader = if v.crew + 1 < v.def.crew { 1.6 } else { 1.0 };
            v.reload -= dt / loader;
        }
        // main gun
        if let (Some(g), Some(_)) = (gun, aim_p) {
            let v = self.units[i].veh.as_ref().unwrap();
            if !gun_dmg && !shaken && aligned && v.reload <= 0.0 {
                let fired = match main_tgt {
                    Some(t) => self.cannon_fire(i, g, pos, self.units[i].veh.as_ref().unwrap().def.hgt * 0.85, t, moving),
                    None => self.cannon_area(i, g, pos, aim_p.unwrap()),
                };
                if fired {
                    // fire discipline: HE at infantry is slower than duelling armour
                    let he_mul = if main_tgt.map_or(true, |t| !self.units[t].veh_alive()) { 2.5 } else { 1.0 };
                    let rl = g.reload * he_mul * self.rng.range(0.9, 1.15) * if self.units[i].state == UState::Pinned { 1.6 } else { 1.0 };
                    let u = &mut self.units[i];
                    u.veh.as_mut().unwrap().reload = rl;
                    u.last_fired = self.time;
                } else {
                    self.units[i].veh.as_mut().unwrap().reload = 0.4;
                }
            }
        }
        let _ = want;
        // machine gun
        let v = self.units[i].veh.as_mut().unwrap();
        v.mg_cool -= dt;
        if v.def.mg > 0 && v.mg_ammo > 0 && v.mg_cool <= 0.0 && !shaken {
            if let Some(t) = mg_tgt {
                let mgw = v.mgw;
                let h = v.def.hgt * 0.8;
                let tp = self.units[t].pos;
                if tp.distance(pos) < mgw.range {
                    self.vehicle_mg(i, t, mgw, h);
                }
            } else if let Some(a) = self.units[i].area {
                let _ = a;
            }
        }
    }

    fn vehicle_mg(&mut self, i: usize, j: usize, w: &'static Weapon, h: f32) {
        let from = self.units[i].pos;
        let act: Vec<usize> = self.units[j].soldiers.iter().enumerate().filter(|(_, s)| s.active()).map(|(k, _)| k).collect();
        if act.is_empty() {
            return;
        }
        let k = *self.rng.pick(&act);
        let tpos = self.units[j].soldiers[k].pos;
        let th = self.soldier_height(&self.units[j].soldiers[k]).max(0.35);
        let (vis, _) = self.map.los(from, h, tpos, th, &self.smoke);
        let v = self.units[i].veh.as_mut().unwrap();
        if vis < 0.15 {
            v.mg_cool = 0.6;
            return;
        }
        let moving = v.speed.abs() > 0.5;
        let rounds = w.burst as i32;
        v.mg_ammo -= rounds;
        v.mg_cool = 60.0 / (w.rpm * ROF) * self.rng.range(0.8, 1.2) * v.def.mg.max(1) as f32 / if v.def.mg >= 2 { 2.0 } else { 1.0 };
        let r = from.distance(tpos);
        let cover = self.map.cover[self.map.idxc(tpos)];
        let tpost = match self.units[j].soldiers[k].posture {
            Posture::Prone => 0.5,
            Posture::Crouch => 0.75,
            Posture::Stand => 1.0,
        };
        let p = w.acc / (1.0 + (r / w.eff).powi(2)) * self.units[i].exp.acc() * if moving { 0.4 } else { 1.0 } * (1.0 - cover) * tpost * vis * 0.4 * SA_ACC;
        for b in 0..rounds {
            if self.rng.chance(if b == 0 { p } else { p * BURST_F }) {
                let vk = self.near_soldier(j, tpos, 4.0).unwrap_or(k);
                self.cause = 3;
                self.hit_soldier(j, vk, w.lethal, Some(i), None);
            }
        }
        let act = self.units[j].active_count().max(1) as f32;
        self.add_supp_from(j, w.supp * rounds as f32 * (1.0 - cover * 0.4) * supp_falloff(w, r) / (1.0 + 0.12 * act), from);
        let end = tpos + self.rng.disc(1.0 + r * 0.01);
        self.fx.push(Fx { k: FxK::Tracer { a: from, b: end, heavy: false }, age: 0.0, life: 0.3 });
        self.sounds.push((Snd::Mg, from));
        self.units[i].last_fired = self.time;
    }

    fn veh_move(&mut self, i: usize, dt: f32) {
        let u = &self.units[i];
        let v = u.veh.as_ref().unwrap();
        let def = v.def;
        let has_path = u.order.kind.is_move() && !u.path_pending && u.path_i < u.path.len() && !v.immobile && v.shaken <= 0.0 && (u.state != UState::Cowering || u.order.kind == OrderKind::Reverse); // a badly frightened crew will still back out
        let pos = u.pos;
        let mut vmax = 0.0;
        let mut blocker = None;
        let mut desired = v.hull;
        let reverse = u.order.kind == OrderKind::Reverse;
        if has_path {
            let tgt = u.path[u.path_i];
            let to = tgt - pos;
            let d = to.length();
            let last = u.path_i + 1 == u.path.len();
            if d < if last { 1.5 } else { 3.0 } {
                let u = &mut self.units[i];
                u.path_i += 1;
                if u.path_i >= u.path.len() {
                    u.order = Order::none();
                    u.path.clear();
                    u.path_i = 0;
                }
                return;
            }
            desired = ang_of(to);
            if reverse {
                desired = ang_norm(desired + PI);
            }
            let k = self.map.idxc(pos);
            let t = self.map.t[k];
            let base = if t == Ter::Road || t == Ter::Bridge { def.rspd } else { def.spd * t.info().veh.min(1.2) };
            vmax = match u.order.kind {
                OrderKind::Fast => base,
                OrderKind::Reverse => def.spd * 0.35,
                _ => base * 0.6,
            };
            // slow before sharp turns and near the end
            let diff = ang_diff(v.hull, desired).abs();
            if diff > 0.5 {
                vmax = vmax.min(0.6);
            } else if diff > 0.2 {
                vmax *= 0.6;
            }
            if last && d < 12.0 {
                vmax = vmax.min(d * 0.4 + 0.5);
            }
            if u.state == UState::Pinned {
                vmax *= 0.5;
            }
            // don't drive into other vehicles
            let fwd = dir(if reverse { ang_norm(v.hull + PI) } else { v.hull });
            for (j, o) in self.units.iter().enumerate() {
                if j == i || o.kind != Kind::Veh {
                    continue;
                }
                let ov = o.veh.as_ref().unwrap();
                let rel = o.pos - pos;
                let dd = rel.length();
                let gap = (def.len + ov.def.len) * 0.45;
                if dd < gap + 4.0 && rel.dot(fwd) > 0.0 && rel.normalize_or_zero().dot(fwd) > 0.6 {
                    vmax = vmax.min(if ov.dead { 0.6 } else { 0.0 });
                    if !ov.dead {
                        blocker = Some((j, gap + 4.0));
                    }
                }
            }
        }
        let turn = def.turn * DEG;
        let u = &mut self.units[i];
        let v = u.veh.as_mut().unwrap();
        if has_path {
            v.hull = rot_toward(v.hull, desired, turn * dt);
        }
        let acc = if vmax > v.speed.abs() { 1.6 } else { 3.0 };
        let cur = v.speed.abs();
        let ns = if cur < vmax { (cur + acc * dt).min(vmax) } else { (cur - acc * dt).max(vmax) };
        v.speed = if reverse { -ns } else { ns };
        let mv = dir(v.hull) * v.speed * dt;
        let np = pos + mv;
        // stay on passable ground
        let ok = {
            let k = self.map.idxc(np);
            self.map.t[k].info().veh > 0.0 && self.map.inside(np)
        };
        let u = &mut self.units[i];
        let v = u.veh.as_mut().unwrap();
        if ok {
            u.pos = np;
        } else {
            v.speed = 0.0;
        }
        u.moving = v.speed.abs() > 0.3;
        u.facing = v.hull;
        // stuck detection
        if has_path && v.speed.abs() < 0.2 {
            v.stuck += dt;
            let waited = v.stuck;
            // a friend is in the way: let him drive on, else go round him
            if let Some((j, room)) = blocker.filter(|b| waited > if self.units[b.0].moving { 6.0 } else { 2.5 }) {
                self.units[i].veh.as_mut().unwrap().stuck = 0.0;
                self.go_round(i, j, room);
            } else if waited > 12.0 {
                let u = &mut self.units[i];
                let v = u.veh.as_mut().unwrap();
                v.stuck = 0.0;
                u.path_pending = true;
                self.path_q.push_back(i);
            }
        } else {
            v.stuck = 0.0;
        }
        // separation from overlapping vehicles
        let mut push = Vec2::ZERO;
        let pos = self.units[i].pos;
        let len = def.len;
        for (j, o) in self.units.iter().enumerate() {
            if j == i || o.kind != Kind::Veh {
                continue;
            }
            let ol = o.veh.as_ref().unwrap().def.len;
            let rel = pos - o.pos;
            let d = rel.length();
            let min = (len + ol) * 0.35;
            if d < min && d > 0.01 {
                push += rel / d * (min - d) * 0.5;
            }
        }
        if push != Vec2::ZERO {
            let np = pos + push.clamp_length_max(1.0 * dt * 4.0);
            if self.map.t[self.map.idxc(np)].info().veh > 0.0 {
                self.units[i].pos = np;
            }
        }
    }

    /// Vehicle `i` finds friend `j` standing in its road. If `j` has the very
    /// spot it was making for, it stops short; else it takes a way round.
    fn go_round(&mut self, i: usize, j: usize, room: f32) {
        let u = &self.units[i];
        let pos = u.pos;
        let left = u.path.len() - u.path_i;
        let tgt = u.path[u.path_i];
        let tried = u.veh.as_ref().unwrap().detours;
        // his spot is ours, or there is no way past: stop here
        if (left == 1 && self.units[j].pos.distance(tgt) < room) || tried >= 5 {
            let u = &mut self.units[i];
            u.order = Order::none();
            u.path.clear();
            u.path_i = 0;
            return;
        }
        let ahead = ang_of(tgt - pos);
        let len = u.veh.as_ref().unwrap().def.len;
        let clear = |q: Vec2| {
            (1..=4).all(|n| {
                let p = pos.lerp(q, n as f32 / 4.0);
                self.map.inside(p) && self.map.veh_ok[self.map.idxc(p)]
            }) && self.units.iter().all(|o| {
                let Some(ov) = o.veh.as_ref().filter(|_| o.id != i) else { return true };
                let gap = (len + ov.def.len) * 0.45 + 1.0;
                // clear of the others, or at least getting away from them
                (1..=4).all(|n| {
                    let d = o.pos.distance(pos.lerp(q, n as f32 / 4.0));
                    d > gap || d > o.pos.distance(pos)
                })
            })
        };
        let mut way = None;
        for a in [60.0f32, -60.0, 85.0, -85.0, 120.0, -120.0, 170.0] {
            let q = pos + dir(ahead + a * DEG) * 14.0;
            if clear(q) {
                way = Some(q);
                break;
            }
        }
        // a friend who is staying put is planned round; one on the move is sidestepped
        let parked = !self.units[j].order.kind.is_move();
        let u = &mut self.units[i];
        u.veh.as_mut().unwrap().detours = tried + 1;
        match way {
            Some(q) if left < 6 && !(parked && tried % 2 == 0) => u.path.insert(u.path_i, q),
            _ => {
                u.path_pending = true;
                self.path_q.push_back(i);
            }
        }
    }

    /// Resolve an armour hit. `pen` mm at the target.
    #[allow(clippy::too_many_arguments)]
    pub fn hit_vehicle(&mut self, j: usize, pen: f32, from: Vec2, deck: bool, fire: bool, heavy: bool, top: bool, by: Option<usize>, src: &str) {
        let Some(v) = self.units[j].veh.as_ref() else {
            // towed gun hit by AP
            if self.units[j].kind == Kind::Gun {
                if self.rng.chance(0.6) {
                    self.gun_destroyed(j, by);
                }
                let p = self.units[j].pos;
                self.explode(p, He { r: 4.0, l: 0.3 }, None, false, false, by);
            }
            return;
        };
        if v.dead {
            return;
        }
        let pos = self.units[j].pos;
        if from.distance(pos) > 15.0 {
            // the crew know where that came from, and act on it at once
            let t = self.time;
            let u = &mut self.units[j];
            u.veh.as_mut().unwrap().hit_from = Some((from, t));
            u.ai.next = u.ai.next.min(t + 1.0);
        }
        let v = self.units[j].veh.as_ref().unwrap();
        let rel = ang_diff(v.hull, ang_of(from - pos)).abs();
        let arm = v.def.arm;
        let (face, a, theta) = if top {
            ("top", arm.t, 0.0)
        } else if deck {
            ("engine deck", arm.r.min(arm.t + 5.0), 0.0)
        } else if rel < 50.0 * DEG {
            ("front", arm.f, rel)
        } else if rel > 130.0 * DEG {
            ("rear", arm.r, PI - rel)
        } else {
            ("side", arm.s, (rel - PI / 2.0).abs())
        };
        let eff = if a <= 0.0 { 0.0 } else { a / (theta.min(60.0 * DEG) * 0.65).cos() };
        let roll = pen * self.rng.range(0.85, 1.15);
        let tname = self.units[j].name();
        let side = self.units[j].side;
        let by_name = by.map(|b| self.units[b].name()).unwrap_or_else(|| "Artillery".into());
        self.sounds.push((Snd::Ping, pos));
        if roll > eff {
            let sev = roll / eff.max(1.0);
            let pd = if heavy || sev > 2.2 { 0.65 } else { 0.38 };
            let x = self.rng.next();
            if x < pd {
                self.msg(format!("{by_name} destroyed {tname} with a {face} hit ({src})."), None, Some(side.other()));
                self.vehicle_lost(j, true, by, "destroyed");
            } else if x < pd + 0.22 {
                self.msg(format!("{by_name} knocked out {tname}: {face} penetration, crew bailing out."), None, Some(side.other()));
                self.vehicle_lost(j, false, by, "knocked out");
            } else if x < pd + 0.34 {
                self.units[j].veh.as_mut().unwrap().immobile = true;
                self.add_supp(j, 40.0);
                self.msg(format!("{tname} immobilised by a {face} hit."), None, Some(side.other()));
            } else if x < pd + 0.44 {
                self.units[j].veh.as_mut().unwrap().gun_dmg = true;
                self.add_supp(j, 40.0);
                self.msg(format!("{tname}: main gun damaged."), None, Some(side.other()));
            } else {
                let v = self.units[j].veh.as_mut().unwrap();
                v.crew = v.crew.saturating_sub(1);
                v.shaken = 4.0;
                self.stats[side.idx()].kia += 1;
                self.add_supp(j, 50.0);
                self.units[j].morale -= 15.0;
                self.msg(format!("{tname} penetrated ({face}); a crewman is killed."), Some(side), Some(side.other()));
            }
        } else {
            self.fx.push(Fx { k: FxK::Spark { p: pos + (from - pos).normalize_or_zero() * 2.0 }, age: 0.0, life: 0.4 });
            if roll > 0.75 * eff {
                self.add_supp(j, 25.0);
                self.units[j].veh.as_mut().unwrap().shaken = 2.5;
                if face != "rear" && self.rng.chance(0.05) {
                    self.units[j].veh.as_mut().unwrap().immobile = true;
                    self.msg(format!("{tname}: track blown off."), None, Some(side.other()));
                }
            } else {
                self.add_supp(j, 8.0);
            }
            if heavy && self.rng.chance(0.2) {
                let v = self.units[j].veh.as_mut().unwrap();
                v.crew = v.crew.saturating_sub(1);
                v.shaken = 5.0;
                self.msg(format!("{tname}: heavy shell hit, crew concussed."), Some(side), None);
            }
        }
        if fire && self.units[j].alive && self.rng.chance(0.4) {
            self.msg(format!("{tname} is on fire!"), None, Some(side.other()));
            self.vehicle_lost(j, true, by, "set on fire");
        }
    }

    fn vehicle_lost(&mut self, j: usize, brew: bool, by: Option<usize>, _how: &str) {
        let (pos, side, crew, len, hull) = {
            let u = &self.units[j];
            let v = u.veh.as_ref().unwrap();
            if v.dead {
                return;
            }
            (u.pos, u.side, v.crew, v.def.len.max(v.def.wid), v.hull)
        };
        let survivors = if brew { (crew as f32 * self.rng.range(0.0, 0.45)).round() as u8 } else { (crew as f32 * self.rng.range(0.4, 1.0)).round() as u8 };
        {
            let u = &mut self.units[j];
            u.alive = false;
            u.state = UState::Destroyed;
            u.moving = false;
            let v = u.veh.as_mut().unwrap();
            v.dead = true;
            v.brewed = brew;
            v.speed = 0.0;
            v.burning = if brew { 120.0 } else { 0.0 };
        }
        self.stats[side.idx()].veh_lost += 1;
        self.stats[side.idx()].kia += (crew - survivors.min(crew)) as u32;
        if let Some(b) = by {
            self.units[b].kills += 1;
        }
        self.map.set_blocked(pos, len * 0.5, true);
        if brew {
            self.fx.push(Fx { k: FxK::Boom { p: pos, r: 7.0 }, age: 0.0, life: 1.0 });
            self.sounds.push((Snd::BigBoom, pos));
            self.decals.push(Decal::Scorch(pos, len * 0.8));
        }
        if survivors > 0 {
            self.spawn_crew(side, pos + dir(hull + PI / 2.0) * 4.0, survivors);
        }
        // nearby friendlies are shaken
        for u in self.units.iter_mut() {
            if u.side == side && u.alive && u.pos.distance(pos) < 80.0 {
                u.morale -= 4.0;
            }
        }
    }

    fn spawn_crew(&mut self, side: Side, pos: Vec2, n: u8) {
        let tid = if side == Side::De { "g_crew" } else { "s_crew" };
        let i = self.spawn(side, tid, Exp::Regular, pos);
        let (smg, pistol) = if side == Side::De { ("mp40", "p08") } else { ("ppsh41", "tt33") };
        for k in 0..n {
            let w = weapon(if k == 0 { smg } else { pistol });
            let name = self.next_name(side);
            self.units[i].soldiers.push(Soldier {
                name,
                role: if k == 0 { "Tank commander" } else { "Crewman" },
                w,
                ammo: w.ammo,
                gren: 0,
                smoke: 0,
                at: None,
                at_n: 0,
                pos: pos + self.rng.disc(2.0),
                slot: pos,
                facing: 0.0,
                hp: Health::Ok,
                cool: 1.0,
                posture: Posture::Stand,
                kills: 0,
            });
        }
        let u = &mut self.units[i];
        u.callsign = u.soldiers[0].name.clone();
        u.max_range = 200.0;
        u.morale = 35.0;
        u.supp = 60.0;
        u.start_str = 0;
        u.ai.home = pos;
        self.seen[side.idx()][i] = true;
    }

    // ================================================================ explosions & shells
    pub fn explode(&mut self, p: Vec2, he: He, side: Option<Side>, heavy: bool, ptab: bool, by: Option<usize>) {
        if he.r >= 2.0 {
            self.fx.push(Fx { k: FxK::Boom { p, r: he.r * 0.5 }, age: 0.0, life: 0.7 });
            self.fx.push(Fx { k: FxK::Puff { p, r: he.r * 0.45, dark: true }, age: 0.0, life: 3.0 + he.r * 0.15 });
            self.sounds.push((if he.r >= 14.0 { Snd::BigBoom } else { Snd::Boom }, p));
        }
        if he.r >= 5.0 && self.map.inside(p) && !self.map.ter(p).is_water() {
            self.decals.push(Decal::Crater(p, (he.r * 0.16).clamp(0.8, 4.5)));
        }
        let _ = side;
        let n = self.units.len();
        for j in 0..n {
            if !self.units[j].alive {
                continue;
            }
            let d0 = self.units[j].pos.distance(p);
            if d0 > he.r * 3.0 + 15.0 {
                continue;
            }
            if self.units[j].kind == Kind::Veh {
                let (len, open) = {
                    let v = self.units[j].veh.as_ref().unwrap();
                    (v.def.len, v.def.open)
                };
                if ptab && d0 < len * 0.5 + 1.0 && self.rng.chance(0.7) {
                    self.hit_vehicle(j, 70.0, p, false, true, false, true, by, "PTAB bomblet");
                    continue;
                }
                if (heavy || he.r >= 15.0) && d0 < len * 0.5 + he.r * 0.12 && self.rng.chance(0.5) {
                    self.hit_vehicle(j, he.r * 2.5, p, false, false, true, true, by, "heavy HE");
                    continue;
                }
                if open && d0 < he.r * 0.7 && self.rng.chance(he.l * 0.6) {
                    let v = self.units[j].veh.as_mut().unwrap();
                    v.crew = v.crew.saturating_sub(1);
                    let s = self.units[j].side;
                    self.stats[s.idx()].kia += 1;
                }
                if d0 < he.r * 2.0 {
                    self.add_supp(j, 15.0 * (1.0 - d0 / (he.r * 2.0)));
                }
                continue;
            }
            let rr = he.r;
            let ns = self.units[j].soldiers.len();
            for k in 0..ns {
                let s = &self.units[j].soldiers[k];
                if !s.active() {
                    continue;
                }
                let ds = s.pos.distance(p);
                if ds >= rr {
                    continue;
                }
                let base = he.l * (1.0 - ds / rr).powi(2);
                let mut cov = self.map.hec[self.map.idxc(s.pos)];
                if heavy {
                    cov *= 0.6;
                }
                let post = match s.posture {
                    Posture::Prone => 0.4,
                    Posture::Crouch => 0.7,
                    Posture::Stand => 1.0,
                };
                if self.rng.chance(base * (1.0 - cov) * post) {
                    self.hit_soldier(j, k, 0.55, by, None);
                }
            }
            if d0 < he.r * 3.0 {
                let src = by.filter(|&b| matches!(self.units[b].kind, Kind::Veh | Kind::Gun) && self.units[b].pos.distance(p) < 900.0).map_or(p, |b| self.units[b].pos);
                self.add_supp_from(j, 40.0 * (1.0 - d0 / (he.r * 3.0)), src);
            }
            if self.units[j].kind == Kind::Gun && d0 < 2.0 + he.r * 0.12 && he.r >= 9.0 && self.rng.chance(0.4) {
                self.gun_destroyed(j, by);
            }
        }
        if heavy && he.r >= 16.0 {
            let mut rng = self.rng.clone();
            self.map.blast_damage(p, he.r * 0.25, &mut rng);
            self.rng = rng;
        }
    }

    fn update_shells(&mut self, dt: f32) {
        let mut land = Vec::new();
        for (k, s) in self.shells.iter_mut().enumerate() {
            s.t -= dt;
            if !s.whistled && s.t < 1.6 && matches!(s.kind, ShellKind::Arty | ShellKind::Air) {
                s.whistled = true;
                self.sounds.push((Snd::Whistle, s.p));
            }
            if s.t <= 0.0 {
                land.push(k);
            }
        }
        for k in land.into_iter().rev() {
            let s = self.shells.swap_remove(k);
            if s.smoke {
                let r = if s.kind == ShellKind::Grenade { 8.0 } else { 13.0 };
                self.smoke.push(Smoke { p: s.p, r, dens: 0.14, life: 75.0, max: 75.0 });
                self.fx.push(Fx { k: FxK::Puff { p: s.p, r: 2.0, dark: false }, age: 0.0, life: 1.0 });
                self.sounds.push((Snd::Thump, s.p));
            } else {
                self.cause = match s.kind {
                    ShellKind::Grenade => 5,
                    ShellKind::Mortar => 6,
                    _ => 1,
                };
                self.explode(s.p, s.he, Some(s.side), s.heavy, s.ptab, s.src);
            }
        }
    }

    pub fn call_support(&mut self, side: Side, k: usize, at: Vec2) -> bool {
        let Some(su) = self.support[side.idx()].get_mut(k) else { return false };
        if su.left == 0 {
            return false;
        }
        su.left -= 1;
        let def = su.def;
        let observed = self.units.iter().any(|u| u.side == side && u.effective() && u.pos.distance(at) < 800.0 && self.map.los(u.pos, u.obs_height(), at, 0.5, &self.smoke).0 > 0.3);
        let off = if observed { Vec2::ZERO } else { self.rng.disc(45.0) };
        let kind = if def.air { ShellKind::Air } else { ShellKind::Arty };
        for n in 0..def.shells {
            let p = at + off + self.rng.disc(def.spread);
            let t = def.delay + n as f32 * def.interval + self.rng.range(0.0, 0.5);
            self.shells.push(Shell { p, t, he: def.he, side, heavy: def.heavy, ptab: def.ptab, smoke: false, kind, whistled: false, src: None });
        }
        let obs = if observed { "observed" } else { "unobserved — expect scatter" };
        self.msg(format!("{}: {} called in, {obs}. Impact in about {:.0} s.", side.army(), def.name, def.delay), Some(side), None);
        if def.air {
            self.msg("Enemy aircraft overhead!".to_string(), Some(side.other()), None);
        }
        true
    }

    // ================================================================ spotting
    fn spotting(&mut self) {
        let t = self.time;
        let n = self.units.len();
        for side in [Side::De, Side::Su] {
            let si = side.idx();
            for j in 0..n {
                let e = &self.units[j];
                if e.side == side {
                    self.seen[si][j] = true;
                    continue;
                }
                if !e.alive {
                    // wrecks stay where they were seen
                    continue;
                }
                let was = self.seen[si][j];
                // target point and concealment
                let (tp, th, mut conceal, rr) = match e.kind {
                    Kind::Veh => {
                        let v = e.veh.as_ref().unwrap();
                        (e.pos, v.def.hgt * 0.7, self.map.conceal[self.map.idxc(e.pos)] * 0.35, 650.0)
                    }
                    _ => {
                        let act: Vec<&Soldier> = e.soldiers.iter().filter(|s| s.active()).collect();
                        if act.is_empty() {
                            continue;
                        }
                        let s = act[(self.rng.next() * act.len() as f32) as usize % act.len()];
                        let mut c = self.map.conceal[self.map.idxc(s.pos)];
                        if s.posture == Posture::Prone {
                            c += 0.2;
                        }
                        let gun = e.gun.as_ref().map_or(false, |g| !g.dead);
                        if gun && (t - e.last_fired < 5.0 || was) {
                            // a quiet, dug-in gun is hard to pick out; firing, its flash
                            // and dust show the gun itself at the 1.2 m it fires from,
                            // and once found, men keep their eyes on it
                            let c = self.map.conceal[self.map.idxc(e.pos)] * 0.9 + 0.1;
                            (e.pos, 1.0, c, 300.0)
                        } else {
                            if gun {
                                c = c * 0.9 + 0.1;
                            }
                            (s.pos, self.soldier_height(s).max(0.3), c, if gun { 300.0 } else { 230.0 })
                        }
                    }
                };
                let holding = e.order.kind == OrderKind::Ambush || (e.ai.open_at.is_some() && !e.ai.sprung);
                match e.order.kind {
                    OrderKind::Sneak => conceal += 0.25,
                    _ if holding => conceal += 0.25,
                    OrderKind::Defend => conceal += 0.1,
                    _ => {}
                }
                if e.moving {
                    conceal *= if e.order.kind == OrderKind::Fast { 0.5 } else if e.order.kind == OrderKind::Sneak { 0.9 } else { 0.7 };
                }
                if t - e.last_fired < 2.5 {
                    conceal *= 0.25;
                }
                let conceal = conceal.clamp(0.0, 0.95);
                let mut vis_any = false;
                for f in 0..n {
                    let o = &self.units[f];
                    if o.side != side || !o.alive || o.state == UState::Surrendered {
                        continue;
                    }
                    let d = o.pos.distance(tp);
                    if d > 1200.0 {
                        continue;
                    }
                    let (op, oh, mut sm) = match o.kind {
                        Kind::Veh => (o.pos, o.veh.as_ref().unwrap().def.hgt, 0.65),
                        _ => {
                            let s = o.soldiers.iter().find(|s| s.active());
                            match s {
                                Some(s) => (s.pos, self.soldier_height(s).max(0.6), 1.0),
                                None => continue,
                            }
                        }
                    };
                    sm *= match o.exp {
                        Exp::Green => 0.85,
                        Exp::Regular => 1.0,
                        Exp::Veteran => 1.1,
                        Exp::Elite => 1.15,
                    };
                    if o.sniper || o.lead {
                        sm *= 1.3;
                    }
                    sm *= 1.0 - (o.supp / 150.0).min(0.8);
                    let (vis, _) = self.map.los(op, oh, tp, th, &self.smoke);
                    if vis < 0.12 {
                        continue;
                    }
                    if was {
                        vis_any = true;
                        break;
                    }
                    let rangef = 1.0 / (1.0 + (d / rr).powi(2));
                    let mut p = (1.0 - conceal) * vis * rangef * sm * 1.5;
                    if d < 25.0 && vis > 0.3 {
                        p = 1.0;
                    }
                    if self.rng.chance(p) {
                        vis_any = true;
                        break;
                    }
                }
                self.seen[si][j] = vis_any;
                if vis_any {
                    self.last_seen[si][j] = Some((self.units[j].pos, t));
                }
            }
        }
        // tank terror: infantry near enemy armour without the means to fight it
        for i in 0..n {
            let u = &self.units[i];
            if !u.alive || u.kind == Kind::Veh || matches!(u.state, UState::Routing | UState::Surrendered) {
                continue;
            }
            let side = u.side;
            let mut near = None;
            for (j, e) in self.units.iter().enumerate() {
                if e.side != side && e.veh_alive() && self.seen[side.idx()][j] && e.pos.distance(u.pos) < 70.0 && !e.veh.as_ref().unwrap().def.open {
                    near = Some(e.pos);
                    break;
                }
            }
            if let Some(tank) = near {
                let amt = terror(u.exp) * 1.25 * if u.has_at() { 0.4 } else { 1.0 };
                self.units[i].supp = (self.units[i].supp + amt).min(120.0);
                self.note_threat(i, amt, tank);
            }
        }
    }

    // ================================================================ objectives and end
    fn update_objectives(&mut self) {
        for k in 0..self.objs.len() {
            let p = self.objs[k].p;
            let mut cnt = [0u32; 2];
            for u in &self.units {
                if u.kind != Kind::Veh && u.effective() && u.active_count() > 0 && u.pos.distance(p) < OBJ_R {
                    cnt[u.side.idx()] += 1;
                }
            }
            let prev = self.objs[k].owner;
            let o = &mut self.objs[k];
            o.contested = cnt[0] > 0 && cnt[1] > 0;
            if cnt[0] > 0 && cnt[1] == 0 {
                o.owner = Some(Side::De);
            } else if cnt[1] > 0 && cnt[0] == 0 {
                o.owner = Some(Side::Su);
            }
            if o.owner != prev {
                if let Some(s) = o.owner {
                    let name = o.name;
                    self.msg(format!("{} have taken {}.", if s == Side::De { "German troops" } else { "Soviet troops" }, name), None, Some(s));
                }
            }
        }
    }

    pub fn strength(&self, side: Side) -> f32 {
        let mut s = 0.0;
        for u in &self.units {
            if u.side != side || !u.alive || matches!(u.state, UState::Surrendered | UState::Destroyed) {
                continue;
            }
            let rout = if u.state == UState::Routing { 0.6 } else { 1.0 };
            s += match u.kind {
                Kind::Veh => 6.0,
                Kind::Gun => {
                    if u.gun.as_ref().map_or(false, |g| !g.dead) {
                        3.0
                    } else {
                        u.active_count() as f32
                    }
                }
                _ => u.active_count() as f32 * rout,
            };
        }
        s
    }

    pub fn obj_value(&self, side: Side) -> u32 {
        self.objs.iter().filter(|o| o.owner == Some(side)).map(|o| o.value).sum()
    }

    fn check_end(&mut self) {
        if self.phase != Phase::Battle {
            return;
        }
        for s in [Side::De, Side::Su] {
            let st = self.strength(s);
            if st < self.start_str[s.idx()] * 0.25 {
                self.finish(Some(s.other()), format!("The {} force has broken.", s.adj()));
                return;
            }
            let all = s == self.scen.attacker && !self.objs.is_empty() && self.objs.iter().all(|o| o.owner == Some(s) && !o.contested);
            if all {
                self.hold_all[s.idx()] += 1.0;
                if self.hold_all[s.idx()] >= 90.0 && self.time > 120.0 {
                    self.finish(Some(s), format!("{} troops hold every objective.", s.adj()));
                    return;
                }
            } else {
                self.hold_all[s.idx()] = 0.0;
            }
        }
        if self.time >= self.limit {
            self.finish(None, "Time has run out.".to_string());
        }
    }

    pub fn finish(&mut self, decided: Option<Side>, reason: String) {
        let obj_val = [self.obj_value(Side::De), self.obj_value(Side::Su)];
        let total: u32 = self.objs.iter().map(|o| o.value).sum();
        let mut score = [0.0f32; 2];
        let loss = |st: &Stats| (st.kia + st.wia + st.captured) as f32 + st.veh_lost as f32 * 6.0 + st.guns_lost as f32 * 3.0;
        let l = [loss(&self.stats[0]), loss(&self.stats[1])];
        for s in 0..2 {
            let objs = obj_val[s] as f32 / total.max(1) as f32;
            let cas = l[1 - s] / (l[0] + l[1]).max(1.0);
            score[s] = objs * 0.65 + cas * 0.35;
        }
        let winner = decided.or_else(|| {
            if (score[0] - score[1]).abs() < 0.1 {
                None
            } else if score[0] > score[1] {
                Some(Side::De)
            } else {
                Some(Side::Su)
            }
        });
        if let Some(w) = decided {
            score[w.idx()] = score[w.idx()].max(0.75);
            score[w.other().idx()] = score[w.other().idx()].min(0.25);
        }
        self.result = Some(BattleResult { winner, reason: reason.clone(), obj_val, score });
        self.phase = Phase::Over;
        self.msg(format!("Ceasefire. {reason}"), None, None);
    }
}

pub fn mortar_def(id: &str) -> &'static Mortar {
    crate::data::mortar(id)
}

pub fn result_label(r: &BattleResult, me: Side) -> &'static str {
    let d = r.score[me.idx()] - r.score[me.other().idx()];
    match r.winner {
        Some(w) if w == me => {
            if d > 0.35 {
                "Decisive Victory"
            } else {
                "Victory"
            }
        }
        Some(_) => {
            if d < -0.35 {
                "Crushing Defeat"
            } else {
                "Defeat"
            }
        }
        None => "Stalemate",
    }
}
