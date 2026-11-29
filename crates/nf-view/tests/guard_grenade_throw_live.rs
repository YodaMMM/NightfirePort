//! A guard's grenade throw (`DroneWeap_ThrowGrenade` 0x179558), driven through the real tick path
//! (`Dev::spawn_guard` + `Dev::force_grenade`, the throw anim's release event → `throw_grenade`).
//!
//! Evidence [M ACTION.ELF disasm 0x179558-0x179740]:
//! - the round is `Bullet_init(.., weapon_data + uVar4 * 0x10C, ..)` with uVar4 the THROWN grenade
//!   [M 0x1796e4-0x17970c], so the flying object takes that record's +0x5C mesh (`Bullet_update`
//!   state 0, disasm 0x12e8f0-0x12e900): the stun 0x35 flies as 0x02000726, the frag 0x34 as
//!   0x020002af [L the records, dev_panel_spawns_live];
//! - a mode-0xD guard throws 0x35, or 0x36 on `Rand_Rand(3) == 0`, whatever `+0xBCC` holds
//!   [M 0x1795a8-0x1795b4];
//! - the direction is row 2 of `MulMatrix2(Mat_Rotate((±π/4, 0, 0)), RotMatrix((0, yaw, 0)))`
//!   (+π/4 under 10.0, −π/4 over 18.0) [M 0x179600-0x1796e0; MulMatrix2 0x1e26b0; RotMatrix /
//!   Mat_Rotate 0x1e2368 / 0x1def70 row 2 = (sin y, −sin x·cos y, cos x·cos y)]: the X turn is a
//!   world one, so a close throw toward +z leaves 45° DOWN and toward ±x flat.

use nf_game::player::Input;

fn iso() -> Option<String> { std::env::var("NF_ISO").ok() }

/// Spawn a guard at `bond + off`, force his throw, and return the first grenade he throws
/// (weapon type, mesh, normalised velocity on its first tick).
fn throw_from(off: [f32; 3], setup: impl Fn(&mut nf_game::drone::Drone)) -> Option<(u16, u32, [f32; 3])> {
    let iso = iso()?;
    let mut scene = nf_view::load(&iso, "07000005.bin", false).expect("load");
    let mut dev = nf_view::dev::Dev { scenario: None, ..Default::default() };
    let bond = scene.sim.as_ref().unwrap().bond.pos;
    let gi = dev.spawn_guard(&mut scene, [bond[0] + off[0], bond[1] + off[1], bond[2] + off[2]], 0.0).expect("guard spawned");
    for _ in 0..4 { scene.sim.as_mut().unwrap().step_bond(Input::default(), false, false, false); }
    scene.sim.as_mut().unwrap().drones.list[gi].grenade_count = 2;
    dev.force_grenade(&mut scene, bond).expect("forced");
    setup(&mut scene.sim.as_mut().unwrap().drones.list[gi]);
    for _ in 0..400u32 {
        scene.sim.as_mut().unwrap().step_bond(Input::default(), false, false, false);
        let sim = scene.sim.as_ref().unwrap();
        if let Some(g) = sim.drones.grenades.iter().find(|g| g.owner == gi) {
            let v = g.velocity;
            let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt().max(1e-9);
            let dr = &sim.drones.list[gi];
            eprintln!("guard at {:?} (bond {:?}) aim {:?} threw {:#x} mesh {:#x} dir {:?}",
                dr.pos, bond, dr.opp_target, g.weapon_type, g.mesh, [v[0] / l, v[1] / l, v[2] / l]);
            return Some((g.weapon_type, g.mesh, [v[0] / l, v[1] / l, v[2] / l]));
        }
    }
    panic!("the guard never threw");
}

/// The thrown grenade flies with ITS record's mesh, not the guard's gun's.
#[test]
fn a_guard_grenade_flies_with_the_grenade_mesh() {
    let Some((ty, mesh, _)) = throw_from([0.0, 0.0, -5.0], |dr| dr.grenade_weapon = 0x35) else { return };
    assert_eq!(ty, 0x35);
    assert_eq!(mesh, 0x0200_0726, "the stun's own +0x5C mesh [M 0x1796e4-0x17970c, Bullet_update 0x12e8f0]");
}

/// A mode-0xD guard throws the stun or the smoke, never the frag he carries.
#[test]
fn a_mode_0d_guard_throws_stun_or_smoke() {
    let Some((ty, _, _)) = throw_from([0.0, 0.0, -5.0], |dr| { dr.grenade_weapon = 0x34; dr.mode = 0xd; }) else { return };
    assert!(ty == 0x35 || ty == 0x36, "mode 0xD picks 0x35 / 0x36 [M 0x1795a8-0x1795b4], threw {ty:#x}");
}

