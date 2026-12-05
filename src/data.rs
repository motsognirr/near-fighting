//! Weapons, vehicles, guns and unit organisation for both armies.
//! Figures are game approximations of historical data. Penetration is RHA mm
//! against a vertical plate at 100 m and 1000 m; armour is line-of-sight
//! thickness (slope folded in).

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Side {
    De,
    Su,
}
impl Side {
    pub fn idx(self) -> usize {
        match self {
            Side::De => 0,
            Side::Su => 1,
        }
    }
    pub fn other(self) -> Side {
        match self {
            Side::De => Side::Su,
            Side::Su => Side::De,
        }
    }
    pub fn army(self) -> &'static str {
        match self {
            Side::De => "Wehrmacht",
            Side::Su => "Red Army",
        }
    }
    pub fn adj(self) -> &'static str {
        match self {
            Side::De => "German",
            Side::Su => "Soviet",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum WClass {
    Rifle,
    Sniper,
    Smg,
    Assault,
    Lmg,
    Hmg,
    Pistol,
    Flame,
    Atr,
    Rocket,
}

pub struct Weapon {
    pub id: &'static str,
    pub name: &'static str,
    pub class: WClass,
    /// max range m
    pub range: f32,
    /// range at which per-shot accuracy halves
    pub eff: f32,
    /// accuracy at point blank
    pub acc: f32,
    /// aimed shots or bursts per minute
    pub rpm: f32,
    pub burst: u8,
    pub ammo: i32,
    /// suppression per round
    pub supp: f32,
    /// chance a hit kills (else wounds)
    pub lethal: f32,
    /// armour penetration at 100 m / 1000 m (AT weapons)
    pub pen: (f32, f32),
}

macro_rules! w {
    ($id:expr, $n:expr, $c:ident, $r:expr, $e:expr, $a:expr, $rpm:expr, $b:expr, $am:expr, $s:expr, $l:expr) => {
        Weapon { id: $id, name: $n, class: WClass::$c, range: $r, eff: $e, acc: $a, rpm: $rpm, burst: $b, ammo: $am, supp: $s, lethal: $l, pen: (0.0, 0.0) }
    };
    ($id:expr, $n:expr, $c:ident, $r:expr, $e:expr, $a:expr, $rpm:expr, $b:expr, $am:expr, $s:expr, $l:expr, $p1:expr, $p2:expr) => {
        Weapon { id: $id, name: $n, class: WClass::$c, range: $r, eff: $e, acc: $a, rpm: $rpm, burst: $b, ammo: $am, supp: $s, lethal: $l, pen: ($p1, $p2) }
    };
}

pub static WEAPONS: &[Weapon] = &[
    // German
    w!("kar98k", "Karabiner 98k", Rifle, 800., 260., 0.24, 7., 1, 90, 4., 0.55),
    w!("kar98zf", "Kar 98k with ZF 39 scope", Sniper, 1000., 650., 0.55, 3., 1, 60, 7., 0.8),
    w!("g43", "Gewehr 43", Rifle, 800., 260., 0.23, 11., 1, 100, 4., 0.55),
    w!("mp40", "MP 40", Smg, 200., 65., 0.26, 26., 4, 192, 2.6, 0.45),
    w!("stg44", "StG 44", Assault, 450., 170., 0.24, 22., 3, 180, 3.2, 0.5),
    w!("mg34", "MG 34 (bipod)", Lmg, 1200., 320., 0.13, 16., 8, 1000, 5.5, 0.55),
    w!("mg42", "MG 42 (bipod)", Lmg, 1200., 320., 0.12, 16., 11, 1200, 6.5, 0.55),
    w!("mg34t", "MG 34 on Lafette 34", Hmg, 1600., 520., 0.15, 20., 10, 2000, 6., 0.55),
    w!("mg42t", "MG 42 on Lafette 42", Hmg, 1600., 520., 0.14, 20., 13, 2400, 7., 0.55),
    w!("p08", "Pistole 08", Pistol, 50., 22., 0.25, 16., 1, 24, 1.5, 0.4),
    w!("flamm41", "Flammenwerfer 41", Flame, 32., 25., 0.9, 9., 1, 10, 30., 0.7),
    w!("pzb39", "Panzerbüchse 39", Atr, 300., 180., 0.55, 6., 1, 40, 3., 0.7, 30., 22.),
    w!("pschreck", "Panzerschreck RPzB 54", Rocket, 150., 110., 0.75, 3., 1, 6, 8., 0.8, 160., 160.),
    // Soviet
    w!("mosin", "Mosin–Nagant M1891/30", Rifle, 800., 260., 0.23, 7., 1, 120, 4., 0.55),
    w!("mosinpu", "Mosin M91/30 with PU scope", Sniper, 1000., 650., 0.55, 3., 1, 60, 7., 0.8),
    w!("svt40", "SVT-40", Rifle, 800., 250., 0.22, 11., 1, 100, 4., 0.55),
    w!("ppsh41", "PPSh-41", Smg, 200., 70., 0.23, 30., 5, 213, 2.6, 0.45),
    w!("pps43", "PPS-43", Smg, 200., 70., 0.25, 28., 4, 210, 2.6, 0.45),
    w!("dp28", "DP-28", Lmg, 1000., 310., 0.14, 16., 6, 600, 5., 0.55),
    w!("maxim", "Maxim M1910/30", Hmg, 1600., 520., 0.15, 20., 10, 2500, 6., 0.55),
    w!("sg43", "SG-43 Goryunov", Hmg, 1600., 520., 0.15, 20., 10, 2000, 6., 0.55),
    w!("tt33", "TT-33 pistol", Pistol, 50., 22., 0.25, 16., 1, 24, 1.5, 0.4),
    w!("roks3", "ROKS-3 flamethrower", Flame, 35., 25., 0.9, 9., 1, 8, 30., 0.7),
    w!("ptrd", "PTRD-41 14.5 mm", Atr, 500., 260., 0.6, 6., 1, 40, 4., 0.75, 40., 22.),
    // Vehicle machine guns
    w!("vmg_de", "MG 34 (vehicle)", Lmg, 1000., 310., 0.13, 16., 10, 3000, 5.5, 0.55),
    w!("vmg_su", "DT (vehicle)", Lmg, 1000., 300., 0.13, 16., 8, 2500, 5., 0.55),
];

pub fn weapon(id: &str) -> &'static Weapon {
    WEAPONS.iter().find(|w| w.id == id).unwrap_or_else(|| panic!("weapon {id}"))
}

