//! projectile-audit: Bond's thrown projectiles, driven through the real fire path
//! (`nf_view::load_weapons` + `Sim::step_bond` with the trigger held).
//!
//! The throw's direction [M Player_WeaponInitBullet 0x1a4bf0:154-164, 226-245]: the head ray to
//! `Player_GetAimingPoint` (head + aim·256) is snapped by `Collide_RayIntersect` (mask 0x20a, 0x208
//! for a `+0x6C & 0x800` record), the start moves to the midpoint of the head and the view model's
//! datum 0 for a `+0x68 & 0x10000` record with a first-person model, and the direction handed to
//! `Bullet_init` is `Vec_Normalise(aim − start)`: the round converges on the crosshair point. The
//! grenade family runs the same code as every other round (no separate throw path).

use nf_game::player::Input;

fn iso() -> Option<String> { std::env::var("NF_ISO").ok() }

/// The frag thrown at the floor a few units ahead flies at the crosshair point, not along the view
/// ray shifted by the head-hand offset.
#[test]
fn the_frag_is_thrown_at_the_crosshair_point() {
    let Some(iso) = iso() else { eprintln!("NF_ISO not set, skipping"); return };
    let mut scene = nf_view::load_weapons(&iso, "07000015.bin", false, &[0x34]).expect("load 07000015");
    let sim = scene.sim.as_mut().unwrap();
    let wd = sim.weapons.clone();
    sim.drones.inventory.equip_weapon(&wd, 0x34, 1, true);
    sim.drones.inventory.equip_ammo(&wd, 0x34, 3);
    sim.auto_aim = false;
    sim.step_bond(Input { switch_to: Some(0x34), ..Input::default() }, false, false, false);
    for _ in 0..120 { sim.step_bond(Input::default(), false, false, false); }
    sim.bond.pitch = -0.6; // the floor a few units ahead
    let mut got = None;
    for t in 0..100 {
        let eye = sim.bond.head();
        let look = sim.bond.look();
        sim.step_bond(Input::default(), t == 0, false, false);
        if let Some(g) = sim.drones.grenades.first() { got = Some((g.pos, g.velocity, g.state, eye, look)); break; }
    }
    let (p, v, state, eye, look) = got.expect("the frag spawned");
    assert_eq!(state, 1, "one update ran");
    // The crosshair point: the same snapped head ray the fire path uses (0x34's +0x6C = 0x8c08
    // carries 0x800 → the glass-pass mask 0x208 [L record]).
    let raw = [eye[0] + look[0] * 256.0, eye[1] + look[1] * 256.0, eye[2] + look[2] * 256.0];
    let aim = sim.drones.aim_snap(&sim.data(), eye, raw, false);
    let dist_aim = ((aim[0] - eye[0]).powi(2) + (aim[1] - eye[1]).powi(2) + (aim[2] - eye[2]).powi(2)).sqrt();
    assert!(dist_aim < 20.0, "the view ray meets the floor nearby ({dist_aim})");
    // The launch direction: undo the one gravity add the first update made [M Bullet_update case 1
    // gravity arm; the port's Grenade::update adds it every flying tick].
    let g = -9.8f32 * (1.0 / 60.0) * (1.0 / 60.0); // WldGravity · REC_FRAME_RATE² [L]
    let v0 = [v[0], v[1] - g, v[2]];
    let l = (v0[0] * v0[0] + v0[1] * v0[1] + v0[2] * v0[2]).sqrt();
    let d = [v0[0] / l, v0[1] / l, v0[2] / l];
    // Distance from the aim point to the launch line through the grenade's position.
    let w = [aim[0] - p[0], aim[1] - p[1], aim[2] - p[2]];
    let along = w[0] * d[0] + w[1] * d[1] + w[2] * d[2];
    let perp = [w[0] - d[0] * along, w[1] - d[1] * along, w[2] - d[2] * along];
    let miss = (perp[0] * perp[0] + perp[1] * perp[1] + perp[2] * perp[2]).sqrt();
    let off = ((p[0] - eye[0]).powi(2) + (p[1] - eye[1]).powi(2) + (p[2] - eye[2]).powi(2)).sqrt();
    eprintln!("[aim] eye {eye:?} aim {aim:?} ({dist_aim:.3} out) spawn {p:?} (off the eye {off:.3}) dir {d:?} miss {miss:.4}");
    assert!(off > 0.05, "the throw starts off the eye (the head-hand midpoint), else the test proves nothing");
    assert!(miss < 0.01, "the launch line passes through the crosshair point (missed by {miss:.4})");
}

