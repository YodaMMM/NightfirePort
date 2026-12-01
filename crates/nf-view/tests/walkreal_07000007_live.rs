//! walkreal-g: 07000007 (Mayhew C, the party) walked with the player's own movement — no
//! teleports after the spawn. Route (docs/levels/07000007.md):
//!
//! 1. the party start #0 (33.4, 44.5, −70.6) [D placements; the loadout is the FISTS with the
//!    weapon cycle locked while ch 0x48 is off (M Player_Weapon 0x1a24c8:242-275)]; the spawn
//!    plate TouchOnce #411 (33.6, 43.8, −70.6) fires ch 0x47 under Bond → objective 1
//!    "Rendezvous with undercover agents…" reveals [L ee_start_05 record 2];
//! 2. through the party to the hall, then upstairs by the west stairs (nav nodes 41→42→43:
//!    (83.1,43.4,−61.1)→(83.2,46.4,−70.2)→(95.6,49.4,−70.6) [D path 0 dump]) to Drake's reveal
//!    TouchOnce #356 (box 92.9–98.0, 49.0–53.8, −79.8–−78.9 [D]) → ch 0x15 → SP #419
//!    (0x06000072, the party fly-through where Bond first sees Drake, 3000 ticks [M levels.md
//!    §5.1]) plays. The reveal comes first: the library door's guards #404/#417 (CivilianDoorGuard
//!    0x31) stand in its doorway and push Bond off until ch 21 takes them away [D p6 = 21];
//! 3. back down, through the library door to the hall walk-in TouchOnce #412 (94.3, 43.7, −45.9)
//!    → ch 0x48: the weapon lock lifts, the P2K auto-draws (Upgrade_Weapon(6) [M Player_Weapon
//!    0x1a24c8:247]), objective 1 completes, and SP #420 (0x06000073, the control-taking
//!    cut-scene) plays;
//! 4. east along the ground floor and up the east stairs to the exit LOAD_LEVEL #418 (135.9, 50.1, −76.5 [D]) and E:
//!    the game's own exit to 07000008 (the exit's gate is 0 — it fires unconditionally [D §5]);
//! 5. the carried load into 07000008 (RamSave + mission states [M 0x1b2318:111-116]), the
//!    gondola intro cut-scene skipped with the game's own skip action, then the intro plate
//!    TouchOnce #237 (139.2, 49.5, −81.2 [D 07000008 placements]) fires ch 0x49 → objective 2
//!    "Spy on secret meeting" completes on the next level, exactly as the mission record's
//!    reveal chain implies.
//!
//! The party rules along the way: Bond is unarmed until ch 0x48 (the bouncers stay calm [M
//! CivilianGuard 0x1603a8 case 3]), and after the auto-draw the walk cycles BACK to the fists
//! (the player's own weapon cycle) so the armed-Bond scare [M 0x160140:44-76] and the bouncer
//! attack range [M NearArmedPerson 0x1787c8] never trip while he crosses the party.
//!
//! ## The objective inventory (level-07-every-objective, all covered on the real-input path)
//!
//! The disc's MissionData row for 07000007 (mission 0x07000005 part 2) carries EXACTLY TWO
//! objective records [L ee_start_05.bin @ 0x2a43a0 → table 0x2a3e58, count 2; re-verified byte
//! for byte against the port's `crates/nf-game/src/mission/c07000007.rs`]:
//!
//! | # | objective [D text id] | completes on | revealed by | asserted where |
//! |---|---|---|---|---|
//! | 1 | "Rendezvous with undercover agents and maintain cover as party guest" (0x04000002) | ch 0x48 | ch 0x47 | state 3 after plate #411 (`obj07().0 == 3`); state 4 after plate #412 |
//! | 2 | "Spy on secret meeting" (0x04000003) | ch 0x49 | ch 0x48 | state 4 after 07000008's intro plate #237 (`states[2][1] == 4`) |
//!
//! Both are covered by `walk_the_party_start_to_finish` end to end on real input; the
//! "maintain cover" half of objective 1 is additionally pinned by
//! `the_group_plate_wakes_the_walkers_and_the_guards_stay_calm` (no bouncer enters combat while
//! Bond crosses unarmed [M 0x1603a8 case 3]). There is no third record to cover — the
//! "photographs" objective has no disc evidence (docs/levels/07000007.md §2 [S]).
//!
//! ## The stand-ins the walk still carries (none is a poke; no channel/state writes anywhere)
//!
//! 1. **The P2K auto-draw is asserted, not worn.** The walk harness steps the Sim directly, and
//!    the rising-edge auto-draw `Upgrade_Weapon(6)` is owned by the view loop, so across the
//!    walk Bond keeps the fists the loadout gave him; the test asserts the LOCK LIFT on the real
//!    path (the cycle request survives `weapon_lock_input` once ch 0x48 is on [M 0x1a24c8:243-246])
//!    instead. The draw itself is pinned through the view loop by `level_carry_live`.
//! 2. **The 07000007 → 07000008 hand-off is the game's own carry** (the exit trigger's
//!    `level_exit` → RamSave + mission states [M 0x1b2318:111-116]) — the same load path a real
//!    player's exit takes, not a teleport: the next Walker loads 07000008 fresh and Bond WALKS
//!    from its start to plate #237 on real input.