#[derive(Clone, Copy)]
pub struct He {
    /// lethal radius m
    pub r: f32,
    /// lethality at centre
    pub l: f32,
}

pub struct Mortar {
    pub id: &'static str,
    pub name: &'static str,
    pub range: f32,
    pub min: f32,
    pub rpm: f32,
    pub ammo: i32,
    pub smoke: i32,
    pub he: He,
    pub flight: f32,
}
pub static MORTARS: &[Mortar] = &[
    Mortar { id: "grw34", name: "8 cm Granatwerfer 34", range: 2400., min: 70., rpm: 8., ammo: 36, smoke: 6, he: He { r: 12., l: 0.3 }, flight: 14. },
    Mortar { id: "legrw36", name: "5 cm leGrW 36", range: 520., min: 30., rpm: 10., ammo: 40, smoke: 0, he: He { r: 6., l: 0.3 }, flight: 8. },
    Mortar { id: "bm37", name: "82 mm BM-37", range: 3000., min: 85., rpm: 8., ammo: 36, smoke: 6, he: He { r: 12., l: 0.3 }, flight: 14. },
    Mortar { id: "rm40", name: "50 mm RM-40", range: 800., min: 60., rpm: 10., ammo: 40, smoke: 0, he: He { r: 6., l: 0.3 }, flight: 9. },
];
pub fn mortar(id: &str) -> &'static Mortar {
    MORTARS.iter().find(|m| m.id == id).expect(id)
}

pub fn grenade_name(s: Side) -> &'static str {
    match s {
        Side::De => "Stielhandgranate 24",
        Side::Su => "F-1 / RGD-33 grenade",
    }
}
pub const GRENADE_HE: He = He { r: 6.5, l: 0.4 };

/// Close-range anti-tank items carried as a secondary weapon
pub struct AtItem {
    pub id: &'static str,
    pub name: &'static str,
    pub range: f32,
    pub acc: f32,
    pub pen: f32,
    /// strikes thin engine-deck armour
    pub deck: bool,
    /// can set the vehicle on fire
    pub fire: bool,
}
pub static AT_ITEMS: &[AtItem] = &[
    AtItem { id: "pf30", name: "Panzerfaust 30", range: 30., acc: 0.65, pen: 140., deck: false, fire: false },
    AtItem { id: "pf60", name: "Panzerfaust 60", range: 60., acc: 0.6, pen: 200., deck: false, fire: false },
    AtItem { id: "ladung", name: "Geballte Ladung", range: 10., acc: 0.7, pen: 35., deck: true, fire: false },
    AtItem { id: "molotov", name: "Molotov cocktail", range: 22., acc: 0.6, pen: 18., deck: true, fire: true },
    AtItem { id: "rpg40", name: "RPG-40 AT grenade", range: 20., acc: 0.55, pen: 22., deck: true, fire: false },
    AtItem { id: "rpg43", name: "RPG-43 HEAT grenade", range: 20., acc: 0.55, pen: 75., deck: false, fire: false },
];
pub fn at_item(id: &str) -> &'static AtItem {
    AT_ITEMS.iter().find(|a| a.id == id).expect(id)
}

