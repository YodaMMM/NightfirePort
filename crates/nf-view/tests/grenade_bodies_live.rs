//! grenade-bodies: Bond's thrown family against a guard's body.
//!
//! [M Bullet_CollisionHandler 0x12ce80]: a char contact (no pass bit, bVar7 = 0) on a `+0x70 & 0x80`
//! record (the frag 0x34) runs `Control_InheritVelocity` and the bounce block LAB_0012d4bc
//! (:118-125); a `+0x100` record (the satchel 0x3b) hitting a class 2/3 object sets obj+0xF4 = 1
//! and iStack_100 = 1 — no stick, the same bounce block (:232-249). The body is the guard's
//! `AnimGetCollData` boxes through `Collide_Jointy` 0x1ec180 (the jointed-object narrowphase).
//! The port's grenades used to pass straight through guards.

use nf_game::player::Input;

fn iso() -> Option<String> { std::env::var("NF_ISO").ok() }

/// A standing guard on 07000005 with a clear level lane 3 units long to his spine box, far from
/// Bond. Returns (scene, guard index, round start, spine centre).
fn staged() -> Option<(nf_view::scene::Scene, usize, [f32; 3], [f32; 3])> {
    let iso = iso()?;
    let mut scene = nf_view::load_weapons(&iso, "07000005.bin", false, &[0x34, 0x3b]).expect("load 07000005");
    let sim = scene.sim.as_mut().unwrap();
    for _ in 0..30 { sim.step_bond(Input::default(), false, false, false); }
    let mut pick = None;
    'outer: for (i, dr) in sim.drones.list.iter().enumerate() {
        if !dr.present || !dr.enabled || dr.corpse || dr.down { continue; }
        let bx = dr.hit_boxes(&sim.data());
        let Some(spine) = bx.iter().find(|b| b.part == 4).map(|b| [b.m[3][0], b.m[3][1], b.m[3][2]]) else { continue };
        let bp = sim.bond.pos;
        if ((bp[0] - spine[0]).powi(2) + (bp[2] - spine[2]).powi(2)).sqrt() < 20.0 { continue; }
        for k in 0..16 {
            let a = k as f32 * std::f32::consts::TAU / 16.0;
            let from = [spine[0] + a.sin() * 3.0, spine[1], spine[2] + a.cos() * 3.0];
            if sim.world.segment(from, spine).is_some() { continue; }
            let past = [spine[0] - a.sin() * 3.0, spine[1], spine[2] - a.cos() * 3.0];
            if sim.world.segment(spine, past).is_some() { continue; }
            pick = Some((i, from, spine));
            break 'outer;
        }
    }
    let (gi, from, spine) = pick.expect("a guard with a clear lane on both sides");
    Some((scene, gi, from, spine))
}

fn round(scene: &nf_view::scene::Scene, w: u16, from: [f32; 3], to: [f32; 3]) -> nf_game::grenade::Grenade {
    let sim = scene.sim.as_ref().unwrap();
    let r = &sim.weapons.records[w as usize];
    let f = |o: usize| f32::from_le_bytes(r[o..o + 4].try_into().unwrap());
    let speed = f(0x20);
    let d = [to[0] - from[0], to[1] - from[1], to[2] - from[2]];
    let l = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
    let dir = [d[0] / l, d[1] / l, d[2] / l];
    nf_game::grenade::Grenade {
        pos: from, velocity: [dir[0] * speed, dir[1] * speed, dir[2] * speed], speed,
        travelled: 0.0, range: if w == 0x3b { 300.0 } else { 210.0 }, damage: f(0x0c), radius: f(0x08),
        weapon_type: w, mesh: sim.weapons.projectile_mesh(w as usize), owner: usize::MAX, state: 1,
        bounces: 0, smoke_popped: false, resting: false, stuck: false, seek_target: None,
        phase: (w == 0x3b).then(|| Box::new(nf_game::grenade::StuckGadget::thrown(dir))),
        burn: if w == 0x3b { 100 } else { 0 }, defused: false, born: 0, loop_handle: 0,
    }
}

