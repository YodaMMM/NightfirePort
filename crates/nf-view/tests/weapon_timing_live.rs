//! Bond's weapon-handling timing after a shot: the view states the game enters once the fire script
//! is done, and what each refuses or allows (`Player_WeaponFiring` 0x1a5460, `Player_SetWeaponAnimObj`
//! 0x1a2e38, `Player_WeaponChange` 0x1a6f80). Driven through `Sim::step_bond`. Opt-in via `NF_ISO`.

use nf_game::player::Input;

fn load(archive: &str) -> Option<nf_view::scene::Scene> {
    // SAFETY: set before any audio thread starts; every test in this binary sets the same value.
    unsafe { std::env::set_var("NF_SILENT", "1"); }
    let iso = std::env::var("NF_ISO").ok()?;
    Some(nf_view::load_dev(&iso, archive, false).expect("level loads"))
}

fn idle(sim: &mut nf_view::scene::Sim, n: u32) {
    for _ in 0..n { sim.step_bond(Input::default(), false, false, false); }
}

fn fire(sim: &mut nf_view::scene::Sim) { sim.step_bond(Input { fire: true, ..Input::default() }, true, false, false); }

/// Give `id` with a full clip and a spare pool, and draw it.
fn give_and_draw(sim: &mut nf_view::scene::Sim, id: usize) {
    let wd = sim.weapons.clone();
    let rounds = wd.clip_size(id).max(1);
    sim.drones.inventory.equip_weapon(&wd, id, rounds, true);
    sim.drones.inventory.equip_ammo(&wd, id, rounds * 3);
    sim.gun.switch_request = id as u8;
    for _ in 0..400 {
        idle(sim, 1);
        if sim.gun.weapon == id as u8 && sim.gun.switch_state == 0 && sim.view_script == sim.weapons.idle_script(id) { return; }
    }
    panic!("weapon {id:#x} never finished its draw (weapon {:#x}, state {})", sim.gun.weapon, sim.gun.switch_state);
}

/// The satchel 0x3b carries `+0x6C & 0x400` and no +0xB4 script [D weapon_data: +0x6C 0x0c08, +0xB4 0],
/// so the press puts the view straight into state 0xc [M 0x1a5460:676-685] and the fire script's stop
/// runs case 0xc's end: the next charge comes up through the draw (+0xC0 at 1.25, view state 3/4)
/// [M 0x1a2e38 case 0xc :521-551 → case 3]. The port sent it straight to idle (no draw ever played).
#[test]
fn the_satchel_comes_back_up_through_the_draw_after_a_placement() {
    let Some(mut scene) = load("07000005.bin") else { eprintln!("NF_ISO not set, skipping"); return };
    let sim = scene.sim.as_mut().unwrap();
    idle(sim, 2);
    give_and_draw(sim, 0x3b);
    let (fire_h, draw_h) = (u32::from_le_bytes(sim.weapons.records[0x3b][0xb0..0xb4].try_into().unwrap()), sim.weapons.draw_script(0x3b));
    assert!(fire_h != 0 && draw_h != 0, "the satchel has a fire and a draw script");
    fire(sim);
    let mut saw_fire = false;
    let mut drew_after = None;
    for t in 0..400 {
        idle(sim, 1);
        if sim.view_script == fire_h { saw_fire = true; }
        if saw_fire && sim.view_script == draw_h && sim.gun.switch_state == 3 { drew_after = Some(t); break; }
        if saw_fire && sim.view_script == sim.weapons.idle_script(0x3b) && sim.gun.switch_state == 0 && !sim.gun.fire_state { break; }
    }
    assert!(saw_fire, "the placement plays the fire script");
    assert!(drew_after.is_some(), "after the placement the satchel draws again (case 0xc → 3) [M 0x1a2e38]; the view went to idle without a draw");
    // And the draw runs to idle with the clip back up (the auto-reload after the draw).
    for _ in 0..200 { idle(sim, 1); if sim.gun.switch_state == 0 && sim.gun.clip > 0 { break; } }
    assert_eq!(sim.gun.switch_state, 0, "the draw ends");
    assert!(sim.gun.clip > 0, "the next satchel is loaded");
}