pub struct Gun {
    pub id: &'static str,
    pub name: &'static str,
    pub ap: (f32, f32),
    pub eff: f32,
    pub reload: f32,
    pub he: He,
    pub heavy: bool,
}
macro_rules! g {
    ($id:expr, $n:expr, $a:expr, $b:expr, $e:expr, $rl:expr, $hr:expr, $hl:expr) => {
        Gun { id: $id, name: $n, ap: ($a, $b), eff: $e, reload: $rl, he: He { r: $hr, l: $hl }, heavy: false }
    };
    ($id:expr, $n:expr, $a:expr, $b:expr, $e:expr, $rl:expr, $hr:expr, $hl:expr, heavy) => {
        Gun { id: $id, name: $n, ap: ($a, $b), eff: $e, reload: $rl, he: He { r: $hr, l: $hl }, heavy: true }
    };
}
pub static GUNS: &[Gun] = &[
    g!("kwk30", "2 cm KwK 30", 20., 9., 450., 1.2, 3., 0.25),
    g!("kwk38t", "3.7 cm KwK 38(t)", 45., 29., 500., 3., 4., 0.25),
    g!("pak36", "3.7 cm PaK 36", 46., 29., 500., 3., 4., 0.25),
    g!("kwk38", "5 cm KwK 38 L/42", 60., 40., 600., 4., 6., 0.3),
    g!("kwk39", "5 cm KwK 39 L/60", 85., 55., 650., 4., 6., 0.3),
    g!("pak38", "5 cm PaK 38", 85., 55., 650., 4., 6., 0.3),
    g!("kwk37", "7.5 cm KwK 37 L/24", 45., 38., 450., 5., 11., 0.5),
    g!("kwk40s", "7.5 cm KwK 40 L/43", 115., 92., 750., 5., 10., 0.45),
    g!("kwk40", "7.5 cm KwK 40 L/48", 125., 100., 800., 5., 10., 0.45),
    g!("stuk40", "7.5 cm StuK 40 L/48", 125., 100., 800., 5.5, 10., 0.45),
    g!("pak39", "7.5 cm PaK 39 L/48", 125., 100., 800., 6., 10., 0.45),
    g!("pak40", "7.5 cm PaK 40", 125., 100., 800., 5., 10., 0.45),
    g!("kwk42", "7.5 cm KwK 42 L/70", 170., 135., 1000., 6., 9., 0.4),
    g!("kwk36", "8.8 cm KwK 36 L/56", 145., 120., 1100., 7., 12., 0.5),
    g!("flak36", "8.8 cm Flak 36", 150., 125., 1100., 4.5, 12., 0.5),
    g!("kwk43", "8.8 cm KwK 43 L/71", 230., 190., 1200., 8., 12., 0.5),
    g!("k20", "45 mm 20-K", 55., 36., 550., 4., 5., 0.3),
    g!("m37", "45 mm M1937 (53-K)", 58., 38., 550., 3.5, 5., 0.3),
    g!("f34", "76 mm F-34", 86., 66., 650., 5.5, 10., 0.45),
    g!("zis5", "76 mm ZiS-5", 86., 66., 650., 5.5, 10., 0.45),
    g!("zis3", "76 mm ZiS-3", 88., 66., 650., 5., 10., 0.45),
    g!("zis2", "57 mm ZiS-2", 140., 105., 800., 4., 6., 0.3),
    g!("s53", "85 mm ZiS-S-53", 135., 105., 800., 7., 11., 0.5),
    g!("d25t", "122 mm D-25T", 175., 145., 700., 20., 16., 0.6, heavy),
    g!("ml20s", "152 mm ML-20S", 150., 125., 500., 25., 20., 0.7, heavy),
];
pub fn gun(id: &str) -> &'static Gun {
    GUNS.iter().find(|g| g.id == id).expect(id)
}
impl Gun {
    pub fn pen_at(&self, r: f32) -> f32 {
        let t = ((r - 100.0) / 900.0).clamp(-0.2, 1.6);
        (self.ap.0 + (self.ap.1 - self.ap.0) * t).max(1.0)
    }
}
impl Weapon {
    pub fn pen_at(&self, r: f32) -> f32 {
        let t = ((r - 100.0) / 900.0).clamp(-0.2, 1.6);
        (self.pen.0 + (self.pen.1 - self.pen.0) * t).max(1.0)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Camo {
    Grey,
    Yellow,
    Green,
}

#[derive(Clone, Copy)]
pub struct Armor {
    pub f: f32,
    pub s: f32,
    pub r: f32,
    pub t: f32,
}

pub struct VehDef {
    pub id: &'static str,
    pub name: &'static str,
    pub side: Side,
    pub crew: u8,
    pub arm: Armor,
    pub gun: Option<&'static str>,
    pub mg: u8,
    /// off-road speed m/s
    pub spd: f32,
    /// road speed m/s
    pub rspd: f32,
    /// hull turn deg/s
    pub turn: f32,
    /// turret traverse deg/s (0 = casemate)
    pub tt: f32,
    pub len: f32,
    pub wid: f32,
    pub hgt: f32,
    pub apr: i32,
    pub her: i32,
    pub camo: Camo,
    pub open: bool,
}
macro_rules! v {
    ($id:expr, $n:expr, $side:ident, $crew:expr, [$f:expr, $s:expr, $r:expr, $t:expr], $gun:expr, $mg:expr, $spd:expr, $rspd:expr, $turn:expr, $tt:expr, $len:expr, $wid:expr, $hgt:expr, $apr:expr, $her:expr, $camo:ident, $open:expr) => {
        VehDef { id: $id, name: $n, side: Side::$side, crew: $crew, arm: Armor { f: $f, s: $s, r: $r, t: $t }, gun: $gun, mg: $mg, spd: $spd, rspd: $rspd, turn: $turn, tt: $tt, len: $len, wid: $wid, hgt: $hgt, apr: $apr, her: $her, camo: Camo::$camo, open: $open }
    };
}
pub static VEHICLES: &[VehDef] = &[
    v!("pz2f", "Panzer II Ausf. F", De, 3, [35., 20., 15., 10.], Some("kwk30"), 1, 5.2, 8.5, 40., 30., 4.8, 2.3, 2.0, 120, 60, Grey, false),
    v!("pz38t", "Panzer 38(t) Ausf. E", De, 4, [50., 30., 15., 10.], Some("kwk38t"), 1, 4.8, 8.5, 35., 25., 4.6, 2.1, 2.4, 60, 30, Grey, false),
    v!("pz3h", "Panzer III Ausf. H", De, 5, [60., 30., 30., 12.], Some("kwk38"), 1, 4.6, 8.5, 30., 25., 5.5, 2.9, 2.5, 55, 44, Grey, false),
    v!("pz3l", "Panzer III Ausf. L", De, 5, [70., 30., 50., 12.], Some("kwk39"), 1, 4.6, 8.5, 30., 25., 6.3, 2.9, 2.5, 50, 42, Grey, false),
    v!("pz4f1", "Panzer IV Ausf. F1", De, 5, [50., 30., 20., 10.], Some("kwk37"), 1, 4.4, 8.5, 30., 14., 5.9, 2.9, 2.7, 30, 50, Grey, false),
    v!("pz4g", "Panzer IV Ausf. G", De, 5, [80., 30., 20., 10.], Some("kwk40s"), 1, 4.4, 8.5, 30., 14., 6.6, 2.9, 2.7, 40, 47, Grey, false),
    v!("pz4h", "Panzer IV Ausf. H", De, 5, [80., 35., 20., 10.], Some("kwk40"), 1, 4.2, 8.0, 30., 14., 7.0, 2.9, 2.7, 40, 47, Yellow, false),
    v!("stug3f", "StuG III Ausf. F/8", De, 4, [80., 30., 30., 12.], Some("stuk40"), 0, 4.5, 8.5, 30., 0., 6.3, 2.9, 2.1, 26, 28, Grey, false),
    v!("stug3g", "StuG III Ausf. G", De, 4, [80., 30., 30., 12.], Some("stuk40"), 1, 4.5, 8.5, 30., 0., 6.8, 2.95, 2.2, 27, 27, Yellow, false),
    v!("marder3", "Marder III Ausf. H", De, 4, [50., 16., 10., 0.], Some("pak40"), 0, 4.6, 9.0, 32., 0., 4.9, 2.15, 2.5, 20, 18, Yellow, true),
    v!("tiger1", "Tiger I Ausf. E", De, 5, [105., 80., 80., 25.], Some("kwk36"), 1, 3.8, 7.5, 22., 10., 8.45, 3.7, 3.0, 46, 46, Yellow, false),
    v!("panther", "Panther Ausf. A", De, 5, [140., 45., 40., 16.], Some("kwk42"), 1, 4.6, 9.0, 28., 16., 8.7, 3.4, 3.0, 40, 39, Yellow, false),
    v!("hetzer", "Jagdpanzer 38(t) Hetzer", De, 4, [120., 20., 20., 10.], Some("pak39"), 1, 4.4, 8.5, 32., 0., 6.3, 2.6, 2.1, 21, 20, Yellow, false),
    v!("tiger2", "Tiger II", De, 5, [220., 80., 80., 40.], Some("kwk43"), 1, 3.6, 7.0, 20., 10., 10.3, 3.75, 3.1, 40, 40, Yellow, false),
    v!("sdkfz251", "Sd.Kfz. 251/1 half-track", De, 2, [14., 8., 8., 0.], None, 2, 5.2, 10., 40., 0., 5.8, 2.1, 1.8, 0, 0, Grey, true),
    v!("t34_41", "T-34 Model 1941", Su, 4, [90., 52., 45., 20.], Some("f34"), 1, 5.4, 9.5, 30., 22., 6.7, 3.0, 2.4, 40, 37, Green, false),
    v!("t34_43", "T-34 Model 1943", Su, 4, [90., 52., 45., 20.], Some("f34"), 1, 5.4, 9.5, 30., 24., 6.7, 3.0, 2.4, 40, 60, Green, false),
    v!("t34_85", "T-34-85", Su, 5, [90., 52., 45., 20.], Some("s53"), 1, 5.2, 9.5, 30., 22., 8.15, 3.0, 2.7, 20, 36, Green, false),
    v!("kv1", "KV-1 Model 1941", Su, 5, [95., 75., 60., 40.], Some("zis5"), 1, 3.4, 6.5, 22., 15., 6.75, 3.3, 2.7, 40, 74, Green, false),
    v!("t70", "T-70", Su, 2, [45., 15., 25., 10.], Some("k20"), 1, 6.0, 10., 40., 30., 4.3, 2.3, 2.0, 45, 25, Green, false),
    v!("su76m", "SU-76M", Su, 4, [35., 15., 10., 0.], Some("zis3"), 0, 5.0, 9.0, 35., 0., 5.0, 2.7, 2.2, 20, 40, Green, true),
    v!("is2", "IS-2 Model 1944", Su, 4, [160., 90., 60., 30.], Some("d25t"), 1, 4.0, 7.5, 24., 10., 9.9, 3.1, 2.7, 12, 16, Green, false),
    v!("isu152", "ISU-152", Su, 5, [100., 90., 60., 30.], Some("ml20s"), 0, 3.8, 7.5, 24., 0., 9.0, 3.1, 2.5, 8, 12, Green, false),
];
pub fn vehicle(id: &str) -> Option<&'static VehDef> {
    VEHICLES.iter().find(|v| v.id == id)
}

pub struct TowedGun {
    pub id: &'static str,
    pub name: &'static str,
    pub side: Side,
    pub gun: &'static str,
    pub crew: u8,
    pub shield: f32,
    /// manhandling speed m/s
    pub mv: f32,
    pub apr: i32,
    pub her: i32,
    pub size: f32,
}
pub static TOWED: &[TowedGun] = &[
    TowedGun { id: "pak36", name: "3.7 cm PaK 36", side: Side::De, gun: "pak36", crew: 4, shield: 5., mv: 0.7, apr: 40, her: 20, size: 3.4 },
    TowedGun { id: "pak38", name: "5 cm PaK 38", side: Side::De, gun: "pak38", crew: 4, shield: 8., mv: 0.5, apr: 35, her: 20, size: 4.0 },
    TowedGun { id: "pak40", name: "7.5 cm PaK 40", side: Side::De, gun: "pak40", crew: 5, shield: 8., mv: 0.35, apr: 30, her: 25, size: 5.0 },
    TowedGun { id: "flak36", name: "8.8 cm Flak 36", side: Side::De, gun: "flak36", crew: 7, shield: 10., mv: 0.0, apr: 30, her: 30, size: 7.0 },
    TowedGun { id: "m37", name: "45 mm AT gun M1937", side: Side::Su, gun: "m37", crew: 4, shield: 7., mv: 0.7, apr: 35, her: 30, size: 3.9 },
    TowedGun { id: "zis3", name: "76 mm ZiS-3", side: Side::Su, gun: "zis3", crew: 5, shield: 8., mv: 0.4, apr: 25, her: 35, size: 6.0 },
    TowedGun { id: "zis2", name: "57 mm ZiS-2", side: Side::Su, gun: "zis2", crew: 5, shield: 8., mv: 0.4, apr: 35, her: 15, size: 6.0 },
];
pub fn towed(id: &str) -> &'static TowedGun {
    TOWED.iter().find(|g| g.id == id).expect(id)
}

