//! The hurt scream bit `+0x4FC |= 2` (the port's `alert_bits & 2`) on bullets and blasts.
//!
//! - `NDrone2_BulletImpact` 0x1461c8 calls `DroneFunc_SendHurtMessage` 0x145e28 after the hit
//!   damage and before the death test [M 0x1461c8:30]: prop 0x32, the once bit `+0x4F8 & 8` clear
//!   and the mode byte +0xC5 != 2 → `+0x4FC |= 2`, the msg-0x12 broadcast, `+0x4F8 |= 8`
//!   [M 0x145e28:11-35].
//! - `NDrone2_ExplosiveImpact` 0x146480 runs the same arm inline on the survival path only, with
//!   no +0xC5 gate [M 0x146480:116-137].
//! The bit is what `DroneVision_DetermineAlertCheck` 0x1766f8 and `ConsiderAlerted` 0x176250 read
//! from the source: an observer with prop 0x27 that sees the hurt drone takes its alert.
//! The port set it on punches only. Opt-in: NF_ISO.

use nf_game::drone::{msg, Drone, Hit};
use nf_game::player::Input;

fn iso() -> Option<String> { std::env::var("NF_ISO").ok() }

fn load() -> Option<nf_view::scene::Scene> {
    let iso = iso()?;
    let mut scene = nf_view::load(&iso, "07000005.bin", false).expect("load 07000005");
    for _ in 0..3 { scene.sim.as_mut().unwrap().step_bond(Input::default(), false, false, false); }
    Some(scene)
}

/// Every live prop-0x32 drone with mode != 2 that has not screamed.
fn screamers(scene: &nf_view::scene::Scene) -> Vec<usize> {
    let sim = scene.sim.as_ref().unwrap();
    let d = sim.data();
    (0..sim.drones.list.len()).filter(|&i| {
        let g = &sim.drones.list[i];
        g.present && g.enabled && !g.corpse && g.health > 0.0 && g.mode != 2 && !g.screamed && g.prop(&d, 0x32)
    }).collect()
}

/// Sends `m` to a copy of drone `i` with `dmg` damage loaded and returns the copy.
fn hit_copy(scene: &nf_view::scene::Scene, i: usize, m: u8, dmg: f32, mode: Option<u8>) -> Drone {
    let sim = scene.sim.as_ref().unwrap();
    let d = sim.data();
    let mut g = sim.drones.list[i].clone();
    if let Some(md) = mode { g.mode = md; }
    let mut rng = sim.drones.rng.clone();
    if m == msg::BULLET {
        g.hit = Some(Hit { part: 0x12, ray: [0.0, 0.0, 1.0], point: g.pos, damage: dmg, weapon: 2 });
    } else {
        g.blast = Some([g.pos[0] + 3.0, g.pos[1], g.pos[2]]);
        g.last_damage = dmg;
    }
    g.send(&d, &mut rng, sim.drones.frame, m);
    g
}

#[test]
fn a_shot_or_blasted_drone_sets_the_scream_bit() {
    let Some(scene) = load() else { eprintln!("NF_ISO not set; skipping"); return };
    let s = screamers(&scene);
    assert!(!s.is_empty(), "07000005 has prop-0x32 drones");
    let i = s[0];
    // A bullet that leaves him alive.
    let g = hit_copy(&scene, i, msg::BULLET, 1.0, None);
    assert!(g.health > 0.0, "the shot is not a kill");
    assert!(g.screamed && g.alert_bits & 2 != 0, "BulletImpact's SendHurtMessage [M 0x1461c8:30, 0x145e28:14]");
    // A killing bullet screams too: the call is before the death test [M 0x1461c8:30-31].
    let k = hit_copy(&scene, i, msg::BULLET, 10_000.0, None);
    assert!(k.health <= 0.0 && k.screamed && k.alert_bits & 2 != 0, "the kill screams [M 0x1461c8:30]");
    // Sister: mode byte 2 holds the bullet scream [M 0x145e28:12].
    let m2 = hit_copy(&scene, i, msg::BULLET, 1.0, Some(2));
    assert!(!m2.screamed && m2.alert_bits & 2 == 0, "+0xC5 == 2 does not scream");
    // A blast that leaves him alive screams, with no mode gate [M 0x146480:116-137].
    let b = hit_copy(&scene, i, msg::EXPLOSION, 1.0, Some(2));
    assert!(b.health > 0.0, "the blast is not a kill");
    assert!(b.screamed && b.alert_bits & 2 != 0, "ExplosiveImpact's inline scream [M 0x146480:116-119]");
    // Sister: a killing blast takes the death branch first and does not scream [M 0x146480:85-114].
    let bk = hit_copy(&scene, i, msg::EXPLOSION, 10_000.0, None);
    assert!(bk.health <= 0.0 && !bk.screamed && bk.alert_bits & 2 == 0, "the blast kill skips the scream");
}

