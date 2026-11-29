//! 0700001b's script-made destroyables (`Script_CreateEntity` 0x1d8968's obj_type-0xE1 arm →
//! `Destroy_Create` 0x12c318), through the real load path (`nf_view::load`).
//!
//! The solar panel SP #220 (script 0x060007e2, gate ch 0x1f, 20 hit points [D]) holds three times
//! (event 3 at t650/t665/t680 [D]) and each release runs sub-script 0x06000960 (t666 and t682
//! [D]): a DESTROY_BoxSmall entity (params [0, 0x49, 3, 0, 0, 0xa]) at t0, ch 0x49 = 1 at t2, 0 at
//! t4. `Destroy_Update` 0x12c4f8:30-35 smashes the entity on the kill channel and
//! `Destroy_Smash` 0x12bb60:58-76 sets off the type-3 blast script 0x6000052 at its world sphere
//! centre [M]. The test releases the holds the way `SP_UnPause` 0x1dca58 does (the hold word
//! zeroed, the one-tick activation flag) instead of aiming rounds at the panel.
use nf_game::player::Input;

fn iso() -> Option<String> { std::env::var("NF_ISO").ok() }

#[test]
fn the_shot_solar_panel_blows_its_script_boxes() {
    let Some(iso) = iso() else { eprintln!("NF_ISO not set — skipping"); return };
    let mut scene = nf_view::load(&iso, "0700001b.bin", false).expect("load 0700001b");
    let sim = scene.sim.as_mut().unwrap();
    let idle = Input::default();
    let i = sim.drones.scripts.players.iter().position(|p| p.placement == 220 && p.scripts[0] == 0x0600_07e2)
        .expect("SP #220 plays 0x060007e2 [D]");
    assert_eq!(sim.drones.scripts.players[i].gate, 0x1f, "[D] the panel's gate channel");
    // The missile script 0x0600092a raises the gate at its t359 [D]; raise it the same way.
    sim.drones.channels.set_script(0x1f, 1, 0);
    for _ in 0..700 { sim.step_bond(idle, false, false, false); }
    let held = sim.drones.scripts.players[i].info[0].as_ref().map(|s| (s.clock, s.delay)).unwrap();
    assert!(held.1 != 0 && (held.0 - 651.0).abs() < 1.0, "the panel waits for its hit points at t651 [D event 3 @t650]: {held:?}");
    let before = sim.drones.blasts.iter().filter(|b| b.script_hash == 0x0600_0052).count();
    assert_eq!(before, 0, "sister: no blast before the panel is released");
    let mut rises = 0;
    let mut prev = 0;
    for _ in 0..60 {
        let p = &mut sim.drones.scripts.players[i];
        let c = p.cur;
        if let Some(s) = p.info[c].as_mut() { if s.delay != 0 { s.delay = 0; p.activated = true; } }
        sim.step_bond(idle, false, false, false);
        let n = sim.drones.blasts.iter().filter(|b| b.script_hash == 0x0600_0052).count();
        if n > prev { rises += n - prev; }
        prev = n;
    }
    assert!(sim.drones.channels.on(1), "the panel script reached its t682 write (ch 1 = 1) [D]");
    assert_eq!(rises, 2, "each 0x06000960 run blows its DESTROY_BoxSmall [M 0x12c4f8:30-35, 0x12bb60:58-76]");
}
