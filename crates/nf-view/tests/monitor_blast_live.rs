//! A shot-out monitor console's blast takes the console's own size.
//!
//! The game [M]: `Monitor_Update` 0x1afcc8:34-46 (health − hit damage < 0, the console not yet
//! state 3) calls `Explode_Create(r·6, r, 0.5, obj, obj+0x80, …, 0x6000027, 200, 200, 0, 0)`
//! with r = obj+0x8C, the glist sphere radius [M disasm 0x1afdb8-0x1afdf8]. `Explode_Create`
//! 0x17cbd0:60-65 zeroes the damage and skips `Camera_Shake` when the radius is under 0.5.
//! The consoles' radii [D the 0x30 placements]: 0700000a's office computer #783 0.254,
//! 07000001's communication tv #105 0.583. The port used a fixed 3.0 radius: every shot-out
//! console shook the view by 3.0 and hurt anyone within 3 u.
//!
//! Each test shoots the console with Bond's own gun through the real sim and records the
//! largest camera shake during the shot. Fails on the old code (shake 3.0 on both levels).

use nf_game::player::Input;

fn iso() -> Option<String> { std::env::var("NF_ISO").ok() }

/// Aims at `at` and taps the trigger until `done` holds; returns the largest `drones.shake`.
fn shoot_until(sim: &mut nf_view::scene::Sim, at: [f32; 3], done: impl Fn(&nf_view::scene::Sim) -> bool) -> (bool, f32) {
    let mut last_tap = 0u32;
    let mut max_shake = 0.0f32;
    for t in 0..900u32 {
        let (input, trigger, reload) = {
            let bp = sim.bond.pos;
            let eye = [bp[0], bp[1] + sim.bond.eye - sim.bond.crouch_drop, bp[2]];
            let (dx, dy, dz) = (at[0] - eye[0], at[1] - eye[1], at[2] - eye[2]);
            let dxz = (dx * dx + dz * dz).sqrt().max(0.3);
            let mut err = dx.atan2(dz) - sim.bond.yaw;
            while err > std::f32::consts::PI { err -= 2.0 * std::f32::consts::PI; }
            while err < -std::f32::consts::PI { err += 2.0 * std::f32::consts::PI; }
            let perr = (dy / dxz).atan() / std::f32::consts::FRAC_PI_2 - sim.bond.pitch;
            let clip_empty = sim.gun.clip == 0 && sim.gun.spare > 0;
            let on_target = err.abs() < 0.02 && perr.abs() < 0.028 && t.saturating_sub(last_tap) > 15;
            (Input { turn: err.clamp(-0.08, 0.08), look: perr.clamp(-0.08, 0.08), ..Default::default() },
             on_target && !clip_empty, clip_empty && t % 20 == 0)
        };
        if trigger { last_tap = t; }
        sim.step_bond(input, trigger, reload, false);
        max_shake = max_shake.max(sim.drones.shake);
        if done(sim) {
            for _ in 0..10 { sim.step_bond(Input::default(), false, false, false); max_shake = max_shake.max(sim.drones.shake); }
            return (true, max_shake);
        }
    }
    (false, max_shake)
}

fn console(level: &str, place: [f32; 3]) -> Option<(f32, f32, [f32; 3])> {
    let iso = iso()?;
    let mut scene = nf_view::load(&iso, level, false).expect("load");
    let sim = scene.sim.as_mut().unwrap();
    // Past any opening cut-scene: Bond enabled, then a settle.
    for _ in 0..6000 { sim.step_bond(Input::default(), false, false, false); if !sim.disabled { break; } }
    for _ in 0..240 { sim.step_bond(Input::default(), false, false, false); }
    let mi = sim.drones.monitors.list.iter().position(|m| m.health > 0.0).expect("a shootable console [D p1 = 0]");
    let (pos, c, r) = { let m = &sim.drones.monitors.list[mi]; (m.pos, m.sph_c, m.radius) };
    sim.bond.pos = [pos[0] + place[0], pos[1] + place[1], pos[2] + place[2]];
    sim.bond.vel = [0.0; 3];
    for _ in 0..120 { sim.step_bond(Input::default(), false, false, false); }
    // Settle the shake of anything earlier before the shot.
    assert!(sim.drones.shake == 0.0, "no shake before the shot: {}", sim.drones.shake);
    let (dead, shake) = shoot_until(sim, c, |s| s.drones.monitors.list[mi].state == 3);
    assert!(dead, "{level}: the console never died to the shots");
    Some((r, shake, c))
}

/// 0700000a's office computer (r 0.254 < 0.5): the blast does not shake the view.
#[test]
fn a_small_console_blast_does_not_shake_the_view() {
    let Some((r, shake, _)) = console("0700000a.bin", [-1.5, -0.5, 0.0]) else { eprintln!("NF_ISO unset"); return };
    assert!((r - 0.254).abs() < 0.01, "the console's glist radius [D #783]: {r}");
    assert_eq!(shake, 0.0, "radius {r} < 0.5: Explode_Create skips Camera_Shake [M 0x17cbd0:60-65]");
}

/// Sister: 07000001's tv (r 0.583 ≥ 0.5) still shakes, by its own radius.
#[test]
fn the_tv_blast_shakes_by_its_own_radius() {
    let Some((r, shake, _)) = console("07000001.bin", [0.0, -1.0, 1.2]) else { eprintln!("NF_ISO unset"); return };
    assert!((r - 0.583).abs() < 0.01, "the tv's glist radius [D #105]: {r}");
    // The sim's shake is read after the tick's decay, so the peak reads a little under r; the old
    // 3.0 stand-in read ~2.65.
    assert!(shake > 0.0 && shake <= r + 1e-4, "the shake comes from the blast radius r [M 0x1afcc8:44-46]: {shake}");
}
