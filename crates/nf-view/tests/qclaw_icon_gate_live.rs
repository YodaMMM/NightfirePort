//! The Q-Claw's fire gate [M Player_WeaponFiring 0x1a5460:515-528]: on the fire-held arm a 0x50/0x51
//! record RETURNS before `Player_RoundToFire` unless the player's third-icon context byte
//! `BLData+0x95F` reads 2 (a type-2 icon's arm) or the match is multiplayer (`MPSettings+0x180`).
//! 07000014 carries one type-2 icon on the trench floor under each grapple point [D icon census:
//! (45.27, 0.41, 62.94) under GRAPPLEPOINT_SkyBridge (45.29, 5.10, 62.94)]. Fails on the old code,
//! which latched from anywhere the bolt ray reached.

fn iso() -> String { std::env::var("NF_ISO").expect("NF_ISO") }

const POINT: [f32; 3] = [45.2888, 5.0961, 62.9362]; // [D placement; the port's resolution]

/// Stand Bond at `at`, draw the claw, aim the head ray at the SkyBridge point and hold fire.
/// Returns (the context byte before the press, latched).
fn press_at(at: [f32; 3]) -> (u8, bool) {
    let mut scene = nf_view::load(&iso(), "07000014.bin", false).unwrap();
    let sim = scene.sim.as_mut().unwrap();
    for _ in 0..60 { sim.step_bond(Default::default(), false, false, false); }
    sim.bond.pos = at;
    sim.bond.pre_collide = at;
    sim.bond.vel = [0.0; 3];
    sim.bond.crouched = false;
    for _ in 0..30 { sim.step_bond(Default::default(), false, false, false); }
    for _ in 0..120 {
        sim.step_bond(nf_game::player::Input { switch_to: Some(0x50), ..Default::default() }, false, false, false);
        if sim.gun.weapon == 0x50 && sim.gun.switch_state == 0 { break; }
    }
    assert_eq!(sim.gun.weapon, 0x50, "the Q-Claw is drawn");
    // qclaw-bolt: the trench's route lid SP #328 ("Vent_StoreRoom_Graphic", script 0x06000A3B [D])
    // lies across the shaft under the point; the claw's bolt stops on its prop (the claw skips the
    // surface pass [M Bullet_CollisionHandler 0x12ce80:145-160]; the live #626 twin held its rope at
    // y 2.342 under the same lid kind [L live-1129-qclaw run.txt]). Open it with the use key first,
    // looking up at it, as the route does. Inside the icon's arm only — the sister stance outside
    // stays a plain press.
    if let Some(spi) = sim.drones.scripts.players.iter().position(|p| p.placement == 328) {
        let lid = [45.28291f32, 2.3715038, 62.940994]; // the lid's use sphere [D the SP's entity pick]
        let near = ((at[0] - lid[0]).powi(2) + (at[2] - lid[2]).powi(2)).sqrt() < 1.5;
        for k in 0..90 {
            if !near { break; }
            let h = sim.bond.head();
            let (dx, dy, dz) = (lid[0] - h[0], lid[1] - h[1], lid[2] - h[2]);
            sim.bond.yaw = dx.atan2(dz);
            sim.bond.pitch = dy.atan2((dx * dx + dz * dz).sqrt()) / std::f32::consts::FRAC_PI_2;
            sim.step_bond(Default::default(), false, false, k % 6 == 0);
            if sim.drones.scripts.players[spi].state != 1 { break; }
        }
        if near { assert!(sim.drones.scripts.players[spi].state != 1, "the use key opens the lid SP #328 [M SP_Activate 0x1dc338]"); }
        for _ in 0..90 { if !near { break; } sim.step_bond(Default::default(), false, false, false); }
    }
    let h = sim.bond.head();
    let (dx, dy, dz) = (POINT[0] - h[0], POINT[1] - h[1], POINT[2] - h[2]);
    sim.bond.yaw = dx.atan2(dz);
    sim.bond.pitch = dy.atan2((dx * dx + dz * dz).sqrt()) / std::f32::consts::FRAC_PI_2;
    sim.step_bond(Default::default(), false, false, false);
    let ctx = sim.bond.icon_ctx;
    let mut latched = false;
    // qclaw-bolt: the bolt flies 0.6667 a tick [L record 0x50 +0x20] before it latches.
    for _ in 0..90 {
        sim.step_bond(nf_game::player::Input { fire: true, ..Default::default() }, true, false, false);
        if sim.bond.grapple.is_some() { latched = true; break; }
    }
    (ctx, latched)
}

#[test]
fn the_claw_fires_from_the_icon_arm() {
    // qclaw-bolt: the hook test is the hook's own sphere [M Collide_PickObj 0x1eae80:91-107]; the old
    // stance (44.37, 62.84) skimmed it only inside the port's +1.0 window. Under the icon's centre the
    // bolt meets the hook [the reel survey: icon 2 → the SkyBridge point hangs].
    let (ctx, latched) = press_at([45.27, 0.45, 62.94]);
    assert_eq!(ctx, 2, "the trench floor under the SkyBridge point is the type-2 icon's arm [D]");
    assert!(latched, "the claw latches the SkyBridge point from the icon's arm [M 0x1a5460:515-528]");
}

#[test]
fn the_claw_does_not_fire_outside_the_icon_arm() {
    // The corridor floor 3.5 u east of the icon: the bolt ray still reaches the point, but no icon
    // arms here, so the press returns before the pull.
    let (ctx, latched) = press_at([48.8, 0.45, 62.8]);
    assert_eq!(ctx, 0xff, "no third icon arms on the corridor floor");
    assert!(!latched, "outside a type-2 icon's arm the claw does not fire [M 0x1a5460:515-528]");
}