pub struct SupportDef {
    pub id: &'static str,
    pub name: &'static str,
    pub shells: u32,
    pub spread: f32,
    pub he: He,
    pub delay: f32,
    pub interval: f32,
    pub heavy: bool,
    pub air: bool,
    pub ptab: bool,
}
macro_rules! sp {
    ($id:expr, $n:expr, $sh:expr, $sp:expr, $r:expr, $l:expr, $d:expr, $i:expr, $heavy:expr, $air:expr, $ptab:expr) => {
        SupportDef { id: $id, name: $n, shells: $sh, spread: $sp, he: He { r: $r, l: $l }, delay: $d, interval: $i, heavy: $heavy, air: $air, ptab: $ptab }
    };
}
pub static SUPPORT: &[SupportDef] = &[
    sp!("lefh18", "10.5 cm leFH 18 battery", 14, 45., 16., 0.32, 28., 1.1, false, false, false),
    sp!("mrs18", "21 cm Mörser 18 fire", 6, 40., 24., 0.5, 35., 3., true, false, false),
    sp!("nebel", "15 cm Nebelwerfer 41 salvo", 12, 60., 15., 0.32, 25., 0.25, false, false, false),
    sp!("stuka", "Ju 87 Stuka dive-bombing", 3, 22., 26., 0.55, 40., 3., true, true, false),
    sp!("m30", "122 mm M-30 howitzer battery", 14, 45., 16., 0.34, 30., 1.1, false, false, false),
    sp!("ml20", "152 mm ML-20 battery", 8, 45., 19., 0.42, 35., 2., true, false, false),
    sp!("katyusha", "BM-13 Katyusha salvo", 16, 75., 14., 0.32, 25., 0.2, false, false, false),
    sp!("il2", "Il-2 Shturmovik, PTAB bomblets", 36, 45., 3., 0.25, 40., 0.08, false, true, true),
    sp!("barrage", "Front artillery preparation", 24, 90., 16., 0.36, 20., 0.6, true, false, false),
];
pub fn support(id: &str) -> &'static SupportDef {
    SUPPORT.iter().find(|s| s.id == id).expect(id)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Inf,
    Mortar,
    Gun,
    Veh,
}

