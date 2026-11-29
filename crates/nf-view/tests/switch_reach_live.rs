//! Switch reach: every switch (placement type 0x29 → `Switch_Create` 0x1adcc0, class 0x39) on
//! every story level is reached the game's way, and only that way.
//!
//! The game's one route to a switch is `Player_Activate` 0x1a5170's hit-list walk: a hit class-0
//! object carrying `obj+0xE4` (a script entity) goes to `SP_Activate` 0x1dc338 [M 0x1a5170:121-122],
//! whose class-0x39 link arm runs the facing test `Mat_GetDir(entity+0x90) · (activator+0xC0 −
//! entity+0xC0) < 0 → refuse` and then `Switch_Activate` 0x1b02a8 on the switch [M 0x1dc338:44-61].
//! The class walk itself has no 0x39 case [M 0x1a5170:126-175] and `Switch_Create` leaves the
//! switch without a glist (`obj+0xD8 = 0` [M 0x1adcc0]), so the switch object is never hit. The
//! port used to add a second walk: any switch whose placement origin sat within 1.0 of the use
//! point toggled, from any side. That walk is removed.
//!
//! - `switch_list`: the switches on the disc per level [D Level::parse over nf_view::dev::LEVELS],
//!   matched one for one against the live sim list.
//! - `reach_<level>`: each switch, from a stand in front of its entity's faces (common/usepick.rs,
//!   the facing test held), toggles on E. The gate channel is set OFF for the trial when it reads
//!   on at load (the mission clearing it stands in), and the row says so. A switch the front stand
//!   cannot reach fails the row.
//! - `behind_panel_does_nothing`: stands on the far side of a switch's entity (facing dot < 0)
//!   with the use point within 1.0 of the switch's placement origin; E there must not toggle.
//!   Fails on the old tree (the extra walk toggled from there).

use nf_formats::iso9660::IsoImage;
use nf_formats::level::Level;
use nf_view::scene::Sim;

type V3 = [f32; 3];

#[path = "common/usepick.rs"]
mod usepick;

fn iso() -> String { std::env::var("NF_ISO").expect("NF_ISO") }
fn sub(a: V3, b: V3) -> V3 { [a[0] - b[0], a[1] - b[1], a[2] - b[2]] }
fn dot(a: V3, b: V3) -> f32 { a[0] * b[0] + a[1] * b[1] + a[2] * b[2] }
fn len(a: V3) -> f32 { dot(a, a).sqrt() }

/// The story levels (the mission table: 01-0d, 11-16, 1b, 4a).
const SP: &[u32] = &[
    0x0700_0001, 0x0700_0002, 0x0700_0003, 0x0700_0004, 0x0700_0005, 0x0700_0006, 0x0700_0007, 0x0700_0008,
    0x0700_0009, 0x0700_000a, 0x0700_000b, 0x0700_000c, 0x0700_000d, 0x0700_0011, 0x0700_0012, 0x0700_0013,
    0x0700_0014, 0x0700_0015, 0x0700_0016, 0x0700_001b, 0x0700_004a,
];

fn read_archive(img: &IsoImage, archive: &str) -> Vec<u8> {
    let (entries, bin) = nf_formats::disc::files_bin_entries(img).expect("FILES.BIN");
    let fe = entries.iter().find(|e| e.name.eq_ignore_ascii_case(archive)).expect("archive");
    img.read_bytes(bin.lba as u64 * 2048 + fe.offset as u64, fe.size as u64).expect("read")
}

/// (placement index, position, channel) of every main-map 0x29 placement [D].
fn disc_switches(img: &IsoImage, id: u32) -> Vec<(usize, V3, u32)> {
    let lv = Level::parse(&read_archive(img, &format!("{id:08x}.bin"))).expect("parse");
    let Some(mm) = lv.main_map() else { return Vec::new() };
    lv.maps[mm].placements.iter().enumerate()
        .filter(|(_, p)| p.flags & 0xff == 0x29)
        .map(|(i, p)| (i, p.translation, p.params.iter().find(|&&(k, _)| k == 0).map_or(0, |&(_, v)| v)))
        .collect()
}

#[test]
fn switch_list() {
    let img = IsoImage::open(&iso()).expect("open iso");
    let mut total = 0;
    for &id in nf_view::dev::LEVELS {
        let sw = disc_switches(&img, id);
        let sp = SP.contains(&id);
        eprintln!("[switches] {id:08x}{}: {}", if sp { "" } else { " (not story)" }, sw.len());
        for (i, p, c) in &sw { eprintln!("    #{i} ch {c:#x} @({:.2},{:.2},{:.2})", p[0], p[1], p[2]); }
        if sp { total += sw.len(); }
    }
    eprintln!("[switches] story total {total}");
    assert!(total > 0, "the story levels carry switches [D]");
}

