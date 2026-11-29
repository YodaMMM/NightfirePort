//! scripts-01-03: every ScriptPlayer of 07000001-07000003 driven from its own input record on the
//! real level (load, the intro skipped through the game's skip action, then the SP's trigger
//! raised the way its upstream record raises it), stepped until the script's effect. The full
//! per-record table is docs/reports/s-scripts-01-03-1129.md.
//!
//! Evidence: [D] the level archives' 0xD9 placements and their kind-7 scripts (`nf-extract nis`),
//! [M] `SP_CreateScriptPlayer` 0x1db9a8 (params p0/p1 scripts, p2/p3 modes, p4 stay, p5 mask,
//! p6 out), `SP_Update` 0x1dbda8 (states 0-7, the out write), `SP_LoadScript` 0x1dbc08 (mode 1 /
//! 8 / else primed), `SP_Activate` 0x1dc338 (mask 4 → the +0x2C flag), `Script_EventHandler`
//! 0x1d94c0 (4 disable, 5 drones off, 6 hand-back from the PREVIOUS stream's object or the
//! player's own matrix, 7 drones back on at free, 0xD channel write), `Script_Free` 0x1da880.
//! Opt-in: NF_ISO.
#[path = "common/walker.rs"]
mod walker;
use walker::Walker;

fn iso() -> Option<String> { std::env::var("NF_ISO").ok() }

/// Load, wait out the intro (the game's skip), settle 30 ticks, then stop skipping.
fn start(level: &str) -> Option<Walker> {
    let scene = nf_view::load(&iso()?, &format!("{level}.bin"), false).expect("load");
    let mut w = Walker::new(scene);
    w.top_up_health = true;
    w.wait_enabled(4000, "the intro");
    w.wait(30);
    w.skip_cutscenes = false;
    Some(w)
}

fn sp<'a>(w: &'a Walker, placement: usize) -> &'a nf_game::nis::Player {
    w.scene.sim.as_ref().unwrap().drones.scripts.players.iter().find(|p| p.placement == placement).expect("the SP")
}

/// One tick's script-path channel writes (`Channels::writes` source 1).
fn tick_writes(w: &mut Walker) -> Vec<(u8, u8)> {
    w.scene.sim.as_mut().unwrap().drones.channels.writes = Some(Vec::new());
    w.tick(nf_game::player::Input::default(), false);
    let ws = w.scene.sim.as_mut().unwrap().drones.channels.writes.take().unwrap_or_default();
    ws.into_iter().filter(|x| x.3 == 1).map(|x| (x.0, x.1)).collect()
}

/// What one SP run did: (first tick of each script-path write, ticks disabled, tick re-enabled,
/// Bond's position before and after, the SP's final state).
struct Run { writes: Vec<(u32, u8, u8)>, disabled: u32, enabled_at: Option<u32>, before: [f32; 3], after: [f32; 3], state: u16 }

fn run(w: &mut Walker, placement: usize, ticks: u32) -> Run {
    let before = w.scene.sim.as_ref().unwrap().bond.pos;
    let (mut writes, mut disabled, mut enabled_at) = (Vec::new(), 0, None);
    let mut was = false;
    for t in 0..ticks {
        for (c, v) in tick_writes(w) {
            if !writes.iter().any(|&(_, c2, v2)| (c2, v2) == (c, v)) { writes.push((t, c, v)); }
        }
        let d = w.scene.sim.as_ref().unwrap().disabled;
        if d { disabled += 1; }
        if was && !d && enabled_at.is_none() { enabled_at = Some(t); }
        was = d;
    }
    Run { writes, disabled, enabled_at, before, after: w.scene.sim.as_ref().unwrap().bond.pos, state: sp(w, placement).state }
}

fn dist(a: [f32; 3], b: [f32; 3]) -> f32 { ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt() }

