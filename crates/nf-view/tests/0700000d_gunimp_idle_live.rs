//! The 0700000d mounted laser (#225) off the mount: the idle drains and the crouch refusal.
//!
//! [M `GunImp_Update` 0x1320d8:100-113] the heat `ext+0x90` and the cooldown `ext+0x94` drain
//! 1.0 a tick, and the heat's floor clears the hot byte `ext+0x9c`, BEFORE the `obj+0xf4 == 0`
//! return at :113 — so every mount cools every tick, ridden or not. The port drained only
//! inside the mounted tick: an overheated gun left alone stayed hot (heat frozen above 200)
//! until it was remounted and sat through another ~200 mounted ticks.
//!
//! [M `GunImp_Activate` 0x132f00:15] the take-over runs only when the player object's
//! substate `obj+0xf6 != 4` (4 = the crouch substate — `PlayerAnimSetInit` 0x195b90's crouch
//! test): a crouched Bond pressing use on the mount does not mount it. The port mounted him.
//!
//! Opt-in via NF_ISO.

fn iso() -> Option<String> { std::env::var("NF_ISO").ok() }

fn at_the_mount() -> Option<nf_view::scene::Scene> {
    let iso = iso()?;
    let mut scene = nf_view::load(&iso, "0700000d.bin", false).expect("load 0700000d");
    {
        let sim = scene.sim.as_mut().unwrap();
        for _ in 0..2000 {
            sim.step_bond(Default::default(), false, false, false);
            if !sim.disabled { break; }
        }
        sim.bond.pos = [137.27, 9.33, -323.0];
        sim.bond.yaw = std::f32::consts::PI;
        sim.bond.pitch = 0.0;
    }
    Some(scene)
}

fn mount(sim: &mut nf_view::scene::Sim) -> bool {
    for _ in 0..6 {
        sim.step_bond(Default::default(), false, false, true);
        if sim.drones.props.gunimps.iter().any(|g| g.active) { return true; }
    }
    false
}

#[test]
fn an_overheated_mount_cools_while_nobody_rides_it() {
    let Some(mut scene) = at_the_mount() else { eprintln!("NF_ISO not set — skipping"); return };
    let sim = scene.sim.as_mut().unwrap();
    assert!(mount(sim), "the use key at the 0d spot mounts #225");
    // Hold the trigger through the real step until the hot byte sets: +2.0 a shot, −1.0 a tick
    // [M 0x1320d8:292-298, :100-106].
    let mut hot = false;
    for _ in 0..400 {
        sim.step_bond(Default::default(), true, false, false);
        if sim.drones.props.gunimps[0].hot { hot = true; break; }
    }
    assert!(hot, "a held trigger overheats the laser");
    let heat0 = sim.drones.props.gunimps[0].heat;
    assert!(heat0 > 200.0, "the hot byte stands above 200 heat (got {heat0})");
    // Dismount (the use key's press, action 0xe mask 4 [M 0x1320d8:119-123]).
    sim.step_bond(Default::default(), false, false, false);
    sim.step_bond(Default::default(), false, false, true);
    assert!(!sim.drones.props.gunimps[0].active, "the use key dismounts");
    // Stand off the gun for 100 ticks: it drains 1.0 a tick while idle.
    let h1 = sim.drones.props.gunimps[0].heat;
    for _ in 0..100 { sim.step_bond(Default::default(), false, false, false); }
    let h2 = sim.drones.props.gunimps[0].heat;
    assert_eq!(h1 - h2, 100.0, "the idle mount drains 1.0 a tick [M 0x1320d8:100-106 runs before the :113 state gate]");
    // Long enough for the rest of the heat: the floor clears the hot byte [M :104-105].
    for _ in 0..(h2 as usize + 2) { sim.step_bond(Default::default(), false, false, false); }
    let g = &sim.drones.props.gunimps[0];
    assert_eq!(g.heat, 0.0, "the idle mount cools to 0");
    assert!(!g.hot, "the heat's floor clears the hot byte while nobody rides the gun [M :104-105]");
    assert_eq!(g.cooldown, 0.0, "the cooldown drains too [M :107-112]");
}

#[test]
fn a_crouched_bond_cannot_take_the_mount() {
    let Some(mut scene) = at_the_mount() else { eprintln!("NF_ISO not set — skipping"); return };
    let sim = scene.sim.as_mut().unwrap();
    // Crouch (the press edge, Toggle mode) and wait out the stance change.
    let crouch = nf_game::player::Input { crouch: true, ..Default::default() };
    sim.step_bond(crouch, false, false, false);
    for _ in 0..80 { sim.step_bond(Default::default(), false, false, false); }
    assert!(sim.bond.crouched && sim.bond.substate == nf_game::player::SS_WALK, "Bond crouches (substate 4)");
    // The crouch wait walks him off the deck's edge: put him back on the spot (the same spot
    // the standing sister below mounts from) before each press.
    let place = |sim: &mut nf_view::scene::Sim| {
        sim.bond.pos = [137.27, 9.33, -323.0];
        sim.bond.vel = [0.0; 3];
        sim.bond.yaw = std::f32::consts::PI;
        sim.bond.pitch = 0.0;
    };
    for k in 0..6 {
        place(sim);
        sim.step_bond(Default::default(), false, false, false);
        place(sim);
        sim.step_bond(Default::default(), false, false, true);
        assert!(sim.bond.crouched, "still crouched at press {k}");
        assert!(!sim.drones.props.gunimps.iter().any(|g| g.active),
            "GunImp_Activate refuses a crouched player [M 0x132f00:15 — player obj+0xf6 != 4] (press {k})");
    }
    // Sister: stood up at the same spot, the same use key mounts.
    let crouch = nf_game::player::Input { crouch: true, ..Default::default() };
    sim.step_bond(crouch, false, false, false);
    for _ in 0..80 { sim.step_bond(Default::default(), false, false, false); }
    assert!(!sim.bond.crouched, "Bond stands again");
    let mut mounted = false;
    for _ in 0..6 {
        place(sim);
        sim.step_bond(Default::default(), false, false, false);
        place(sim);
        sim.step_bond(Default::default(), false, false, true);
        if sim.drones.props.gunimps.iter().any(|g| g.active) { mounted = true; break; }
    }
    assert!(mounted, "standing, the same press at the same spot mounts #225");
}
