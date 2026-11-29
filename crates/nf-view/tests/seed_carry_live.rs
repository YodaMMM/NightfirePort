//! seed-carry: a retry continues the shared random stream instead of replaying it.
//!
//! Evidence (all [M] work/decomp/ACTION.ELF unless noted):
//! - `SEED_X`/`SEED_Y` (0x30d0a0/0x30d0a4) are `.data` words, initial 0x1f123bb5/0x159a55e5
//!   [D ACTION.ELF segment 0]. Their only writers are the `Rand_*` steps (0x1e36f0 `Rand_Random`,
//!   0x1e3738 `Rand_Rand`, 0x1e3780, 0x1e3810, 0x1e38b0, 0x1dfef0, 0x1e00d0; whole-decompile grep):
//!   no load, restart or hand-off reseeds them.
//! - [L] Every RAM capture on hand (ee_start_05/07000001/0700000a, ee_snapshot, ee_02_ladder,
//!   ee_02b) holds a state on that one stream: 0.52 M to 8.97 M steps from the initial pair (x and y
//!   at the same step count), so the stream ran on through the loads before each capture.
//! - Only a fresh ACTION.ELF exec starts it over: boot, and the return from a driving module
//!   (`psiLaunchDriving` 0x120af0 runs BASE.ELF, which execs ACTION.ELF [M SLUS 0xa000e0:228-238]).
//!
//! The port rebuilt the generator from one constant on every load, so every Restart replayed the
//! same guard and voice rolls. The app now carries the old sim's stream into the reload
//! (`stream_after` + `with_carried_stream`, the calls `start_async_load` makes). Direct loads keep
//! the constant, so the walk and replay tests are unchanged.
//!
//! Opt-in via `NF_ISO`.

fn iso() -> Option<String> { std::env::var("NF_ISO").ok() }

fn tick(sim: &mut nf_view::scene::Sim, n: u32) {
    for _ in 0..n { sim.step_bond(Default::default(), false, false, false); }
}

fn rng(scene: &nf_view::scene::Scene) -> (u32, u32, u64) {
    let r = &scene.sim.as_ref().unwrap().drones.rng;
    (r.x, r.y, r.draws)
}

/// The fail/death menu's Restart the way `start_async_load` serves it: the entry checkpoint, and
/// (seed-carry) the dying sim's stream carried into the reload.
fn restart(iso: &str, level: &str, from: &nf_view::scene::Scene, entry: &nf_game::player::RamSave) -> nf_view::scene::Scene {
    let save = nf_view::fail_restart_save(Some(entry), from.sim.as_ref().unwrap());
    let stream = nf_view::stream_after(from, None, false);
    nf_view::with_carried_stream(stream, || nf_view::load_with_carry(iso, level, false, Some(&save))).expect("restart")
}

#[test]
fn two_restarts_draw_different_rolls() {
    let Some(iso) = iso() else { eprintln!("NF_ISO unset: skipped"); return; };
    let level = "07000005.bin";
    // A direct load is the port's fresh start: deterministic, as before.
    let a = nf_view::load(&iso, level, false).expect("load");
    let b = nf_view::load(&iso, level, false).expect("load");
    assert_eq!(rng(&a), rng(&b), "two direct loads must build on the same stream");
    let mut first = a;
    let entry = nf_view::entry_checkpoint_save(first.sim.as_ref().unwrap());
    tick(first.sim.as_mut().unwrap(), 300);
    let played = rng(&first);
    let mut r1 = restart(&iso, level, &first, &entry);
    let s1 = rng(&r1);
    tick(r1.sim.as_mut().unwrap(), 300);
    let r2 = restart(&iso, level, &r1, &entry);
    let s2 = rng(&r2);
    eprintln!("direct {:x?} played {:x?} retry1 {:x?} retry2 {:x?}", rng(&b), played, s1, s2);
    // The game's stream runs on: each reload starts where the last run left it, so the two
    // retries (and the first run) build their guards from different numbers.
    assert_ne!((s1.0, s1.1), (rng(&b).0, rng(&b).1), "the first retry replayed the direct load's stream");
    assert_ne!((s1.0, s1.1), (s2.0, s2.1), "two retries replayed the same stream");
    // Continuation, not a new seed: the draw count keeps climbing across the reloads.
    assert!(s1.2 > played.2 && s2.2 > s1.2, "the reload did not continue the stream: {played:?} {s1:?} {s2:?}");
}

/// A load out of a driving module starts the stream over (ACTION.ELF is exec'd again), and a
/// scene with no sim hands the last carried stream on.
#[test]
fn stream_after_rules() {
    let Some(iso) = iso() else { eprintln!("NF_ISO unset: skipped"); return; };
    let a = nf_view::load(&iso, "07000005.bin", false).expect("load");
    assert!(nf_view::stream_after(&a, None, true).is_none(), "a drive's end must start the stream over");
    let r = nf_view::stream_after(&a, None, false).expect("carry");
    assert_eq!((r.x, r.y), (rng(&a).0, rng(&a).1));
}
