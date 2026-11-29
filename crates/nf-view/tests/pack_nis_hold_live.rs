//! pack-nis-1129: the loadable-pack cut-scene start. `SP_Update` 0x1dbda8 case 0, after the
//! start checks: `if (isLoadable(SP+0x1c) && SP+0x38 == 0) { SP+0x38 = 1;
//! GameFlow_PushState(20.0f, 0xd, 0xff); return; }` [M]. The push runs `Camera_SetFade(6, 20.0,
//! 0xff, 1)` and stacks state 0xe [M 0x1c9f38]; `GameFlow_Main` case 0xe skips `Game_Run`
//! (SkipCodeFrame) while viewer 6's fade flag +0x235 is 1 and pops the frame after
//! `Camera_UpdateGlbVars` flips it to 2 [M 0x1c98c8 case 0xe, 0x1bada0:16-47]. The fade step is
//! (60/20)·0.016666668·0.003921569·255 = 0.05000001f [M 0x1bbdd8:11-13]: the push frame's own
//! `Camera_UpdateAll` (after the object walk [M 0x1c9790]) adds the first step, the 20th add
//! (alpha 1.0000001f) lands on the 19th frozen frame, and the 20th frame after the push runs the
//! game again — where the SP, still triggered (mask 1: its out channel stays on), loads the pack
//! and plays [M 0x1dbda8 case 0 → `SP_LoadScript` 0x1dbc08].
//!
//! Pinned: the 13 reachable mode-0 pack SPs on every level carry the flag [D type-0xC records];
//! on 0700004a the lobby scene SP #276 (0x060006d3, mask 1, out 0x84 [D]) waits out the 20-frame
//! fade with the world frozen before it starts.

use nf_game::player::Input;

fn iso() -> String { std::env::var("NF_ISO").expect("NF_ISO") }

/// [D] every mode-0 (state-0) SP whose slot-A script is in its level's type-0xC records
/// (zz census over `nf_view::dev::LEVELS`): (level, placement index, script).
const PACK_SPS: &[(u32, usize, u32)] = &[
    (0x0700_0002, 399, 0x0600_007f),
    (0x0700_0007, 419, 0x0600_0072), (0x0700_0007, 420, 0x0600_0073),
    (0x0700_0008, 294, 0x0600_0077), (0x0700_0008, 296, 0x0600_0078),
    (0x0700_000b, 177, 0x0600_04fa), (0x0700_000b, 246, 0x0600_04f9),
    (0x0700_0014, 276, 0x0600_0833), (0x0700_0014, 382, 0x0600_062f), (0x0700_0014, 407, 0x0600_0848),
    (0x0700_0016, 262, 0x0600_0631), (0x0700_0016, 263, 0x0600_0632),
    (0x0700_004a, 273, 0x0600_06cf), (0x0700_004a, 276, 0x0600_06d3), (0x0700_004a, 289, 0x0600_06cf),
];

#[test]
fn pack_sps_are_marked_loadable_from_the_type_c_records() {
    let img = nf_formats::iso9660::IsoImage::open(&iso()).expect("open iso");
    let (entries, bin) = nf_formats::disc::files_bin_entries(&img).expect("FILES.BIN");
    for &lv in nf_view::dev::LEVELS {
        let Some(fe) = entries.iter().find(|e| e.name.eq_ignore_ascii_case(&format!("{lv:08x}.bin"))) else { continue };
        let data = img.read_bytes(bin.lba as u64 * 2048 + fe.offset as u64, fe.size as u64).expect("read");
        let Ok(level) = nf_formats::level::Level::parse(&data) else { continue };
        let Some(m) = level.main_map() else { continue };
        let mut scripts = nf_game::nis::Scripts::new(Default::default(), &level.maps[m].placements);
        scripts.mark_loadable(&level.loadable);
        let mut got: Vec<(usize, u32)> = scripts.players.iter()
            .filter(|p| p.loadable && p.state == 0).map(|p| (p.placement, p.scripts[0])).collect();
        got.sort();
        let want: Vec<(usize, u32)> = PACK_SPS.iter().filter(|r| r.0 == lv).map(|r| (r.1, r.2)).collect();
        assert_eq!(got, want, "{lv:08x}: the state-0 SPs whose slot-A script is a type-0xC record [D]");
    }
}

