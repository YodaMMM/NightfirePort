//! audit-sound-1129: game sounds the guards hear that the port played unheard.
//!
//! `Sound_Play3D` 0x1dd548's default arm (`param_8 == 0`) seats the node's AI weight from
//! `SFXOutputData[id]+0xc` [M 0x1dd548:96-98]; `Sound_Alertness` 0x1ddc48 then sums every
//! non-looped node with a weight inside its outer radius for each guard, and
//! `DroneFunc_HandleSoundAlerts` 0x148a30 turns that into alertness and the msg-0x14 "heard
//! something" [M 0x148a30:52-81]. Only an explicit `Sound_SetAlertness(0, h)` after the play
//! silences a sound to the AI (the footsteps do it [M 0x1cec48:68-78]). These calls have none:
//! - the stun grenade's bang 0x16 [M `Bullet_DoTrails` 0x12d890:292] (weight 100, outer 45 [D]),
//! - the smoke grenade's pop 0x14 [M 0x12d890:411] (weight 75, outer 30 [D]),
//! - a thrown grenade's bounce 0x15 / 0x13 / 0x51c [M `Bullet_CollisionHandler` 0x12ce80:412-413,
//!   :430-432] (weight 50 [D]),
//! - the barrel traps' operate sample 0x11b [M `SS_Update` 0x1a9948:86-88] (weight 100, outer 40 [D]).
//! The port played all of them on the audio pool only, so a guard beside the noise never heard it.
//! The tests read the drones' hearing list (`Drones::sounds`, the port's weighted node set) right
//! after the tick that played each sound. Opt-in: NF_ISO.

use nf_game::player::Input;

fn iso() -> Option<String> { std::env::var("NF_ISO").ok() }

fn q(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
    pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
}

fn load_grenade(iso: &str, id: u8) -> nf_view::scene::Scene {
    let mut scene = nf_view::load_weapons(iso, "07000005.bin", false, &[id]).expect("load");
    let (_msg, switch_to) = nf_view::panel::apply(&mut scene, &q(&[("do", "weapon"), ("id", &id.to_string()), ("rounds", "5")]));
    assert_eq!(switch_to, Some(id), "the panel must switch to {id:#04x}");
    for _ in 0..180 {
        scene.sim.as_mut().unwrap().step_bond(Input { switch_to: Some(id), ..Default::default() }, false, false, false);
        let s = scene.sim.as_ref().unwrap();
        if s.gun.weapon == id && s.gun.switch_state == 0 { break; }
    }
    assert_eq!(scene.sim.as_ref().unwrap().gun.weapon, id, "the grenade {id:#04x} is in hand");
    for _ in 0..4 { scene.sim.as_mut().unwrap().step_bond(Input::default(), false, false, false); }
    scene
}

fn heard(scene: &nf_view::scene::Scene, ids: &[u32]) -> Option<nf_game::drone::Sound> {
    scene.sim.as_ref().unwrap().drones.sounds.iter().find(|s| ids.contains(&s.id)).cloned()
}

/// Throws one grenade at the floor ahead and records, per tick, whether the bounce and the pop
/// entered the hearing list. Returns (bounce heard, pop heard, popped).
fn throw_and_listen(id: u8, pop_ids: &[u32], popped: impl Fn(&nf_view::scene::Scene) -> bool) -> Option<(Option<nf_game::drone::Sound>, Option<nf_game::drone::Sound>, bool)> {
    let iso = iso()?;
    let mut scene = load_grenade(&iso, id);
    scene.sim.as_mut().unwrap().bond.pitch = -0.6;
    let (mut bounce, mut pop, mut did_pop) = (None, None, false);
    for t in 0..900u32 {
        // One press: the trigger held for the first ticks only (a single grenade in the air).
        scene.sim.as_mut().unwrap().step_bond(Input::default(), t < 4, false, false);
        if bounce.is_none() { bounce = heard(&scene, &[0x15, 0x13, 0x51c]); }
        if pop.is_none() { pop = heard(&scene, pop_ids); }
        if popped(&scene) { did_pop = true; }
        if did_pop && pop.is_some() { break; }
    }
    Some((bounce, pop, did_pop))
}

#[test]
fn the_stun_grenade_bang_and_bounce_reach_the_guards_hearing() {
    let Some((bounce, pop, did_pop)) = throw_and_listen(0x35, &[0x16], |s| s.sim.as_ref().unwrap().drones.health.flashbang > 0.0) else {
        eprintln!("NF_ISO not set; skipping"); return };
    assert!(did_pop, "the stun grenade flashed Bond at its fuse");
    let pop = pop.expect("the bang 0x16 enters the hearing list [M 0x12d890:292, no SetAlertness]");
    assert_eq!((pop.weight, pop.outer), (100.0, 45.0), "the bank row's weight and outer radius [D SFXOutputData 0x16]");
    let b = bounce.expect("the first bounce enters the hearing list [M 0x12ce80:430-432]");
    assert_eq!(b.weight, 50.0, "the bounce row's weight [D SFXOutputData]");
}

#[test]
fn the_smoke_grenade_pop_reaches_the_guards_hearing() {
    let Some((_bounce, pop, did_pop)) = throw_and_listen(0x36, &[0x14], |s| !s.sim.as_ref().unwrap().drones.smoke_clouds.is_empty()) else {
        eprintln!("NF_ISO not set; skipping"); return };
    assert!(did_pop, "the smoke grenade popped its cloud");
    let pop = pop.expect("the pop 0x14 enters the hearing list [M 0x12d890:411, no SetAlertness]");
    assert_eq!((pop.weight, pop.outer), (75.0, 30.0), "the bank row's weight and outer radius [D SFXOutputData 0x14]");
}

/// 07000006's west barrel traps (#353/#354, ch 14, sample 0x11b [D census]): the operate tick's
/// sample enters the hearing list at the barrels.
#[test]
fn the_barrel_trap_sample_reaches_the_guards_hearing() {
    let Some(iso) = iso() else { eprintln!("NF_ISO not set; skipping"); return };
    let mut scene = nf_view::load(&iso, "07000006.bin", false).expect("load 07000006");
    for _ in 0..3 { scene.sim.as_mut().unwrap().step_bond(Input::default(), false, false, false); }
    let mut got = None;
    for _ in 0..4 {
        {
            let sim = scene.sim.as_mut().unwrap();
            let f = sim.drones.frame;
            sim.drones.channels.set(0xe, 1, f);
        }
        scene.sim.as_mut().unwrap().step_bond(Input::default(), false, false, false);
        if let Some(s) = heard(&scene, &[0x11b]) { got = Some(s); break; }
    }
    let s = got.expect("the trap's 0x11b sample enters the hearing list [M 0x1a9948:86-88, no SetAlertness]");
    assert_eq!((s.weight, s.outer), (100.0, 40.0), "the bank row [D SFXOutputData 0x11b]");
    assert!((s.pos[1] - 39.0).abs() < 1.5, "heard at the barrels [D #353 y 39.47]: {:?}", s.pos);
}