/// The close throw (under 10.0) toward +z leaves downward; toward ±x it leaves flat.
#[test]
fn a_close_throw_follows_the_world_x_turn() {
    let Some((_, _, d)) = throw_from([0.0, 0.0, -5.0], |dr| dr.grenade_weapon = 0x35) else { return };
    assert!(d[1] < -0.5, "toward +z: (sin y, −sin(π/4)·cos y, ..) leaves down [M 0x179600-0x1796e0], dir {d:?}");
    let Some((_, _, d)) = throw_from([5.0, 0.0, 0.0], |dr| dr.grenade_weapon = 0x35) else { return };
    assert!(d[1].abs() < 0.2, "toward −x: cos y = 0, the throw leaves flat [M 0x179600-0x1796e0], dir {d:?}");
}

/// The pure direction law.
#[test]
fn throw_dir_rows() {
    let close = nf_game::drone::throw_dir([0.0; 3], [0.0, 0.0, 5.0]);
    assert!((close[1] + std::f32::consts::FRAC_1_SQRT_2).abs() < 1e-4 && (close[2] - std::f32::consts::FRAC_1_SQRT_2).abs() < 1e-4, "{close:?}");
    let far = nf_game::drone::throw_dir([0.0; 3], [0.0, 0.0, -20.0]);
    assert!((far[1] + std::f32::consts::FRAC_1_SQRT_2).abs() < 1e-4 && (far[2] + std::f32::consts::FRAC_1_SQRT_2).abs() < 1e-4, "{far:?}");
    let mid = nf_game::drone::throw_dir([0.0; 3], [14.0, 0.0, 0.0]);
    assert!((mid[0] - 1.0).abs() < 1e-4 && mid[1].abs() < 1e-4, "{mid:?}");
}

/// Census [D]: guard placements (0x0f) carrying grenades (param 11 >> 4 in 1/2/4 with a count), and
/// those whose normal / alert mode (params 16 / 21) is 0xD, per level.
#[test]
#[ignore = "assertion-free census; run with --ignored --nocapture"]
fn guard_grenade_census() {
    use nf_formats::iso9660::IsoImage;
    let Some(iso) = iso() else { return };
    let img = IsoImage::open(&iso).expect("iso");
    let (entries, bin) = nf_formats::disc::files_bin_entries(&img).expect("FILES.BIN");
    for &lv in nf_view::dev::LEVELS {
        let name = format!("{lv:08x}.bin");
        let Some(fe) = entries.iter().find(|e| e.name.eq_ignore_ascii_case(&name)) else { continue };
        let data = img.read_bytes(bin.lba as u64 * 2048 + fe.offset as u64, fe.size as u64).expect("read");
        let Ok(level) = nf_formats::level::Level::parse(&data) else { continue };
        let (mut n, mut m0d) = (0, 0);
        let mut kinds = std::collections::BTreeMap::new();
        for map in &level.maps {
            for p in map.placements.iter().filter(|p| p.flags & 0xff == 0x0f) {
                let param = |k: u32| p.params.iter().find(|(j, _)| *j == k).map(|&(_, v)| v).unwrap_or(0);
                let sel = (param(11) >> 4) & 0xffff;
                if sel == 0 { continue; }
                n += 1;
                *kinds.entry(sel).or_insert(0) += 1;
                if param(16) == 0xd || param(21) == 0xd { m0d += 1; }
            }
        }
        if n > 0 { println!("{lv:08x}: grenadiers {n} (sel {kinds:?}), mode-0xD {m0d}"); }
    }
}

/// Census [D]: the per-round damage of every 0c/0d guard's gun from the loaded weapon table
/// (`weapon_data+0x0C` × `Drone+0x100`) and its Bond-side value per difficulty
/// (`bullet::damage_factor`, the `Plr_DMod_*` row) — before the hit-time TooClose / back-shot ×2.
#[test]
#[ignore = "assertion-free census; run with --ignored --nocapture"]
fn guard_round_damage_census() {
    let Some(iso) = iso() else { return };
    for lv in ["0700000c.bin", "0700000d.bin"] {
        let scene = nf_view::load(&iso, lv, false).expect("load");
        let sim = scene.sim.as_ref().unwrap();
        let mut seen = std::collections::BTreeMap::new();
        for dr in &sim.drones.list {
            let Some(r) = sim.weapons.records.get(dr.weapon as usize) else { continue };
            let raw = f32::from_le_bytes(r[0x0c..0x10].try_into().unwrap());
            *seen.entry((dr.weapon, raw.to_bits(), dr.damage_mul.to_bits())).or_insert(0) += 1;
        }
        let lid = u32::from_str_radix(&lv[..8], 16).unwrap();
        for ((w, raw, mul), n) in seen {
            let (raw, mul) = (f32::from_bits(raw), f32::from_bits(mul));
            let per: Vec<String> = (1..=3).map(|d| format!("{:.3}", raw * mul * nf_game::bullet::damage_factor(lid, d))).collect();
            println!("{lv}: weapon {w:#x} x{n}: raw {raw} mul {mul} -> easy/normal/hard {per:?}");
        }
    }
}
