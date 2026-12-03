//! The guards' sight eye is the head bone, not a fixed height over the object.
//!
//! `DroneVision_ProcessDroneSight` 0x176a28:92-97 stores `NDrone2_GetHeadPosOld` 0x141150 in
//! `Drone+0x390` for every live drone: the head bone's world translation (`AnimGetBoneWorldTrans(obj,
//! 0x80000005)`, palette row 5 [M 0x141150:37-49, 0x1c3120:76-83]) on every level but 0x0700001B.
//! `NDrone2_GetHeadPos` 0x149aa8:16-25 returns that stored point to `NDrone2_CanSeeObject` 0x1785e0,
//! the eye end of every sight ray at Bond.
//!
//! [L PCSX2 2026-12-01, 0700000d, Bond standing at the level start, three rifle guards firing]: head
//! minus object = +0.512..0.524 up and 0.211 forward in the standing fire anim 50, +0.430..0.438 up
//! and 0.347 forward in the kneeling fire anim 15. The game's object rides the hip (`Drone+0xA0` =
//! hip - 0.02 over the floor: object y 13.77 standing, 13.15 kneeling on the 12.70 platform), so the
//! kneeling eye sits 0.70 below the standing one. With a fixed +0.6 the kneeling guard on the
//! platform at (208.4, -232.3) kept unbroken sight of the start; in the game that guard's sight
//! counter `+0x270` restarts again and again while he kneels (25 of his 60 shots fell inside the
//! 2 s new-sighting window and could not hit [M DroneWeap_DoBulletAccuracy 0x179740:103-105]).
#[path = "common/walker_b2.rs"]
mod walker;
use walker::Walker;

#[test]
fn the_sight_eye_is_the_head_bone_standing_and_kneeling() {
    let iso = std::env::var("NF_ISO").expect("NF_ISO");
    walker::with_real_damage_no_return_fire(|| {
        let mut w = Walker::new(nf_view::load_with_carry_difficulty(&iso, "0700000d.bin", false, None, 2).expect("load"));
        w.dmg.die_panics = false;
        w.wait_enabled(3000, "the intro");
        // (danim, eye - drawn origin y, eye horizontal offset, eye - (pos + 0.6)) per sample.
        let mut stand: Vec<(f32, f32)> = Vec::new();
        let mut kneel: Vec<(f32, f32, f32)> = Vec::new();
        let mut last_yaw: std::collections::HashMap<usize, f32> = std::collections::HashMap::new();
        for _ in 0..9000 {
            w.wait(1);
            let sim = w.scene.sim.as_mut().unwrap();
            if sim.drones.health.health < 50.0 { sim.drones.health.health = 100.0; }
            let sim = w.scene.sim.as_ref().unwrap();
            let data = sim.data();
            for d in sim.drones.list.iter().filter(|d| d.present && d.enabled && !d.corpse && d.weapon == 0x1e) {
                let (Some(eye), Some((_, hip))) = (d.eye, d.object_pose(&data)) else { continue };
                // The eye is refreshed in the vision pass, the pose read here after the tick:
                // only a settled anim (a few ticks in) compares like for like.
                if d.anim.time < 30 { continue; }
                // The eye is stored in the vision pass, before this tick's turn: a guard whose facing
                // moved since the last tick reads a stale offset (0.15 out mid-turn), so only a
                // facing held over two ticks compares like for like.
                let turned = last_yaw.insert(d.index, d.yaw).map_or(true, |y| (y - d.yaw).abs() > 0.002);
                if turned || (d.yaw - d.desired_yaw).sin().abs() > 0.05 { continue; }
                let up = eye[1] - d.draw_y(hip);
                let out = ((eye[0] - d.pos[0]).powi(2) + (eye[2] - d.pos[2]).powi(2)).sqrt();
                match d.anim.danim {
                    50 => stand.push((up, out)),
                    15 => kneel.push((up, out, d.head()[1] - eye[1])),
                    _ => {}
                }
            }
            if stand.len() > 200 && kneel.len() > 60 { break; }
        }
        assert!(stand.len() > 200 && kneel.len() > 60, "the rifle guards fire standing and kneeling at Bond on the start: {} / {}", stand.len(), kneel.len());
        for &(up, out) in &stand {
            assert!((up - 0.518).abs() < 0.03 && (out - 0.211).abs() < 0.04, "standing fire: the eye 0.518 over the object and 0.211 out [L], got {up:.3} / {out:.3}");
        }
        for &(up, out, below) in &kneel {
            assert!((up - 0.434).abs() < 0.03 && (out - 0.347).abs() < 0.04, "kneeling fire: the eye 0.434 over the object and 0.347 out [L], got {up:.3} / {out:.3}");
            // The comparison can fail: the fixed +0.6 point is not this eye.
            assert!(below > 0.6, "the kneeling eye sits well under the fixed +0.6 point, got {below:.3}");
        }
    });
}