/// An observer reacts to the bit: `DetermineAlertCheck` 0x1766f8 takes the shot drone as the
/// source (`+0x4FC != 0` [M :19-21]), `ConsiderAlerted` 0x176250 accepts bit 2 through the
/// observer's prop 0x27 [M :119-193] and the effect copies it as `2 << 16` and points +0x528 at
/// the source [M :201-207]. The source is a drone whose shot leaves bit 2 alone (no attack bit
/// 0x10: a civilian); the observer is placed 2 u in front of it, facing it (setup). Sister: the
/// same shot with the bit cleared (the old rule) draws no observer.
#[test]
fn an_observer_takes_the_alert_of_a_shot_civilian() {
    let Some(iso) = iso() else { eprintln!("NF_ISO not set; skipping"); return };
    let ld = |lv: &str| {
        let mut sc = nf_view::load(&iso, lv, false).expect("load");
        for _ in 0..3 { sc.sim.as_mut().unwrap().step_bond(Input::default(), false, false, false); }
        sc
    };
    let mut pick = None;
    'lv: for lv in ["07000007.bin", "07000005.bin", "07000006.bin", "07000009.bin", "0700000c.bin", "07000011.bin", "07000012.bin", "07000014.bin"] {
        let probe = ld(lv);
        for i in screamers(&probe) {
            let g = hit_copy(&probe, i, msg::BULLET, 1.0, None);
            if g.alert_bits != 2 { continue; }
            let sim = probe.sim.as_ref().unwrap();
            let d = sim.data();
            if let Some(o) = (0..sim.drones.list.len()).find(|&o| {
                let x = &sim.drones.list[o];
                o != i && x.present && x.enabled && !x.corpse && x.health > 0.0 && x.watching
                    && x.alert_bits == 0 && !x.alerted_by_drone && x.team != 2 && x.mode != 5 && x.prop(&d, 0x27)
            }) { pick = Some((lv, i, o)); break 'lv; }
        }
    }
    let (lv, i, o) = pick.expect("a civilian screamer and a prop-0x27 observer");
    eprintln!("{lv}: source {i}, observer {o}");
    for with_bit in [true, false] {
        let mut scene = ld(lv);
        let mut g = hit_copy(&scene, i, msg::BULLET, 1.0, None);
        if !with_bit { g.alert_bits &= !2; g.screamed = false; }
        let src = g.pos;
        {
            let sim = scene.sim.as_mut().unwrap();
            sim.drones.list[i] = g;
            let ob = &mut sim.drones.list[o];
            ob.pos = [src[0], src[1], src[2] - 2.0];
            ob.yaw = 0.0; // facing +z, at the source
            ob.desired_yaw = 0.0;
        }
        let mut hit = false;
        for _ in 0..90 {
            scene.sim.as_mut().unwrap().step_bond(Input::default(), false, false, false);
            let x = &scene.sim.as_ref().unwrap().drones.list[o];
            if x.assist_src == Some(i) && x.alert_bits & 0x2_0000 != 0 { hit = true; break; }
        }
        if with_bit {
            assert!(hit, "{lv}: observer {o} copies the scream bit of shot drone {i} [M 0x176250:201-207]");
        } else {
            assert!(!hit, "{lv}: sister, with the bit clear observer {o} takes nothing from {i}");
        }
    }
}