pub struct TeamDef {
    pub id: &'static str,
    pub name: &'static str,
    pub short: &'static str,
    pub side: Side,
    pub kind: Kind,
    pub men: &'static [(&'static str, &'static str)],
    pub gren: u8,
    pub smoke: u8,
    pub at: Option<(&'static str, u8)>,
    pub lead: bool,
    pub sniper: bool,
    pub mortar: Option<&'static str>,
    pub tgun: Option<&'static str>,
}
const T0: TeamDef = TeamDef { id: "", name: "", short: "", side: Side::De, kind: Kind::Inf, men: &[], gren: 2, smoke: 0, at: None, lead: false, sniper: false, mortar: None, tgun: None };

pub static TEAMS: &[TeamDef] = &[
    // ---------------- German
    TeamDef { id: "g_rifle41", name: "Schützengruppe", short: "Rifle Squad", men: &[("mp40", "Gruppenführer"), ("mg34", "MG gunner"), ("kar98k", "MG assistant"), ("kar98k", "Ammo bearer"), ("kar98k", "Rifleman"), ("kar98k", "Rifleman"), ("kar98k", "Rifleman"), ("kar98k", "Deputy leader")], smoke: 1, ..T0 },
    TeamDef { id: "g_rifle42", name: "Schützengruppe", short: "Rifle Squad", men: &[("mp40", "Gruppenführer"), ("mg42", "MG gunner"), ("kar98k", "MG assistant"), ("kar98k", "Ammo bearer"), ("kar98k", "Rifleman"), ("kar98k", "Rifleman"), ("kar98k", "Rifleman"), ("mp40", "Deputy leader")], smoke: 1, ..T0 },
    TeamDef { id: "g_rifle44", name: "Grenadiergruppe", short: "Grenadier Squad", men: &[("mp40", "Gruppenführer"), ("mg42", "MG gunner"), ("kar98k", "MG assistant"), ("g43", "Rifleman"), ("kar98k", "Rifleman"), ("kar98k", "Rifleman"), ("stg44", "Deputy leader")], smoke: 1, at: Some(("pf30", 2)), ..T0 },
    TeamDef { id: "g_pzgren", name: "Panzergrenadiergruppe", short: "Panzergrenadiers", men: &[("mp40", "Gruppenführer"), ("mg42", "MG gunner"), ("kar98k", "MG assistant"), ("kar98k", "Rifleman"), ("kar98k", "Rifleman"), ("kar98k", "Rifleman"), ("mp40", "Rifleman"), ("kar98k", "Deputy leader")], gren: 3, smoke: 2, at: Some(("ladung", 1)), ..T0 },
    TeamDef { id: "g_sturm45", name: "Sturmgruppe", short: "Assault Squad", men: &[("stg44", "Gruppenführer"), ("mg42", "MG gunner"), ("kar98k", "MG assistant"), ("stg44", "Rifleman"), ("stg44", "Rifleman"), ("stg44", "Rifleman"), ("kar98k", "Rifleman"), ("stg44", "Deputy leader")], gren: 3, smoke: 2, at: Some(("pf60", 3)), ..T0 },
    TeamDef { id: "g_volks", name: "Volkssturm-Gruppe", short: "Volkssturm", men: &[("mp40", "Gruppenführer"), ("kar98k", "Volkssturmmann"), ("kar98k", "Volkssturmmann"), ("kar98k", "Volkssturmmann"), ("kar98k", "Volkssturmmann"), ("kar98k", "Volkssturmmann"), ("kar98k", "Volkssturmmann"), ("kar98k", "Volkssturmmann")], gren: 1, at: Some(("pf60", 4)), ..T0 },
    TeamDef { id: "g_pioneer", name: "Pioniergruppe", short: "Pioneers", men: &[("mp40", "Gruppenführer"), ("flamm41", "Flamethrower"), ("kar98k", "Flame assistant"), ("mp40", "Pioneer"), ("kar98k", "Pioneer"), ("kar98k", "Pioneer")], gren: 4, smoke: 2, at: Some(("ladung", 2)), ..T0 },
    TeamDef { id: "g_hmg41", name: "s.MG-Trupp", short: "Heavy MG", men: &[("mg34t", "MG gunner"), ("kar98k", "MG assistant"), ("kar98k", "Ammo bearer")], gren: 1, ..T0 },
    TeamDef { id: "g_hmg", name: "s.MG-Trupp", short: "Heavy MG", men: &[("mg42t", "MG gunner"), ("kar98k", "MG assistant"), ("kar98k", "Ammo bearer")], gren: 1, ..T0 },
    TeamDef { id: "g_sniper", name: "Scharfschütze", short: "Sniper", men: &[("kar98zf", "Sniper")], gren: 1, sniper: true, ..T0 },
    TeamDef { id: "g_pzb", name: "Panzerbüchsen-Trupp", short: "AT Rifle", men: &[("pzb39", "Gunner"), ("kar98k", "Assistant")], gren: 1, ..T0 },
    TeamDef { id: "g_schreck", name: "Panzerschreck-Trupp", short: "Panzerschreck", men: &[("pschreck", "Gunner"), ("kar98k", "Loader")], gren: 1, ..T0 },
    TeamDef { id: "g_hq", name: "Zugtrupp", short: "Platoon HQ", men: &[("mp40", "Zugführer"), ("kar98k", "Messenger"), ("kar98k", "Messenger")], smoke: 2, lead: true, ..T0 },
    TeamDef { id: "g_mortar", name: "Granatwerfer-Trupp", short: "8 cm Mortar", kind: Kind::Mortar, mortar: Some("grw34"), men: &[("p08", "Gunner"), ("kar98k", "Loader"), ("kar98k", "Ammo bearer")], gren: 0, ..T0 },
    TeamDef { id: "g_lmortar", name: "le.Granatwerfer-Trupp", short: "5 cm Mortar", kind: Kind::Mortar, mortar: Some("legrw36"), men: &[("p08", "Gunner"), ("kar98k", "Loader")], gren: 0, ..T0 },
    TeamDef { id: "g_pak36", name: "PaK 36", short: "3.7 cm PaK", kind: Kind::Gun, tgun: Some("pak36"), ..T0 },
    TeamDef { id: "g_pak38", name: "PaK 38", short: "5 cm PaK", kind: Kind::Gun, tgun: Some("pak38"), ..T0 },
    TeamDef { id: "g_pak40", name: "PaK 40", short: "7.5 cm PaK", kind: Kind::Gun, tgun: Some("pak40"), ..T0 },
    TeamDef { id: "g_flak88", name: "Flak 36", short: "8.8 cm Flak", kind: Kind::Gun, tgun: Some("flak36"), ..T0 },
    // ---------------- Soviet
    TeamDef { id: "s_rifle41", name: "Strelkovoe otdelenie", short: "Rifle Squad", side: Side::Su, men: &[("svt40", "Squad leader"), ("dp28", "DP gunner"), ("mosin", "Assistant gunner"), ("mosin", "Rifleman"), ("mosin", "Rifleman"), ("mosin", "Rifleman"), ("mosin", "Rifleman"), ("mosin", "Rifleman"), ("svt40", "Rifleman")], at: Some(("molotov", 2)), ..T0 },
    TeamDef { id: "s_rifle42", name: "Strelkovoe otdelenie", short: "Rifle Squad", side: Side::Su, men: &[("ppsh41", "Squad leader"), ("dp28", "DP gunner"), ("mosin", "Assistant gunner"), ("mosin", "Rifleman"), ("mosin", "Rifleman"), ("ppsh41", "Rifleman"), ("mosin", "Rifleman"), ("mosin", "Rifleman"), ("mosin", "Rifleman")], at: Some(("rpg40", 1)), ..T0 },
    TeamDef { id: "s_rifle43", name: "Strelkovoe otdelenie", short: "Rifle Squad", side: Side::Su, men: &[("ppsh41", "Squad leader"), ("dp28", "DP gunner"), ("mosin", "Assistant gunner"), ("ppsh41", "Rifleman"), ("mosin", "Rifleman"), ("ppsh41", "Rifleman"), ("mosin", "Rifleman"), ("mosin", "Rifleman"), ("mosin", "Rifleman")], smoke: 1, at: Some(("rpg43", 1)), ..T0 },
    TeamDef { id: "s_guards", name: "Gvardeyskoe otdelenie", short: "Guards Squad", side: Side::Su, men: &[("ppsh41", "Squad leader"), ("dp28", "DP gunner"), ("mosin", "Assistant gunner"), ("ppsh41", "Guardsman"), ("ppsh41", "Guardsman"), ("mosin", "Guardsman"), ("mosin", "Guardsman"), ("svt40", "Guardsman")], gren: 3, at: Some(("rpg40", 1)), ..T0 },
    TeamDef { id: "s_guards45", name: "Gvardeyskoe otdelenie", short: "Guards Squad", side: Side::Su, men: &[("ppsh41", "Squad leader"), ("dp28", "DP gunner"), ("mosin", "Assistant gunner"), ("ppsh41", "Guardsman"), ("ppsh41", "Guardsman"), ("ppsh41", "Guardsman"), ("mosin", "Guardsman"), ("pps43", "Guardsman")], gren: 3, smoke: 1, at: Some(("rpg43", 2)), ..T0 },
    TeamDef { id: "s_smg", name: "Otdelenie avtomatchikov", short: "SMG Squad", side: Side::Su, men: &[("ppsh41", "Squad leader"), ("ppsh41", "Avtomatchik"), ("ppsh41", "Avtomatchik"), ("ppsh41", "Avtomatchik"), ("ppsh41", "Avtomatchik"), ("ppsh41", "Avtomatchik"), ("ppsh41", "Avtomatchik")], gren: 3, at: Some(("rpg40", 1)), ..T0 },
    TeamDef { id: "s_assault", name: "Shturmovaya gruppa", short: "Assault Group", side: Side::Su, men: &[("ppsh41", "Group leader"), ("roks3", "Flamethrower"), ("pps43", "Sapper"), ("pps43", "Sapper"), ("ppsh41", "Sapper"), ("dp28", "DP gunner"), ("ppsh41", "Sapper")], gren: 4, smoke: 2, at: Some(("rpg43", 2)), ..T0 },
    TeamDef { id: "s_maxim", name: "Pulemyotny raschet", short: "Maxim MG", side: Side::Su, men: &[("maxim", "Gunner"), ("mosin", "Assistant"), ("mosin", "Ammo bearer")], gren: 1, ..T0 },
    TeamDef { id: "s_sg43", name: "Pulemyotny raschet", short: "SG-43 MG", side: Side::Su, men: &[("sg43", "Gunner"), ("mosin", "Assistant"), ("mosin", "Ammo bearer")], gren: 1, ..T0 },
    TeamDef { id: "s_ptrd", name: "Raschet PTR", short: "PTRD Team", side: Side::Su, men: &[("ptrd", "Gunner"), ("mosin", "Assistant")], gren: 1, ..T0 },
    TeamDef { id: "s_sniper", name: "Snaiper", short: "Sniper", side: Side::Su, men: &[("mosinpu", "Sniper")], gren: 1, sniper: true, ..T0 },
    TeamDef { id: "s_hq41", name: "Komandir i politruk", short: "Company HQ", side: Side::Su, men: &[("tt33", "Company commander"), ("svt40", "Politruk"), ("mosin", "Runner")], lead: true, ..T0 },
    TeamDef { id: "s_hq", name: "Komandir roty", short: "Company HQ", side: Side::Su, men: &[("ppsh41", "Company commander"), ("ppsh41", "Deputy (political)"), ("mosin", "Runner")], smoke: 1, lead: true, ..T0 },
    TeamDef { id: "s_mortar", name: "Minomyotny raschet", short: "82 mm Mortar", side: Side::Su, kind: Kind::Mortar, mortar: Some("bm37"), men: &[("tt33", "Gunner"), ("mosin", "Loader"), ("mosin", "Ammo bearer")], gren: 0, ..T0 },
    TeamDef { id: "s_lmortar", name: "Minomyotny raschet", short: "50 mm Mortar", side: Side::Su, kind: Kind::Mortar, mortar: Some("rm40"), men: &[("tt33", "Gunner"), ("mosin", "Loader")], gren: 0, ..T0 },
    TeamDef { id: "s_45mm", name: "45-mm PTO", short: "45 mm AT Gun", side: Side::Su, kind: Kind::Gun, tgun: Some("m37"), ..T0 },
    TeamDef { id: "s_zis3", name: "ZiS-3", short: "76 mm Gun", side: Side::Su, kind: Kind::Gun, tgun: Some("zis3"), ..T0 },
    TeamDef { id: "s_zis2", name: "ZiS-2", short: "57 mm AT Gun", side: Side::Su, kind: Kind::Gun, tgun: Some("zis2"), ..T0 },
    // crews of knocked-out vehicles / guns
    TeamDef { id: "g_crew", name: "Besatzung", short: "Crew", men: &[], gren: 0, ..T0 },
    TeamDef { id: "s_crew", name: "Ekipazh", short: "Crew", side: Side::Su, men: &[], gren: 0, ..T0 },
];
pub fn team(id: &str) -> Option<&'static TeamDef> {
    TEAMS.iter().find(|t| t.id == id)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Exp {
    Green,
    Regular,
    Veteran,
    Elite,
}
impl Exp {
    pub fn name(self) -> &'static str {
        match self {
            Exp::Green => "Green",
            Exp::Regular => "Regular",
            Exp::Veteran => "Veteran",
            Exp::Elite => "Elite",
        }
    }
    pub fn morale(self) -> f32 {
        match self {
            Exp::Green => 55.,
            Exp::Regular => 70.,
            Exp::Veteran => 84.,
            Exp::Elite => 94.,
        }
    }
    pub fn acc(self) -> f32 {
        match self {
            Exp::Green => 0.8,
            Exp::Regular => 1.0,
            Exp::Veteran => 1.15,
            Exp::Elite => 1.25,
        }
    }
    pub fn supp(self) -> f32 {
        match self {
            Exp::Green => 1.3,
            Exp::Regular => 1.0,
            Exp::Veteran => 0.8,
            Exp::Elite => 0.65,
        }
    }
}

