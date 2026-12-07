//! The ten Eastern Front battles: maps, forces, objectives and briefings.

use crate::data::*;
use crate::terrain::Ter::*;
use crate::terrain::*;
use crate::util::*;

/// name, x, y, value, initial owner
pub struct Obj(pub &'static str, pub f32, pub f32, pub u32, pub Option<Side>);
/// x, y, w, h
pub struct Zone(pub f32, pub f32, pub f32, pub f32);
/// team or vehicle id, experience, count
pub struct F(pub &'static str, pub Exp, pub u8);

pub struct Scenario {
    pub name: &'static str,
    pub date: &'static str,
    pub place: &'static str,
    pub w: f32,
    pub h: f32,
    pub season: Season,
    pub history: &'static str,
    pub brief_de: &'static str,
    pub brief_su: &'static str,
    pub attacker: Side,
    pub minutes: f32,
    pub objs: &'static [Obj],
    pub zones: [&'static [Zone]; 2],
    pub forces: [&'static [F]; 2],
    pub support: [&'static [(&'static str, u8)]; 2],
    pub build: fn(&mut Map, &mut Rng),
    pub seed: u32,
}

impl Scenario {
    pub fn make_map(&self) -> Map {
        let mut m = Map::new(self.w, self.h, self.season, self.seed);
        let mut r = Rng::new(self.seed);
        (self.build)(&mut m, &mut r);
        m.finalize();
        m
    }
    pub fn in_zone(&self, side: Side, p: Vec2) -> bool {
        self.zones[side.idx()].iter().any(|z| p.x >= z.0 && p.y >= z.1 && p.x <= z.0 + z.2 && p.y <= z.1 + z.3)
    }
    pub fn zone_center(&self, side: Side) -> Vec2 {
        let z = &self.zones[side.idx()];
        let mut c = Vec2::ZERO;
        let mut a = 0.0;
        for r in z.iter() {
            let ar = r.2 * r.3;
            c += vec2(r.0 + r.2 * 0.5, r.1 + r.3 * 0.5) * ar;
            a += ar;
        }
        c / a.max(1.0)
    }
}

fn v(x: f32, y: f32) -> Vec2 {
    vec2(x, y)
}

use Exp::*;
use Side::*;

pub static SCENARIOS: &[Scenario] = &[
    // ------------------------------------------------------------------ 1
    Scenario {
        name: "Brest Fortress",
        date: "22 June 1941",
        place: "Brest-Litovsk, Byelorussian SSR",
        w: 560.,
        h: 420.,
        season: Season::Summer,
        history: "At 04:15 on the first morning of Operation Barbarossa, German artillery opened on the 19th-century citadel at Brest. The 45th Infantry Division expected to take it by noon. Instead, cut-off soldiers of the 6th and 42nd Rifle Divisions, border guards and NKVD troops fought on in the ring barracks, the Kholm and Terespol gates and the garrison club in the old church. The Eastern Fort held until 29 June; isolated resistance went on for weeks.",
        brief_de: "45. Infanterie-Division. Cross the Bug at the Terespol bridge and the Mukhavets at the Kholm bridge, using assault boats where you must. Take the gates, then the garrison club and the White Palace. Pioneers with flamethrowers will be needed against the barracks. Heavy mortar fire is on call.",
        brief_su: "The garrison is surrounded and has no orders. Hold the Kholm and Terespol gates, the garrison club and the White Palace. The enemy must cross open water and bridges under your guns. There is no artillery and no relief coming.",
        attacker: De,
        minutes: 25.,
        objs: &[
            Obj("Terespol Gate", 180., 205., 2, Some(Su)),
            Obj("Kholm Gate", 340., 365., 2, Some(Su)),
            Obj("Garrison Club", 330., 160., 3, Some(Su)),
            Obj("White Palace", 270., 240., 2, Some(Su)),
            Obj("Engineering Directorate", 415., 250., 1, Some(Su)),
        ],
        zones: [&[Zone(0., 0., 26., 420.), Zone(0., 400., 560., 20.)], &[Zone(62., 0., 498., 372.)]],
        forces: [
            &[F("g_rifle41", Regular, 7), F("g_pioneer", Veteran, 2), F("g_hmg41", Regular, 2), F("g_mortar", Regular, 2), F("g_pak36", Regular, 1), F("g_sniper", Veteran, 1), F("g_hq", Regular, 1)],
            &[F("s_rifle41", Veteran, 4), F("s_rifle41", Regular, 2), F("s_maxim", Regular, 2), F("s_45mm", Regular, 1), F("s_lmortar", Regular, 1), F("s_sniper", Regular, 1), F("s_hq41", Veteran, 1)],
        ],
        support: [&[("mrs18", 1), ("nebel", 1), ("lefh18", 1)], &[]],
        build: build_brest,
        seed: 1941_0622,
    },
    // ------------------------------------------------------------------ 2
    Scenario {
        name: "Dubosekovo Junction",
        date: "16 November 1941",
        place: "Volokolamsk Highway, west of Moscow",
        w: 640.,
        h: 460.,
        season: Season::Winter,
        history: "As Operation Typhoon resumed its drive on Moscow, the 2nd Panzer Division struck the 1075th Rifle Regiment of Panfilov's 316th Rifle Division at the Dubosekovo railway halt. The riflemen fought from snow trenches with anti-tank rifles, grenades and bottles of petrol. The action became the legend of the 28 Panfilov Guardsmen. Postwar inquiries found that story embellished, but the division's stand on the Volokolamsk road was real and costly.",
        brief_de: "2. Panzer-Division. The road to Moscow runs past this railway halt. Break the Soviet trench line along the embankment, take the halt and the Petelino heights, and push on to Nelidovo. Their rifles cannot hurt your panzers, but watch for anti-tank rifles and the 45 mm gun.",
        brief_su: "1075th Rifle Regiment. Not a step back. Hold the railway crossing, the Dubosekovo halt, the Petelino heights and Nelidovo village. Let the tanks come close: PTRD rifles at their sides, Molotovs on their engine decks.",
        attacker: De,
        minutes: 25.,
        objs: &[
            Obj("Railway Crossing", 300., 212., 2, Some(Su)),
            Obj("Dubosekovo Halt", 395., 228., 3, Some(Su)),
            Obj("Petelino Heights", 330., 370., 2, Some(Su)),
            Obj("Nelidovo", 565., 330., 2, Some(Su)),
        ],
        zones: [&[Zone(0., 0., 90., 460.)], &[Zone(250., 0., 390., 460.)]],
        forces: [
            &[F("pz3h", Veteran, 2), F("pz4f1", Veteran, 1), F("pz2f", Regular, 1), F("sdkfz251", Regular, 1), F("g_rifle41", Veteran, 5), F("g_hmg41", Regular, 1), F("g_mortar", Regular, 1), F("g_hq", Veteran, 1)],
            &[F("s_rifle41", Veteran, 5), F("s_ptrd", Veteran, 4), F("s_maxim", Regular, 2), F("s_45mm", Regular, 1), F("s_hq41", Veteran, 1)],
        ],
        support: [&[("lefh18", 2)], &[("m30", 1)]],
        build: build_dubosekovo,
        seed: 1941_1116,
    },
    // ------------------------------------------------------------------ 3
    Scenario {
        name: "Pavlov's House",
        date: "October 1942",
        place: "9 January Square, Stalingrad",
        w: 480.,
        h: 420.,
        season: Season::Autumn,
        history: "In late September 1942 Sergeant Yakov Pavlov's platoon of the 42nd Guards Rifle Regiment, 13th Guards Rifle Division, seized a four-storey apartment block on 9 January Square, 300 metres from the Volga. With machine guns, anti-tank rifles and mortars, reinforced through a communication trench from the Gerhardt mill, the garrison held it for 58 days against repeated German assaults until the counter-offensive of November.",
        brief_de: "Clear the strongpoint on 9 January Square. The Soviets hold the long apartment block, the burnt-out Zabolotny house and the mill behind. Your start line is the Milk House across the square. Pioneers and the assault gun must do the close work. Stukas are on call.",
        brief_su: "Hold the house. Pavlov's House, Zabolotny's house and the Gerhardt mill must not fall. The square in front is a killing ground: let them come across it. The guns on the east bank of the Volga will answer your calls.",
        attacker: De,
        minutes: 25.,
        objs: &[
            Obj("Pavlov's House", 327., 220., 3, Some(Su)),
            Obj("Zabolotny House", 327., 82., 2, Some(Su)),
            Obj("Gerhardt Mill", 395., 330., 2, Some(Su)),
            Obj("9 January Square", 225., 220., 1, None),
            Obj("Milk House", 108., 215., 2, Some(De)),
        ],
        zones: [&[Zone(0., 0., 145., 420.)], &[Zone(305., 0., 135., 420.)]],
        forces: [
            &[F("g_rifle42", Veteran, 6), F("g_pioneer", Veteran, 2), F("g_hmg", Veteran, 2), F("g_mortar", Regular, 1), F("g_sniper", Veteran, 1), F("g_hq", Veteran, 1), F("stug3f", Veteran, 1), F("pz3l", Regular, 1)],
            &[F("s_guards", Veteran, 3), F("s_smg", Veteran, 1), F("s_maxim", Veteran, 2), F("s_ptrd", Veteran, 2), F("s_lmortar", Regular, 1), F("s_sniper", Elite, 1), F("s_45mm", Regular, 1), F("s_hq", Veteran, 1)],
        ],
        support: [&[("stuka", 1), ("lefh18", 1)], &[("m30", 2)]],
        build: build_pavlov,
        seed: 1942_1001,
    },
    // ------------------------------------------------------------------ 4
    Scenario {
        name: "The Tractor Factory",
        date: "14 October 1942",
        place: "Dzerzhinsky Tractor Works, northern Stalingrad",
        w: 640.,
        h: 480.,
        season: Season::Autumn,
        history: "On 14 October Paulus threw the 14th Panzer, 305th and 389th Infantry Divisions at the Stalingrad Tractor Factory, which had been building T-34s until weeks before. After the heaviest Luftwaffe bombing of the battle, German tanks and infantry broke into the halls, held by Zholudev's 37th Guards Rifle Division. The Guards fought in the workshops until the division was nearly wiped out. By the next day the factory was in German hands and the 62nd Army was split.",
        brief_de: "Take the tractor works. Break through the main gate, clear the assembly hall and the foundry, and seize the rail yard between them. The workers' settlement covers your flank. Stukas will soften the halls before you go in.",
        brief_su: "37th Guards Rifle Division. Hold the factory. Keep the main gate, the halls and the rail yard. Two T-34s from the last production run are crewed by factory workers. Katyushas are on call from across the river.",
        attacker: De,
        minutes: 30.,
        objs: &[
            Obj("Main Gate", 236., 240., 2, Some(Su)),
            Obj("Workers' Settlement", 160., 360., 1, Some(Su)),
            Obj("Assembly Hall", 400., 160., 3, Some(Su)),
            Obj("Rail Yard", 330., 262., 1, Some(Su)),
            Obj("Foundry", 420., 350., 2, Some(Su)),
        ],
        zones: [&[Zone(0., 0., 70., 480.)], &[Zone(130., 0., 465., 480.)]],
        forces: [
            &[F("pz3l", Veteran, 1), F("pz4g", Veteran, 2), F("stug3f", Veteran, 1), F("g_rifle42", Veteran, 6), F("g_pioneer", Veteran, 2), F("g_hmg", Regular, 2), F("g_mortar", Regular, 2), F("g_hq", Veteran, 1)],
            &[F("s_guards", Veteran, 4), F("s_smg", Veteran, 2), F("s_maxim", Regular, 2), F("s_ptrd", Regular, 2), F("s_45mm", Regular, 1), F("s_zis3", Regular, 1), F("s_mortar", Regular, 1), F("s_hq", Veteran, 1), F("t34_41", Green, 1)],
        ],
        support: [&[("stuka", 2), ("lefh18", 1)], &[("katyusha", 1), ("m30", 1)]],
        build: build_tractor,
        seed: 1942_1014,
    },
    // ------------------------------------------------------------------ 5
    Scenario {
        name: "Rzhev: Operation Mars",
        date: "25 November 1942",
        place: "Vazuza river, Rzhev salient",
        w: 640.,
        h: 480.,
        season: Season::Winter,
        history: "While Operation Uranus encircled Stalingrad, Zhukov launched Operation Mars against the Rzhev salient. The 20th Army attacked west across the frozen Vazuza in fog and snow into the German 102nd Infantry Division's fortified villages. Bolshoye and Maloye Kropotovo changed hands repeatedly. The Soviets cut the Rzhev–Sychevka road only briefly. German reserves sealed the breach, and Mars cost the Red Army about 100,000 dead.",
        brief_de: "102. Infanterie-Division. Hold the river line and the villages of Bolshoye and Maloye Kropotovo. The Sychevka road behind you must stay open. A few Panzer IIIs are in reserve for counter-attacks.",
        brief_su: "20th Army. Cross the Vazuza ice and the bridges, break the German trench line, take both Kropotovo villages and cut the Rzhev–Sychevka road. The KV and T-34s must use the bridges: the ice will not take them.",
        attacker: Su,
        minutes: 30.,
        objs: &[
            Obj("River Trenches", 408., 255., 1, Some(De)),
            Obj("Bolshoye Kropotovo", 230., 152., 3, Some(De)),
            Obj("Maloye Kropotovo", 245., 378., 2, Some(De)),
            Obj("Sychevka Road", 62., 262., 2, Some(De)),
        ],
        zones: [&[Zone(0., 0., 430., 480.)], &[Zone(520., 0., 120., 480.)]],
        forces: [
            &[F("g_rifle42", Regular, 5), F("g_hmg", Regular, 3), F("g_pak40", Regular, 1), F("g_pak38", Regular, 1), F("g_mortar", Regular, 2), F("g_sniper", Veteran, 1), F("g_hq", Regular, 1), F("pz3l", Veteran, 2), F("pz4g", Veteran, 1)],
            &[F("s_rifle42", Green, 4), F("s_rifle42", Regular, 4), F("s_smg", Regular, 2), F("s_maxim", Regular, 2), F("s_mortar", Regular, 2), F("s_hq", Regular, 1), F("t34_41", Regular, 3), F("kv1", Regular, 1)],
        ],
        support: [&[("lefh18", 1)], &[("katyusha", 1), ("m30", 2)]],
        build: build_rzhev,
        seed: 1942_1125,
    },
    // ------------------------------------------------------------------ 6
    Scenario {
        name: "Prokhorovka",
        date: "12 July 1943",
        place: "Hill 252.2 and Oktyabrsky State Farm, Kursk salient",
        w: 900.,
        h: 600.,
        season: Season::Summer,
        history: "On the morning of 12 July, Rotmistrov's 5th Guards Tank Army counter-attacked II SS Panzer Corps across the wheat fields west of Prokhorovka. The 29th Tank Corps charged the Leibstandarte on Hill 252.2. Its T-34s and T-70s closed the range on the Tigers and Panzer IVs, and many crashed into their own anti-tank ditch on the slope. Soviet tank losses were very heavy, but the German advance on Prokhorovka was stopped.",
        brief_de: "Leibstandarte SS Adolf Hitler. You hold Hill 252.2 and the Oktyabrsky state farm, taken yesterday. A large Soviet tank force is massing to the east. Your Tigers out-range anything they have: kill them at distance before they close.",
        brief_su: "29th Tank Corps. Attack at full speed. Close the range before the Tigers can pick you off, take Hill 252.2 and the state farm, and secure the railway embankment. Mind the anti-tank ditch on the slope. Il-2s with PTAB bomblets are available.",
        attacker: Su,
        minutes: 30.,
        objs: &[
            Obj("Hill 252.2", 420., 300., 3, Some(De)),
            Obj("Oktyabrsky State Farm", 625., 205., 2, Some(De)),
            Obj("Railway Embankment", 700., 392., 1, None),
            Obj("Psel Bank", 300., 72., 1, None),
        ],
        zones: [&[Zone(0., 0., 480., 600.), Zone(575., 160., 110., 95.)], &[Zone(800., 0., 100., 600.)]],
        forces: [
            &[F("tiger1", Elite, 2), F("pz4h", Veteran, 2), F("stug3g", Veteran, 1), F("marder3", Regular, 1), F("g_pak40", Veteran, 1), F("g_pzgren", Veteran, 4), F("g_hmg", Veteran, 1), F("g_mortar", Regular, 1), F("g_hq", Veteran, 1)],
            &[F("t34_43", Veteran, 8), F("t70", Regular, 4), F("su76m", Regular, 1), F("s_rifle43", Veteran, 6), F("s_smg", Regular, 2), F("s_ptrd", Regular, 1), F("s_maxim", Regular, 1), F("s_hq", Regular, 1)],
        ],
        support: [&[("nebel", 1), ("stuka", 1)], &[("katyusha", 1), ("il2", 2)]],
        build: build_prokhorovka,
        seed: 1943_0712,
    },
    // ------------------------------------------------------------------ 7
    Scenario {
        name: "Dnieper: Bukrin Bridgehead",
        date: "24 September 1943",
        place: "Velykyi Bukryn bend, south of Kiev",
        w: 640.,
        h: 520.,
        season: Season::Autumn,
        history: "Racing the retreating Germans to the Dnieper, forward detachments of the 3rd Guards Tank Army and 40th Army crossed the river on boats, rafts and anything that floated at the Bukrin bend. They clung to a strip of beach under steep bluffs cut by ravines. The airborne drop meant to widen the bridgehead around Grigorovka went badly wrong. German panzer and infantry divisions sealed the heights, and the Bukrin bridgehead never broke out.",
        brief_de: "19. Panzer-Division. Russians are on the beach below the heights. Hold the bluff crest, both ravine heads and Grigorovka village. Use the Panzer IVs and the assault gun to throw them back into the river.",
        brief_su: "Forward detachment. We are across. Climb the bluffs through the two ravines, take the crest and Grigorovka before German armour arrives. Two T-34s have been ferried over. The guns on the east bank will support you.",
        attacker: Su,
        minutes: 30.,
        objs: &[
            Obj("Landing Beach", 456., 300., 1, Some(Su)),
            Obj("North Ravine Head", 318., 125., 2, Some(De)),
            Obj("South Ravine Head", 328., 402., 2, Some(De)),
            Obj("Bluff Crest", 335., 262., 1, Some(De)),
            Obj("Grigorovka", 200., 255., 3, Some(De)),
        ],
        zones: [&[Zone(0., 0., 350., 520.)], &[Zone(432., 0., 46., 520.)]],
        forces: [
            &[F("g_rifle42", Regular, 5), F("g_hmg", Regular, 2), F("g_pak40", Regular, 1), F("g_mortar", Regular, 1), F("g_sniper", Veteran, 1), F("g_hq", Regular, 1), F("pz4h", Veteran, 2), F("stug3g", Veteran, 1)],
            &[F("s_rifle43", Regular, 6), F("s_smg", Veteran, 2), F("s_maxim", Regular, 2), F("s_ptrd", Regular, 2), F("s_45mm", Regular, 1), F("s_mortar", Regular, 2), F("s_hq", Regular, 1), F("t34_43", Regular, 2)],
        ],
        support: [&[("nebel", 1)], &[("m30", 2), ("katyusha", 1)]],
        build: build_dnieper,
        seed: 1943_0924,
    },
    // ------------------------------------------------------------------ 8
    Scenario {
        name: "Bobruisk: Operation Bagration",
        date: "24 June 1944",
        place: "Telusha, south-east of Bobruisk",
        w: 720.,
        h: 520.,
        season: Season::Summer,
        history: "Three years to the week after Barbarossa, the Red Army destroyed Army Group Centre. South of Bobruisk, Rokossovsky's 1st Belorussian Front attacked where the Germans thought the marshes impassable. Sappers laid corduroy roads, and infantry crossed the bog on improvised marsh shoes. Within days the 1st Guards Tank Corps had cut the Berezina crossings and the German 9th Army was encircled at Bobruisk.",
        brief_de: "9. Armee. The marshes on your southern flank are supposed to be impassable. Hold the road junction, Telusha, the causeway exit, and above all the Berezina bridge: it is the only way out.",
        brief_su: "65th Army with 1st Guards Tank Corps. Attack along the highway from the east while assault infantry crosses the marsh. T-34-85s can only use the log causeway through the bog. Seize the Berezina bridge to trap the German 9th Army.",
        attacker: Su,
        minutes: 30.,
        objs: &[
            Obj("Berezina Bridge", 62., 150., 3, Some(De)),
            Obj("Forest Edge", 220., 112., 1, Some(De)),
            Obj("Telusha", 360., 212., 2, Some(De)),
            Obj("Causeway Exit", 432., 312., 2, Some(De)),
            Obj("Road Junction", 515., 200., 1, Some(De)),
        ],
        zones: [&[Zone(70., 0., 460., 330.)], &[Zone(640., 0., 80., 520.), Zone(150., 478., 570., 42.)]],
        forces: [
            &[F("g_rifle44", Regular, 3), F("g_rifle44", Green, 2), F("g_hmg", Regular, 2), F("g_pak40", Regular, 1), F("g_schreck", Regular, 1), F("g_mortar", Regular, 1), F("g_hq", Regular, 1), F("stug3g", Regular, 2), F("pz4h", Regular, 1)],
            &[F("s_rifle43", Regular, 5), F("s_smg", Veteran, 2), F("s_assault", Veteran, 1), F("s_maxim", Regular, 1), F("s_sniper", Veteran, 1), F("s_mortar", Regular, 2), F("s_hq", Regular, 1), F("t34_85", Regular, 3), F("su76m", Regular, 1), F("isu152", Regular, 1)],
        ],
        support: [&[("lefh18", 1)], &[("katyusha", 1), ("il2", 1), ("ml20", 1)]],
        build: build_bobruisk,
        seed: 1944_0624,
    },
    // ------------------------------------------------------------------ 9
    Scenario {
        name: "Seelow Heights",
        date: "16 April 1945",
        place: "Oderbruch and Seelow, 70 km east of Berlin",
        w: 720.,
        h: 560.,
        season: Season::Spring,
        history: "The last natural barrier before Berlin. Zhukov opened the Berlin operation before dawn with a huge barrage and 143 searchlights meant to dazzle the defenders. The 8th Guards Army struggled across the waterlogged Oderbruch and the Hauptgraben canal. Busse's 9th Army, dug in on the escarpment, held for three days. The Seelow Heights fell on 18–19 April at the cost of some 30,000 Soviet dead.",
        brief_de: "9. Armee. This is the last line before Berlin. Hold the Hauptgraben bridge as long as you can, then the slopes, the station and Seelow itself. A Tiger II, the 8.8 cm Flak and every Panzerfaust you have must stop their armour.",
        brief_su: "8th Guards Army. The final offensive. Cross the Hauptgraben, climb the escarpment and take Seelow station and the town. IS-2s and the ISU-152 lead. The artillery preparation is yours to call.",
        attacker: Su,
        minutes: 35.,
        objs: &[
            Obj("Hauptgraben Bridge", 340., 300., 1, Some(De)),
            Obj("North Slope", 262., 140., 2, Some(De)),
            Obj("South Spur", 262., 462., 2, Some(De)),
            Obj("Seelow Station", 212., 290., 2, Some(De)),
            Obj("Seelow", 92., 272., 3, Some(De)),
        ],
        zones: [&[Zone(0., 0., 350., 560.)], &[Zone(630., 0., 90., 560.)]],
        forces: [
            &[F("g_rifle44", Regular, 4), F("g_volks", Regular, 2), F("g_hmg", Regular, 2), F("g_schreck", Regular, 2), F("g_flak88", Regular, 1), F("g_pak40", Regular, 1), F("g_mortar", Regular, 1), F("g_hq", Veteran, 1), F("tiger2", Veteran, 1), F("hetzer", Regular, 1)],
            &[F("s_guards45", Veteran, 5), F("s_assault", Veteran, 2), F("s_sg43", Regular, 1), F("s_mortar", Regular, 2), F("s_hq", Veteran, 1), F("t34_85", Veteran, 3), F("is2", Veteran, 2), F("isu152", Regular, 1)],
        ],
        support: [&[("lefh18", 1)], &[("barrage", 1), ("katyusha", 1), ("il2", 1)]],
        build: build_seelow,
        seed: 1945_0416,
    },
    // ------------------------------------------------------------------ 10
    Scenario {
        name: "The Reichstag",
        date: "30 April 1945",
        place: "Königsplatz, Berlin",
        w: 520.,
        h: 480.,
        season: Season::Spring,
        history: "On the night of 28–29 April the 150th and 171st Rifle Divisions of the 79th Rifle Corps rushed the half-demolished Moltke bridge over the Spree and stormed the Ministry of the Interior, \"Himmler's House\". On 30 April they crossed the Königsplatz, cratered and cut by a flooded tunnel excavation and covered by guns in the Kroll Opera. Waffen-SS, Volkssturm and sailors fought for the Reichstag room by room. A red banner went up on the roof late that night; the last defenders surrendered on 2 May.",
        brief_de: "Kampfgruppe Mohnke. You hold the Reichstag, the Kroll Opera and the Königsplatz. The Russians are in the Ministry across the square. Every Panzerfaust counts. There is no artillery left.",
        brief_su: "79th Rifle Corps, 3rd Shock Army. Raise the banner over the Reichstag. Cross the Königsplatz from the Ministry, suppress the Kroll Opera, and clear the building. Assault groups with flamethrowers lead. The IS-2s and ISU-152 fire point-blank.",
        attacker: Su,
        minutes: 35.,
        objs: &[
            Obj("Moltke Bridge", 122., 55., 1, Some(Su)),
            Obj("Ministry of the Interior", 130., 130., 1, Some(Su)),
            Obj("Kroll Opera", 150., 320., 2, Some(De)),
            Obj("Königsplatz", 330., 215., 1, Some(De)),
            Obj("Reichstag", 330., 420., 4, Some(De)),
        ],
        zones: [&[Zone(190., 180., 330., 300.), Zone(100., 280., 100., 95.)], &[Zone(0., 0., 520., 36.), Zone(90., 88., 125., 80.)]],
        forces: [
            &[F("g_sturm45", Veteran, 2), F("g_volks", Regular, 2), F("g_rifle44", Regular, 1), F("g_hmg", Regular, 1), F("g_schreck", Veteran, 2), F("g_flak88", Regular, 1), F("g_sniper", Veteran, 1), F("g_hq", Veteran, 1), F("stug3g", Veteran, 1)],
            &[F("s_assault", Elite, 5), F("s_guards45", Veteran, 4), F("s_smg", Veteran, 2), F("s_maxim", Regular, 1), F("s_sniper", Veteran, 1), F("s_zis3", Regular, 1), F("s_hq", Veteran, 1), F("is2", Veteran, 3), F("isu152", Regular, 1), F("su76m", Regular, 1)],
        ],
        support: [&[], &[("ml20", 2), ("katyusha", 2)]],
        build: build_reichstag,
        seed: 1945_0430,
    },
];

// ====================================================================== builders

fn build_brest(m: &mut Map, r: &mut Rng) {
    m.roughen(1.5, 0.01);
    // earth ramparts of the outer fortifications
    m.ridge(&[v(75., 10.), v(72., 365.)], 14., 4.);
    m.river(&[v(42., -10.), v(40., 100.), v(45., 205.), v(40., 300.), v(36., 430.)], 26., Water);
    m.river(&[v(30., 392.), v(150., 386.), v(260., 384.), v(380., 388.), v(480., 383.), v(570., 386.)], 22., Water);
    // assault-boat crossing points
    m.line_over(&[v(26., 100.), v(60., 100.)], 9., Shallow, &[Water]);
    m.line_over(&[v(24., 318.), v(58., 318.)], 9., Shallow, &[Water]);
    m.line_over(&[v(180., 370.), v(180., 400.)], 9., Shallow, &[Water]);
    m.line_over(&[v(480., 368.), v(480., 400.)], 9., Shallow, &[Water]);
    m.woods(0., 0., 28., 390., 0.45, 0.05, Forest);
    m.woods(0., 397., 560., 23., 0.52, 0.05, Forest);
    m.woods(60., 0., 500., 370., 0.6, 0.035, Forest);
    m.scatter(r, 60., 10., 500., 350., 25, 3., 6., Brush, &[Grass]);
    // ring barracks
    let c = v(340., 205.);
    let rr = 160.;
    let mut a = 0.0f32;
    while a < 360.0 {
        let gate = [90.0f32, 180.0, 300.0].iter().any(|g| (a - g).abs() < 6.0);
        let ar = a * DEG;
        let p = c + dir(ar) * rr;
        if !gate && m.inside(p) {
            let ruin = if r.chance(0.35) { r.range(0.1, 0.35) } else { 0.0 };
            m.building(p, 26., 13., a + 90., BKind::Stone, ruin, r);
        }
        a += 9.0;
    }
    // gate towers
    for g in [90.0f32, 180.0, 300.0] {
        let p = c + dir(g * DEG) * (rr + 9.);
        m.building(p + dir((g + 90.) * DEG) * 9., 7., 9., g + 90., BKind::Stone, 0., r);
        m.building(p - dir((g + 90.) * DEG) * 9., 7., 9., g + 90., BKind::Stone, 0., r);
    }
    m.road(&[v(0., 205.), v(180., 205.), v(250., 200.), v(330., 185.)], 6.);
    m.bridge(v(14., 205.), v(68., 205.), 7.);
    m.road(&[v(330., 185.), v(342., 300.), v(340., 372.)], 6.);
    m.bridge(v(340., 366.), v(340., 406.), 7.);
    m.road(&[v(340., 404.), v(340., 420.)], 6.);
    m.road(&[c + dir(300. * DEG) * 175., v(400., 120.), v(330., 185.)], 5.);
    // inner ring track
    let mut ring = Vec::new();
    for k in 0..=36 {
        ring.push(c + dir(k as f32 * 10. * DEG) * 118.);
    }
    m.track(&ring, 4.);
    // garrison club (former St Nicholas church)
    m.building(v(330., 160.), 32., 15., 0., BKind::Church, 0.05, r);
    m.building(v(322., 160.), 11., 26., 0., BKind::Church, 0.05, r);
    m.building(v(270., 240.), 36., 15., 0., BKind::Stone, 0.05, r);
    m.building(v(415., 250.), 40., 14., 15., BKind::Stone, 0.3, r);
    for (x, y, w, h, a) in [(250., 120., 30., 12., 30.), (430., 130., 34., 12., -30.), (445., 300., 28., 12., 40.), (240., 310., 26., 12., -40.), (380., 90., 20., 10., 0.)] {
        m.building(v(x, y), w, h, a, BKind::Stone, r.range(0.0, 0.3), r);
    }
    // Soviet trenches on the west rampart and by the Kholm gate
    m.trench(&[v(80., 60.), v(82., 160.)]);
    m.trench(&[v(82., 240.), v(78., 340.)]);
    m.trench(&[v(300., 345.), v(380., 345.)]);
    m.craters(r, 60., 0., 500., 375., 70, 2., 5.);
    m.craters(r, 0., 0., 26., 400., 6, 2., 3.);
}

fn build_dubosekovo(m: &mut Map, r: &mut Rng) {
    m.roughen(3., 0.008);
    m.hill(v(330., 375.), 110., 9.);
    m.hill(v(140., 90.), 90., 5.);
    m.woods(430., 0., 210., 150., 0.45, 0.02, Forest);
    m.woods(0., 360., 160., 100., 0.5, 0.03, Forest);
    m.woods(140., 0., 120., 70., 0.55, 0.03, Forest);
    m.scatter(r, 0., 0., 640., 460., 30, 3., 7., Brush, &[Grass]);
    m.rail(&[v(-5., 150.), v(200., 190.), v(400., 232.), v(645., 290.)], 1.8);
    m.road(&[v(0., 330.), v(200., 320.), v(420., 345.), v(560., 332.), v(640., 322.)], 7.);
    m.track(&[v(400., 240.), v(412., 300.), v(420., 345.)], 4.);
    m.track(&[v(90., 120.), v(150., 250.), v(200., 320.)], 4.);
    m.building(v(392., 214.), 14., 8., 12., BKind::Wood, 0., r);
    m.building(v(412., 252.), 10., 7., 12., BKind::Wood, 0., r);
    m.building(v(372., 245.), 9., 6., 12., BKind::Wood, 0., r);
    m.houses_along(r, &[v(505., 336.), v(625., 323.)], 22., 6., BKind::Wood, 0., true);
    m.trench(&[v(285., 110.), v(298., 200.), v(305., 262.), v(300., 330.), v(290., 430.)]);
    m.trench(&[v(355., 182.), v(385., 172.)]);
    m.trench(&[v(325., 330.), v(360., 345.)]);
    m.craters(r, 270., 100., 80., 330., 14, 1.4, 2.0);
    m.craters(r, 60., 0., 300., 460., 15, 2., 4.);
}

fn build_pavlov(m: &mut Map, r: &mut Rng) {
    m.fill(Dirt);
    m.rect(430., 0., 25., 420., Sand);
    m.rect(452., 0., 28., 420., Water);
    m.rect(160., 130., 140., 180., Grass);
    // streets
    m.road(&[v(0., 120.), v(445., 120.)], 10.);
    m.road(&[v(0., 320.), v(445., 320.)], 10.);
    m.road(&[v(150., 0.), v(150., 420.)], 10.);
    m.road(&[v(352., 0.), v(352., 420.)], 9.);
    // German side: Milk House (L-shaped) and ruined blocks
    m.building(v(118., 205.), 14., 62., 0., BKind::Stone, 0.12, r);
    m.building(v(96., 240.), 34., 13., 0., BKind::Stone, 0.12, r);
    m.city_block(r, 0., 0., 142., 112., 0.5);
    m.city_block(r, 0., 328., 142., 92., 0.5);
    m.building(v(40., 180.), 40., 14., 0., BKind::Stone, 0.6, r);
    m.building(v(40., 270.), 40., 14., 0., BKind::Stone, 0.6, r);
    // north and south of the square
    m.city_block(r, 160., 0., 140., 112., 0.6);
    m.city_block(r, 160., 328., 140., 92., 0.6);
    // Soviet strongpoints
    m.building(v(327., 220.), 18., 72., 0., BKind::Stone, 0.06, r);
    m.building(v(327., 82.), 18., 50., 0., BKind::Stone, 0.55, r);
    m.building(v(395., 330.), 26., 20., 0., BKind::Stone, 0.25, r);
    for (x, y, w, h) in [(395., 160., 30., 14.), (395., 230., 14., 30.), (400., 60., 30., 16.), (395., 395., 30., 14.)] {
        m.building(v(x, y), w, h, 0., BKind::Stone, r.range(0.3, 0.7), r);
    }
    m.trench(&[v(340., 245.), v(372., 262.), v(388., 316.)]);
    m.trench(&[v(408., 345.), v(428., 380.), v(438., 405.)]);
    m.trench(&[v(340., 110.), v(370., 140.), v(390., 190.)]);
    m.wire(&[v(300., 168.), v(302., 272.)]);
    m.craters(r, 160., 130., 140., 180., 45, 1.5, 4.);
    m.craters(r, 0., 0., 450., 420., 35, 1.5, 3.5);
    m.scatter(r, 160., 130., 140., 180., 10, 1.5, 3., Rubble, &[Grass, Crater]);
    m.line(&[v(220., 150.), v(250., 150.)], 1.2, Wall);
    m.line(&[v(200., 280.), v(200., 300.)], 1.2, Wall);
}

fn build_tractor(m: &mut Map, r: &mut Rng) {
    m.roughen(1.5, 0.01);
    m.rect(595., 0., 15., 480., Sand);
    m.rect(610., 0., 30., 480., Water);
    // Mokraya Mechetka ravine
    m.gully(&[v(-5., 22.), v(200., 28.), v(400., 18.), v(600., 26.)], 30., 6.);
    m.line_over(&[v(-5., 22.), v(200., 28.), v(400., 18.), v(600., 26.)], 14., Brush, &[Grass]);
    // factory compound
    m.rect(230., 58., 365., 388., Paved);
    m.line(&[v(230., 58.), v(230., 226.)], 1.5, Wall);
    m.line(&[v(230., 256.), v(230., 446.)], 1.5, Wall);
    m.line(&[v(230., 58.), v(595., 58.)], 1.5, Wall);
    m.line(&[v(230., 446.), v(595., 446.)], 1.5, Wall);
    m.building(v(400., 160.), 140., 58., 0., BKind::Hall, 0.22, r);
    m.building(v(420., 352.), 120., 56., 0., BKind::Hall, 0.3, r);
    m.building(v(545., 165.), 64., 50., 0., BKind::Hall, 0.35, r);
    m.building(v(550., 355.), 56., 60., 0., BKind::Hall, 0.4, r);
    m.building(v(275., 200.), 26., 14., 0., BKind::Stone, 0.2, r);
    m.building(v(280., 300.), 22., 14., 0., BKind::Stone, 0.3, r);
    m.building(v(290., 100.), 30., 16., 0., BKind::Stone, 0.25, r);
    m.rail(&[v(120., 248.), v(230., 250.), v(600., 254.)], 0.);
    m.rail(&[v(230., 268.), v(600., 272.)], 0.);
    m.road(&[v(0., 240.), v(231., 240.)], 10.);
    // workers' settlement
    for y in [110.0f32, 200., 320., 410.] {
        m.track(&[v(10., y), v(205., y + 4.)], 5.);
        m.houses_along(r, &[v(20., y), v(200., y + 4.)], 21., 4., BKind::Wood, 0.35, true);
    }
    m.track(&[v(110., 40.), v(115., 460.)], 5.);
    m.trench(&[v(244., 80.), v(244., 220.)]);
    m.trench(&[v(244., 262.), v(244., 430.)]);
    m.wire(&[v(212., 70.), v(212., 225.)]);
    m.wire(&[v(212., 258.), v(212., 440.)]);
    m.craters(r, 0., 40., 600., 430., 110, 2., 5.5);
}

fn build_rzhev(m: &mut Map, r: &mut Rng) {
    m.roughen(3., 0.008);
    m.hill(v(230., 60.), 100., 7.);
    m.hill(v(260., 420.), 90., 5.);
    m.woods(560., 0., 80., 130., 0.42, 0.03, Forest);
    m.woods(560., 370., 80., 110., 0.42, 0.03, Forest);
    m.woods(90., 200., 190., 130., 0.45, 0.03, Forest);
    m.scatter(r, 0., 0., 640., 480., 28, 3., 7., Brush, &[Grass]);
    m.river(&[v(470., -10.), v(450., 120.), v(462., 250.), v(445., 380.), v(455., 490.)], 22., Ice);
    m.road(&[v(62., -5.), v(62., 485.)], 8.);
    m.road(&[v(62., 160.), v(180., 156.), v(300., 150.), v(420., 150.)], 7.);
    m.bridge(v(425., 150.), v(485., 150.), 7.);
    m.road(&[v(485., 150.), v(640., 140.)], 7.);
    m.road(&[v(62., 370.), v(200., 374.), v(300., 380.), v(420., 382.)], 7.);
    m.bridge(v(420., 382.), v(478., 382.), 7.);
    m.road(&[v(478., 382.), v(640., 390.)], 7.);
    m.houses_along(r, &[v(165., 156.), v(295., 150.)], 21., 6., BKind::Wood, 0.2, true);
    m.houses_along(r, &[v(200., 374.), v(292., 380.)], 21., 6., BKind::Wood, 0.2, true);
    m.trench(&[v(400., 30.), v(410., 140.), v(405., 250.), v(415., 360.), v(405., 470.)]);
    m.wire(&[v(424., 20.), v(428., 138.)]);
    m.wire(&[v(428., 162.), v(424., 370.)]);
    m.wire(&[v(424., 394.), v(428., 475.)]);
    m.trench(&[v(160., 105.), v(155., 205.)]);
    m.trench(&[v(320., 120.), v(325., 190.)]);
    m.trench(&[v(195., 340.), v(310., 345.)]);
    m.trench(&[v(85., 230.), v(85., 300.)]);
    m.craters(r, 370., 0., 90., 480., 40, 2., 4.5);
}

fn build_prokhorovka(m: &mut Map, r: &mut Rng) {
    m.roughen(4., 0.006);
    m.hill(v(420., 300.), 260., 14.);
    m.hill(v(760., 200.), 160., 6.);
    m.woods(0., 70., 900., 420., 0.47, 0.012, Field);
    m.river(&[v(-10., 22.), v(300., 30.), v(600., 15.), v(910., 30.)], 24., Water);
    m.woods(0., 38., 900., 40., 0.5, 0.05, Mud);
    m.scatter(r, 0., 40., 900., 40., 12, 4., 9., Brush, &[Grass, Field]);
    m.rail(&[v(-10., 560.), v(300., 500.), v(600., 430.), v(910., 360.)], 2.2);
    m.road(&[v(-10., 540.), v(300., 480.), v(600., 410.), v(910., 340.)], 8.);
    m.track(&[v(600., 410.), v(625., 300.), v(625., 205.), v(560., 80.)], 5.);
    m.track(&[v(140., 520.), v(300., 300.), v(420., 300.), v(625., 220.)], 4.);
    // Oktyabrsky state farm
    m.building(v(600., 190.), 40., 12., 10., BKind::Wood, 0.1, r);
    m.building(v(645., 215.), 30., 12., 10., BKind::Stone, 0.1, r);
    m.building(v(610., 232.), 26., 10., 10., BKind::Wood, 0.2, r);
    m.building(v(655., 185.), 16., 10., 100., BKind::Stone, 0., r);
    m.blob(v(665., 155.), 30., 18., 0.4, Orchard, &[Grass, Field]);
    m.at_ditch(&[v(500., 110.), v(522., 240.), v(540., 330.), v(560., 420.)]);
    m.gully(&[v(700., 600.), v(760., 520.), v(830., 470.)], 34., 7.);
    m.line_over(&[v(700., 600.), v(760., 520.), v(830., 470.)], 14., Brush, &[Grass, Field]);
    m.woods(650., 470., 250., 130., 0.42, 0.02, Forest);
    m.woods(0., 280., 120., 170., 0.5, 0.03, Forest);
    m.trench(&[v(380., 238.), v(440., 248.), v(462., 318.)]);
    m.trench(&[v(380., 350.), v(430., 365.)]);
    m.craters(r, 300., 150., 420., 320., 55, 2., 5.);
}

fn build_dnieper(m: &mut Map, r: &mut Rng) {
    m.slope_x(440., 330., 32., 14.);
    m.roughen(3., 0.01);
    m.gully(&[v(485., 130.), v(400., 140.), v(320., 120.), v(250., 92.)], 42., 15.);
    m.gully(&[v(485., 390.), v(400., 380.), v(330., 402.), v(262., 432.)], 42., 15.);
    m.woods(0., 0., 330., 520., 0.5, 0.02, Field);
    m.line_over(&[v(470., 130.), v(400., 140.), v(320., 120.), v(260., 95.)], 18., Brush, &[Grass, Field]);
    m.line_over(&[v(470., 390.), v(400., 380.), v(330., 402.), v(270., 430.)], 18., Brush, &[Grass, Field]);
    m.scatter(r, 340., 0., 100., 520., 22, 4., 9., Brush, &[Grass]);
    m.rect_over(438., 0., 42., 520., Sand, &[Grass, Brush, Field]);
    m.rect(478., 0., 162., 520., Water);
    m.road(&[v(0., 250.), v(150., 250.), v(300., 260.), v(400., 285.), v(470., 300.)], 7.);
    m.road(&[v(195., 150.), v(202., 360.)], 6.);
    m.houses_along(r, &[v(110., 250.), v(272., 258.)], 20., 6., BKind::Wood, 0.15, true);
    m.houses_along(r, &[v(196., 165.), v(201., 345.)], 22., 5., BKind::Wood, 0.15, true);
    m.building(v(165., 305.), 20., 12., 0., BKind::Church, 0.05, r);
    m.scatter(r, 60., 160., 260., 200., 10, 6., 12., Orchard, &[Grass, Field]);
    m.trench(&[v(338., 40.), v(330., 180.), v(342., 300.), v(330., 480.)]);
    m.trench(&[v(250., 60.), v(240., 140.)]);
    m.trench(&[v(255., 380.), v(240., 470.)]);
    m.craters(r, 300., 0., 178., 520., 30, 2., 4.);
}

fn build_bobruisk(m: &mut Map, r: &mut Rng) {
    m.roughen(2., 0.01);
    m.woods(0., 0., 720., 105., 0.4, 0.02, Forest);
    m.woods(100., 110., 520., 190., 0.5, 0.025, Field);
    m.woods(0., 300., 720., 220., 0.36, 0.02, Mud);
    m.woods(0., 330., 720., 190., 0.66, 0.03, Forest);
    m.scatter(r, 0., 300., 720., 220., 30, 3., 8., Brush, &[Grass, Mud]);
    m.river(&[v(30., -10.), v(45., 200.), v(30., 400.), v(40., 530.)], 40., Water);
    m.road(&[v(0., 150.), v(120., 160.), v(260., 200.), v(420., 210.), v(560., 200.), v(720., 190.)], 8.);
    m.bridge(v(0., 150.), v(80., 152.), 8.);
    m.road(&[v(360., 210.), v(362., 300.)], 6.);
    m.houses_along(r, &[v(290., 205.), v(425., 212.)], 20., 6., BKind::Wood, 0., true);
    m.houses_along(r, &[v(361., 225.), v(362., 295.)], 22., 5., BKind::Wood, 0., true);
    m.track(&[v(432., 212.), v(430., 330.), v(442., 430.), v(432., 525.)], 6.);
    m.track(&[v(560., 200.), v(600., 320.), v(660., 420.)], 4.);
    m.trench(&[v(480., 115.), v(492., 200.), v(486., 285.)]);
    m.wire(&[v(506., 110.), v(510., 192.)]);
    m.wire(&[v(510., 210.), v(508., 290.)]);
    m.trench(&[v(120., 130.), v(110., 190.)]);
    m.trench(&[v(400., 300.), v(465., 300.)]);
    m.craters(r, 450., 100., 160., 250., 30, 2., 4.);
}

fn build_seelow(m: &mut Map, r: &mut Rng) {
    m.slope_x(330., 190., 45., 20.);
    m.roughen(2., 0.012);
    m.gully(&[v(345., 130.), v(260., 110.), v(195., 100.)], 32., 11.);
    m.gully(&[v(345., 450.), v(270., 470.), v(195., 485.)], 32., 11.);
    m.woods(345., 0., 375., 560., 0.56, 0.03, Mud);
    m.line(&[v(480., -5.), v(490., 565.)], 3., Shallow);
    m.line(&[v(600., -5.), v(595., 565.)], 3., Shallow);
    m.river(&[v(345., -10.), v(338., 200.), v(342., 400.), v(336., 570.)], 10., Water);
    m.road(&[v(720., 300.), v(345., 300.), v(260., 290.), v(180., 280.), v(0., 270.)], 9.);
    m.bridge(v(326., 300.), v(354., 300.), 9.);
    m.bridge(v(326., 120.), v(352., 120.), 6.);
    m.track(&[v(352., 120.), v(480., 130.), v(720., 140.)], 4.);
    m.road(&[v(100., 130.), v(100., 420.)], 7.);
    m.houses_along(r, &[v(25., 270.), v(170., 279.)], 18., 6., BKind::Stone, 0.35, true);
    m.houses_along(r, &[v(100., 140.), v(100., 410.)], 20., 5., BKind::Stone, 0.35, true);
    m.rail(&[v(192., -5.), v(202., 280.), v(192., 565.)], 0.5);
    m.building(v(218., 292.), 30., 12., 90., BKind::Stone, 0.2, r);
    m.scatter(r, 0., 0., 200., 560., 12, 6., 12., Orchard, &[Grass]);
    m.scatter(r, 190., 0., 140., 560., 18, 3., 8., Brush, &[Grass]);
    m.trench(&[v(282., 20.), v(276., 200.), v(292., 298.), v(272., 450.), v(282., 550.)]);
    m.trench(&[v(232., 30.), v(226., 540.)]);
    m.wire(&[v(304., 10.), v(300., 290.)]);
    m.wire(&[v(300., 312.), v(305., 550.)]);
    m.building(v(550., 150.), 18., 10., 0., BKind::Wood, 0.5, r);
    m.building(v(600., 420.), 20., 10., 30., BKind::Wood, 0.5, r);
    m.craters(r, 180., 0., 200., 560., 90, 2., 5.);
    m.craters(r, 350., 0., 370., 560., 30, 2., 4.);
}

fn build_reichstag(m: &mut Map, r: &mut Rng) {
    m.fill(Paved);
    m.rect(195., 150., 250., 210., Grass);
    m.river(&[v(-10., 52.), v(150., 58.), v(300., 46.), v(530., 55.)], 30., Water);
    m.bridge(v(120., 26.), v(124., 84.), 8.);
    m.city_block(r, 0., 0., 100., 34., 0.6);
    m.city_block(r, 140., 0., 140., 34., 0.6);
    m.city_block(r, 320., 0., 200., 34., 0.6);
    m.building(v(130., 130.), 60., 40., 0., BKind::Stone, 0.15, r);
    m.building(v(200., 105.), 22., 18., 0., BKind::Stone, 0.25, r);
    m.woods(0., 290., 112., 190., 0.35, 0.03, Forest);
    m.woods(0., 90., 80., 150., 0.5, 0.03, Forest);
    m.road(&[v(124., 84.), v(124., 172.), v(200., 176.), v(448., 176.)], 9.);
    m.road(&[v(450., 70.), v(450., 480.)], 10.);
    m.road(&[v(0., 372.), v(520., 372.)], 9.);
    m.road(&[v(190., 176.), v(190., 480.)], 8.);
    m.building(v(150., 320.), 60., 50., 0., BKind::Stone, 0.45, r);
    m.building(v(330., 420.), 150., 70., 0., BKind::Stone, 0.08, r);
    m.building(v(330., 420.), 28., 28., 0., BKind::Church, 0.0, r);
    m.river(&[v(208., 252.), v(442., 256.)], 10., Water);
    m.line_over(&[v(262., 238.), v(262., 270.)], 6., Rubble, &[Water]);
    m.line_over(&[v(382., 240.), v(382., 272.)], 6., Rubble, &[Water]);
    m.trench(&[v(248., 362.), v(412., 362.)]);
    m.trench(&[v(205., 290.), v(205., 345.)]);
    m.wire(&[v(220., 300.), v(430., 305.)]);
    m.city_block(r, 462., 80., 58., 125., 0.6);
    m.city_block(r, 462., 225., 58., 135., 0.6);
    m.city_block(r, 210., 380., 40., 100., 0.5);
    m.craters(r, 190., 150., 260., 210., 70, 2., 5.);
    m.craters(r, 0., 70., 520., 410., 40, 2., 4.);
}