/// The laser 0x4e (`+0x68 & 0x400`): released, its fire script hands over to the +0xB4 release script
/// in view state 8 [M 0x1a2e38 case 9's 0x400 arm]. The trigger is refused there
/// [M 0x1a5460:631-648, only {0, 9, 0xB} reach the shot], and the press is spent: the trigger held on
/// past the release script still takes no shot until it is pressed again. The port fired straight
/// through the release script (the meter drained on the re-press).
#[test]
fn the_laser_refuses_a_press_during_its_release_script() {
    let Some(mut scene) = load("07000005.bin") else { eprintln!("NF_ISO not set, skipping"); return };
    let sim = scene.sim.as_mut().unwrap();
    idle(sim, 2);
    sim.gun.switch_request = 0x4e;
    for _ in 0..400 { idle(sim, 1); if sim.gun.weapon == 0x4e && sim.gun.switch_state == 0 { break; } }
    assert_eq!(sim.gun.weapon, 0x4e, "the laser is drawn");
    idle(sim, 5);
    let release_h = u32::from_le_bytes(sim.weapons.records[0x4e][0xb4..0xb8].try_into().unwrap());
    assert_ne!(release_h, 0);
    // Hold 40 ticks: the beam drains the meter.
    let full = sim.drones.inventory.clip[0x4e];
    for _ in 0..40 { fire(sim); }
    assert!(sim.drones.inventory.clip[0x4e] < full, "the held laser drains its meter");
    // Release until the release script plays.
    let mut in_release = false;
    for _ in 0..60 {
        idle(sim, 1);
        if sim.view_script == release_h { in_release = true; break; }
    }
    assert!(in_release, "the release script +0xB4 plays after the hold");
    // Press and hold through the release script and past it.
    let at_press = sim.drones.inventory.clip[0x4e];
    let mut ticks_in_release = 0;
    let mut min_clip = at_press;
    for _ in 0..80 {
        fire(sim);
        if sim.view_script == release_h { ticks_in_release += 1; }
        min_clip = min_clip.min(sim.drones.inventory.clip[0x4e]);
    }
    assert!(ticks_in_release > 3, "the release script was still playing for the press ({ticks_in_release} ticks)");
    assert!(min_clip >= at_press, "no shot from a press during the release script (view state 8) [M 0x1a5460:631-648]: meter {at_press} -> {min_clip}");
    // Released and pressed again: it fires.
    idle(sim, 2);
    let before = sim.drones.inventory.clip[0x4e];
    for _ in 0..10 { fire(sim); }
    assert!(sim.drones.inventory.clip[0x4e] < before, "a fresh press after the release script fires");
}

/// The stunner 0x4a's meter refills (clip +1 every 4th frame) in every view state but 9
/// [M Player_Update 0x193600, the regen's `+0xF4 != 9` gate] — including its release script (state 8).
/// The port held the refill until the release script ended.
#[test]
fn the_stunner_meter_refills_during_its_release_script() {
    let Some(mut scene) = load("07000005.bin") else { eprintln!("NF_ISO not set, skipping"); return };
    let sim = scene.sim.as_mut().unwrap();
    idle(sim, 2);
    sim.gun.switch_request = 0x4a;
    for _ in 0..400 { idle(sim, 1); if sim.gun.weapon == 0x4a && sim.gun.switch_state == 0 { break; } }
    assert_eq!(sim.gun.weapon, 0x4a, "the stunner is drawn");
    idle(sim, 5);
    let release_h = u32::from_le_bytes(sim.weapons.records[0x4a][0xb4..0xb8].try_into().unwrap());
    for _ in 0..30 { fire(sim); }
    let mut start = None;
    let mut gained = 0i32;
    let mut ticks = 0;
    for _ in 0..80 {
        idle(sim, 1);
        if sim.view_script == release_h {
            // An off-target stunner spends nothing, so start the release with a part-drained meter.
            if start.is_none() { sim.drones.inventory.clip[0x4a] = 50; sim.gun.clip = 50; }
            let c = sim.drones.inventory.clip[0x4a] as i32;
            match start { None => start = Some(c), Some(s) => gained = c - s }
            ticks += 1;
        } else if start.is_some() { break; }
    }
    assert!(ticks >= 12, "the release script plays ({ticks} ticks)");
    assert!(gained >= 2, "the meter refills during the release script: +{gained} over {ticks} ticks");
}

/// A weapon cycle pressed during a grenade's follow-through (+0xB4, view state 0xc) is taken
/// [M 0x1a6f80:30-47: 0xc is not in the refused set]; the switch lands after the follow-through, the
/// draw reversing into it [M 0x1a2e38 case 0xc → 3 → case 4:309-315]. The port dropped the press.
#[test]
fn a_cycle_during_the_grenade_follow_through_is_taken() {
    let Some(mut scene) = load("07000005.bin") else { eprintln!("NF_ISO not set, skipping"); return };
    let sim = scene.sim.as_mut().unwrap();
    idle(sim, 2);
    give_and_draw(sim, 0x35);
    let tail_h = u32::from_le_bytes(sim.weapons.records[0x35][0xb4..0xb8].try_into().unwrap());
    assert_ne!(tail_h, 0);
    fire(sim);
    let mut pressed = false;
    for _ in 0..200 {
        if !pressed && sim.view_script == tail_h && sim.view_time > 3.0 {
            sim.step_bond(Input { weapon_cycle: 1, ..Input::default() }, false, false, false);
            pressed = true;
            assert_eq!(sim.view_script, tail_h, "the press does not cut the follow-through");
            continue;
        }
        idle(sim, 1);
        if pressed && sim.gun.weapon != 0x35 { break; }
    }
    assert!(pressed, "the follow-through played");
    assert_ne!(sim.gun.weapon, 0x35, "the cycle pressed during the follow-through switched the weapon");
}

