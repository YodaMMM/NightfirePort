//! fix-gadgets: the Q-Claw grapple through the real sim path.
//!
//! The game: the claw (**0x50/0x51** — the bank's "Grapple" records, `weapon_data+0x70 & 0x40`
//! [L ee_start_05.bin; fix-qclaw] — the old 0x4A/0x4C ids were the STUNNER's, the hardcoded table's
//! shift) out, the fire's bolt hits the class-0x51 point and `Player_SetGrapplePoint` 0x195da0
//! enters the substate 2, phase 1; `Player_SSGrapple` 0x192860 reels Bond toward the point (the
//! pull 0.05/tick up to 1.5 single-player [M 0x192860:96-104]), hangs him under 2.0 from it — and
//! the polarity is the game's own: the HANG HOLDS while the fire is held [M 0x192860:57-62] and the
//! button's RELEASE detaches [M 0x192860:64-66] (fix-gadgets2). The bolt dies at the claw's own
//! `weapon_data+0x1c` = 50.0 for 0x50 [M 0x12e7b0:158; L ee_start_05.bin], so Bond stands close.
//! The claw is equipped the way `--give 0x50` draws it (the real inventory + switch path).

use nf_game::player::Input;

fn iso() -> String { std::env::var("NF_ISO").expect("NF_ISO") }