#[path = "common/walker.rs"]
mod walker;

use nf_game::player::{Input, RamSave};
use walker::{Act, Walker, Wp};

fn iso() -> String { std::env::var("NF_ISO").expect("NF_ISO") }

/// The mission objective states for 07000007 (LEVELS[2] [M mission.rs LEVELS table]).
fn obj07(w: &Walker) -> (u32, u32) {
    let m = &w.scene.sim.as_ref().unwrap().drones.mission;
    (m.states[2][0], m.states[2][1])
}

/// The full walk: start → the hall (ch 0x48, the control-taking scene) → Drake's reveal
/// (ch 0x15, the fly-through) → the exit → 07000008's intro plate (ch 0x49, objective 2).
#[test]
fn walk_the_party_start_to_finish() { walk_the_party_start_to_finish_at(1) }

/// The walk body at `difficulty` (1 Operative = the plain load's replay parity; 2 Agent rides the
/// front-end's launch path [M C_SBNFDFCTY 0x216ca8:15 → load_with_carry_difficulty]).
fn walk_the_party_start_to_finish_at(difficulty: u32) {
    let iso = iso();
    let mut w = Walker::new(if difficulty == 1 {
        nf_view::load(&iso, "07000007.bin", false).expect("load 07000007")
    } else {
        nf_view::load_with_carry_difficulty(&iso, "07000007.bin", false, None, difficulty)
            .expect("load 07000007")
    });
    assert_eq!(w.scene.sim.as_ref().unwrap().drones.difficulty, difficulty,
        "the sim runs the picked difficulty [M GameState+0x28 0x2a3790 → Drones::difficulty]");
    // level-07-rook-doorway-pin: Rook (drone 22, placement #426 [D], WaitSwitch on ch 0x17 at
    // load) walks his civilian mission route once the party releases him and never freezes in
    // the west doorway (a user report: he stood frozen there). Track it per step: after the
    // release he must leave his spawn by > 10 u, and while in CivilianMission (0x16) he must
    // not stand still for 600 ticks. [D placement #426; the route itself is the port's nav
    // walk - [S] no PCSX2 timing pinned, only "moves through".]
    let rook: std::rc::Rc<std::cell::RefCell<(Option<u32>, f32, [f32; 3], u32, u32)>> =
        std::rc::Rc::new(std::cell::RefCell::new((None, 0.0, [0.0; 3], 0, 0)));
    {
        let r = rook.clone();
        let spawn = w.scene.sim.as_ref().unwrap().drones.list[22].pos;
        w.on_step = Some(Box::new(move |scene: &nf_view::scene::Scene, tick: u32| {
            let sim = scene.sim.as_ref().unwrap();
            let d = &sim.drones.list[22];
            let mut st = r.borrow_mut();
            if st.0.is_none() && d.enabled { st.0 = Some(tick); }
            let moved = ((d.pos[0] - spawn[0]).powi(2) + (d.pos[2] - spawn[2]).powi(2)).sqrt();
            if moved > st.1 { st.1 = moved; }
            if d.state == nf_game::drone::state::CIVILIAN_MISSION {
                let step = ((d.pos[0] - st.2[0]).powi(2) + (d.pos[2] - st.2[2]).powi(2)).sqrt();
                if step < 0.01 { st.3 += 1; st.4 = st.4.max(st.3); } else { st.3 = 0; }
            } else { st.3 = 0; }
            st.2 = d.pos;
        }));
    }
    {
        let sim = w.scene.sim.as_ref().unwrap();
        let p = sim.bond.pos;
        assert!((p[0] - 33.4).abs() < 2.0 && (p[2] - -70.6).abs() < 2.0, "the party start #0 [D], got {p:?}");
        assert_eq!(sim.gun.switch_request, 1, "the loadout request is the fists [M 0x1a7ef8 case 0x7000007]");
    }
    w.wait_enabled(3000, "the party start");
    w.wait(60);
    {
        let sim = w.scene.sim.as_ref().unwrap();
        assert_eq!(sim.gun.weapon, 1, "Bond holds the fists once the draw settles [M 0x1a7ef8]");
        assert!(sim.drones.channels.on(0x47), "the spawn plate #411 fired ch 0x47 [D placements]");
        assert_eq!(obj07(&w).0, 3, "objective 1 announced by ch 0x47 (state 3 = announced [M mission.rs states])");
        // Objective 2 "Spy on secret meeting" (enable 0x48 [L ee_start_05 record 2]) waits ARMED
        // but unannounced: Mission_Init set it to state 1 [M 0x182270:98-105 (port mission.rs
        // init: enable != 0 → 1)].
        assert_eq!(obj07(&w).1, 1, "objective 2 armed-unannounced from the load [M 0x182270:98-105]");
    }

    // ── the hall walk-in: ch 0x48 + the control-taking scene ────────────────────────────────────
    // The level's own AI graph splits into components (the guests' walk roads; [D the path-0 link
    // dump: {0..7} the west end, {8..17}, {18,19}, {20,21}, {22..25}, {26..44+}, {45..47}]), so the
    // walk bridges them with the nodes' own positions — the same floor the plates sit on. Walking
    // through them fires the guests' group-enable plates (ch 6 #476, ch 0x17 #415, ch 0x16 #417
    // [D census §4]) — the party wakes group by group on the way.
    for (name, at) in [
        ("west aisle south", [35.7f32, 43.6, -70.6]),
        ("west aisle north", [42.6, 43.6, -70.5]),
        ("the west wall run", [42.6, 43.6, -45.0]),
        ("the north door", [49.4, 43.6, -44.7]),
        ("the north row west", [62.7, 43.6, -44.3]),
        ("the north row east", [76.5, 43.6, -44.9]),
        ("the hall west mouth", [76.6, 43.6, -50.7]),
        ("the hall floor", [83.1, 43.6, -50.5]),
    ] {
        w.walk_nav_to(at, name, 1.5);
    }
    // The library door's guards (#404/#417, CivilianDoorGuard 0x31) hold the doorway until Drake's
    // reveal: ch 21 takes them off [D p6 = 21, p8 = 100] and the corridor pair #441/#442 with them.
    // So the reveal comes first, up the west stairs.
    walker::drakes_reveal_07(&mut w);
    w.walk_nav_to([93.3, 43.6, -50.4], "the hall east", 1.5);
    eprintln!("[07] at the hall mouth tick {} bond {:?}", w.total_ticks, w.scene.sim.as_ref().unwrap().bond.pos);
    // The hall's E-door (94.9, −47.2 [D door 2 of the free set]) stands between the mouth and the
    // plate: E it open (the player's own use), then the manual steps below cross into the plate
    // with the per-tick scene poll.
    w.walk_to(Wp { at: [94.6, 43.6, -47.4], act: Act::Use { use_ticks: 240 }, arrive: 0.7 }, "E the hall door");
    {
        let target = [94.3f32, 43.6, -45.9];
        let mut still = 0u32;
        let mut last = [0.0f32, 0.0];
        for t in 0..1200u32 {
            let sim = w.scene.sim.as_ref().unwrap();
            let p = sim.bond.pos;
            if sim.drones.channels.on(0x48) { break; }
            // A wedged stretch means the hall door swung shut again: pulse E (the player's own use)
            // — Door_Activate is a TOGGLE [M walker.rs's door pass], so only pulse a CLOSED door.
            let door_closed = w.scene.sim.as_ref().unwrap().drones.doors.list.iter()
                .filter(|d| walker::dxz(d.pos, p) < 3.0)
                .any(|d| d.state & 0xc == 0);
            let use_key = if (p[0] - last[0]).abs() < 0.01 && (p[2] - last[1]).abs() < 0.01 {
                still += 1; door_closed && still % 30 == 0
            } else { still = 0; last = [p[0], p[2]]; false };
            let desired = (target[0] - p[0]).atan2(target[2] - p[2]);
            let err = walker::wrap_pi(desired - sim.bond.yaw);
            let input = Input { turn: err.clamp(-0.08, 0.08), forward: if err.abs() > 1.0 { 0.0 } else { 1.0 }, ..Default::default() };
            w.tick(input, use_key);
            if t % 300 == 0 {
                let sim = w.scene.sim.as_ref().unwrap();
                eprintln!("[07 hall t{t}] bond {:?} 0x48 {}", sim.bond.pos, sim.drones.channels.on(0x48) as u8);
                for (k, d) in sim.drones.doors.list.iter().enumerate() {
                    if walker::dxz(d.pos, sim.bond.pos) < 6.0 { eprintln!("[07 hall t{t}] door{k} pos {:?} state {:#04x}", d.pos, d.state); }
                }
                for (gi, g) in sim.drones.list.iter().enumerate() {
                    let near = walker::dxz(g.pos, sim.bond.pos) < 25.0;
                    if near && (g.state == nf_game::drone::state::CIVILIAN_DOOR_GUARD || gi == 10 || gi == 19) {
                        eprintln!("[07 hall t{t}] guard{gi} pos {:?} yaw {:.2} state {:#04x} partner {:?} side {:#04x} zone {:#04x} los {}",
                            g.pos, g.yaw, g.state, g.door_partner, g.door_side, g.door_zone, g.los);
                    }
                }
            }
        }
    }
    {
        let sim = w.scene.sim.as_ref().unwrap();
        assert!(sim.drones.channels.on(0x48), "the hall walk-in plate #412 fired ch 0x48 [D placements]");
    }
    // The mission monitor folds the objective on its own tick [M mission.update].
    let mut done = 3u32;
    for _ in 0..120 {
        done = obj07(&w).0;
        if done == 4 { break; }
        w.tick(Input::default(), false);
    }
    assert_eq!(done, 4, "objective 1 completes on ch 0x48 [L ee_start_05 record 2]");
    // Objective 2's reveal is the SAME channel: enable 0x48 [L ee_start_05 record 2] fires → the
    // monitor announces it (state 1 → 3) [M 0x1827d8:55-67 (port mission.rs monitor case 1)].
    assert_eq!(obj07(&w).1, 3, "objective 2 announced by the same ch 0x48 (enable 0x48) [M 0x1827d8:55-67]");
    // The scene holds Bond (the game's own disable); the walker's tick carries the game's skip
    // action [M nis.rs skip_request = Input_Action(−1, 0x19, 1)], then Bond hands back at the
    // stream-6 entity's key-498 spot [D fix_cutscene_actors_live].
    w.wait_enabled(1200, "the control-taking scene");
    {
        let sim = w.scene.sim.as_ref().unwrap();
        assert!(sim.drones.scripts.players.iter()
            .any(|p| p.scripts.contains(&0x0600_0073) && p.state >= 3),
            "the control-taking cut-scene (0x06000073) ran to its end through the real trigger [M levels.md §5.1]");
        let p = sim.bond.pos;
        assert!((p[0] - 91.52).abs() < 1.0 && (p[1] - 43.85).abs() < 1.0 && (p[2] + 31.09).abs() < 1.0,
            "Bond hands back at the stream-6 entity key 498 [D fix_cutscene_actors_live], got {p:?}");
    }
    // The lock LIFTED with ch 0x48: a cycle request survives weapon_lock_input now [M 0x1a24c8:243-246]
    // (level_carry_live pins the lock itself; the view loop owns the rising-edge auto-draw
    // Upgrade_Weapon(6) — the walk harness steps the Sim directly, so Bond keeps the fists he
    // holds, which is also the cover-safe play across the rest of the party).
    {
        let s = w.scene.sim.as_ref().unwrap();
        let mut input = Input { weapon_cycle: 1, ..Default::default() };
        nf_game::player::weapon_lock_input(s.level, s.drones.channels.on(nf_game::player::WEAPON_LOCK_CHANNEL), &mut input);
        assert_eq!(input.weapon_cycle, 1, "the cycle survives once ch 0x48 is on [M 0x1a24c8:243-246]");
        assert_eq!(s.gun.weapon, 1, "Bond stays on the fists across the party");
    }

    // ── back through the hall to the east stairs ───────────────────────────────────────────────
    // Drake's reveal came first (the door guards); from the hand-back the hall floor's own nodes
    // ([D path-0 dump]: 22 (95.2,−44.6) → 21 (93.3,−50.4) → 20 (83.1,−50.5) → 26 (83.1,−56.2) → 41
    // (83.1,−61.1) the stair foot; the direct diagonal wedges on the seating) lead to the north row. The upper floor
    // splits into four rooms ([D path-0 nodes + the walk's wedges]): the exit's wing (the east south
    // wing behind door 6 (132.4,−73.2)) is reached only from the GROUND floor: east along the north
    // row ([D nodes 30 (105,−55.9) → 38 (135.3,−56) → 48 (145.1,−61)]), up the east stairs ([D 48
    // (145.1,43.4,−61) → 62 (144,46.4,−70.2) → 50/63 (132.9/131.8, 49.4, −70.5)]), then south through
    // door 6 to the exit's wing ([D 52 (133.2,−76.1)]).
    for (name, at) in [
        ("the hall south node", [95.2f32, 43.6, -44.6]),
        ("the hall centre node", [93.3, 43.6, -50.4]),
        ("the hall west node", [83.1, 43.6, -50.5]),
        ("the hall south-west node", [83.1, 43.6, -56.2]),
        ("the west stair foot", [83.1, 43.4, -61.1]),
    ] {
        w.walk_nav_to(at, name, 1.4);
    }
    for (name, at) in [
        ("the north row mid", [98.6f32, 43.6, -55.8]),
        ("the north row east 1", [105.0, 43.6, -55.9]),
    ] {
        w.walk_nav_to(at, name, 1.5);
    }
    if difficulty == 3 {
        // 00 Agent: the east room's guards (#33-#37) are fought from the doorway before Bond
        // walks in — walking the room's diagonal first put him at arm's reach of #37 with three
        // more guns open on him from x 120 [L the join's NF_DMG_TRACE ledger: 100 -> 14 there].
        w.switch_to_armed("the east room doorway");
        for _ in 0..8 {
            let next = {
                let sim = w.scene.sim.as_ref().unwrap();
                let bp = sim.bond.pos;
                sim.drones.list.iter().enumerate()
                    .filter(|(_, d)| d.team == 1 && d.present && !d.corpse && d.health > 0.0
                        && d.pos[0] > 103.0 && d.pos[0] < 130.0 && d.pos[2] > -66.0 && d.pos[2] < -50.0
                        && (d.pos[1] - bp[1]).abs() < 2.5)
                    .min_by(|a, b| walker::dxz(a.1.pos, bp).total_cmp(&walker::dxz(b.1.pos, bp)))
                    .map(|(i, _)| i)
            };
            let Some(di) = next else { break };
            let killed = w.shoot_bounded(di, "the east room doorway", 1800);
            eprintln!("[07] doorway stand: drone #{di} killed {killed} at tick {} health {:.1}", w.total_ticks,
                w.scene.sim.as_ref().unwrap().drones.health.health);
        }
    }
    for (name, at) in [
        ("the north row east 2", [111.0f32, 43.6, -61.8]),
        ("the north row east 3", [126.5, 43.6, -55.8]),
        ("the east stair foot", [145.1, 43.4, -61.0]),
    ] {
        w.walk_nav_to(at, name, 1.5);
    }
    w.climb_stairs([144.0, 46.4, -70.2], "up the east stairs", 1.6, 4200);
    w.climb_stairs([132.9, 49.4, -70.5], "the east stair head", 1.6, 4200);
    w.walk_to(Wp { at: [132.4, 49.4, -73.6], act: Act::Use { use_ticks: 240 }, arrive: 1.4 }, "south through door 6");
    w.walk_nav_to([133.2, 49.4, -76.1], "the east wing south node", 1.4);
    let exit = w.scene.sim.as_ref().unwrap().drones.triggers.iter()
        .find(|t| t.kind == walker::trigger_kind::LOAD_LEVEL)
        .map(|t| t.centre()).expect("the exit LOAD_LEVEL #418");
    w.walk_to(Wp { at: exit, act: Act::Use { use_ticks: 120 }, arrive: 1.6 }, "E the exit");
    {
        let sim = w.scene.sim.as_ref().unwrap();
        assert_eq!(sim.drones.level_exit, Some(0x0700_0008), "the exit #418 loads 07000008 unconditionally [D §5]");
    }
    eprintln!("[07] the party walked start to exit in {} ticks; falls {:?}", w.total_ticks, w.report.falls);

    // ── the next level: the carried load, the intro plate, objective 2 ─────────────────────────
    let carry = {
        let sim = w.scene.sim.as_ref().unwrap();
        RamSave::capture(&sim.drones.health, sim.gun.switch_request, &sim.drones.inventory, &sim.drones.channels)
            .with_mission(&sim.drones.mission)
    };
    let mut n = Walker::new(nf_view::load_with_carry(&iso, "07000008.bin", false, Some(&carry)).expect("carry 07000008"));
    n.wait_enabled(4000, "the gondola intro");
    n.wait(60);
    // Walk to 07000008's intro plate #237 (139.2, 49.5, −81.2 [D 07000008 placements]) — ch 0x49.
    n.walk_nav_to([139.2, 49.5, -81.2], "to the intro plate", 1.4);
    let mut ch49 = false;
    for _ in 0..600 {
        if n.scene.sim.as_ref().unwrap().drones.channels.on(0x49) { ch49 = true; break; }
        n.tick(Input::default(), false);
    }
    assert!(ch49, "07000008's intro plate #237 fired ch 0x49 [D 07000008 placements]");
    let m = &n.scene.sim.as_ref().unwrap().drones.mission;
    assert_eq!(m.states[2][1], 4, "objective 2 'Spy on secret meeting' completes on the next level's plate [L ee_start_05 record 2]");
    eprintln!("[07] objectives after the carry: 07 [{}] [{}], done in {} more ticks",
        m.states[2][0], m.states[2][1], n.total_ticks);
    {
        let st = rook.borrow();
        eprintln!("[07] Rook: released at {:?}, max distance from spawn {:.1} u, longest mid-route stand {} ticks", st.0, st.1, st.4);
        assert!(st.0.is_some(), "the party releases Rook (drone 22, ch 0x17 [D #426])");
        assert!(st.1 > 10.0, "Rook walks his route out of the west doorway area, got {:.1} u from his spawn", st.1);
        assert!(st.4 < 600, "Rook never freezes mid-route (a user report: frozen in the west doorway), longest stand {} ticks", st.4);
    }
}