pub static NAMES_DE: &[&str] = &[
    "Becker", "Schulz", "Hoffmann", "Koch", "Richter", "Klein", "Wolf", "Schröder", "Neumann", "Schwarz", "Zimmermann", "Braun", "Krüger", "Hartmann", "Lange", "Werner", "Krause", "Lehmann", "Köhler", "Maier", "Walter", "Huber", "Kaiser", "Fuchs", "Peters", "Lang", "Scholz", "Möller", "Weiß", "Jung", "Hahn", "Vogel", "Friedrich", "Keller", "Günther", "Frank", "Berger", "Winkler", "Roth", "Beck", "Lorenz", "Baumann", "Franke", "Albrecht", "Schuster", "Simon", "Ludwig", "Böhm", "Winter", "Kraus", "Martin", "Schumacher", "Haas", "Sommer", "Graf", "Brandt", "Dietrich", "Engel", "Pohl", "Kuhn", "Busch", "Horn", "Bergmann", "Pfeiffer", "Voigt", "Sauer", "Arnold", "Ernst", "Seidel", "Thiele",
];
pub static NAMES_SU: &[&str] = &[
    "Ivanov", "Smirnov", "Kuznetsov", "Popov", "Vasiliev", "Petrov", "Sokolov", "Mikhailov", "Novikov", "Fyodorov", "Morozov", "Volkov", "Alekseev", "Lebedev", "Semyonov", "Yegorov", "Pavlenko", "Kozlov", "Stepanov", "Nikolaev", "Orlov", "Andreev", "Makarov", "Nikitin", "Zakharov", "Solovyov", "Borisov", "Yakovlev", "Grigoriev", "Romanov", "Vorobyov", "Sergeev", "Frolov", "Aleksandrov", "Dmitriev", "Korolev", "Gusev", "Kiselev", "Ilyin", "Maksimov", "Polyakov", "Sorokin", "Vinogradov", "Kovalyov", "Belov", "Medvedev", "Antonov", "Tarasov", "Baranov", "Filippov", "Komarov", "Davydov", "Belyaev", "Gerasimov", "Bogdanov", "Osipov", "Sidorov", "Matveev", "Titov", "Markov", "Mironov", "Krylov", "Kulikov", "Karpov", "Melnikov", "Denisov", "Gavrilov", "Tikhonov", "Kazakov", "Abdullaev", "Nurmagambetov", "Shevchenko", "Bondarenko", "Kovalenko", "Tkachenko", "Gurgenidze", "Petrosyan", "Rakhimov",
];
pub fn names(s: Side) -> &'static [&'static str] {
    match s {
        Side::De => NAMES_DE,
        Side::Su => NAMES_SU,
    }
}
