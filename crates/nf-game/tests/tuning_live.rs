//! The port's `read_tuning_vars` against the game's own `ReadTuningVars` (0x1d3a80), run in the R5900 interpreter over
//! the disc's ACTION.ELF with `GameState+12` (0x2a3768 + 12) set to each level id 0x07000000..=0x0700004F.
//! Opt-in: `NF_ISO`.

use nf_formats::ee::Machine;
use nf_formats::iso9660::IsoImage;
use nf_game::tuning::{read_tuning_vars, Tuning};

#[test]
fn tuning_matches_the_game_for_every_level() {
    let Some(path) = std::env::var_os("NF_ISO") else { eprintln!("skip: NF_ISO not set"); return };
    let iso = IsoImage::open(&path).unwrap();
    let elf = iso.read_file(iso.find("/ACTION.ELF").unwrap()).unwrap();
    let defaults = Tuning::from_action_elf(&elf).unwrap();
    let addrs = Tuning::addresses(&elf).unwrap();
    let game = |level: u32| {
        let mut m = Machine::from_elf(&elf).unwrap();
        m.poke(0x2a3768 + 12, &level.to_le_bytes()).unwrap();
        m.call(0x1d3a80, 0, 0, 1 << 20).unwrap();
        addrs.iter().map(|&(n, a)| (n, f32::from_le_bytes(m.read(a, 4).unwrap().try_into().unwrap()).to_bits())).collect::<Vec<_>>()
    };
    let port = |level: u32| {
        let mut t = defaults.clone();
        read_tuning_vars(&mut t, level);
        Tuning::NAMES.iter().map(|&n| (n, t.get(n).unwrap().to_bits())).collect::<Vec<_>>()
    };
    for level in 0x0700_0000..=0x0700_004f {
        assert_eq!(port(level), game(level), "level {level:08x}");
    }
    // The values the drone code relies on for 07000005 (also read in the level-start snapshot work/ee_start_05.bin).
    let mut t = defaults.clone();
    read_tuning_vars(&mut t, 0x0700_0005);
    assert_eq!([t.DroneDamage_Easy, t.DroneDamage_Normal, t.DroneDamage_Hard, t.DroneDamage_Head, t.DroneDamage_Legs], [1.5, 1.0, 0.8, 10.0, 0.75]);
    // Sister: the group values differ between levels, so a port applying the wrong group would fail.
    assert_ne!(port(0x0700_0005), game(0x0700_0009));
    assert_ne!(port(0x0700_0005), port(0x0700_0050));
}

