//! The health-pane fade `BL+0x8BC` (`Drones::pain_alpha`) with the pane-fade option on
//! (`PlayerSetting+0xB`, `Drones::decay_gate`).
//! - `Player_Update` 0x193600:414-429 decays it by d = 0.0020833334 · FRAME_RATE_MUL TWICE per
//!   tick while the first result is not negative [M disasm 0x1940a8-0x1940e0]: from 1.0 the pane
//!   (alpha F = min(4·v, 1) [M HUD_UpdateHealthPane 0x19b9c8:117-126]) starts fading at 180 ticks
//!   and is gone at 240.
//! - Every `Player_HandlePain` past its early outs writes 1.0 [M 0x1902c8:27] — a fall (type 6)
//!   brings the faded pane back like a blast does.
//! Opt-in: NF_ISO.
use nf_game::player::Input;

fn iso() -> String { std::env::var("NF_ISO").expect("NF_ISO") }

const D: f32 = 0.002_083_333_4;

#[test]
fn the_pane_fade_takes_240_ticks_and_any_pain_restores_it() {
    let mut scene = nf_view::load(&iso(), "07000005.bin", false).expect("load 07000005");
    let sim = scene.sim.as_mut().unwrap();
    for _ in 0..60 { sim.step_bond(Input::default(), false, false, false); }
    sim.drones.health.health = 100.0;
    sim.drones.decay_gate = true;
    sim.drones.pain_alpha = 1.0;
    let mut v = 1.0f32;
    for t in 0..300u32 {
        sim.drones.health.health = 100.0;
        sim.step_bond(Input::default(), false, false, false);
        let f0 = v - D;
        v = if 0.0 <= f0 { f0 - D } else { 0.0 };
        if t == 179 {
            // 180 ticks: 1 − 360·d = 0.25 — the old single decrement read 0.625 here.
            assert!((sim.drones.pain_alpha - 0.25).abs() < 1e-3, "180 ticks of the double decrement [M 0x1940a8-0x1940e0]: {}", sim.drones.pain_alpha);
        }
    }
    assert_eq!(sim.drones.pain_alpha, v, "the game's two-subtract decay, op for op [M 0x1940a8-0x1940e0]");
    assert_eq!(sim.drones.pain_alpha, 0.0, "the pane is gone by tick 300");
    // A fall's pain (type 6, `Player_CollisionHandler` 0x1949a8:120) writes 1.0 [M 0x1902c8:27].
    let lv = sim.level;
    let (h, r) = (&mut sim.drones.health, &mut sim.drones.rng);
    h.pain_generic(r, 12.0, 2, lv, 6);
    sim.step_bond(Input::default(), false, false, false);
    assert!((sim.drones.pain_alpha - (1.0 - 2.0 * D)).abs() < 1e-6, "the fall restores the pane, then one tick's decay: {}", sim.drones.pain_alpha);
    // Sister: a zero-damage call is an early out — no write [M 0x1902c8:20-22].
    for _ in 0..300 { sim.drones.health.health = 100.0; sim.step_bond(Input::default(), false, false, false); }
    assert_eq!(sim.drones.pain_alpha, 0.0);
    let (h, r) = (&mut sim.drones.health, &mut sim.drones.rng);
    h.pain_generic(r, 0.0, 2, lv, 6);
    sim.step_bond(Input::default(), false, false, false);
    assert_eq!(sim.drones.pain_alpha, 0.0, "a 0-damage pain leaves the fade alone");
}
