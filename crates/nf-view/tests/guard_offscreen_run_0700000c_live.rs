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
