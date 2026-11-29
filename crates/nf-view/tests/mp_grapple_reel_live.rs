//! audit-mp-arenas: the Q-Claw reel in a match. `Player_SSGrapple` 0x192860:96-101 caps the reel
//! accumulator (BL+0x150, +0.05 a tick) at 0.5 while `MPSettings+0x180` is set and at 1.5 in
//! single player [M disasm 0x19295c-0x192998: `lw v1,0x180(MPSettings)`; the MP arm loads
//! 0x3f000000, the SP arm 0x3fc00000]. The port reeled at the SP 1.5 in every match.
//!
//! Real path: an arena loaded as a match with the Grapple row on (the load's kit owns 0x50
//! [M MP_EquipPlayer 0x1855f8:27-34]), Bond stood under an arena grapple point, the claw drawn,
//! aimed and fired through the scene's own fire arm, then the reel stepped tick by tick.
//! NF_ISO-gated.

#[path = "common/walker_b2.rs"]
mod walker;
use nf_game::mp::MpSettings;
use nf_game::player::Input;
use walker::{wrap_pi, Walker};

const ARENAS: [u32; 8] = [0x0700_0024, 0x0700_0027, 0x0700_0029, 0x0700_0026, 0x0700_0023, 0x0700_0028, 0x0700_0025, 0x0700_004b];

fn settings(level: u32) -> MpSettings {
    let mut s = MpSettings::deathmatch(level);
    s.human_count = 1;
    s.player_count = 1;
    s.bot_count = 0;
    s.total_players = 1;
    s.seed = 0x0bed_0bad;
    s.grapple = 1;
    s.time_limit = 10 * 60;
    s
}

fn dist(a: [f32; 3], b: [f32; 3]) -> f32 { ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt() }

fn draw_claw(w: &mut Walker) -> bool {
    for _ in 0..200 {
        w.tick(Input { switch_to: Some(0x50), ..Default::default() }, false);
        let g = &w.scene.sim.as_ref().unwrap().gun;
        if g.weapon == 0x50 && g.switch_state == 0 { return true; }
    }
    false
}

fn aim(w: &mut Walker, at: [f32; 3]) {
    for _ in 0..120 {
        let b = &w.scene.sim.as_ref().unwrap().bond;
        let h = b.head();
        let to = [at[0] - h[0], at[1] - h[1], at[2] - h[2]];
        let horiz = (to[0] * to[0] + to[2] * to[2]).sqrt().max(1e-4);
        let want_yaw = to[0].atan2(to[2]);
        let want_look = (to[1] / horiz).atan() / std::f32::consts::FRAC_PI_2;
        let inp = Input {
            turn: wrap_pi(want_yaw - b.yaw).clamp(-0.08, 0.08),
            look: (want_look - b.pitch).clamp(-0.08, 0.08),
            ..Default::default()
        };
        w.tick(inp, false);
    }
}

/// Latch one arena grapple point from a stand under it and reel: every reel step is at most
/// 0.5 and the pull reaches 0.5 (a reel long enough to hit the cap).
#[test]
fn the_match_claw_reels_at_half_a_unit_per_tick() {
    let Ok(iso) = std::env::var("NF_ISO") else { eprintln!("skip: NF_ISO not set"); return };
    for &level in &ARENAS {
        let probe = nf_view::load_mp_carry(&iso, &format!("{level:08x}.bin"), false, None, settings(level)).expect("arena loads");
        let points: Vec<[f32; 3]> = probe.sim.as_ref().unwrap().drones.grapple_points.iter().map(|p| p.pos).collect();
        drop(probe);
        for (pi, point) in points.iter().copied().enumerate() {
            // The stand: straight down from just under the point to the first floor, offset 3 units
            // so the claw aims up at an angle and the reel is long.
            let mut w = Walker::new(nf_view::load_mp_carry(&iso, &format!("{level:08x}.bin"), false, None, settings(level)).unwrap());
            let stand = {
                let sim = w.scene.sim.as_ref().unwrap();
                let mut best = None;
                for off in [[3.0f32, 0.0], [-3.0, 0.0], [0.0, 3.0], [0.0, -3.0]] {
                    let from = [point[0] + off[0], point[1] - 0.5, point[2] + off[1]];
                    let to = [from[0], from[1] - 40.0, from[2]];
                    if let Some(t) = sim.world.segment(from, to) {
                        let floor = [from[0], from[1] - 40.0 * t, from[2]];
                        if point[1] - floor[1] > 8.0 { best = Some(floor); break; }
                    }
                }
                best
            };
            let Some(stand) = stand else { continue };
            {
                let sim = w.scene.sim.as_mut().unwrap();
                sim.bond.pos = [stand[0], stand[1] + 0.05, stand[2]];
                sim.bond.vel = [0.0; 3];
            }
            w.wait(20);
            if !draw_claw(&mut w) { continue; }
            aim(&mut w, point);
            let mut latched = false;
            for _ in 0..30 {
                w.tick_fire(Input::default());
                if w.scene.sim.as_ref().unwrap().bond.grapple.is_some() { latched = true; break; }
            }
            if !latched { continue; }
            let g = w.scene.sim.as_ref().unwrap().bond.grapple.clone().unwrap();
            assert!(g.mp, "{level:08x} point {pi}: the match latch carries the MP flag");
            let mut prev = w.scene.sim.as_ref().unwrap().bond.pos;
            let (mut max_step, mut max_pull, mut ticks, mut end_phase) = (0.0f32, 0.0f32, 0, None);
            while ticks < 600 {
                w.tick_fire(Input::default());
                ticks += 1;
                let sim = w.scene.sim.as_ref().unwrap();
                let Some(g) = sim.bond.grapple.as_ref() else { break };
                if g.phase != 1 { end_phase = Some(g.phase); break; }
                max_step = max_step.max(dist(sim.bond.pos, prev));
                max_pull = max_pull.max(g.pull);
                prev = sim.bond.pos;
            }
            eprintln!("{level:08x} point {pi} {point:?}: stand {stand:?}, reel {ticks} ticks, max step {max_step:.3}, max pull {max_pull:.3}, end phase {end_phase:?}");
            if max_pull < 0.45 { continue; } // too short a reel to reach the cap: try the next point
            assert!(max_step <= 0.5 + 1e-3, "{level:08x}: a match reel step past the 0.5 cap: {max_step:.3} [M 0x192860:96-101]");
            assert!((max_pull - 0.5).abs() < 1e-3, "{level:08x}: the match pull caps at 0.5, got {max_pull:.3}");
            // The match reel's line-of-sight exit [M 0x192860:85-90] must not cut a clear reel:
            // this one arrives and hangs (phase 2), it is not dropped (phase 4).
            assert_eq!(end_phase, Some(2), "{level:08x}: the clear match reel arrives and hangs");
            return;
        }
    }
    panic!("no arena grapple point latched with a reel long enough to reach the cap");
}
