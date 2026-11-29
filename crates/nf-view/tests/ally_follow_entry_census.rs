//! Who enters the ally follow states 0x24..0x27 (`NDrone2_DSTATE_AllyFollowInit` 0x15f3c8,
//! `AllyFollow` 0x15f4e0, `AllyFollowWait` 0x15f6a0, `AllyFollowDone` 0x15f858)? Opt-in via NF_ISO.
//!
//! The game's only ways into a drone state that does not come from another state's own constant:
//! - the start state `+0x5A2` = `DroneTypeSettings[mode].start` (or the −1 arms of
//!   `GetDroneTypeAttackTypeFriend` 0x14cbd8 / `DoTypeSettingsOLD` 0x14d2e8), entered by
//!   `DSTATE_Global` 0x15b830 msg 1;
//! - the switch state `+0x5A4` = `DroneTypeSettings[alt mode].switch` (else the mode's), entered by
//!   `PreDroneControl` 0x148db0:62-86 when the switch channel fires;
//! - the coder event (`Script_EventHandler` 0x1d94c0 case 8 → `Drone_CoderCreate` 0x13a108 with
//!   state 4);
//! - `DSTATE_Global` msg 0x1D → state msg[6]. No code sends msg 0x1D: every `Drone_Message`,
//!   `SendMsgSelf`, `BroadcastMsg` and `SendMsg` call site has a fixed or computed type that is never
//!   0x1D [M the decompile + a jal/li scan of ACTION.ELF].
//! The table holds no 0x24..0x27 in either column [D 0x29aee8, 85 rows], and no `SetState` call
//! site loads 0x24 or 0x27 at all; 0x25/0x26 come only from the follow states themselves [M scan].
//! So no shipped drone can reach the follow chain. This census pins that on the disc: no placed
//! drone's start or switch state is one of them, on any level.

#[test]
fn no_drone_starts_or_switches_into_the_ally_follow_states() {
    let Some(iso) = std::env::var("NF_ISO").ok() else { eprintln!("NF_ISO not set — skipping"); return };
    let mut hits = Vec::new();
    let mut allies = 0;
    for &id in nf_view::dev::LEVELS {
        let name = format!("{id:08x}.bin");
        let Ok(scene) = nf_view::load_with_carry(&iso, &name, false, None) else { eprintln!("{name}: no load"); continue };
        let Some(sim) = scene.sim.as_ref() else { continue };
        let d = nf_game::drone::Data {
            tables: &sim.tables, props: &sim.props, scripts: &sim.scripts, weapons: &sim.weapons,
            world: &sim.world, level: sim.level, sequences: &sim.seqs, skins: &sim.skins,
            skeletons: &sim.skeletons, nav: &sim.nav, covers: &sim.covers, tuning: &sim.tuning,
            hitboxes: &sim.hitboxes, volumes: &sim.volumes, sfx: sim.sfx.as_ref(), models: &sim.models,
            surfaces: sim.surfaces.as_ref(), voices: sim.voices.as_deref(), difficulty: sim.drones.difficulty, ai_points: &sim.ai_points,
        };
        for (i, dr) in sim.drones.list.iter().enumerate() {
            let st = dr.start_state(&d);
            if dr.team == 2 || dr.mode == 0xc || dr.kind == 0xb {
                allies += 1;
                eprintln!("{id:08x} #{i}: ally skin {:#x} kind {:#x} voice {:#x} mode {:#x} alt_mode {:#x} start {:#x} switch {:#x} ch {} state {:#x}",
                    dr.skin, dr.kind, dr.voice_type, dr.mode, dr.alt_mode, st, dr.alt_state, dr.switch_channel, dr.state);
            }
            if std::env::var_os("NF_CENSUS_ALL").is_some() {
                eprintln!("ALL {id:08x} #{i} skin {:#x} voice {:#x} team {} mode {:#x} start {:#x} switch {:#x}", dr.skin, dr.voice_type, dr.team, dr.mode, st, dr.alt_state);
            }
            for s in [st, dr.alt_state, dr.state] {
                if (0x24..=0x27).contains(&s) { hits.push(format!("{id:08x} #{i} skin {:#x} state {s:#x}", dr.skin)); }
            }
        }
    }
    eprintln!("allies, escorts and ninjas listed: {allies}");
    assert!(allies > 0, "the census found no allies at all");
    assert!(hits.is_empty(), "drones that enter the follow states: {hits:?}");
}