/// The party's zoning rules, walked: the guests stand in groups until their plate fires, then the
/// prop-0x1D walkers take their kind-8 mission routes — the guests' party rules
/// and the hall walkers' walk (the six kind-8 paths [D the level's nav dump: paths 2-7, kind 0x8]).
/// [M] the chain: `NDrone2_DSTATE_Global` 0x15b830 ENTER → WaitSwitch (switch_channel param 3) →
/// `DSTATE_WaitSwitch` 0x15b960 case 3 (the channel on) → the start state → `PartyGirlInit`
/// 0x1728c0 / `CivilianInit` 0x172730 ENTER: prop 0x1D → `AssignAIPath(8)` 0x154190 →
/// `CivilianMission` 0x15d860 walks `UpdateMissionRoute` 0x154a80. The ch-6 plate is TouchOnce
/// #476 (49.26, 45.4, −46.71 [D]); the walk also holds the GUARDS' rule — no bouncer enters combat
/// while Bond crosses unarmed [M CivilianGuard 0x1603a8 case 3: attack only armed+seen].
#[test]
fn the_group_plate_wakes_the_walkers_and_the_guards_stay_calm() {
    let iso = iso();
    let mut w = Walker::new(nf_view::load(&iso, "07000007.bin", false).expect("load 07000007"));
    w.wait_enabled(3000, "the party start");
    w.wait(60);
    // The ch-6 waiters before the plate: WAIT_SWITCH (state 1), standing.
    let waiters = |w: &Walker| -> Vec<(usize, [f32; 3], u8, bool)> {
        w.scene.sim.as_ref().unwrap().drones.list.iter().enumerate()
            .filter(|(_, d)| d.present && !d.corpse && d.state == crate_wait_switch()
                && (d.switch_channel == 6))
            .map(|(i, d)| (i, d.pos, d.switch_channel, d.enabled)).collect()
    };
    fn crate_wait_switch() -> u8 { nf_game::drone::state::WAIT_SWITCH }
    let before = waiters(&w);
    eprintln!("[07 zone] ch-6 waiters before: {:?}", before.iter().map(|(i, p, _, _)| (*i, p[0], p[2])).collect::<Vec<_>>());
    assert!(before.len() >= 4, "the party's ch-6 group stands in WaitSwitch before their plate [D census §4], got {before:?}");

    // Walk to the plate through the real path (the same first anchors the full walk uses; the
    // plate sits 2 units south of the north-door node, so the last stretch steps into it).
    for (name, at) in [
        ("west aisle south", [35.7f32, 43.6, -70.6]),
        ("west aisle north", [42.6, 43.6, -70.5]),
        ("the west wall run", [42.6, 43.6, -45.0]),
        ("the north door", [49.4, 43.6, -44.7]),
    ] {
        w.walk_nav_to(at, name, 1.3);
    }
    {
        let target = [49.26f32, 43.6, -46.71];
        let mut still = 0u32;
        let mut last = [0.0f32, 0.0];
        for t in 0..900u32 {
            if w.scene.sim.as_ref().unwrap().drones.channels.on(6) { break; }
            let sim = w.scene.sim.as_ref().unwrap();
            let p = sim.bond.pos;
            let door_closed = sim.drones.doors.list.iter()
                .filter(|d| walker::dxz(d.pos, p) < 3.0).any(|d| d.state & 0xc == 0);
            let use_key = if (p[0] - last[0]).abs() < 0.01 && (p[2] - last[1]).abs() < 0.01 {
                still += 1; door_closed && still % 30 == 0
            } else { still = 0; last = [p[0], p[2]]; false };
            let desired = (target[0] - p[0]).atan2(target[2] - p[2]);
            let err = walker::wrap_pi(desired - sim.bond.yaw);
            let input = Input { turn: err.clamp(-0.08, 0.08), forward: if err.abs() > 1.0 { 0.0 } else { 1.0 }, ..Default::default() };
            w.tick(input, use_key);
            if t % 300 == 0 { eprintln!("[07 zone t{t}] bond {:?} ch6 {}", w.scene.sim.as_ref().unwrap().bond.pos,
                w.scene.sim.as_ref().unwrap().drones.channels.on(6) as u8); }
        }
    }
    {
        let sim = w.scene.sim.as_ref().unwrap();
        assert!(sim.drones.channels.on(6), "plate #476 fired ch 6 as Bond crossed [D census §4]");
    }
    // The guards' rule: Bond crossed half the party unarmed — no combat anywhere.
    {
        let sim = w.scene.sim.as_ref().unwrap();
        let combat: Vec<usize> = sim.drones.list.iter().enumerate()
            .filter(|(_, d)| d.present && !d.corpse && matches!(d.state, 0x56..=0x7e | 0x85..=0x99))
            .map(|(i, _)| i).collect();
        assert!(combat.is_empty(), "no bouncer entered combat against an unarmed Bond [M 0x1603a8 case 3], got {combat:?}");
    }
    // The walkers wake: out of WaitSwitch, onto their routes, MOVING within 20 s of sim.
    w.wait(60);
    let mut moved = Vec::new();
    let awake: Vec<usize> = w.scene.sim.as_ref().unwrap().drones.list.iter().enumerate()
        .filter(|(_, d)| d.present && !d.corpse && d.switch_channel == 6 && d.state != crate_wait_switch())
        .map(|(i, _)| i).collect();
    eprintln!("[07 zone] awake after ch 6: {:?} (states {:?})", awake,
        awake.iter().map(|&i| w.scene.sim.as_ref().unwrap().drones.list[i].state).collect::<Vec<_>>());
    let starts: Vec<(usize, [f32; 3])> = awake.iter()
        .map(|&i| (i, w.scene.sim.as_ref().unwrap().drones.list[i].pos)).collect();
    for _ in 0..1200 {
        w.tick(Input::default(), false);
    }
    for &(i, p0) in &starts {
        let p1 = w.scene.sim.as_ref().unwrap().drones.list[i].pos;
        let d = ((p0[0] - p1[0]).powi(2) + (p0[2] - p1[2]).powi(2)).sqrt();
        if d > 0.5 { moved.push((i, d)); }
        eprintln!("[07 zone] waiter {i} moved {d:.2} state {:#x}", w.scene.sim.as_ref().unwrap().drones.list[i].state);
    }
    assert!(!moved.is_empty(), "the ch-6 walkers walk their kind-8 routes once the plate fires [M 0x1728c0/0x172730 → 0x154190 → 0x15d860], moved {moved:?}");
}