/// The trial state, restored before every press (as interactables_census_live does).
struct Snap {
    ch: nf_game::triggers::Channels,
    sw: Vec<(u8, u8, u16)>,
    players: Vec<nf_game::nis::Player>,
    triggers: Vec<nf_game::triggers::Trigger>,
    doors: nf_game::door::Doors,
    bond: nf_game::player::Bond,
    health: nf_game::bullet::PlayerHealth,
    guards: Vec<nf_game::drone::Drone>,
    monitors: Vec<nf_game::monitor::Monitor>,
    locks: Vec<nf_game::lock::Lock>,
}

impl Snap {
    fn take(sim: &Sim) -> Snap {
        Snap {
            ch: sim.drones.channels.clone(),
            sw: sim.drones.useobjs.switches.iter().map(|w| (w.value, w.latch, w.auto_ct)).collect(),
            players: sim.drones.scripts.players.clone(),
            triggers: sim.drones.triggers.clone(),
            doors: sim.drones.doors.clone(),
            bond: sim.bond.clone(),
            health: sim.drones.health,
            guards: sim.drones.list.clone(),
            monitors: sim.drones.monitors.list.clone(),
            locks: sim.drones.locks.clone(),
        }
    }
    fn put(&self, sim: &mut Sim) {
        sim.drones.channels = self.ch.clone();
        for (w, &(v, l, a)) in sim.drones.useobjs.switches.iter_mut().zip(&self.sw) { (w.value, w.latch, w.auto_ct) = (v, l, a); }
        sim.drones.scripts.players = self.players.clone();
        sim.drones.triggers = self.triggers.clone();
        sim.drones.doors = self.doors.clone();
        sim.drones.level_exit = None;
        sim.bond = self.bond.clone();
        sim.drones.health = self.health;
        sim.drones.list = self.guards.clone();
        sim.drones.monitors.list = self.monitors.clone();
        sim.disabled = false;
        sim.drones.locks = self.locks.clone();
        sim.drones.keypad = None;
    }
}

fn near_load_trigger(sim: &Sim, p: V3, r: f32) -> bool {
    sim.drones.triggers.iter().any(|t| t.kind == nf_game::triggers::kind::LOAD_LEVEL
        && !(0..3).any(|k| p[k] + r < t.lo[k] || p[k] - r > t.hi[k]))
}

fn load(id: u32) -> nf_view::scene::Scene {
    let a = format!("{id:08x}.bin");
    nf_view::load_with_carry_weapons_difficulty(&iso(), &a, false, None, &[], 3).unwrap_or_else(|e| panic!("load {a}: {e}"))
}

/// Hold the stand, prove the channel unchanged on a still tick (sister), press E once and read
/// four ticks. Returns Some(toggled) when the stand held, None when Bond slid off it.
fn press_at(sim: &mut Sim, pos: V3, yaw: f32, pitch: f32, ch: u32, on0: bool, sister: &mut bool) -> Option<bool> {
    let hold = |sim: &mut Sim| { sim.bond.pos = pos; sim.bond.vel = [0.0; 3]; sim.bond.yaw = yaw; sim.bond.pitch = pitch; };
    hold(sim);
    sim.step_bond(Default::default(), false, false, false);
    if sim.drones.channels.on(ch) != on0 { *sister = true; return Some(false); }
    hold(sim);
    sim.step_bond(Default::default(), false, false, true);
    if len(sub(sim.bond.pos, pos)) > 0.2 { return None; }
    for _ in 0..4 {
        if sim.drones.channels.on(ch) != on0 { break; }
        hold(sim);
        sim.step_bond(Default::default(), false, false, false);
    }
    sim.drones.level_exit = None;
    Some(sim.drones.channels.on(ch) != on0)
}

/// The prepared state for switch `si`: the load snapshot with the gate channel OFF.
fn arm(sim: &mut Sim, base: &Snap, gate: u8) {
    base.put(sim);
    if gate != 0 { sim.drones.channels.set(gate as u32, 0, 0); }
}

struct Row { name: String, ok: bool, note: String }