/// Steps until the round is past the guard or `ticks` ran out; returns the furthest signed
/// progress along the lane (0 = the start, 3 = the spine) and whether it ever stuck.
fn fly(scene: &mut nf_view::scene::Scene, gi: usize, from: [f32; 3], spine: [f32; 3], ticks: u32) -> (f32, bool, u8) {
    let sim = scene.sim.as_mut().unwrap();
    let gpos = sim.drones.list[gi].pos;
    let axis = { let d = [spine[0] - from[0], 0.0, spine[2] - from[2]]; let l = (d[0] * d[0] + d[2] * d[2]).sqrt(); [d[0] / l, 0.0, d[2] / l] };
    let (mut far, mut stuck, mut bounces) = (0.0f32, false, 0u8);
    for _ in 0..ticks {
        sim.drones.list[gi].pos = gpos; // hold the guard still
        sim.step_bond(Input::default(), false, false, false);
        let Some(g) = sim.drones.grenades.iter().find(|g| g.owner == usize::MAX) else { break };
        let p = (g.pos[0] - from[0]) * axis[0] + (g.pos[2] - from[2]) * axis[2];
        far = far.max(p);
        stuck |= g.stuck;
        bounces = bounces.max(g.bounces);
    }
    (far, stuck, bounces)
}

/// The frag flying into a guard's chest takes his body in its pick: the contact counts on the
/// bounce counter (the bounce block's count and its 0x51c sound gate) [M 0x12ce80 LAB_0012d4bc].
/// The frag's 0.167 u move takes the 0x201 ray form, whose contact normal is the REVERSED ray
/// direction in the box's own frame [M Collide_Jointy 0x1ec320-0x1ec3b0, never rotated back]; on
/// this lane that normal faces along the flight (v·n > 0), so the reflect arm is skipped and the
/// frag flies on through him — the decompile's outcome with the port's posed boxes [M + the boxes
/// the damage tests pin]; the real game's outcome on such a throw is not live-checked.
#[test]
fn a_frag_flying_into_a_guard_counts_his_body_as_a_contact() {
    let Some((mut scene, gi, from, spine)) = staged() else { eprintln!("NF_ISO not set, skipping"); return };
    let g = round(&scene, 0x34, from, spine);
    scene.sim.as_mut().unwrap().drones.grenades.push(g);
    let (far, stuck, bounces) = fly(&mut scene, gi, from, spine, 22);
    eprintln!("[frag] guard {gi} spine {spine:?}: furthest {far:.3} of the 3.0 lane, bounces {bounces}, stuck {stuck}");
    assert!(far > 3.0, "the run reaches the spine (furthest {far:.3})");
    assert!(bounces >= 1, "the guard's body is a contact in the frag's pick (counts {bounces})");
}

/// The satchel thrown at a guard bounces off him and does NOT stick to him (the +0x100 arm's
/// class 2/3 branch sets state 1, not the stuck state 3).
#[test]
fn a_satchel_bounces_off_a_guard_and_does_not_stick_to_him() {
    let Some((mut scene, gi, from, spine)) = staged() else { eprintln!("NF_ISO not set, skipping"); return };
    // The satchel's 0.067 u/tick needs ~45 ticks for a 3 u lane and gravity drops it ~2.7 u in
    // that time, so it is tossed from 1.2 u out (a close toss at the chest).
    let near = [spine[0] + (from[0] - spine[0]) * 0.4, spine[1], spine[2] + (from[2] - spine[2]) * 0.4];
    let g = round(&scene, 0x3b, near, spine);
    scene.sim.as_mut().unwrap().drones.grenades.push(g);
    let (far, stuck, bounces) = fly(&mut scene, gi, near, spine, 40);
    eprintln!("[satchel] guard {gi}: furthest {far:.3} of the 1.2 lane, bounces {bounces}, stuck {stuck}");
    assert!(bounces >= 1, "the body contact counts as a bounce");
    assert!(far < 1.2, "the satchel never passes the guard's spine (furthest {far:.3})");
}