/// Real damage: the same walk with the health top-up off for every walker it makes (the
/// tests' own `top_up_health = true` included) and the walker's return fire on — Bond's death
/// panics with the death spot and the last hits (common/damage_log.rs), so a pass pins that the
/// walk completes on the port's own damage.
#[test]
fn walk_the_party_start_to_finish_real_damage() {
    walker::with_real_damage(walk_the_party_start_to_finish);
}

/// Agent-difficulty sister of `..._real_damage` (real-health-agent-difficulty): the same walked
/// party → hall → Drake's-reveal → exit route at the menu's Agent pick — GameState+0x28 = 2
/// through the front-end's launch path [M C_SBNFDFCTY 0x216ca8:15; the `difficulty[]` table
/// 0x2df4c0 row 1 carries 2; Txt 0x14e = "Agent"]. On this level group the pick scales Bond's
/// pain by Plr_DMod_Normal 0.7 instead of Easy 0.6 and the guards' hit chance by
/// DroneFiring_Accuracy_Normal 1.1 instead of Easy 0.8 [M Player_HandlePain 0x1902c8;
/// DroneWeap_DoBulletAccuracy 0x179740:74-88; tuning.rs 05-08 group]; the min-difficulty
/// placements pass Drone_Create's gate [M 0x136be0:49]. Real input only — the load path is the
/// only difference.
#[test]
fn walk_the_party_start_to_finish_real_damage_agent() {
    walker::with_real_damage(|| walk_the_party_start_to_finish_at(2));
}