fn reach(id: u32) -> Vec<Row> {
    let mut scene = load(id);
    let sim = scene.sim.as_mut().unwrap();
    for _ in 0..30 { sim.step_bond(Default::default(), false, false, false); }
    let base = Snap::take(sim);
    let img = IsoImage::open(&iso()).expect("open iso");
    let disc = disc_switches(&img, id);
    assert_eq!(disc.len(), sim.drones.useobjs.switches.len(), "{id:08x}: every disc switch is in the sim list");
    let mut rows = Vec::new();
    for si in 0..sim.drones.useobjs.switches.len() {
        let s = &sim.drones.useobjs.switches[si];
        let (ch, gate, placement, busy, latch, sp, pos) = (s.ch, s.gate, s.placement, s.busy, s.latch, s.sp, s.pos);
        let name = format!("{id:08x} switch #{placement} ch {ch:#x} @({:.2},{:.2},{:.2})", pos[0], pos[1], pos[2]);
        if ch == 0 { rows.push(Row { name, ok: true, note: "no channel: never toggles in the game either [M 0x1b02a8:24]".into() }); continue; }
        if ch == 0x61 { rows.push(Row { name, ok: true, note: "alarm channel: refuses the player in the game too [M 0x1b02a8:20-21]".into() }); continue; }
        if busy && latch != 0 { rows.push(Row { name, ok: true, note: format!("spent one-shot at load (latch {latch})") }); continue; }
        let mut note = String::new();
        if gate != 0 && base.ch.on(gate as u32) { note = format!("gate {gate:#x} on at load, set off for the trial; "); }
        let Some(spi) = sp else { rows.push(Row { name, ok: false, note: note + "no embedded SP: only the removed walk reached it" }); continue };
        let picks = { let d = sim.data(); sim.drones.scripts.players[spi].entity_use_picks(&sim.drones.scripts.objects, &d) };
        if picks.is_empty() { rows.push(Row { name, ok: false, note: note + "no live entity: only the removed walk reached it" }); continue; }
        let mut got = None;
        let mut sister = false;
        for (c, r, dir, epos, h, m) in picks {
            let tris = usepick::posed(sim, h, &m);
            if tris.is_empty() { continue; }
            arm(sim, &base, gate);
            let on0 = sim.drones.channels.on(ch as u32);
            usepick::for_each_stand(sim, &tris, (c, r), &mut |sim: &mut Sim| {
                if near_load_trigger(sim, sim.bond.pos, 2.5) { return false; }
                // SP_Activate's facing test [M 0x1dc338:50-61], read on the stand itself.
                if dot(dir, sub(sim.bond.pos, epos)) < 0.0 { return false; }
                let (p, y, pt) = (sim.bond.pos, sim.bond.yaw, sim.bond.pitch);
                arm(sim, &base, gate);
                match press_at(sim, p, y, pt, ch as u32, on0, &mut sister) {
                    Some(true) => { got = Some((p, y)); true }
                    _ => false,
                }
            });
            if got.is_some() { break; }
        }
        arm(sim, &base, gate);
        match got {
            Some((p, y)) if !sister => rows.push(Row { name, ok: true, note: note + &format!("front stand ({:.2},{:.2},{:.2}) yaw {:.2}", p[0], p[1], p[2], y) }),
            _ => rows.push(Row { name, ok: false, note: note + if sister { "channel moved before the press (sister)" } else { "no front stand toggles it" } }),
        }
    }
    rows
}

fn check(id: u32) {
    let rows = reach(id);
    for r in &rows { eprintln!("  [{}] {}: {}", if r.ok { "ok" } else { "FAIL" }, r.name, r.note); }
    let bad: Vec<_> = rows.iter().filter(|r| !r.ok).map(|r| format!("{}: {}", r.name, r.note)).collect();
    assert!(bad.is_empty(), "{id:08x}: switches the game's route does not reach:\n{}", bad.join("\n"));
}