#[test]
fn the_4a_lobby_scene_waits_out_the_pack_fade_with_the_world_frozen() {
    let mut scene = nf_view::load(&iso(), "0700004a.bin", false).expect("load 0700004a");
    let sim = scene.sim.as_mut().unwrap();
    for _ in 0..30u32 { sim.step_bond(Input::default(), false, false, false); }
    let i = sim.drones.scripts.players.iter().position(|p| p.scripts[0] == 0x0600_06d3).expect("SP #276");
    assert!(sim.drones.scripts.players[i].loadable, "0x060006d3 is a type-0xC record [D 0700004a.bin]");
    assert_eq!(sim.drones.scripts.players[i].state, 0);
    // Plate #275's TouchOnce out (0x84) is SP #276's mask-1 channel [D]; raise it as the plate does.
    sim.drones.channels.set(0x84, 1, sim.drones.frame);
    // The push tick: the SP latches and returns — no start [M 0x1dbda8 case 0].
    sim.step_bond(Input::default(), false, false, false);
    let p = &sim.drones.scripts.players[i];
    assert!(p.pack_latch, "the first trigger latches SP+0x38");
    assert_eq!(p.state, 0, "the first trigger of a pack script does not start it [M 0x1dbda8 case 0's return]");
    let a0 = sim.drones.exit_fade_view().expect("the viewer-6 fade stands").alpha;
    assert_eq!(a0, nf_game::drone::PackHold::RATE, "one fade step in the push frame [M 0x1c9790 → 0x1bada0]");
    let frozen_at = sim.drones.frame;
    // The lift SP #42 (0x06000571, mode 1: playing since the load [D]) is the world clock here.
    let lift = sim.drones.scripts.players.iter().position(|p| p.scripts[0] == 0x0600_0571).expect("SP #42");
    let lift_clock = |sim: &nf_view::scene::Sim| sim.drones.scripts.players[lift].info[sim.drones.scripts.players[lift].cur].as_ref().map(|s| s.clock);
    let c0 = lift_clock(sim);
    assert!(c0.is_some());
    // 19 frozen frames: no Game_Run (scripts hold), the SP still waits; GameState+0x34 counts on
    // [M 0x1c98c8:39-46 — the bump precedes the state switch].
    for k in 0..19u32 {
        sim.step_bond(Input::default(), false, false, false);
        assert_eq!(lift_clock(sim), c0, "frame {k}: state 0xe skips Game_Run, no script advances [M 0x1c98c8 case 0xe]");
        assert_eq!(sim.drones.frame, frozen_at + k + 1, "frame {k}: the frame counter still runs");
        assert_eq!(sim.drones.scripts.players[i].state, 0, "frame {k}: the scene waits for the fade");
        let a = sim.drones.exit_fade_view().expect("the fade runs").alpha;
        assert!(a > a0, "frame {k}: the fade advances under the freeze");
    }
    assert_eq!(sim.drones.exit_fade_view().unwrap().alpha, 1.0, "the 20th step reaches black (1.0000001f, clamped)");
    // The frame after: the state pops, the game runs, the SP's second trigger loads and plays.
    sim.step_bond(Input::default(), false, false, false);
    assert_eq!(sim.drones.frame, frozen_at + 20, "the pop frame runs Game_Run");
    assert_ne!(lift_clock(sim), c0, "the scripts run again on the pop frame");
    assert!(sim.drones.pack_hold.is_none(), "the hold is gone");
    assert_eq!(sim.drones.scripts.players[i].state, 2, "the scene starts on the SP's next trigger [M 0x1dbda8 case 0]");
}
