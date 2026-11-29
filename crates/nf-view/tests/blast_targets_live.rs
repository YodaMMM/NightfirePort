//! audit-blast-1129: three blast/grenade divergences against the decompile, on the real levels.
//!
//! 1. `Explode_Propagate` 0x17c518:78-81 reaches and measures a destroyable from its WORLD
//!    SPHERE — `Vec_Dist3D(obj+0x80, pos) − obj+0x8C` — where obj+0x80 is the glist's local
//!    sphere centre through the object matrix and obj+0x8C the glist radius × |obj+0xE8| (1.0 at
//!    create) [M Control_BuildWorldSph 0x133070:19-31; docs/atlas/object.md +0xE8]. The port
//!    measured from the placed box (centre + half-diagonal): 07000006's oil barrel #321 is a
//!    1.62 sphere but a 2.55 box half-diagonal [D placements/objects], so a blast up to ~0.9 u
//!    past the game's reach set it off.
//! (The other two fixes of the branch — the mode-0xD grenade record and the voice-set-0x10
//! self-blast gate — are pinned in nf-game's `drone::blast_audit_tests`: neither guard is
//! reachable from a level start without its spawner or its scripted state.)
//! 2. `DroneWeap_ThrowGrenade` 0x179558: a mode-0xD drone's record is `0x35`, `0x36` when
//!    `Rand_Rand(3) == 0` — NOT its +0xBCC weapon [M disasm 0x1795a4-0x1795c0: `addiu s2,0x35`
//!    in the jal delay slot, `movz s2,0x36,v0`]. 07000016's mode-0xD drone carrying 0x36 smoke
//!    [D its param 11] threw smoke every time in the port.
//! 3. `Drone_ExplosiveHit` 0x13aab8: a voice-set-0x10 drone (+0xD8) caught in its OWN blast
//!    gets no msg 9 [M disasm 0x13aadc-0x13aaf0]. 07000014 carries one such grenadier [D].
use nf_formats::iso9660::IsoImage;
use nf_formats::level::Level;
use nf_game::player::Input;

fn iso() -> Option<String> { std::env::var("NF_ISO").ok() }

fn load(name: &str) -> Option<nf_view::scene::Scene> {
    unsafe { std::env::set_var("NF_SILENT", "1"); }
    let iso = iso()?;
    Some(nf_view::load(&iso, name, false).expect("load"))
}

fn level(name: &str) -> Level {
    let img = IsoImage::open(iso().unwrap()).expect("iso");
    let (entries, bin) = nf_formats::disc::files_bin_entries(&img).expect("FILES.BIN");
    let fe = entries.iter().find(|e| e.name.eq_ignore_ascii_case(name)).expect("archive");
    let data = img.read_bytes(bin.lba as u64 * 2048 + fe.offset as u64, fe.size as u64).expect("read");
    Level::parse(&data).expect("parse")
}

fn settle(scene: &mut nf_view::scene::Scene) {
    let sim = scene.sim.as_mut().unwrap();
    for _ in 0..400 { sim.step_bond(Input::default(), false, false, false); if !sim.disabled { break; } }
}

fn dist(a: [f32; 3], b: [f32; 3]) -> f32 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

/// The game's obj+0x80 / obj+0x8C for placement `pi` of the main map, read off the disc: the
/// target object's glist sphere (Entity params +0x08 centre, +0x14 radius = glist +0x10/+0x1C)
/// through the placement matrix.
fn glist_sphere(lv: &Level, pi: usize) -> ([f32; 3], f32) {
    let m = lv.main_map().unwrap();
    let p = &lv.maps[m].placements[pi];
    let o = if p.by_hash() { let (mm, oo) = lv.by_hash[&p.hashcode]; &lv.maps[mm].objects[oo] }
        else { &lv.maps[m].objects[p.index as usize] };
    let mx = nf_formats::placement::object_matrix_for_class(p.flags & 0xff, p.creates_cel(), p.rotation, p.translation, p.quaternion());
    (nf_formats::placement::transform(&mx, o.centre), o.radius)
}

#[test]
fn a_blast_reaches_the_barrel_by_its_glist_sphere_not_its_box() {
    let Some(mut scene) = load("07000006.bin") else { eprintln!("skip: NF_ISO not set"); return };
    let lv = level("07000006.bin");
    settle(&mut scene);
    let (di, box_c, box_r) = {
        let sim = scene.sim.as_ref().unwrap();
        let di = sim.drones.props.destroy.iter().position(|x| x.placement == 321).expect("barrel #321");
        let x = &sim.drones.props.destroy[di];
        let e = [(x.hi[0] - x.lo[0]) / 2.0, (x.hi[1] - x.lo[1]) / 2.0, (x.hi[2] - x.lo[2]) / 2.0];
        (di, [(x.lo[0] + x.hi[0]) / 2.0, (x.lo[1] + x.hi[1]) / 2.0, (x.lo[2] + x.hi[2]) / 2.0],
         (e[0] * e[0] + e[1] * e[1] + e[2] * e[2]).sqrt())
    };
    let (c, r) = glist_sphere(&lv, 321);
    assert!((r - 1.62).abs() < 0.01 && box_r > r + 0.5, "the barrel's sphere {r} vs box {box_r} [D]");
    // A radius-3, damage-100 blast (the falloff ≥ 1.0 smash gate [M 0x17c518:168-176]) placed
    // 0.35 u past the game's reach, in the direction the old box measure reaches deepest: the
    // box measure still admits it.
    let (radius, damage) = (3.0f32, 100.0f32);
    // The direction where the old box measure reaches deepest (the barrel's twin sits 0.82 u
    // away; its own smash queues a blast for the NEXT tick, so this tick's pin is #321's reach).
    let mut pick: Option<([f32; 3], f32)> = None;
    for k in 0..32 {
        let a = k as f32 * std::f32::consts::PI / 16.0;
        let p = [c[0] + a.cos() * (radius + r + 0.35), c[1], c[2] + a.sin() * (radius + r + 0.35)];
        let old_amount = damage * (1.0 - (dist(p, box_c) - box_r).max(0.0) / radius);
        if old_amount >= 1.0 && pick.is_none_or(|(_, b)| old_amount > b) { pick = Some((p, old_amount)); }
    }
    let pick = pick.map(|(p, _)| p);
    let p = pick.expect("a direction where the box measure reaches and the game's does not");
    {
        let sim = scene.sim.as_mut().unwrap();
        sim.drones.pending_blasts.push((p, radius, damage, usize::MAX, 0, 0x0600_0052, radius, 0));
        sim.step_bond(Input::default(), false, false, false);
    }
    assert!(!scene.sim.as_ref().unwrap().drones.props.destroy[di].latched,
        "a blast 0.35 u past obj+0x80/obj+0x8C must not smash the barrel [M 0x17c518:78-81]");
    // Sister: 0.35 u INSIDE the game's reach (falloff 100·(1 − 2.65/3) ≈ 11.7 ≥ 1) smashes it.
    let u = [(p[0] - c[0]) / dist(p, c), 0.0, (p[2] - c[2]) / dist(p, c)];
    let q = [c[0] + u[0] * (radius + r - 0.35), c[1], c[2] + u[2] * (radius + r - 0.35)];
    {
        let sim = scene.sim.as_mut().unwrap();
        sim.drones.pending_blasts.push((q, radius, damage, usize::MAX, 0, 0x0600_0052, radius, 0));
        sim.step_bond(Input::default(), false, false, false);
    }
    assert!(scene.sim.as_ref().unwrap().drones.props.destroy[di].latched,
        "a blast inside obj+0x8C + radius smashes the barrel");
}