/// The 0700000d sniper round, settled from the disc instead of inferred. Every factor is read here:
/// - `weapon_data[0x1e]+0x0C` = 40.0, the boot initialiser's record on the disc's ACTION.ELF [D];
///   `Bullet_init` 0x12c5a0:97/175 carries it as HITDATA+8 unscaled [M].
/// - `Drone+0x100` = 1.0: `NDrone2_DefaultInit` 0x14b300:50 writes 1.0, only the pistol class
///   (2, 6, 0xA, 0xB, 0xE, 0x10, 0x3B..0x40) writes 2.0 (:292) and only a captain overwrites it (:559);
///   weapon 0x1e takes anim set 0x13 (:321-326), so the 0x12-only back-shot ×2 never applies [M
///   `Drone_ModBulletDamage` 0x139f50:24-48]. Beyond `TooClose_Distance` (3.0 on 0d) no ×2 either.
/// - `Player_HandlePain` 0x1902c8:28-49 × `Plr_DMod_*` as the game's own `ReadTuningVars` leaves them
///   for 0x0700000d (run here in the interpreter): 0.4 / 0.7 / 1.2, difficulty 4 doubles [M].
/// So a body round costs 16 / 28 / 48 / 80 at difficulty 1 / 2 / 3 / 4; a 0d captain with the same
/// rifle (`DroneCaptain_Mod_BulletDamage` 1.5 on 0c/0d) 24 / 42 / 72 / 120.
#[test]
fn sniper_round_0d_from_the_disc() {
    let Some(path) = std::env::var_os("NF_ISO") else { eprintln!("skip: NF_ISO not set"); return };
    let iso = IsoImage::open(&path).unwrap();
    let elf = iso.read_file(iso.find("/ACTION.ELF").unwrap()).unwrap();
    let wd = nf_formats::weapon::WeaponData::from_action_elf(&elf).unwrap();
    let raw = f32::from_le_bytes(wd.records[0x1e][0x0c..0x10].try_into().unwrap());
    assert_eq!(raw, 40.0, "weapon_data[0x1e]+0x0C [D]");
    // The game's tuning for 0d, from its own function.
    let mut m = Machine::from_elf(&elf).unwrap();
    m.poke(0x2a3768 + 12, &0x0700_000du32.to_le_bytes()).unwrap();
    m.call(0x1d3a80, 0, 0, 1 << 20).unwrap();
    let g = |a: u32| f32::from_le_bytes(m.read(a, 4).unwrap().try_into().unwrap());
    let (easy, normal, hard, captain) = (g(0x30cc50), g(0x30cc54), g(0x30cc58), g(0x30cb24));
    assert_eq!((easy, normal, hard, captain), (0.4, 0.7, 1.2, 1.5), "0d's Plr_DMod_Easy/Normal/Hard and DroneCaptain_Mod_BulletDamage [M 0x1d3a80]");
    // The port's chain: the hit-time modifiers, then the pain funnel on bare health.
    let mut t = Tuning::from_action_elf(&elf).unwrap();
    read_tuning_vars(&mut t, 0x0700_000d);
    let round = |mul: f32, anim_set: u16, bullet_yaw: f32, difficulty: u32| {
        let hit = nf_game::drone::player_hit_damage(&t, 0x0700_000d, raw * mul, 0x1e, 0, 40.0, 0, anim_set, bullet_yaw, 0.0);
        let mut h = nf_game::bullet::PlayerHealth::default();
        h.health = 200.0;
        h.pain(&mut nf_game::drone::Rng::new(1), hit, difficulty, 0x0700_000d);
        200.0 - h.health
    };
    for (d, want, want_captain) in [(1, 16.0, 24.0), (2, 28.0, 42.0), (3, 48.0, 72.0), (4, 80.0, 120.0)] {
        assert_eq!(round(1.0, 0x13, 0.0, d), want, "a 0d sniper round at difficulty {d}");
        assert_eq!(round(captain, 0x13, 0.0, d), want_captain, "a 0d captain's rifle round at difficulty {d}");
        // The sniper's anim set 0x13 never takes the back-shot ×2, even into Bond's back.
        assert_eq!(round(1.0, 0x13, 0.0, d), round(1.0, 0x13, std::f32::consts::PI, d));
    }
    // Sister: an anim-set-0x12 shooter's round into Bond's back (bullet travelling along his facing) doubles.
    assert_eq!(round(1.0, 0x12, 0.0, 2), 56.0);
    assert_eq!(round(1.0, 0x12, std::f32::consts::PI, 2), 28.0);
}

/// The readers that keep their own copy of a tuning value agree with `ReadTuningVars` on every level:
/// `bullet::damage_factor` (the `Plr_DMod_*` pick of `Player_HandlePain` 0x1902c8:28-49: 1 Easy, 3 Hard,
/// 4 ×2, else Normal [M]) and `player::CONTINUE_HEALTH_BOOST` (`Player_RamLoad` 0x1957a8:21-33 [M]).
#[test]
fn copied_tuning_values_match_every_level() {
    let Some(path) = std::env::var_os("NF_ISO") else { eprintln!("skip: NF_ISO not set"); return };
    let iso = IsoImage::open(&path).unwrap();
    let elf = iso.read_file(iso.find("/ACTION.ELF").unwrap()).unwrap();
    let defaults = Tuning::from_action_elf(&elf).unwrap();
    for level in 0x0700_0000..=0x0700_004f {
        let mut t = defaults.clone();
        read_tuning_vars(&mut t, level);
        for d in 0..=5 {
            let want = match d { 1 => t.Plr_DMod_Easy, 3 => t.Plr_DMod_Hard, 4 => 2.0, _ => t.Plr_DMod_Normal };
            assert_eq!(nf_game::bullet::damage_factor(level, d), want, "level {level:08x} difficulty {d}");
        }
        assert_eq!(nf_game::player::CONTINUE_HEALTH_BOOST, [t.ContinueHealthBoostEasy, t.ContinueHealthBoostMedium, t.ContinueHealthBoostHard], "level {level:08x}");
    }
}
