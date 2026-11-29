//! fix-input: the keyboard/mouse regression trace. A fixed sequence of `Input`s runs through the real
//! load path on 07000005; Bond's state is compared against golden values recorded from the
//! pre-fix-input tree (the gamepad backend must not move the keyboard path by a bit).
//! Opt-in via `NF_ISO`.

use nf_game::player::{Bond, Input};

fn iso() -> Option<String> { std::env::var("NF_ISO").ok() }

/// The scripted trace: (tick, Input) — the keyboard path's shapes: full-deflection axes, mouse-turn
/// radians, edge presses (jump/crouch), aim mode, fire.
fn input_at(t: u32) -> Input {
    let mut i = Input::default();
    if (20..60).contains(&t) { i.forward = 1.0; }
    if (60..120).contains(&t) { i.forward = 1.0; i.strafe = 1.0; }
    if (120..180).contains(&t) { i.forward = 0.6; i.aiming = true; }
    if (30..50).contains(&t) { i.turn = 0.02; }
    if (90..130).contains(&t) { i.turn = -0.03; }
    if (130..180).contains(&t) { i.turn = 0.01; i.look = -0.004; }
    if t == 45 { i.jump = true; }
    if t == 80 { i.crouch = true; }
    if (100..110).contains(&t) { i.fire = true; }
    if t == 150 { i.jump = true; }
    i
}

#[test]
fn keyboard_trace_unchanged() {
    let Some(iso) = iso() else { eprintln!("skip: NF_ISO not set"); return };
    let mut scene = nf_view::load(&iso, "07000005.bin", false).expect("load");
    let sim = scene.sim.as_mut().expect("sim");
    sim.bond = Bond::stand_at(&sim.world, [sim.bond.pos[0], sim.bond.pos[1], sim.bond.pos[2]], 0.6);
    for t in 0..180u32 {
        sim.step_bond(input_at(t), (100..110).contains(&t), false, false);
        if t % 30 == 29 || t == 179 {
            let b = &sim.bond;
            // The goldens were recorded from the pre-fix-input tree (the gamepad backend must not
            // move the keyboard/mouse path by a bit). Bit-exact on every recorded field.
            // collide-push-3 re-record: the game's one-sided wall push moves the t45 jump's
            // contact (pos only, up to 0.0016; yaw, pitch, local, vel and cc unchanged).
            // kerb-chop-1128 re-record: the fall, the walk integration and the cylinder push in the
            // game's rounding (VU ops toward zero [M 0x194df0:107-114, :189-197]) move pos and vel
            // by ulps to 1.4e-4; yaw, pitch, local and cc unchanged.
            let (pos, yaw, pitch, local, vel, cc) = match t {
                29 => ([105.3352f32, 24.977407, 109.382454], 0.6f32, 0.0f32, [0.0f32, 0.09372571], [0.0f32, 0.0, 0.0], 1.0347183f32),
                59 => ([107.22379, 25.676231, 111.11433], 0.99999964, 0.0, [0.0, 0.1], [0.0, 1.9599991, 0.0], 1.0347183),
                89 => ([110.63467, 26.184532, 111.01954], 0.99999964, 0.0, [0.074907154, 0.1], [0.0, -1.4700012, 0.0], 1.0347183),
                119 => ([113.983925, 24.183672, 112.40564], 0.10000008, 0.0, [0.07499989, 0.1], [0.0, -6.3699937, 0.0], 1.0347183),
                149 => ([114.27651, 19.732817, 112.73567], 0.027819457, 0.0, [0.0, 0.0], [0.0, -11.269981, 0.0], 1.0347183),
                179 => ([114.27651, 16.817308, 112.73567], 0.072180696, -0.053007107, [0.0, 0.0], [0.0, 0.0, 0.0], 1.0347183),
                _ => unreachable!(),
            };
            for k in 0..3 { assert_eq!(b.pos[k].to_bits(), pos[k].to_bits(), "t={t} pos[{k}] = {} (want {})", b.pos[k], pos[k]); }
            assert_eq!(b.yaw.to_bits(), yaw.to_bits(), "t={t} yaw = {} (want {yaw})", b.yaw);
            assert_eq!(b.pitch.to_bits(), pitch.to_bits(), "t={t} pitch");
            for k in 0..2 { assert_eq!(b.local[k].to_bits(), local[k].to_bits(), "t={t} local[{k}]"); }
            for k in 0..3 { assert_eq!(b.vel[k].to_bits(), vel[k].to_bits(), "t={t} vel[{k}]"); }
            assert_eq!(b.cc.to_bits(), cc.to_bits(), "t={t} cc");
        }
    }
}
