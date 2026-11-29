//! water-switch-46: 07000046's rising pool. Opt-in via `NF_ISO`.
//!
//! [M SS_Update 0x1a9948:134-136] every update of a SimpleScript whose ext+0x2A (placement param
//! 7, `SS_Create` 0x1a9c58:48-50) is set writes its world-sphere centre y (obj+0x84) into its
//! cel's water surface `cel+0x90`. 07000046's #54 is the one such SS on the disc [D census]: the
//! pool plane, 2 keys y −14.82 → −9.06, rate 300, channel 0x26 (mask 1: channel-driven). Its
//! room (cel 1) is no 0xC023 cel — the plane alone makes it water, from the first update.
//!
//! [M Player_InWater 0x195e50:17-20] in a match (`MPSettings+0x180 != 0`) the player never enters
//! the swim substate; [M Player_Collision 0x194df0:99-149] the walk's root under `cel+0x90` takes
//! no gravity and no velocity integration; [M Player_MonitorAir 0x191a70] the head under the
//! surface drains the air at 5/s whatever the substate (bar zero-g).

use nf_view::scene::Sim;

fn load() -> Option<Sim> {
    let iso = std::env::var("NF_ISO").ok()?;
    let mut scene = nf_view::load(&iso, "07000046.bin", false).expect("load 07000046");
    scene.sim.take()
}

fn step(sim: &mut Sim) {
    if sim.disabled { sim.drones.scripts.skip_request = true; }
    sim.step_bond(nf_game::player::Input::default(), false, false, false);
}

fn pool_cel(sim: &Sim) -> usize {
    let s = sim.drones.sss.list.iter().find(|s| s.placement == 54).expect("SS #54");
    assert!(s.water, "#54 carries the water-plane flag (param 7)");
    sim.cel_at(s.world_sphere().0).expect("the pool's cel")
}

#[test]
fn the_pool_plane_sets_and_raises_its_cels_water() {
    let Some(mut sim) = load() else { eprintln!("NF_ISO not set"); return };
    let cel = pool_cel(&sim);
    for _ in 0..3 { step(&mut sim); }
    let w0 = sim.cels[cel].water;
    eprintln!("rest water {w0}");
    assert!((w0 - -14.81773).abs() < 1e-3, "at rest the cel's surface is the plane's key-0 y: {w0}");
    let f = sim.drones.frame;
    sim.drones.channels.set(0x26, 1, f);
    let mut ws = Vec::new();
    for _ in 0..330 { step(&mut sim); ws.push(sim.cels[cel].water); }
    eprintln!("water t60 {} t150 {} t330 {}", ws[60], ws[150], ws[329]);
    assert!(ws.windows(2).all(|p| p[1] >= p[0] - 1e-4), "the surface only rises");
    assert!(ws[150] > -13.0 && ws[150] < -10.5, "half way up at the middle of the 300-tick sweep: {}", ws[150]);
    assert!((ws[329] - -9.059155).abs() < 0.02, "the surface ends at the plane's key-1 y: {}", ws[329]);
}

/// 07000041's pool (cel 6, the one 0xC023 cel of the map [D census]: surface −2.766 = the cel's
/// top, floor −3.816 [D collision]). Placed with the root just under the surface (inside the
/// cel; a walk-in from the bank never gets there — the standing root, floor + 1.1, sits above the
/// cel's top). Single player swims there [M 0x195e50: `pos.y − 0.3 < surface` →
/// `ChangeSubState(3)`]; in a match the player keeps walking — no swim substate (so no air pane
/// [M Player_MonitorAir 0x191a70:16-23 enables pane 5 only for substate 3/6]) — and the root
/// under the surface stops the fall [M Player_Collision 0x194df0:99-149].
#[test]
fn a_match_player_walks_through_the_07000041_pool() {
    let Some(iso) = std::env::var("NF_ISO").ok() else { eprintln!("NF_ISO not set"); return };
    let run = |mp: u32| {
        let mut scene = nf_view::load(&iso, "07000041.bin", false).expect("load 07000041");
        let mut sim = scene.sim.take().expect("sim");
        sim.drones.mp_master = mp; // the MP load's write (lib.rs: `sim.drones.mp_master = m.settings.master`)
        for _ in 0..3 { step(&mut sim); }
        sim.bond = nf_game::player::Bond::new([52.34, -2.9, -40.16], 0.0); // root under the surface
        let z0 = sim.bond.pos[2];
        let mut subs = Vec::new();
        let mut in_pool = false;
        for _ in 0..120 {
            if sim.disabled { sim.drones.scripts.skip_request = true; }
            sim.step_bond(nf_game::player::Input { forward: 1.0, ..Default::default() }, false, false, false);
            subs.push(sim.bond.substate);
            in_pool |= sim.cel_at(sim.bond.pos).is_some_and(|c| sim.cels[c].water > -2.8 && sim.cels[c].water < -2.7);
        }
        eprintln!("mp {mp}: subs {:?} pos {:?} moved {} in_pool {in_pool}", &subs[..40], sim.bond.pos, sim.bond.pos[2] - z0);
        (subs, sim.bond.pos, sim.bond.pos[2] - z0, in_pool)
    };
    let (subs, pos, moved, in_pool) = run(1);
    assert!(in_pool, "the root reached the pool cel");
    assert!(subs.iter().all(|&s| s == nf_game::player::SS_WALK), "a match player never swims: {subs:?}");
    assert!(pos[1] > -3.816103 + 0.9, "he stands at the floor or wades above it: {pos:?}");
    assert!(moved > 1.0, "he walks on through the pool: {moved}");
    let (subs, _, _, _) = run(0);
    assert!(subs.contains(&nf_game::player::SS_SWIM), "single player swims at the same spot");
}