macro_rules! level_rows { ($($name:ident = $id:expr;)*) => { $( #[test] fn $name() { check($id); } )* } }

level_rows! {
    reach_07000001 = 0x0700_0001; reach_07000002 = 0x0700_0002; reach_07000003 = 0x0700_0003;
    reach_07000004 = 0x0700_0004; reach_07000005 = 0x0700_0005; reach_07000006 = 0x0700_0006;
    reach_07000007 = 0x0700_0007; reach_07000008 = 0x0700_0008; reach_07000009 = 0x0700_0009;
    reach_0700000a = 0x0700_000a; reach_0700000b = 0x0700_000b; reach_0700000c = 0x0700_000c;
    reach_0700000d = 0x0700_000d; reach_07000011 = 0x0700_0011; reach_07000012 = 0x0700_0012;
    reach_07000013 = 0x0700_0013; reach_07000014 = 0x0700_0014; reach_07000015 = 0x0700_0015;
    reach_07000016 = 0x0700_0016; reach_0700001b = 0x0700_001b; reach_0700004a = 0x0700_004a;
    // The multiplayer map with switches (the one that sets an auto-return delay).
    reach_07000046_mp = 0x0700_0046;
}

/// Behind the panel: Bond on the far side of a switch's entity (facing dot < 0), the use point
/// within 1.0 of the switch's placement origin. The game refuses there [M 0x1dc338:59-61, and no
/// 0x39 case in 0x1a5170's walk]; E must not toggle. Every story switch is tried from 16
/// directions at 0.6-1.6 out; at least one such stand must exist on the disc for the test to
/// mean anything (it does: it fails on the tree with the extra walk).
#[test]
fn behind_panel_does_nothing() {
    let mut stands = 0;
    let mut toggled = Vec::new();
    for &id in SP {
        let mut scene = load(id);
        let sim = scene.sim.as_mut().unwrap();
        for _ in 0..30 { sim.step_bond(Default::default(), false, false, false); }
        let base = Snap::take(sim);
        for si in 0..sim.drones.useobjs.switches.len() {
            let s = &sim.drones.useobjs.switches[si];
            let (ch, gate, placement, busy, latch, sp, pos) = (s.ch, s.gate, s.placement, s.busy, s.latch, s.sp, s.pos);
            if ch == 0 || ch == 0x61 || (busy && latch != 0) { continue; }
            let picks = match sp {
                Some(spi) => { let d = sim.data(); sim.drones.scripts.players[spi].entity_use_picks(&sim.drones.scripts.objects, &d) }
                None => Vec::new(),
            };
            let mut found = 0;
            'dirs: for k in 0..16 {
                let a = k as f32 * std::f32::consts::TAU / 16.0;
                for back in [0.6f32, 1.0, 1.3, 1.6] {
                    let (hx, hz) = (pos[0] + a.sin() * back, pos[2] + a.cos() * back);
                    let (top, bot) = ([hx, pos[1] + 1.0, hz], [hx, pos[1] - 3.0, hz]);
                    let Some(fr) = sim.world.segment(top, bot) else { continue };
                    let ground = top[1] + (bot[1] - top[1]) * fr;
                    let feet = [hx, ground + 1.086, hz];
                    // Behind every entity of the switch's SP (the game's facing test refuses).
                    if picks.iter().any(|(_, _, dir, epos, _, _)| dot(*dir, sub(feet, *epos)) >= 0.0) { continue; }
                    arm(sim, &base, gate);
                    sim.bond.pos = feet;
                    sim.bond.vel = [0.0; 3];
                    for _ in 0..2 { sim.step_bond(Default::default(), false, false, false); }
                    if len(sub(sim.bond.pos, feet)) > 0.2 { continue; }
                    let to = sub(pos, sim.bond.head());
                    let pitch = (to[1] / len(to)).asin() / std::f32::consts::FRAC_PI_2;
                    if pitch.abs() > 0.9 { continue; }
                    sim.bond.yaw = to[0].atan2(to[2]);
                    sim.bond.pitch = pitch;
                    let u = { let h = sim.bond.head(); let l = sim.bond.look(); [h[0] + l[0], h[1] + l[1], h[2] + l[2]] };
                    if len(sub(u, pos)) > 1.0 { continue; }
                    if near_load_trigger(sim, feet, 2.5) { continue; }
                    let (p, y, pt) = (sim.bond.pos, sim.bond.yaw, sim.bond.pitch);
                    arm(sim, &base, gate);
                    let on0 = sim.drones.channels.on(ch as u32);
                    let mut sister = false;
                    let Some(t) = press_at(sim, p, y, pt, ch as u32, on0, &mut sister) else { continue };
                    if sister { continue; }
                    stands += 1;
                    found += 1;
                    if t { toggled.push(format!("{id:08x} switch #{placement} ch {ch:#x} from ({:.2},{:.2},{:.2})", p[0], p[1], p[2])); }
                    if found >= 2 { break 'dirs; }
                }
            }
            if found > 0 { eprintln!("[behind] {id:08x} switch #{placement} ch {ch:#x}: {found} stand(s) behind the panel within 1.0 of its origin"); }
        }
        arm(sim, &base, 0);
    }
    eprintln!("[behind] {stands} stands tried");
    assert!(stands > 0, "at least one behind-the-panel stand reaches the placement origin");
    assert!(toggled.is_empty(), "E from behind a panel toggled {} switch(es):\n{}", toggled.len(), toggled.join("\n"));
}