/// The placed SP records decode with the game's create map [D params; M 0x1db9a8]: scripts,
/// modes, stay, mask, out, and the create state (mode A 1 → 7; mask 0 → 6; else 0, then the
/// mode ∉ {0, 1} prime leaves state 1: the fax #79 and the dragon #110).
#[test]
fn the_placed_players_decode_like_the_create() {
    let want: &[(&str, &[(usize, [u32; 2], [u16; 2], bool, u16, u16)])] = &[
        ("07000001", &[(79, [0x0600_0016, 0x0600_0017], [64, 8], false, 4, 0), (276, [0x0600_0086, 0], [0, 0], true, 1, 0x33), (277, [0x0600_0087, 0], [1, 0], true, 0, 0)]),
        ("07000002", &[(399, [0x0600_007f, 0], [0, 0], true, 1, 0x35), (400, [0x0600_0084, 0], [1, 0], true, 0, 0)]),
        ("07000003", &[(109, [0x0600_0563, 0], [0, 0], true, 4, 0), (110, [0x0600_0563, 0], [64, 0], true, 4, 0), (475, [0x0600_0080, 0], [0, 0], true, 1, 0x36)]),
    ];
    let Some(iso) = iso() else { return };
    for (level, rows) in want {
        let scene = nf_view::load(&iso, &format!("{level}.bin"), false).expect("load");
        let players = &scene.sim.as_ref().unwrap().drones.scripts.players;
        assert_eq!(players.len(), rows.len(), "{level}: one player per placed 0xD9 with a script [D]");
        for &(pl, scripts, modes, stay, mask, out) in rows.iter() {
            let p = players.iter().find(|p| p.placement == pl).unwrap_or_else(|| panic!("{level} SP #{pl}"));
            assert_eq!((p.scripts, p.modes, p.stay, p.mask, p.out), (scripts, modes, stay, mask, out), "{level} SP #{pl}");
            // Every script the players name is in the level's script library (the archive or its
            // loadable pack [M SP_LoadScript 0x1dbc08's isLoadable arm]).
            for h in scripts.iter().filter(|&&h| h != 0) {
                assert!(scene.sim.as_ref().unwrap().drones.scripts.lib.contains_key(h), "{level} SP #{pl}: script {h:08x} loaded");
            }
        }
    }
}

/// 07000001 SP #276 (0x06000086, mask 1, out 0x33): the TOUCH_ONCE #160 → ch 0x32, the OUT mux
/// #296 copies it to 0x33 [M Trigger_Update case 5], the SP starts that tick. The scene disables
/// Bond and the drones at t0 (s9 event 4, s10 event 5), writes ch 0xE at t279 (s9 event 0xD
/// [0xE, 1]), and its event 6 (s11) has no previous-stream object (s10 is event-only), so the
/// hand-back is Bond's own matrix: he stays where he stood [M 0x1d94c0 case 6]. Sister: with
/// nothing raised the SP stays in state 0 and nothing is written.
#[test]
fn the_01_hall_scene_plays_from_its_plate_channel() {
    let Some(mut w) = start("07000001") else { return };
    let mut idle = start("07000001").unwrap();
    let quiet = run(&mut idle, 276, 60);
    assert_eq!(quiet.state, 0, "sister: no ch 0x32, no scene");
    assert!(!quiet.writes.iter().any(|&(_, c, _)| c == 0x0e));
    let f = w.scene.sim.as_ref().unwrap().drones.frame;
    w.scene.sim.as_mut().unwrap().drones.channels.set(0x32, 1, f);
    let r = run(&mut w, 276, 320);
    assert!(r.writes.contains(&(0, 0x33, 1)), "the SP's out write on its trigger tick [M 0x1dbda8 tail]: {:?}", r.writes);
    assert!(r.writes.iter().any(|&(t, c, v)| (c, v) == (0x0e, 1) && t == 279), "ch 0xE at script t279 [D s9]: {:?}", r.writes);
    assert!((279..=282).contains(&r.disabled), "Bond held for the scene's 280 ticks: {}", r.disabled);
    assert_eq!(r.state, 5, "stay = 1: the player deletes itself after the end [M case 2]");
    assert!(dist(r.before, r.after) < 0.05, "event 6 hands back at Bond's own matrix: {:?} -> {:?}", r.before, r.after);
}

/// 07000001 SP #79, the radio-room fax (mask 4): primed at create (mode 64 → state 1), E plays
/// 0x06000016 (91 ticks), then the other script 0x06000017 (mode 8) is loaded and the player
/// waits in state 3 [M 0x1dbda8 case 2, SP_LoadScript]. No cut-scene: Bond stays enabled.
#[test]
fn the_01_fax_plays_on_use_and_swaps_to_its_loop() {
    let Some(mut w) = start("07000001") else { return };
    assert_eq!(sp(&w, 79).state, 1, "primed at create [M 0x1db9a8 → 0x1dbc08 else-arm]");
    w.scene.sim.as_mut().unwrap().drones.scripts.players.iter_mut().find(|p| p.placement == 79).unwrap().activated = true;
    let mut states = Vec::new();
    for _ in 0..120 { let _ = tick_writes(&mut w); states.push(sp(&w, 79).state); }
    assert_eq!(states[0], 2);
    let swap = states.iter().position(|&s| s == 3).expect("the swap to state 3");
    assert!((88..=93).contains(&swap), "0x06000016 runs its 91 ticks: {swap}");
    assert_eq!(sp(&w, 79).cur, 1, "script B is current");
    assert!(!w.scene.sim.as_ref().unwrap().disabled, "the fax is not a cut-scene");
}