/// 00 Agent-difficulty sister of `..._real_damage` (real-health-00agent-05-07): the same walked
/// party → hall → Drake's-reveal → exit route at the menu's 00 Agent pick — GameState+0x28 = 3
/// through the front-end's launch path [M C_SBNFDFCTY 0x216ca8:15; the `difficulty[]` table
/// 0x2df4c0 row 2 carries 3; Txt 0x14f = "00 Agent"]. On this level group the pick scales Bond's
/// pain by Plr_DMod_Hard 1.0 (the Operative run rides Easy 0.6, Agent 0.7) and the guards' hit
/// chance by DroneFiring_Accuracy_Hard 1.3 (Easy 0.8, Normal 1.1) [M Player_HandlePain 0x1902c8;
/// DroneWeap_DoBulletAccuracy 0x179740:74-88; tuning.rs 05-08 group ← ReadTuningVars 0x1d3a80];
/// the min-difficulty placements pass Drone_Create's gate [M 0x136be0:49]. Real input only — the
/// load path is the only difference.
#[test]
fn walk_the_party_start_to_finish_real_damage_00agent() {
    // Stream batch 1122 (the combat move choice without the 0x5E arm, fallback-goal routes pulled
    // back from the AI boundary, and the other joined guard rules):
    // the no-stop walk died at (113.24,44.13,-61.99) t9436 to drone #36. Lever: 100/30 [L the
    // first value swept completes].
    // Stream batch 1126: lever 500/30 [L the lever sweep on the joined tree; the previous lever died].
    // stream batch without the collision rounding [L the 13-value sweep 11-30, audits/sweep-b2nk]: lever 1000/30 [L the lever sweep on the joined tree; the previous lever died].
    walker::with_pause(1000, 30, || walker::with_real_damage(|| walk_the_party_start_to_finish_at(3)));
}

