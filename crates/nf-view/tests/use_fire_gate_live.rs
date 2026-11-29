//! The use key's two input gates.
//!
//! - Fire held: `Player_WeaponFiring` 0x1a5460:393-402 reads the use press only inside
//!   `if (Input_Action(slot, 9, 1) == 0)`: action 9 is fire, mask 1 its held bit. With fire held
//!   the fresh use press (`Input_Action(slot, 0xe, 4)`) is never read and `Player_Activate`
//!   0x1a5170 does not run [M].
//! - Cut-scene: a script's `Player_Disable(player, 0)` writes `BLData+0x94A = 0` [M 0x195f70:16]
//!   and `Player_Update` 0x193600:80-87 returns before any input arm while +0x94A != 1, so
//!   `Player_WeaponFiring` (:413) and the use key never run [M].
//!
//! The pins drive the real sim path (`nf_view::load` + `Sim::step_bond`) on 07000001's first
//! kind-2 slide door (the door react test's door and stand); 07000001 opens on its intro scene
//! with Bond disabled.
//!
//! Opt-in via `NF_ISO`.

fn iso() -> Option<String> { std::env::var("NF_ISO").ok() }

fn tick(scene: &mut nf_view::scene::Scene, n: u32) {
    let sim = scene.sim.as_mut().unwrap();
    for _ in 0..n { sim.step_bond(Default::default(), false, false, false); }
}

/// The door leaf's posed collision box (its glist shape through the live matrix).
fn leaf_box(scene: &nf_view::scene::Scene, di: usize) -> ([f32; 3], [f32; 3]) {
    let sim = scene.sim.as_ref().unwrap();
    let d = &sim.drones.doors.list[di];
    let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
    for t in sim.world.shape(d.glist).expect("the door's collision shape") {
        for p in t {
            let w = nf_formats::placement::transform(&d.matrix, *p);
            for k in 0..3 { lo[k] = lo[k].min(w[k]); hi[k] = hi[k].max(w[k]); }
        }
    }
    (lo, hi)
}

/// Stand at `stand`, look at `target`, press E on one tick with the fire lane `fire`.
fn aim_press(scene: &mut nf_view::scene::Scene, stand: [f32; 3], target: [f32; 3], fire: bool) {
    let sim = scene.sim.as_mut().unwrap();
    sim.bond.pos = stand;
    sim.bond.vel = [0.0; 3];
    for _ in 0..2 { sim.step_bond(Default::default(), false, false, false); }
    let h = sim.bond.head();
    let d = [target[0] - h[0], target[1] - h[1], target[2] - h[2]];
    let l = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
    sim.bond.yaw = d[0].atan2(d[2]);
    sim.bond.pitch = (d[1] / l).asin() / std::f32::consts::FRAC_PI_2;
    let input = nf_game::player::Input { fire, ..Default::default() };
    sim.step_bond(input, fire, false, true);
}

/// Returns the door's state 120 ticks after an E press made with fire held (`fire`) or not,
/// during the opening scene (`in_scene`) or after it is skipped.
fn press_door(iso: &str, fire: bool, in_scene: bool) -> u16 {
    let mut scene = nf_view::load(iso, "07000001.bin", false).expect("load 07000001");
    {
        let sim = scene.sim.as_mut().unwrap();
        sim.step_bond(Default::default(), false, false, false);
        assert!(sim.disabled, "07000001 starts on its intro scene with Bond disabled");
        if !in_scene {
            // The game's own skip action until the scene hands Bond back.
            for _ in 0..2000 {
                if !sim.disabled { break; }
                sim.drones.scripts.skip_request = true;
                sim.step_bond(Default::default(), false, false, false);
            }
            assert!(!sim.disabled, "the intro never handed Bond back");
            for _ in 0..10 { sim.step_bond(Default::default(), false, false, false); }
        }
    }
    let di = scene.sim.as_ref().unwrap().drones.doors.list.iter().position(|d| d.kind == 2)
        .expect("a kind-2 slide door exists on 07000001");
    let door_pos = scene.sim.as_ref().unwrap().drones.doors.list[di].pos;
    let (lo, hi) = leaf_box(&scene, di);
    let mid = [(lo[0] + hi[0]) * 0.5, (lo[1] + hi[1]) * 0.5, (lo[2] + hi[2]) * 0.5];
    let before = scene.sim.as_ref().unwrap().drones.doors.list[di].state;
    assert_eq!(before, 2, "the slide door starts closed");
    aim_press(&mut scene, [hi[0] + 1.4, door_pos[1] + 1.1, mid[2]], [hi[0], mid[1], mid[2]], fire);
    assert_eq!(scene.sim.as_ref().unwrap().disabled, in_scene, "the press ran in the wrong phase");
    tick(&mut scene, 120);
    scene.sim.as_ref().unwrap().drones.doors.list[di].state
}

/// E with fire held leaves the door shut [M 0x1a5460:393-397]; the sister press without fire,
/// from the same stand and aim, opens it (state 4).
#[test]
fn use_press_with_fire_held_does_nothing() {
    let Some(iso) = iso() else { eprintln!("NF_ISO not set, skipping"); return };
    assert_eq!(press_door(&iso, false, false), 4, "sister: the plain E press opens the slide door");
    assert_eq!(press_door(&iso, true, false), 2, "an E press with fire held must not reach Player_Activate");
}

/// E during the opening scene leaves the door shut [M 0x193600:80-87, 0x195f70:16]; the sister
/// is the plain press after the scene (the test above).
#[test]
fn use_press_during_a_cut_scene_does_nothing() {
    let Some(iso) = iso() else { eprintln!("NF_ISO not set, skipping"); return };
    assert_eq!(press_door(&iso, false, true), 2, "an E press while a script holds Bond must not reach Player_Activate");
}