/// A switch request written straight into `anim+0x63` (a pickup's auto-switch, `Player_EquipWeapon`
/// 0x1a8a58:72-75, no `Player_WeaponChange` gate) starts `Player_WeaponSelect` only from view state 0
/// [M 0x1a2e38:197-200, the default case]. Thrown mid-script (state 9), the grenade keeps its throw and the
/// switch lands after it. The port started the holster at once and cut the throw.
#[test]
fn a_pickup_auto_switch_waits_for_the_throw() {
    let Some(mut scene) = load("07000005.bin") else { eprintln!("NF_ISO not set, skipping"); return };
    let sim = scene.sim.as_mut().unwrap();
    idle(sim, 2);
    let start = sim.gun.weapon;
    assert!(start != 0 && start != 0x35 && start != 0x47, "a start weapon to switch back to ({start:#x})");
    give_and_draw(sim, 0x35);
    let throw_h = u32::from_le_bytes(sim.weapons.records[0x35][0xb0..0xb4].try_into().unwrap());
    assert_ne!(throw_h, 0);
    let live = |sim: &nf_view::scene::Sim| sim.drones.grenades.iter().filter(|g| g.owner == usize::MAX).count();
    let before = live(sim);
    fire(sim);
    let mut peak = live(sim);
    let mut asked = false;
    for _ in 0..40 {
        if !asked && sim.view_script == throw_h && sim.view_time > 2.0 {
            sim.drones.weapon_switch_request = Some(start as u16);
            idle(sim, 1);
            peak = peak.max(live(sim));
            asked = true;
            assert_eq!(sim.gun.weapon, 0x35, "the auto-switch does not swap the weapon mid-throw");
            assert_eq!(sim.view_script, throw_h, "the auto-switch does not cut the throw script (view state 9) [M 0x1a2e38:197-200]");
            assert_eq!(sim.gun.switch_state, 0, "no holster during the throw");
            continue;
        }
        idle(sim, 1);
        peak = peak.max(live(sim));
    }
    assert!(asked, "the throw script played");
    for _ in 0..400 { idle(sim, 1); peak = peak.max(live(sim)); if sim.gun.weapon == start && sim.gun.switch_state == 0 { break; } }
    assert!(peak > before, "the grenade left the hand before the switch (the round is not lost)");
    assert_eq!(sim.gun.weapon, start, "the pending auto-switch lands once the throw is done");
}

/// The laser 0x4e held parks its fire script at the last frame and stays in view state 9
/// [M 0x1a2e38 case 9's 0x400 arm: `break` while the trigger is held and ammo is left], which
/// `Player_WeaponChange` refuses [M 0x1a6f80:33-47]. A weapon cycle pressed during the hold is dropped.
/// The port read "fire script still advancing" and took the press.
#[test]
fn a_cycle_while_holding_the_laser_is_refused() {
    let Some(mut scene) = load("07000005.bin") else { eprintln!("NF_ISO not set, skipping"); return };
    let sim = scene.sim.as_mut().unwrap();
    idle(sim, 2);
    let start = sim.gun.weapon;
    sim.gun.switch_request = 0x4e;
    for _ in 0..400 { idle(sim, 1); if sim.gun.weapon == 0x4e && sim.gun.switch_state == 0 { break; } }
    assert_eq!(sim.gun.weapon, 0x4e, "the laser is drawn");
    idle(sim, 5);
    let fire_h = u32::from_le_bytes(sim.weapons.records[0x4e][0xb0..0xb4].try_into().unwrap());
    let len = sim.scripts.get(&fire_h).map_or(0.0, |s| s.length as f32);
    for _ in 0..40 { fire(sim); }
    assert_eq!(sim.view_script, fire_h, "the held laser is on its fire script");
    assert!(sim.view_time >= len - 1.0, "the held fire script is parked at its last frame ({} of {len})", sim.view_time);
    sim.step_bond(Input { fire: true, weapon_cycle: 1, ..Input::default() }, true, false, false);
    assert_eq!(sim.gun.switch_request, 0x4e, "a cycle during the laser hold is refused (view state 9)");
    for _ in 0..5 { fire(sim); }
    idle(sim, 200);
    assert_eq!(sim.gun.weapon, 0x4e, "the laser stays after the hold (start weapon {start:#x})");
}

