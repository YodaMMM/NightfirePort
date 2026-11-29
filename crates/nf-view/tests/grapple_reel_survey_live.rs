//! The Q-Claw reel survey over every single-player level: every grapple point (placement 0x3A,
//! `Grapple_Create` 0x198298) fired at from every type-2 third icon (the claw fires only inside a
//! type-2 icon's arm [M Player_WeaponFiring 0x1a5460:515-528]) within the claw's 50.0 range. Bond
//! settles on the floor under the icon, aims at the point and holds the fire; the reel then runs
//! the real sim path (`Player_SSGrapple` 0x192860 through `Bond::grapple_tick`). The survey prints
//! each pair's outcome. A reel that ends early on the feet exit [M 0x192860:85-90] must leave Bond
//! standing where it ended (the exit is the reel setting his feet on a ledge top), never dropping
//! him: the 0x0c ledge under point 1 is the one shipped spot (fired from icon 7).

use nf_game::player::{Input, SS_GRAPPLE, SS_WALK};

fn iso() -> String { std::env::var("NF_ISO").expect("NF_ISO") }

#[test]
fn a_feet_exit_reel_leaves_bond_standing_on_the_ledge() {
    let iso = iso();
    let mut early = Vec::new();
    let mut pairs = 0usize;
    for &lv in nf_view::dev::LEVELS.iter().filter(|&&l| l <= 0x0700_001b) {
        let name = format!("{lv:08x}.bin");
        let Ok(probe) = nf_view::load(&iso, &name, false) else { continue };
        let Some(sim) = probe.sim.as_ref() else { continue };
        let points: Vec<[f32; 3]> = sim.drones.grapple_points.iter().map(|g| g.pos).collect();
        if points.is_empty() { continue; }
        let icons: Vec<[f32; 3]> = sim.icons.iter().filter(|i| i.ctx == 2).map(|i| i.centre).collect();
        eprintln!("{name}: {} grapple points, {} type-2 icons", points.len(), icons.len());
        drop(probe);
        for (ii, &icon) in icons.iter().enumerate() {
            for (pi, &point) in points.iter().enumerate() {
                let d = ((icon[0] - point[0]).powi(2) + (icon[1] - point[1]).powi(2) + (icon[2] - point[2]).powi(2)).sqrt();
                if d > 50.0 { continue; }
                let mut scene = nf_view::load(&iso, &name, false).expect("load");
                let sim = scene.sim.as_mut().unwrap();
                sim.bond.pos = icon;
                let wd = sim.weapons.clone();
                let _ = sim.drones.inventory.equip_weapon(&wd, 0x50, wd.clip_size(0x50).max(1), true);
                sim.gun.switch_request = 0x50;
                for _ in 0..120 { sim.step_bond(Input::default(), false, false, false); }
                if sim.gun.weapon != 0x50 { eprintln!("  icon {ii} point {pi}: the claw did not draw"); continue; }
                let mut outcome = String::from("no latch");
                let mut latched_at = None;
                for t in 0..900 {
                    let sim = scene.sim.as_mut().unwrap();
                    let head = sim.bond.head();
                    let (dx, dy, dz) = (point[0] - head[0], point[1] - head[1], point[2] - head[2]);
                    let dxz = (dx * dx + dz * dz).sqrt().max(1e-3);
                    sim.bond.yaw = dx.atan2(dz);
                    sim.bond.pitch = ((dy / dxz).atan() / std::f32::consts::FRAC_PI_2).clamp(-1.0, 1.0);
                    sim.step_bond(Input::default(), true, false, false);
                    let sim = scene.sim.as_ref().unwrap();
                    if latched_at.is_none() && sim.bond.substate == SS_GRAPPLE { latched_at = Some(t); }
                    if let Some(l) = latched_at {
                        if sim.bond.grapple.as_ref().is_some_and(|g| g.phase == 2) {
                            outcome = format!("hung after {} reel ticks", t - l);
                            break;
                        }
                        if sim.bond.substate == SS_WALK {
                            let end = sim.bond.pos;
                            let sim = scene.sim.as_mut().unwrap();
                            for _ in 0..90 { sim.step_bond(Input::default(), false, false, false); }
                            outcome = format!("ENDED EARLY after {} reel ticks at {:?}; 90 ticks later {:?} grounded {}",
                                t - l, end, sim.bond.pos, sim.bond.grounded);
                            if !(sim.bond.grounded && (sim.bond.pos[1] - end[1]).abs() < 1.0) {
                                early.push(format!("{name} icon {ii} point {pi}: {outcome}"));
                            }
                            break;
                        }
                    }
                    if latched_at.is_none() && t > 120 { break; }
                }
                pairs += 1;
                eprintln!("  icon {ii} {icon:?} -> point {pi} {point:?} (d {d:.1}): {outcome}");
            }
        }
    }
    eprintln!("pairs tried: {pairs}");
    assert!(early.is_empty(), "feet-exit reels that did not leave Bond standing: {early:#?}");
}