/// The MGL 'Grenade' 0x2a (`+0x70 & 0x4`, contact detonation [L record]) flying straight at a guard
/// bursts AT the guard [M Bullet_CollisionHandler 0x12ce80:194-206 — the char contact runs the same
/// `Explode_Create` as a wall contact; Collide_PickObj 0x1eae80:57-59 offers the drones to every
/// bullet's pick], not on the wall behind him. The round is placed in flight (the throw path is the
/// test above); Bond stays at the level start, out of the blast.
#[test]
fn the_mgl_contact_grenade_bursts_on_the_guard_it_hits() {
    let Some(iso) = iso() else { eprintln!("NF_ISO not set, skipping"); return };
    let mut scene = nf_view::load_weapons(&iso, "07000005.bin", false, &[0x2a]).expect("load 07000005");
    let sim = scene.sim.as_mut().unwrap();
    for _ in 0..30 { sim.step_bond(Input::default(), false, false, false); }
    // A live guard (standing: his spine box is the target) with a clear 5-unit lane to his spine
    // and a wall within 40 units behind him.
    let mut pick = None;
    'outer: for (i, dr) in sim.drones.list.iter().enumerate() {
        if !dr.present || !dr.enabled || dr.corpse || dr.down { continue; }
        let bx = dr.hit_boxes(&sim.data());
        let Some(spine) = bx.iter().find(|b| b.part == 4).map(|b| [b.m[3][0], b.m[3][1], b.m[3][2]]) else { continue };
        let bp = sim.bond.pos;
        if ((bp[0] - spine[0]).powi(2) + (bp[2] - spine[2]).powi(2)).sqrt() < 20.0 { continue; }
        for k in 0..16 {
            let a = k as f32 * std::f32::consts::TAU / 16.0;
            let (sx, cz) = (a.sin(), a.cos());
            let from = [spine[0] + sx * 5.0, spine[1], spine[2] + cz * 5.0];
            if sim.world.segment(from, spine).is_some() { continue; }
            let behind = [spine[0] - sx * 40.0, spine[1], spine[2] - cz * 40.0];
            if sim.world.segment(spine, behind).is_none() { continue; }
            pick = Some((i, from, spine));
            break 'outer;
        }
    }
    let (gi, from, spine) = pick.expect("a guard with a clear lane");
    let w = &sim.weapons.records[0x2a];
    let speed = f32::from_le_bytes(w[0x20..0x24].try_into().unwrap());
    let d = [spine[0] - from[0], spine[1] - from[1], spine[2] - from[2]];
    let l = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
    sim.drones.grenades.push(nf_game::grenade::Grenade {
        pos: from, velocity: [d[0] / l * speed, d[1] / l * speed, d[2] / l * speed], speed,
        travelled: 0.0, range: 400.0 / speed, damage: 75.0, radius: 6.0, weapon_type: 0x2a, mesh: 0,
        owner: usize::MAX, state: 1, bounces: 0, smoke_popped: false, resting: false, stuck: false,
        seek_target: None, phase: None, burn: 0, defused: false, born: 0, loop_handle: 0,
    });
    let gpos = sim.drones.list[gi].pos;
    let mut hit = None;
    for _ in 0..120 {
        sim.drones.list[gi].pos = gpos; // hold the guard still
        sim.step_bond(Input::default(), false, false, false);
        if let Some(e) = sim.drones.explosions.iter().find(|e| e.4 == 0x2a) { hit = Some(e.0); break; }
    }
    let at = hit.expect("the MGL round burst within 120 ticks");
    let dist = ((at[0] - spine[0]).powi(2) + (at[1] - spine[1]).powi(2) + (at[2] - spine[2]).powi(2)).sqrt();
    eprintln!("[mgl] guard {gi} spine {spine:?}, from {from:?}, burst {at:?} ({dist:.3} from the spine)");
    assert!(dist < 1.0, "the round burst at the guard ({dist:.3} units off his spine)");
}