/// THE REAL-PATH FIRST-ATTACK FAIL (level-07-library-guards-attack): the party fails when a guard
/// is attacked first, reached with real input from the load — no teleport after the spawn. The
/// disc's 0x52 carriers are ALL on this level, map47: exactly 38 drone placements (the [D] census,
/// probe_prop52_census), and the reveal chain can never take all of them off: the second-channel
/// census (params 6/8 [D], the fresh dump) gives #349/#350/#399/#402/#424/#425 p6 = 0 and
/// #414/#429/#488/#489/#501 p6 = 72 — no writer for ch 72 exists on this level [D the
/// interactables census §7] — so #402, a stationary guest (p3 = 0) standing at (42.96, 44.08,
/// −59.39) between the walk's west-aisle north node and the west wall run, is attackable BEFORE
/// Drake's reveal (ch 21) — the old setup's dead end (the hall walk-in plate #412 that lifts the
/// weapon lock sits behind the ch-21-gated library door, and ch 21/22 walk the hall crowd off).
///
/// The way the game fails it [M]: the player's punch dispatch (`NDrone2_DealWithObjHit` case 5 →
/// msg 6 → `NDrone2_PunchImpact` 0x145f28) — on 07000007 a punch on an UNARMED victim
/// (`ObjectIsArmed` 0x178768 on the class byte; DoModeSettingsOLD 0x14cfa0:159-163 zeroes it for
/// the party modes) calls `SetMissionFailReason(5)` [M 0x145f28:45-56] = `Mission_SetFailLabel`
/// (0x4000033 "Cover Lost") + `switch_channels[99] = 1` [M 0x13e560]; the guest is team 3 [M
/// 0x145bd0:21-43], so PunchImpact's team≠1 arm then ALSO fires for the same swing — reason 6 =
/// the civilians' label 0x4000034 + ch 0x60 [M 0x145f28:69-73 → 0x13e560 case 6] — the last
/// call's label stands, ch 99 stays latched → mission fail → end to 0x7000048 [M 0x182c60:45-57].
/// The punch arms are the ported `punch_impact` [M drone.rs]; the fail is pinned here through the
/// real walk + the real swing, the thing the ignored round could not reach (it armed past ch 21
/// and hunted a carrier's own first attack in a crowd that had already walked off).
#[test]
fn the_prop52_guard_first_attack_fails_the_mission() {
    let iso = iso();
    let mut w = Walker::new(nf_view::load(&iso, "07000007.bin", false).expect("load 07000007"));
    w.wait_enabled(3000, "the party start");
    w.wait(60);
    {
        let sim = w.scene.sim.as_ref().unwrap();
        assert_eq!(sim.drones.mission.fail_label, 0, "no fail label at the load [M 0x182270]");
        assert!(!sim.drones.channels.on(99), "ch 99 clear at the load");
        assert_eq!(sim.gun.weapon, 1, "the loadout is the fists [M Player_InitWeapon 0x1a7ef8 case 0x7000007]");
    }
    // The main walk's own proven legs through the west aisle — unarmed, so the crowd stays calm
    // [M CivilianGuard 0x1603a8 case 3; the armed-Bond scare 0x160140:44-76 never trips].
    for (name, at) in [
        ("west aisle south", [35.7f32, 43.6, -70.6]),
        ("west aisle north", [42.6, 43.6, -70.5]),
    ] {
        w.walk_nav_to(at, name, 1.5);
        let sim = w.scene.sim.as_ref().unwrap();
        assert!(!sim.drones.channels.on(99), "the walk to {name} fails nothing — Bond is unarmed [M 0x1603a8 case 3]");
    }
    {
        let sim = w.scene.sim.as_ref().unwrap();
        let attacked: Vec<u32> = sim.drones.list.iter()
            .filter(|d| d.first_attack_done && d.present)
            .map(|d| d.placement as u32).collect();
        assert!(attacked.is_empty(), "no carrier first-attacks an unarmed Bond on the walk [M 0x1603a8 case 3], attacked {attacked:?}");
    }
    // Step to the punch stand just south of carrier #402 and take the swing: face the guest,
    // close inside the fists' reach, hold the fire button (weapon 1 = the punch [M the
    // DealWithObjHit case-5 dispatch]), and poll the fail the way the game latches it.
    w.walk_nav_to([42.8, 43.6, -61.0], "the #402 stand", 0.6);
    let mut label = 0u32;
    let mut ch99 = false;
    let mut swings = 0u32;
    for t in 0..420u32 {
        {
            let sim = w.scene.sim.as_ref().unwrap();
            label = sim.drones.mission.fail_label;
            ch99 = sim.drones.channels.on(99);
        }
        if ch99 { break; }
        let (bp, gp, gy) = {
            let sim = w.scene.sim.as_ref().unwrap();
            let g = sim.drones.list.iter().find(|d| d.placement as u32 == 402 && d.present && !d.corpse)
                .expect("the #402 guest is still up");
            (sim.bond.pos, g.pos, sim.bond.yaw)
        };
        let dist = walker::dxz(bp, gp);
        let err = walker::wrap_pi((gp[0] - bp[0]).atan2(gp[2] - bp[2]) - gy);
        // The punch round flies from the EYE along the view ray [M Player_WeaponInitBullet
        // 0x1a4bf0 — the excluded-base records (the fists, base 1) spawn at the camera], so the
        // swing must LOOK at the chest. bond.pitch is in half-π units (positive = up — the
        // walkreal-0d idiom), so the error is the chest ray's angle minus the current pitch.
        let (look, pitch, on_line) = {
            let sim = w.scene.sim.as_ref().unwrap();
            let eye_y = sim.bond.pos[1] + sim.bond.eye - sim.bond.crouch_drop;
            let want = -((eye_y - (gp[1] + 0.45)).atan2(dist.max(0.5))) * 2.0 / std::f32::consts::PI;
            let perr = want - sim.bond.pitch;
            (perr.clamp(-0.08, 0.08), sim.bond.pitch, perr.abs() < 0.06)
        };
        if err.abs() > 0.05 {
            w.tick(Input { turn: err.clamp(-0.08, 0.08), look, ..Default::default() }, false);
        } else if dist > 1.15 {
            w.tick(Input { forward: 1.0, look, ..Default::default() }, false);
        } else if on_line {
            swings += 1;
            w.tick_fire(Input { look, ..Default::default() });
        } else {
            w.tick(Input { look, ..Default::default() }, false);
        }
        if t % 120 == 0 {
            let sim = w.scene.sim.as_ref().unwrap();
            eprintln!("[07 prop52] t{t}: vic ({:.2},{:.2},{:.2}) dist {dist:.2} err {err:.3} pitch {pitch:.3} swings {swings} label {label:#x} ch99 {ch99} gun w{} st{} clip{} sp{}",
                gp[0], gp[1], gp[2], sim.gun.weapon, sim.gun.switch_state, sim.gun.clip, sim.gun.spare);
        }
    }
    {
        let sim = w.scene.sim.as_ref().unwrap();
        let ch60 = sim.drones.channels.on(0x60);
        eprintln!("[07 prop52] after {swings} swings: label {label:#x} ch99 {ch99} ch60 {ch60} bond {:?}", sim.bond.pos);
        assert!(swings > 0, "the loop must have swung the fists at #402");
        assert!(ch99, "the punch on the unarmed 0x52 carrier #402 raises ch 99 [M 0x145f28:45-56 → 0x13e560]");
        assert!(label == 0x0400_0033 || label == 0x0400_0034,
            "the fail label is the punch arms' — Cover Lost 0x4000033 (reason 5 [M 0x145f28:45-56]) or the team≠1 arm's civilians' label 0x4000034 (reason 6 [M 0x145f28:69-73]), got {label:#x}");
    }
    let mut failed = false;
    for _ in 0..120 {
        w.tick(Input::default(), false);
        if w.scene.sim.as_ref().unwrap().drones.mission.state == 2 { failed = true; break; }
    }
    assert!(failed, "attacking the guard first fails the mission → end to 0x7000048 [M 0x182c60:45-57]");
}
