//! copter-guns: while the 07000008 Hind and the 07000012 office helicopter attack with the gun,
//! `Copter_FireGun` 0x17d828 turns both gun barrels toward Bond (`Mat_LookAt(gun+0x90,
//! gun+0xC0, Bond+0x30 with y+0.5, CONSTANT_UP1, CONSTANT_UP2)` on gun A rec+0x44 and gun B
//! rec+0x48, on EVERY call, before the fire cadence [M :55-62]), and gun B is shown only for the
//! shot tick and the next one: the shot clears its obj+0xF0 bit 0x10 and primes its +0xF4 to 2
//! [M :94-95], `Copter_Update`'s head re-hides it when the count runs out [M 0x17dbb8:104-113].
//! The SP updates before the copter in the game's walk (head insertion, `control_add_object_to_list`
//! 0x134698), so the drawn pose is the turned one.
//!
//! The reads here are the draw's own (`Scene::script_entity`, which skips the hidden set).
//! Bond is held 25 units ahead of the copter's nose so it spots him and attacks.
//!
//! Opt-in: set `NF_ISO`.

use nf_game::player::Input;

fn iso() -> Option<String> { std::env::var("NF_ISO").ok() }

fn src_of(sim: &nf_view::scene::Sim, o: usize) -> Option<(u32, u8)> {
    match sim.drones.scripts.objects.list.get(o).and_then(|x| x.as_ref()) {
        Some(nf_game::nis::Obj::Entity { src, .. }) => Some(*src),
        _ => None,
    }
}

const TICKS: u32 = 1400;

fn run(iso: &str, level: &str, gate: u32) {
    let mut scene = nf_view::load(iso, level, false).expect("load");
    {
        let sim = scene.sim.as_mut().unwrap();
        assert_eq!(sim.drones.copters.len(), 1, "{level}: one copter");
        let f = sim.drones.frame;
        sim.drones.channels.set(gate, 1, f);
    }
    let (mut aimed, mut shots, mut shown, mut idle_checked) = (0u32, Vec::new(), Vec::new(), 0u32);
    let mut prev_gc0 = 0u16;
    for t in 0..TICKS {
        let sim = scene.sim.as_mut().unwrap();
        if sim.drones.copters.is_empty() { break; }
        let m = sim.drones.copters[0].matrix;
        let p = [m[3][0] + m[2][0] * 25.0, m[3][1] + m[2][1] * 25.0 - 3.0, m[3][2] + m[2][2] * 25.0];
        sim.bond.pos = p;
        sim.bond.prev_pos = p;
        sim.bond.vel = [0.0; 3];
        sim.drones.health.health = 100.0;
        sim.step_bond(Input::default(), false, false, false);
        let c = sim.drones.copters[0].clone();
        let (Some((a, ha)), Some((b, hb))) = (c.parts[5], c.parts[6]) else { panic!("{level}: guns registered") };
        let (sa, sb) = (src_of(sim, a).unwrap(), src_of(sim, b).unwrap());
        let ga = sim.script_entity(sa, ha).expect("gun A drawn");
        let gb = sim.script_entity(sb, hb);
        if gb.is_some() { shown.push(t); }
        if let Some(target) = c.gun_aim {
            // A FireGun call this tick: a counter back at 0 after it is a shot [M :63-65, :93].
            if c.gun_counters[0] == 0 && prev_gc0 != 0 { shots.push(t); }
            // Gun A's drawn forward row points from its own position at the target [M 0x1df088].
            let d = [target[0] - ga[3][0], target[1] - ga[3][1], target[2] - ga[3][2]];
            let l = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
            let dot = (ga[2][0] * d[0] + ga[2][1] * d[1] + ga[2][2] * d[2]) / l;
            assert!(dot > 0.9999, "{level} t{t}: gun A faces Bond (cos {dot})");
            assert!(ga[0][1].abs() < 1e-5, "{level} t{t}: gun A's row 0 is level (up × aim)");
            aimed += 1;
        } else if c.state == 1 && idle_checked < 50 {
            // Sister: off the attack the script's pose stands — both guns share the body's
            // rotation (the turned pose would differ by their offset).
            if let Some(gb) = gb {
                assert!((0..3).all(|r| (0..3).all(|k| (ga[r][k] - gb[r][k]).abs() < 1e-4)), "{level} t{t}: script pose");
            }
            idle_checked += 1;
        }
        prev_gc0 = c.gun_counters[0];
    }
    eprintln!("[copter-guns] {level}: aimed ticks {aimed}, shots {}, gun B shown {} ticks", shots.len(), shown.len());
    assert!(aimed > 60 && shots.len() >= 10, "{level}: a gun attack ran (aimed {aimed}, shots {})", shots.len());
    let mut want: Vec<u32> = shots.iter().flat_map(|&s| [s, s + 1]).filter(|&t| t < TICKS).collect();
    want.dedup();
    assert_eq!(shown, want, "{level}: gun B shows on each shot tick and the next only");
}

#[test]
fn the_08_hind_turns_its_guns_and_flashes_gun_b() {
    let Some(iso) = iso() else { eprintln!("NF_ISO not set — skipping"); return };
    unsafe { std::env::set_var("NF_SILENT", "1"); }
    run(&iso, "07000008.bin", 5);
}

#[test]
fn the_12_copter_turns_its_guns_and_flashes_gun_b() {
    let Some(iso) = iso() else { eprintln!("NF_ISO not set — skipping"); return };
    unsafe { std::env::set_var("NF_SILENT", "1"); }
    run(&iso, "07000012.bin", 0x25);
}