/// 07000002 SP #399 (0x0600007F, loadable pack 07900002, mask 1, out 0x35): the SEQ_AND #496
/// raises 0x35 from the AND #397 (the four guards' death channels 0x29/0x2A/0x88/0x49) then the
/// Touch #495 (Bond in the bathhouse) [D; M Trigger_Update case 4]. The scene holds Bond for its
/// 740 ticks and hands him back at the s2 Bond animation's pose (s3 event 6, previous stream s2).
/// Sister: the deaths alone (no plate) do not start it.
#[test]
fn the_02_bathhouse_scene_plays_from_the_seq_and() {
    let Some(mut w) = start("07000002") else { return };
    let mut idle = start("07000002").unwrap();
    {
        let sim = idle.scene.sim.as_mut().unwrap();
        let f = sim.drones.frame;
        for c in [0x29, 0x2a, 0x88, 0x49] { sim.drones.channels.set(c, 1, f); }
    }
    assert_eq!(run(&mut idle, 399, 30).state, 0, "sister: the AND alone does not open the SEQ_AND");
    {
        let sim = w.scene.sim.as_mut().unwrap();
        let f = sim.drones.frame;
        for c in [0x29, 0x2a, 0x88, 0x49] { sim.drones.channels.set(c, 1, f); }
        sim.place_bond([-45.0, 5.2, 11.7], 0.0); // inside Touch #495's volume [D its tris' box]
    }
    let r = run(&mut w, 399, 800);
    assert!(r.writes.iter().any(|&(t, c, v)| (c, v) == (0x35, 1) && t <= 2), "the SP's trigger: {:?}", r.writes);
    assert!((738..=743).contains(&r.disabled), "Bond held for the scene's 740 ticks: {}", r.disabled);
    assert_eq!(r.state, 5);
    assert!(r.enabled_at.is_some());
}

/// 07000003 SP #475 (0x06000080, mask 1, out 0x36): TOUCH_ONCE #416/#417 → ch 0x36. 390 ticks;
/// event 6 [0xFFFFFFFF] at t389 snapshots the s1 Bond animation (enable mode 0xFF: the
/// wire/creep-wall attach pass [M 0x195498]). Sister: nothing raised, nothing plays.
#[test]
fn the_03_library_scene_plays_from_its_plates() {
    let Some(mut w) = start("07000003") else { return };
    let mut idle = start("07000003").unwrap();
    assert_eq!(run(&mut idle, 475, 30).state, 0, "sister");
    let f = w.scene.sim.as_ref().unwrap().drones.frame;
    w.scene.sim.as_mut().unwrap().drones.channels.set(0x36, 1, f);
    let r = run(&mut w, 475, 420);
    assert!((388..=392).contains(&r.disabled), "Bond held for the scene's 390 ticks: {}", r.disabled);
    assert_eq!(r.state, 5);
    assert!(dist(r.before, r.after) > 1.0, "the hand-back moves Bond to the scene's end pose");
}

/// 07000003 the Dragon Safe: SP #110 (mode 64) is primed at create, so its t0 Entity (the dragon
/// 0x020005F0) exists and is the use target [M Player_Activate 0x1a5170 → SP_Activate 0x1dc338];
/// its twin #109 (mode 0, the same script) loads nothing until triggered and has no entity, so
/// nothing can ever use it. E on #110 plays 0x06000563: ch 0x96 = 1 at t119 (s3 event 0xD, the
/// alarm channel `Drone_InitComms` 0x139520:255 reads), the end at t121, stay → state 5, and
/// event 0xC (keep objects) leaves the opened dragon and the keycard behind.
#[test]
fn the_03_dragon_safe_opens_from_the_primed_player_only() {
    let Some(mut w) = start("07000003") else { return };
    assert_eq!(sp(&w, 110).state, 1, "#110 primed");
    assert_eq!(sp(&w, 109).state, 0, "#109 waits unloaded");
    {
        // The use pick's candidates are the class-0 script entities of the current SCRIPTINFO
        // (`Player::entity_use_targets`, obj+0xE4 [M 0x1d8d78:108-110]).
        let scripts = &w.scene.sim.as_ref().unwrap().drones.scripts;
        assert!(scripts.stream_hashes_for_placement(110).contains(&0x0200_05f0), "#110's dragon entity exists");
        assert!(scripts.stream_hashes_for_placement(109).is_empty(), "#109 has no entity to use");
    }
    w.scene.sim.as_mut().unwrap().drones.scripts.players.iter_mut().find(|p| p.placement == 110).unwrap().activated = true;
    let r = run(&mut w, 110, 140);
    assert!(r.writes.iter().any(|&(t, c, v)| (c, v) == (0x96, 1) && t == 119), "ch 0x96 at t119 [D s3]: {:?}", r.writes);
    assert_eq!(r.state, 5);
    assert_eq!(r.disabled, 0, "no cut-scene");
}