/// 07000005's grapple point #282 (13.75, 32.29, 57.30 [D placement probe]): Bond stands ~4 units
/// away (inside the claw's 50.0 bolt range [M 0x12e7b0:158 + weapon_data[0x50]+0x1c]), draws the
/// claw through the `--give` path, aims through the look input, and HOLDS the fire — the reel pulls
/// him to the point, the hang holds while held; the button's RELEASE puts him back in the walk
/// substate.
#[test]
fn the_q_claw_reels_bond_to_the_grapple_point_and_releases() {
    let iso = iso();
    let mut scene = nf_view::load(&iso, "07000005.bin", false).expect("load 07000005");
    let sim = scene.sim.as_mut().unwrap();
    assert!(!sim.drones.grapple_points.is_empty(), "07000005 carries grapple points [D #281/#282]");
    assert!(*sim.drones.inventory.owned.get(0x50).unwrap_or(&false), "the claw (0x50) is owned at the level start [L]");
    // Stand on the ledge inside the type-2 third icon's arm [D (-18.46, 37.49, -72.49) r 3.39] — the claw
    // fires only there [M 0x1a5460 `BL+0x95F == 2`] — 15.4 units from point #281, and draw the claw like --give does.
    sim.bond.pos = [-18.28, 38.19, -71.83];
    sim.bond.yaw = 0.0;
    let wd = sim.weapons.clone();
    let rounds = wd.clip_size(0x50).max(1);
    let _ = sim.drones.inventory.equip_weapon(&wd, 0x50, rounds, true); // the owned re-equip may decline
    sim.gun.switch_request = 0x50;
    let mut equipped = false;
    for _ in 0..120 {
        sim.step_bond(Input::default(), false, false, false);
        if sim.gun.weapon == 0x50 { equipped = true; break; }
    }
    assert!(equipped, "the claw (0x50) must draw; weapon {:#x}", sim.gun.weapon);
    let target = [-3.3962271f32, 42.940285, -71.76922];
    // Aim at the point first (no fire), then HOLD the fire: the substate 2 latches and the reel
    // runs while held (phase 1 reads no fire input [M 0x192860:79-121]).
    for _ in 0..200 {
        let (turn, look) = aim_inputs(&scene, target);
        scene.sim.as_mut().unwrap().step_bond(Input { turn, look, ..Default::default() }, false, false, false);
    }
    // Sister: aiming alone never plays the claw's latch sound.
    assert!(!scene.sim.as_ref().unwrap().drones.audio.live_ids().contains(&nf_view::scene::GRAPPLE_LATCH_SFX),
        "no latch sound before the fire");
    let mut hung = false;
    let mut latch_sounds = 0;
    let mut latched_at: Option<u32> = None;
    let mut bolt_seen = false;
    let stand = scene.sim.as_ref().unwrap().bond.pos;
    for t in 0..1200u32 {
        let (turn, look) = aim_inputs(&scene, target);
        let was_walk = scene.sim.as_ref().unwrap().bond.grapple.is_none();
        scene.sim.as_mut().unwrap().step_bond(Input { turn, look, ..Default::default() }, true, false, false);
        let sim = scene.sim.as_mut().unwrap();
        // qclaw-bolt: the bolt flies first (0.6667 a tick [L record 0x50 +0x20]); while it does,
        // `BL+0x160` freezes the walk's turn/strafe/forward [M Player_Move 0x191dd0:78-83].
        if sim.claw_bolt_live() {
            // The release frame: the fire script spawns the bolt at frame +0x44 = 20 [L record 0x50;
            // M Player_SetWeaponAnimObj 0x1a2e38:416-420]; the live 07000014 press saw BL+0x160 rise
            // 21 frames after the pad write [L PCSX2 2026-11-29, live-1129-qclaw run.txt — one more
            // frame for the pad read].
            if !bolt_seen { assert!((18..=21).contains(&t), "the bolt spawns on the fire script's frame 20, got tick {t}"); }
            bolt_seen = true;
            let p = sim.bond.pos;
            assert!((p[0] - stand[0]).abs() < 1e-3 && (p[2] - stand[2]).abs() < 1e-3, "Bond stands still while the bolt flies: {p:?}");
        }
        // The latch tick plays 0x28d once [M Bullet_Delete 0x12e660:53].
        if was_walk && sim.bond.grapple.is_some() {
            latched_at = Some(t);
            latch_sounds = sim.drones.audio.live_ids().iter().filter(|&&id| id == nf_view::scene::GRAPPLE_LATCH_SFX).count();
        }
        let sim = scene.sim.as_ref().unwrap();
        if let Some(g) = sim.bond.grapple.as_ref() {
            // The hang point is where the bolt stopped [M Bullet_Delete 0x12e660:55], short of the
            // hook's centre along the aim, never past its own sphere's far side.
            let off = ((g.point[0] - target[0]).powi(2) + (g.point[1] - target[1]).powi(2) + (g.point[2] - target[2]).powi(2)).sqrt();
            assert!(off < 1.4, "the hang point is the bolt's stop on the hook (off {off:.2})");
            let d = ((sim.bond.pos[0] - g.point[0]).powi(2) + (sim.bond.pos[1] - g.point[1]).powi(2) + (sim.bond.pos[2] - g.point[2]).powi(2)).sqrt();
            if g.phase == 2 && d < 2.0 { hung = true; break; }
        }
        if latched_at.is_some() {
            assert!(!(sim.bond.substate == nf_game::player::SS_WALK && sim.bond.grapple.is_none()),
                "the grapple must not detach while the fire is held (the game holds the hang [M 0x192860:57-62])");
        }
    }
    assert!(bolt_seen, "the claw fires a bolt");
    // The hook sits ~15 units out: at 0.6667 a tick the bolt needs > 15 ticks to reach it.
    assert!(latched_at.is_some_and(|t| t > 15), "the latch waits for the bolt's flight, got {latched_at:?}");
    assert_eq!(latch_sounds, 1, "the latch plays the claw's 0x28d once [M Bullet_Delete 0x12e660:53]");
    let sim = scene.sim.as_ref().unwrap();
    assert!(hung, "the reel must hang Bond at the point (pos {:?}, phase {:?})",
        sim.bond.pos, sim.bond.grapple.as_ref().map(|g| g.phase));
    // The button's RELEASE detaches him [M 0x192860:64-66] back to the walk substate.
    scene.sim.as_mut().unwrap().step_bond(Input::default(), false, false, false);
    let sim = scene.sim.as_ref().unwrap();
    assert_eq!(sim.bond.substate, nf_game::player::SS_WALK, "the release returns Bond to the walk substate");
    assert!(sim.bond.grapple.is_none(), "the grapple state clears on release");
}

fn aim_inputs(scene: &nf_view::scene::Scene, target: [f32; 3]) -> (f32, f32) {
    let sim = scene.sim.as_ref().unwrap();
    let bp = sim.bond.pos;
    let dx = target[0] - bp[0];
    let dz = target[2] - bp[2];
    let dy = target[1] - (bp[1] + sim.bond.eye - sim.bond.crouch_drop);
    let desired = dx.atan2(dz);
    let err = desired - sim.bond.yaw;
    let want_pitch = (dy / dxz(bp, target).max(0.5)).atan() / std::f32::consts::FRAC_PI_2;
    (err.clamp(-0.08, 0.08), (want_pitch - sim.bond.pitch).clamp(-0.08, 0.08))
}

fn dxz(a: [f32; 3], b: [f32; 3]) -> f32 { ((a[0] - b[0]).powi(2) + (a[2] - b[2]).powi(2)).sqrt() }
