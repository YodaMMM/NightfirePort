//! audit-restart: a level restarted after its state changed comes back the way a fresh load of it
//! does.
//!
//! The fail/death menu's REPLAY is `ResetMap_LevelToLoad(GameState+0xC, 1, 1)` +
//! `Player_RamLoad(Bond, 1)` [M P_ENDMISSION_Handler 0x216618:19-21]: the level is rebuilt by
//! `ResetMap_GameInit` 0x1d5080 (scripts, drones, doors, pickups, cameras, the sound list and its
//! `EventList` [M Sound_Init 0x1ddf88]) and the player gets the ENTRY checkpoint back (the channels,
//! hold, prev and times, the kit, the SSYS records, the tally [M 0x1957a8:9-20]). So after Bond
//! walks, fires, dies and replays, the reloaded level must match a fresh load fed the same entry
//! checkpoint: channels, health, kit, pickups, music, Bond, the mission and every drone.
//!
//! Known, not compared: the tally's `spawned` row (+0x18) and the 1/100 s timer (no score row reads
//! +0x18 [M PlrStat_GetScore 0x1984b0:62-77]); a warm arrival's first tick (the previous part's
//! objective completes on arrival, already complete on the replay, as in the game: the states ride
//! `.data` and `Mission_Init(level, 1)` keeps the previous parts [M 0x182270:68-129]).
//!
//! Opt-in via `NF_ISO`.

use nf_game::player::RamSave;

fn iso() -> Option<String> { std::env::var("NF_ISO").ok() }

fn load(iso: &str, level: &str, save: Option<&RamSave>) -> nf_view::scene::Scene {
    nf_view::load_front_end_gc(iso, level, false, save, false, 1, 0, false).expect("load")
}

fn tick(sim: &mut nf_view::scene::Sim, n: u32) {
    for _ in 0..n { sim.step_bond(Default::default(), false, false, false); }
}

fn snap(sim: &nf_view::scene::Sim) -> Vec<(String, String)> {
    let d = &sim.drones;
    let mut v = vec![
        ("channels".into(), format!("{:?}", d.channels.v)),
        ("health".into(), format!("{:?} {:?}", d.health.health, d.health.armour)),
        ("inventory".into(), format!("{:?}", d.inventory)),
        ("pickups".into(), format!("{:?}", d.pickups)),
        ("music".into(), format!("{:?}", d.music)),
        ("bond".into(), format!("{:?}", sim.bond)),
        ("weapon".into(), format!("{:?} {:?}", d.bond_weapon, sim.gun.switch_request)),
        ("mission".into(), format!("{} {:?}", d.mission.status(), d.mission.snapshot())),
        ("ssys".into(), format!("{:?}", d.ssys)),
        ("ndrones".into(), format!("{}", d.list.len())),
        ("rng".into(), format!("{:?}", d.rng)),
        ("frame".into(), format!("{}", d.frame)),
    ];
    for (i, dr) in d.list.iter().enumerate() { v.push((format!("drone{i}"), format!("{:?}", dr))); }
    v
}

fn diff(a: &[(String, String)], b: &[(String, String)]) -> Vec<String> {
    let mut out = Vec::new();
    for ((ka, va), (_, vb)) in a.iter().zip(b.iter()) {
        if va != vb {
            let n = va.len().min(vb.len());
            let p = (0..n).find(|&i| va.as_bytes()[i] != vb.as_bytes()[i]).unwrap_or(n);
            let s = p.saturating_sub(60);
            out.push(format!("{ka}: fresh ..{}.. | replay ..{}..", &va[s..(p + 60).min(va.len())], &vb[s..(p + 60).min(vb.len())]));
        }
    }
    if a.len() != b.len() { out.push(format!("{} vs {} entries", a.len(), b.len())); }
    out
}

/// `prev`: the part Bond arrives from (warm), or a cold load.
fn replay_matches_fresh(prev: Option<&str>, level: &str) {
    let Some(iso) = iso() else { eprintln!("NF_ISO not set, skipping"); return };
    let code = u32::from_str_radix(&level[..8], 16).unwrap();
    let arrive = prev.map(|p| {
        let mut s = load(&iso, p, None);
        let sim = s.sim.as_mut().unwrap();
        for _ in 0..120 { sim.step_bond(nf_game::player::Input { turn: 0.3, ..Default::default() }, true, false, false); }
        let (h, r) = (&mut sim.drones.health, &mut sim.drones.rng); h.pain_generic(r, 30.0, 1, code, 0);
        tick(sim, 30);
        nf_view::warm_exit_save(sim)
    });
    // The fresh load and its entry checkpoint (the viewer's post-load capture [M 0x1a7ef8:325]).
    let mut fresh = load(&iso, level, arrive.as_ref());
    let entry = nf_view::entry_checkpoint_save(fresh.sim.as_ref().unwrap());
    // The played run: walk and fire, die, the ✕ (or the red fade), the menu's REPLAY.
    let mut run = load(&iso, level, arrive.as_ref());
    let serve = {
        let sim = run.sim.as_mut().unwrap();
        for _ in 0..200 { sim.step_bond(nf_game::player::Input { forward: 1.0, ..Default::default() }, true, false, false); }
        let (h, r) = (&mut sim.drones.health, &mut sim.drones.rng); h.pain_generic(r, 500.0, 1, code, 0);
        tick(sim, 1);
        for _ in 0..2 { sim.step_bond(Default::default(), true, false, false); }
        tick(sim, 6);
        if !sim.drones.level_exit_restart { tick(sim, nf_game::death::RED_FADE_TICKS + 8); }
        assert!(sim.drones.level_exit_restart, "{level}: the death reached the menu's REPLAY");
        nf_view::fail_restart_save(Some(&entry), sim)
    };
    let mut replay = load(&iso, level, Some(&serve));
    let (a, b) = (fresh.sim.as_mut().unwrap(), replay.sim.as_mut().unwrap());
    let d = diff(&snap(a), &snap(b));
    assert!(d.is_empty(), "{level} at load: {d:#?}");
    tick(a, 60); tick(b, 60);
    for t in [60u32, 300] {
        if t == 300 { tick(a, 240); tick(b, 240); }
        let d = diff(&snap(a), &snap(b));
        assert!(d.is_empty(), "{level} tick {t}: {d:#?}");
    }
}

#[test] fn replay_matches_fresh_07000001() { replay_matches_fresh(None, "07000001.bin"); }
#[test] fn replay_matches_fresh_07000005() { replay_matches_fresh(None, "07000005.bin"); }
#[test] fn replay_matches_fresh_07000007() { replay_matches_fresh(None, "07000007.bin"); }
#[test] fn replay_matches_fresh_07000006_warm() { replay_matches_fresh(Some("07000005.bin"), "07000006.bin"); }
#[test] fn replay_matches_fresh_0700000b_warm() { replay_matches_fresh(Some("0700000a.bin"), "0700000b.bin"); }
