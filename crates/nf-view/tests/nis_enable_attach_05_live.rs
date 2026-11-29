//! The cut-scene hand-back's attach pass (`Player_Enable` 0x195498:89-110) on 07000005's ledge
//! cut-scene 0x06000994.
//!
//! Evidence:
//! - `Script_Free` 0x1da880:44-48 calls `Player_Enable(glb_players, SCRIPTINFO+0x40, +0xAB6)` for
//!   a script whose event 6 ran; +0xAB6 is event 6's param 0 [M `Script_EventHandler` 0x1d94c0
//!   case 6].
//! - `Player_Enable` with a non-zero mode runs `Collide_SphereIntersect(obj+0x30, 2.0, …)` and
//!   walks the hits for the first class-',' (wire, `Player_CollWire`) or class-'+' (creepwall,
//!   `Player_CollCreepWall`) object [M 0x195498:89-110].
//! - 0x06000994's stream 10 creates an entity on key 266 at t1399 and stream 11 fires event 6 with
//!   param 0 = 2 the same tick [D 07000005.bin]; key 266 sits at (25.514, 32.351, 65.198), 0.275
//!   off the "Wall Hug Short" creepwall's axis (#140, x 25.789, z 60.21..71.41) [D].
//! Opt-in via `NF_ISO`.

fn iso() -> Option<String> { std::env::var("NF_ISO").ok() }

const IDENT: [[f32; 4]; 4] = [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.0, 0.0, 0.0, 1.0]];

/// The disc's event-6 modes the hand-back reads [D]: 0x06000994 is the one script whose mode is
/// non-zero AND whose level carries a creepwall or wire.
#[test]
fn ledge_scene_hands_back_with_mode_2() {
    let Some(iso) = iso() else { eprintln!("NF_ISO not set — skipping"); return };
    let scene = nf_view::load(&iso, "07000005.bin", false).expect("load 05");
    let sim = scene.sim.as_ref().unwrap();
    let nis = sim.drones.scripts.lib.get(&0x0600_0994).expect("0x06000994 ships in 05's archive");
    let ev6: Vec<(usize, Vec<u32>)> = nis.streams.iter().enumerate()
        .flat_map(|(si, s)| s.decode().into_iter().map(move |c| (si, c)))
        .filter_map(|(si, c)| match c { nf_formats::nis::Cmd::Event { kind: 6, params } => Some((si, params)), _ => None })
        .collect();
    assert_eq!(ev6, vec![(11, vec![2])], "stream 11's event 6, mode 2 [D]");
}

/// The real script path: the level's own ScriptPlayer for 0x06000994 (mask 1, out channel 0x43,
/// stay [D 07000005.bin]) starts on channel 0x43 — the "WallHug_touchplate" write — plays to its
/// end, and its free hands Bond back with mode 2,
/// and the attach pass puts him back on the creepwall's crawl [M 0x195498:89-110 →
/// `Player_CollCreepWall` 0x196758]. On the old tree the mode was dropped and Bond stood on the
/// ledge in the walk substate.
#[test]
fn ledge_scene_hand_back_resumes_the_crawl() {
    let Some(iso) = iso() else { eprintln!("NF_ISO not set — skipping"); return };
    let mut scene = nf_view::load(&iso, "07000005.bin", false).expect("load 05");
    let sim = scene.sim.as_mut().unwrap();
    let wall = sim.creepwalls.iter().position(|w| w.placement == 140).expect("creepwall #140 [D]");
    assert!(sim.drones.scripts.players.iter().any(|p| p.scripts[0] == 0x0600_0994 && p.stay && p.out == 0x43),
        "the level's ScriptPlayer for the ledge scene [D]");
    let f = sim.drones.frame;
    sim.drones.channels.set(0x43, 1, f);
    let mut was_disabled = false;
    let mut handed_back = false;
    for _ in 0..1700 {
        sim.step_bond(Default::default(), false, false, false);
        if sim.disabled { was_disabled = true; }
        if was_disabled && !sim.disabled { handed_back = true; break; }
    }
    assert!(handed_back, "the scene's event 4 disables Bond and its free re-enables him");
    assert_eq!(sim.bond.substate, nf_game::player::SS_CREEP, "mode 2 attaches to the creepwall [M 0x195498:89-110]");
    assert_eq!(sim.bond.creep, Some(wall), "the wall the hand-back point touches: #140");
    let p = sim.bond.pos;
    assert!((p[2] - 65.198).abs() < 0.05, "the crawl starts at the hand-back point's z (key 266 [D]), got {p:?}");
}

/// The control: the same hand-back point with mode 0 attaches nothing [M 0x195498:89 — the pass
/// runs only when the mode is non-zero].
#[test]
fn mode_0_hand_back_attaches_nothing() {
    let Some(iso) = iso() else { eprintln!("NF_ISO not set — skipping"); return };
    let mut scene = nf_view::load(&iso, "07000005.bin", false).expect("load 05");
    let sim = scene.sim.as_mut().unwrap();
    let mut m = IDENT;
    m[3] = [25.5141, 32.351196, 65.1978, 1.0];
    sim.drones.player_events.push(nf_game::nis::Request::PlayerDisable);
    sim.step_bond(Default::default(), false, false, false);
    sim.drones.player_events.push(nf_game::nis::Request::PlayerEnable { at: Some(m), mode: 0 });
    sim.step_bond(Default::default(), false, false, false);
    assert_ne!(sim.bond.substate, nf_game::player::SS_CREEP, "mode 0: no attach");
    sim.drones.player_events.push(nf_game::nis::Request::PlayerDisable);
    sim.step_bond(Default::default(), false, false, false);
    sim.drones.player_events.push(nf_game::nis::Request::PlayerEnable { at: Some(m), mode: 2 });
    sim.step_bond(Default::default(), false, false, false);
    assert_eq!(sim.bond.substate, nf_game::player::SS_CREEP, "mode 2 at the same point attaches");
}
