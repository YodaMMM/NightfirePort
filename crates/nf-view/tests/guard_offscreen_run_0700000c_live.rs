//! A guard the camera does not draw runs plain: no strafe, no aimed run, no shots on the run.
//!
//! `DroneAnim_SetCombatMoveAnim` 0x13cfb0:46-56 asks `NDrone2_DoAnimation` 0x149f88 first; for a
//! drone it refuses (`obj+0xFC` = 0, a danim with info flag 4, no blend) it calls the run anim
//! 0x1e and returns, before the move-quad pick that sets the fire request.
//!
//! [L PCSX2 2026-12-01, 0700000c, Bond placed on the ring's west edge (4.10, 12.14, -208.0) with
//! his spawn yaw 2.461, Agent]: the guard at (-19.70, -217.32) is behind Bond's view. He sees Bond,
//! takes RunForCover 0x8c at frame 147 and runs anim 220 to (-8.37, -218.48) with his clip
//! unchanged for 750 frames; on the frame Bond is turned to face him (`obj+0xFC` 0 -> 2) the anim
//! becomes 100 and the clip drops. Before this rule the port's guard took the aimed run (danim
//! 100) off screen and fired from it at t+408.
#[path = "common/walker_b2.rs"]
mod walker;
use walker::Walker;

#[test]
fn an_undrawn_guard_runs_for_cover_without_the_aimed_run() {
    let iso = std::env::var("NF_ISO").expect("NF_ISO");
    walker::with_real_damage_no_return_fire(|| {
        let mut w = Walker::new(nf_view::load_with_carry_difficulty(&iso, "0700000c.bin", false, None, 2).expect("load"));
        w.dmg.die_panics = false;
        w.wait_enabled(3000, "the intro");
        w.wait(120);
        let gi = {
            let sim = w.scene.sim.as_mut().unwrap();
            assert!((sim.bond.yaw - 2.461).abs() < 0.01, "the spawn yaw [L], got {}", sim.bond.yaw);
            sim.bond.pos = [4.10, 12.14, -208.0];
            sim.drones.list.iter().position(|d| d.present && (d.pos[0] + 19.7).abs() < 1.0 && (d.pos[2] + 217.3).abs() < 1.0)
                .expect("the guard at (-19.7, -217.3) [L]")
        };
        let (mut run_ticks, mut drawn_ticks, mut shots_on_the_run) = (0u32, 0u32, 0usize);
        let mut shots = w.scene.sim.as_ref().unwrap().drones.list[gi].shots.len();
        for _ in 0..900 {
            w.wait(1);
            let sim = w.scene.sim.as_mut().unwrap();
            if sim.drones.health.health < 50.0 { sim.drones.health.health = 100.0; }
            let d = &sim.drones.list[gi];
            let fired = d.shots.len() - shots;
            shots = d.shots.len();
            if d.state != nf_game::drone::state::RUN_FOR_COVER { continue; }
            if d.drawn { drawn_ticks += 1; continue; }
            run_ticks += 1;
            shots_on_the_run += fired;
            // The call is the run anim 0x1e; its danims here are the run 220 and the start step 50.
            assert!(d.anim.danim != 100 && d.anim.danim != 101, "the undrawn run took an aimed-run danim {}", d.anim.danim);
        }
        // The comparison can fail: he must really make the run behind Bond's back.
        assert!(run_ticks > 150, "the guard ran for cover undrawn for {run_ticks} ticks (drawn {drawn_ticks})");
        assert_eq!(shots_on_the_run, 0, "no shot on the undrawn run [L: the clip holds from frame 147 to the turn]");
    });
}

/// The same guard is held by the wall on his way: `NDrone2_Collision` 0x140e90 arms the body's
/// 0x800 capsule (radius 0.4) while `NDrone2_DoCollision` 0x149ec8 says so, and
/// `Drone_CollisionHandler` 0x140968 adds the contact push to his position.
///
/// [L PCSX2 2026-12-01, the same placement, two runs]: his cover goal `+0x830` is (-7.075, 11.24,
/// -218.598); he stops at (-8.371, 12.362, -218.481) with 1.248 of route left, 0.36 from a
/// material-6 wall, and stays in RunForCover 0x8c there for as long as Bond looks away. Before
/// this rule the port's guard walked through the wall, reached the cover point and fired from it.
#[test]
fn the_undrawn_guard_is_held_at_the_wall_short_of_his_cover() {
    let iso = std::env::var("NF_ISO").expect("NF_ISO");
    walker::with_real_damage_no_return_fire(|| {
        let mut w = Walker::new(nf_view::load_with_carry_difficulty(&iso, "0700000c.bin", false, None, 2).expect("load"));
        w.dmg.die_panics = false;
        w.wait_enabled(3000, "the intro");
        w.wait(120);
        let gi = {
            let sim = w.scene.sim.as_mut().unwrap();
            sim.bond.pos = [4.10, 12.14, -208.0];
            sim.drones.list.iter().position(|d| d.present && (d.pos[0] + 19.7).abs() < 1.0 && (d.pos[2] + 217.3).abs() < 1.0)
                .expect("the guard at (-19.7, -217.3) [L]")
        };
        for _ in 0..1500 {
            w.wait(1);
            let sim = w.scene.sim.as_mut().unwrap();
            if sim.drones.health.health < 50.0 { sim.drones.health.health = 100.0; }
        }
        let sim = w.scene.sim.as_ref().unwrap();
        let d = &sim.drones.list[gi];
        let off = ((d.pos[0] + 8.371).powi(2) + (d.pos[2] + 218.481).powi(2)).sqrt();
        assert!(off < 0.15, "held at (-8.371, -218.481) [L], got ({:.3}, {:.3})", d.pos[0], d.pos[2]);
        assert_eq!(d.state, nf_game::drone::state::RUN_FOR_COVER, "still running for cover [L state 0x8c held]");
        // The comparison can fail: the cover point itself is 1.3 further on.
        assert!(((d.pos[0] + 7.075).powi(2) + (d.pos[2] + 218.598).powi(2)).sqrt() > 1.0, "he did not reach the cover point");
    });
}
