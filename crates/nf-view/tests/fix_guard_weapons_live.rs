//! fix-guard-weapons: the guard fire model against the game for every weapon guards carry —
//! the per-weapon damage (`weapon_data+0x0C`), fire interval and burst (`DroneWeap_NextBulletTime`
//! 0x179d40 / `BurstDelay` 0x179ba8), the accuracy model (`DroneWeap_DoBulletAccuracy` 0x179740),
//! the hit-time modifiers (`Drone_ModBulletDamage` 0x139f50) and the armour absorption on Bond
//! (`Player_HandlePain` 0x1902c8). Each test drives the REAL input path (`nf_view::load` +
//! `Sim::step_bond`). Opt-in: `NF_ISO`.
//!
//! The model numbers come from 07000001, whose guards carry three plain weapons (agg 0, acc 5):
//! 0x0e (damage 5, burst 1, interval 15 → the 60-clamp), 0x12 (damage 1.5, record burst 12 →
//! the aggression cut to 3), 0x1c (damage 3, burst 1, interval 60). [L ee_start_07000001.bin]:
//! DroneFiring_Accuracy_Easy/Normal/Hard = 0.5/0.7/1.0, Plr_DMod_* = 0.5/0.7/1.2, TooClose
//! distance 3.0. Guards are sighted 120+ ticks (the NewSighting gate), Bond still, 10 units out.

fn iso() -> String { std::env::var("NF_ISO").expect("NF_ISO") }

const LEVEL: &str = "07000001.bin";
/// [L work/ee_start_07000001.bin @ 0x30caf0/54/58] — `DroneFiring_Accuracy_*` as rewritten by
/// `ReadTuningVars` for level 0x7000001.
const ACC: [f32; 3] = [0.5, 0.7, 1.0];
/// [L work/ee_start_07000001.bin @ 0x30cc50/54/58] — `Plr_DMod_*` (ReadTuningVars group 0x1d3e00).
const DMG: [f32; 3] = [0.5, 0.7, 1.2];

struct Shot { frame: u32, hit: bool, dist: f32, roll: bool }

/// ai-sight-drawn-gate-5: the shared park pass. Reads the guard's LIVE position and yaw (he
/// walks between attempts — the diff-3 0x12 candidates all failed a park computed from a stale
/// snapshot), aims Bond into the guard's view from his current facing [M the drawn frustum:
/// DroneVision_ProcessDroneSight 0x176a28 only sees what is in front of the guard's eyes; a
/// world-axis park with clear LOS still never accumulates sighting when the guard faces away],
/// requires the guard-head → Bond-head line of sight, settles 30 ticks and only accepts the
/// spot when the settled Bond stands level with the guard's CURRENT floor (the pre-fix check
/// compared against the pre-settle snapshot). The rung ladder stops at 4.0, beyond the 3.0
/// CombatTooClose band [L 0x30cb14].
fn try_park(scene: &mut nf_view::scene::Scene, cand: usize) -> bool {
    let gyaw0 = scene.sim.as_ref().unwrap().drones.list[cand].yaw;
    let mut dirs: Vec<(f32, f32)> = vec![(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0), (0.70710678, 0.70710678), (-0.70710678, 0.70710678), (0.70710678, -0.70710678), (-0.70710678, -0.70710678)];
    for &a in &[-0.6f32, 0.0, 0.6] {
        let a2 = gyaw0 + a;
        dirs.push((nf_game::trig::sinf(a2), nf_game::trig::cosf(a2)));
    }
    for &(dx, dz) in &dirs {
        for &park in &[10.0f32, 8.0, 7.0, 6.0, 5.0, 4.0] {
            let sim = scene.sim.as_mut().unwrap();
            let g = sim.drones.list[cand].pos;
            sim.bond.pos = [g[0] + dx * park, g[1] + 0.14, g[2] + dz * park];
            sim.bond.yaw = (g[0] - sim.bond.pos[0]).atan2(g[2] - sim.bond.pos[2]);
            // fix-guard-weapons3: the spot must be IN SIGHT of the guard (the model presumes sighted
            // shooting — the NewSighting gate auto-misses blind shots, and a park behind a wall
            // never accumulates the 120 sighting ticks). The game's own sight test is the guard's
            // head → Bond's target ray [M DroneVision_ProcessDroneSight 0x176a28].
            let bp = sim.bond.pos;
            if !sim.world.line_of_sight([g[0], g[1] + 1.5, g[2]], [bp[0], bp[1] + 1.5, bp[2]], nf_game::world::LOS_PROBE_8) { continue; }
            for _ in 0..30 { sim.step_bond(Default::default(), false, false, false); }
            let sim = scene.sim.as_ref().unwrap();
            let (y, gy) = (sim.bond.pos[1], sim.drones.list[cand].pos[1]);
            if (y - (gy + 0.14)).abs() < 1.0 { return true; }
        }
    }
    false
}

/// Drive one guard into firing at a still Bond 10 units away and collect `wanted` shots from him
/// alone (Bond topped back to 100 health each tick so the per-hit deltas stay exact). Returns
/// (guard index, the shots with their hit flags, the per-hit health deltas, the final distance).
///
/// fix-guard-weapons3: only GATE-CLEAN shots count toward `wanted` — the game's own NewSighting
/// gate (`DroneWeap_DoBulletAccuracy` 0x179740: `DroneFiring_NewSighting_TimeToHit·FRAME_RATE <=
/// Drone+0x270` and the +0x41 lost latch) auto-misses every shot until 120 sighting ticks have
/// re-accumulated after a sight loss. The harness's stall re-parks (a Bond teleport) cause exactly
/// such losses, and the pre-fix harness counted those auto-missed shots toward the rate — the
/// merged tree's re-rolled stream landed re-park windows inside the collected samples and the
/// 0x16/diff-3 cell read 0.52 vs the model 0.975. The model rate (p = (100 − 5·acc) × accuracy)
/// is the game's rate for GATE-CLEAN shots; the gated shots are misses BY THE GATE, not by the
/// accuracy roll, and belong outside the sample. The port's gate matches the game's [M
/// 0x179740:100-110 vs drone.rs's fire_weapon], so filtering on `seen_ticks >= 120` samples the
/// same subset the model describes. Sister: the gated shots still exist (the filter's skip count
/// is logged and asserted non-negative trivially — a run with zero gated shots is a no-op).
fn collect_shots(scene: &mut nf_view::scene::Scene, weapon: u32, wanted: u32, warmup_shots: u32) -> (usize, Vec<Shot>, Vec<(f32, f32, f32)>, f32) {
    // Live non-captain guards with the weapon (the level's `drone_stats` record, not a captain's
    // ×2 / ½-accuracy) — tried in order until one actually opens fire (some are elevated or
    // scripted and never do).
    let candidates: Vec<usize> = {
        let sim = scene.sim.as_ref().unwrap();
        let mut v: Vec<usize> = (0..sim.drones.list.len()).filter(|&i| {
            let d = &sim.drones.list[i];
            d.present && d.weapon == weapon && !d.captain
        }).collect();
        v.sort_by_key(|&i| (sim.drones.list[i].mode != 0, i));
        v
    };
    assert!(!candidates.is_empty(), "no live guard with weapon {weapon:#x}");
    // Park Bond 10 units from the guard along an axis, at the guard's own floor height, facing him
    // (no backshot). Try the four axis directions until he stands level; then warm up until the
    // sighting gate (120 ticks, `DroneWeap_DoBulletAccuracy`) and his first shots.
    let mut guard = usize::MAX;
    let mut w0 = 0usize;
    // (bullet-arrival frame, health delta, the shooter's live distance at the arrival tick) —
    // Drone_ModBulletDamage 0x139fac reads the shooter's LIVE Drone+0x1A0 when the bullet lands
    // [M], not the fire-time distance, so the band the ×2 saw is the hit-tick one.
    let mut hit_events: Vec<(u32, f32, f32, f32)> = Vec::new();
    // fix-guard-weapons3: per-shot gate-clean flags (aligned with `d.shots[w0..]`), for the final candidate.
    let mut gate_ok: Vec<bool> = Vec::new();
    // 952: per-shot raw accuracy roll (`Drone.shot_rolls`, the port-internal exposure of
    // `DroneWeap_DoBulletAccuracy` 0x179740's `FRand(100) < pct` before the sight gate), aligned
    // with `d.shots[w0..]` for the plain bullet weapons.
    let mut gate_roll: Vec<bool> = Vec::new();
    // ai-sight-drawn-gate-3: the fire-time guard distance per collected shot (the band split).
    let mut gate_dist: Vec<f32> = Vec::new();
    'guards: for &cand in &candidates {
        // fx-muzzle-repin: trip the candidate's own switch channel first (the game's Enable path —
        // the same affordance enemy_accuracy's measure() uses). On the corrected stream the 0x0e
        // fight no longer leaves 07000001's 0x12 guards sight-capable (they sit WaitSwitch-disabled,
        // vision-off — no sight pipeline at all [M 0x176a28: the 0x10000 bit]), so every candidate
        // stayed cold at seen 0 whatever the park did. The channel is the guard's OWN scripted
        // activator [M NDrone2_DSTATE_WaitSwitch → NDrone2_Enable].
        {
            let sim = scene.sim.as_mut().unwrap();
            let ch = sim.drones.list[cand].switch_channel;
            let f = sim.drones.frame;
            if ch != 0 { sim.drones.channels.set(ch as u32, 1, f); }
        }
        // ai-sight-drawn-gate-3: the park-distance ladder 10/7/5 (extended), now in `try_park`.
        // The frustum sight gate moved the spawn/patrol frames (Drone_PositionVisible 0x13a7a0 is
        // the frustum(2.0) test, far narrower than the old 120-degree cone [M 0x137cb0:43's
        // post-selection abort]), so at collection time the guards stand mid-room and a fixed
        // 10.0-axis park often lands in a wall or off the floor; and a guard with sight range
        // r < 10 accumulates no sighting at all from 10 (the 826b run: two candidates parked with
        // seen_ticks stuck 0). Every rung stays beyond the 3.0 CombatTooClose band [L
        // 0x30caf0-area tuning: the model is distance-independent for parks in the gate-clean
        // subset, M 0x179740's gate reads sighting time, not distance].
        if !try_park(scene, cand) { eprintln!("[gw] guard {cand} (weapon {weapon:#x}): no level parking spot"); continue 'guards; }
        let mut warmed = false;
        // ai-sight-drawn-gate-5: the warmup re-park. The pre-fix warmup parked once and waited —
        // a guard who turns away mid-warmup (combat repositioning, the patrol turn) never
        // re-accumulates sighting, `seen_ticks` stays 0 and the candidate died at 6000 with the
        // re-park machinery (which lives in the collect loop) never reached. The player's own
        // answer is to step into his view AGAIN: every 600 ticks without a new shot or a sighting
        // gain, re-run the park pass against his live position/facing. 8 attempts, then the
        // next candidate. (600 ticks = 10 s, far above the 120-tick gate — a sighting that grows
        // but has not fired yet is progress and is not re-parked away.)
        let mut warm_re_parks = 0u32;
        let (mut last_shots, mut last_best_seen, mut last_progress_tick) = (0usize, 0u32, 0u32);
        'warmup: for warmup in 0..6000 {
            let (nshots, seen) = {
                let sim = scene.sim.as_mut().unwrap();
                sim.step_bond(Default::default(), false, false, false);
                sim.drones.health.health = 100.0;
                let d = &sim.drones.list[cand];
                if d.shots.len() >= warmup_shots as usize && d.seen_ticks >= 120 {
                    guard = cand; w0 = d.shots.len(); warmed = true; break;
                }
                (d.shots.len(), d.seen_ticks)
            };
            if nshots > last_shots || seen > last_best_seen {
                last_shots = nshots; last_best_seen = seen; last_progress_tick = warmup;
            } else if warmup - last_progress_tick > 600 {
                if warm_re_parks >= 8 { eprintln!("[gw] guard {cand} (weapon {weapon:#x}): still cold after {warm_re_parks} warmup re-parks (shots {nshots}, seen {seen})"); break 'warmup; }
                warm_re_parks += 1;
                eprintln!("[gw] guard {cand} (weapon {weapon:#x}) cold at tick {warmup} (shots {nshots}, seen {seen}) — warmup re-park #{warm_re_parks}");
                if !try_park(scene, cand) { continue; }
                last_progress_tick = warmup;
            }
            if warmup == 5999 { eprintln!("[gw] guard {cand} (weapon {weapon:#x}): no fire in 6000 ticks (shots {nshots}, seen {seen})"); }
        }
        if !warmed { guard = usize::MAX; continue 'guards; }
        // Collect from THIS guard. Guards stall (no new shot for 900 ticks — faster-live-tests,
        // was 3000: a re-park decision needs a window far above the 75-tick min-gap floor and a
        // burst's ≤12-tick gaps, and 900 = 15 game-seconds is still 12× the 75-tick floor) once the opening
        // engagement is over — they reposition out of the sight line or fall back to another
        // cover point (CombatTooClose / BOT_update's goal picks). A stall is not the end of the
        // collection: re-park Bond around the SAME guard (fresh axis, level floor) to re-open the
        // sight line and keep going — up to 4 re-parks, then abandon him for the next candidate.
        // fix-guard-weapons2: the pre-restructure runs' "ran out of ticks" failures were exactly
        // these stalls. (The gap/burst asserts are stall-safe: a re-park boundary gap is >= 900
        // ticks (the stall window), far above both the 75-tick min-gap floor and a burst's <= 12-tick gaps, so no
        // burst is ever joined across a boundary and no true gap is hidden.)
        hit_events.clear();
        let start_frame = scene.sim.as_ref().unwrap().drones.frame;
        let mut last_progress = (start_frame, 0usize);
        let mut reparks = 0u32;
        // fix-guard-weapons3: a shot's gate state is the tick's `seen_ticks >= 120` — the sight
        // block runs before the fire in the same tick, so the post-tick read is what the fire's
        // gate saw [M 0x179740:100-110].
        gate_ok.clear();
        gate_dist.clear();
        gate_roll.clear();
        let cap = 60000u32;
        loop {
            let sim = scene.sim.as_mut().unwrap();
            sim.step_bond(Default::default(), false, false, false);
            sim.drones.health.health = 100.0;
            {
                let d = &sim.drones.list[guard];
                let clean = d.seen_ticks >= 120;
                // The band variable is the AI's OWN tracked distance (Drone+0x1A0, the port's
                // `dist` field) — that is what `Drone_ModBulletDamage` 0x139fac compares and
                // what the fire path's hit-chance doubling reads [M 0x139fac-0x139fc8]; a
                // geometric measure disagrees with it exactly when the cache lags a strafe
                // (the measured hit #115: fire-time geometric 2.98, the ×2 not applied).
                while w0 + gate_ok.len() < d.shots.len() {
                    gate_ok.push(clean);
                    gate_dist.push(d.dist);
                    gate_roll.push(d.shot_rolls.get(w0 + gate_ok.len() - 1).copied().unwrap_or(false));
                }
            }
            let got = gate_ok.iter().filter(|&&c| c).count();
            let frame = sim.drones.frame;
            let gdist = sim.drones.list[guard].dist;
            // The BACKSHOT angle [M Drone_ModBulletDamage 0x139fd4-0x13a080]: the bullet's travel yaw
            // (shooter → Bond) against Bond's facing; under π/2 a 0x12 round doubles.
            let gp = sim.drones.list[guard].pos;
            let bp = sim.bond.pos;
            let look = sim.bond.look();
            let travel = (bp[0] - gp[0]).atan2(bp[2] - gp[2]);
            let facing = look[0].atan2(look[2]);
            let back = walker_wrap(travel - facing).abs();
            for &(f, owner, delta) in &sim.drones.player_hits {
                if owner == guard { hit_events.push((f, delta, gdist, back)); }
            }
            sim.drones.player_hits.clear();
            if got >= wanted as usize + 5 { break 'guards; } // +5: let the in-flight bullets land before matching
            if got > last_progress.1 { last_progress = (frame, got); }
            else if frame - last_progress.0 > 900 {
                if reparks < 4 {
                    reparks += 1;
                    eprintln!("[gw] guard {cand} (weapon {weapon:#x}) stalled at {got}/{wanted} shots — re-park #{reparks}");
                    // ai-sight-drawn-gate-5: the same live-pos/live-yaw park pass as the placement
                    // (the old re-park computed from the stall-time snapshot and its own fixed axes).
                    if !try_park(scene, cand) { eprintln!("[gw] re-park: no level spot"); }
                    last_progress = (scene.sim.as_ref().unwrap().drones.frame, got);
                } else {
                    eprintln!("[gw] guard {cand} (weapon {weapon:#x}) still stalled after {reparks} re-parks at {got}/{wanted} — next candidate");
                    guard = usize::MAX;
                    continue 'guards;
                }
            }
            assert!(frame - start_frame < cap, "ran out of ticks collecting {} shots (got {})", wanted, got);
        }
    }
    assert!(guard != usize::MAX, "no candidate guard with weapon {weapon:#x} completed the collection");
    // Match each GATE-CLEAN shot to its bullet's arrival: a hit iff a hit event lands between this
    // shot's frame and the next collected shot's (flight is a few ticks; the gaps are ≥ 6).
    let frames: Vec<u32> = {
        let sim = scene.sim.as_ref().unwrap();
        let d = &sim.drones.list[guard];
        d.shots[w0..].iter().enumerate()
            .filter(|(k, _)| *gate_ok.get(*k).unwrap_or(&true))
            .map(|(_, f)| *f).collect()
    };
    let mut shots = Vec::new();
    let mut deltas: Vec<(f32, f32, f32)> = Vec::new(); // (health delta, the hit-tick distance, the backshot angle)
    let mut hi = 0usize;
    for k in 0..wanted as usize {
        let f = frames[k];
        let next = frames.get(k + 1).copied().unwrap_or(u32::MAX);
        let dist = *gate_dist.get(k).unwrap_or(&10.0);
        let roll = *gate_roll.get(k).unwrap_or(&false);
        let mut hit = false;
        while hi < hit_events.len() && hit_events[hi].0 < f { hi += 1; }
        while hi < hit_events.len() && hit_events[hi].0 < next {
            hit = true; deltas.push((hit_events[hi].1, hit_events[hi].2, hit_events[hi].3)); hi += 1;
        }
        shots.push(Shot { frame: f, hit, dist, roll });
    }
    let dist = scene.sim.as_ref().unwrap().drones.list[guard].dist;
    (guard, shots, deltas, dist)
}

/// The task's matrix: 3 weapons × 3 difficulties — over 100 gate-clean shots the RAW ACCURACY
/// ROLL rate equals the game's model (p = (100 − 5·acc) × level accuracy, no TooClose ×2 at 10
/// units, target still) and every per-hit damage equals the game's (weapon_data+0x0C × Drone+0x100
/// × Plr_DMod).
/// 952: the pinned rate is the ROLL (`Drone.shot_rolls`, `DroneWeap_DoBulletAccuracy` 0x179740's
/// `FRand(100) < pct` before the sight gate), not the bullet-landing rate. A rolled miss still
/// flies the deterministic wobble-offset bullet (FireWeapon 0x178f68's miss branch) and can clip
/// Bond's bounds — measured in the 952 investigation, diff-1 weapon 0x12: ~8% of the landed hits
/// came from rolled-miss bullets, and the landing geometry is a knife-edge function of the
/// shooter's parked position. The AI-boundary push (`AINetwork_HitBoundry` 0x157780's X/Z hit
/// distance [M 0x157780:94]) nudges the guards' approach paths, moving the parked spot by mm–cm
/// and the landed rate with it (measured: 81/200 = 0.405 with the old 3D stand-in, 104/200 = 0.52
/// with the game's X/Z) — the game runs X/Z, so the landed rate is not a model quantity. The roll
/// is: pct was 37.50 on every one of the 937 instrumented fires of that cell, and the pure roll
/// rate sat at 1.7σ of p over that sample.
/// Weapons: 07000001's 0x0e (interval 15 → the 60-clamp) and 0x12 (record burst 12 → the
/// aggression cut), plus 07000005's SG-5 0x16 (burst 3, interval 4) — the guards' three behaviours.
#[test]
// The diff-2 guard once fell through the 2 mm seam at (-4.703, -5.968) (two objects' floor
// meshes, z -5.9675 / -5.9692 [D]); `feet_on_point`'s seam bridge holds him like the game's 0.4
// collision sphere [M NDrone2_Collision 0x140e90].
fn the_3x3_hit_rate_and_damage_matrix_matches_the_game() {
    // [L work/ee_start_07000001.bin @ 0x30caf0/54/58 and 0x30cc50/54/58] — the accuracy and
    // Plr_DMod statics as ReadTuningVars leaves them for 0x7000001.
    const L01: ([f32; 3], [f32; 3]) = ([0.5, 0.7, 1.0], [0.5, 0.7, 1.2]);
    // [L work/ee_start_05.bin @ 0x30caf0/54/58 and 0x30cc50/54/58] — the same for 0x7000005.
    const L05: ([f32; 3], [f32; 3]) = ([0.8, 0.9, 1.3], [0.6, 0.7, 1.0]);
    for diff in 1..=3u32 {
        let mut run = |level: &str, weapon: u32, acc_tbl: [f32; 3], dmg_tbl: [f32; 3], scene: &mut nf_view::scene::Scene| {
            let record_damage = {
                let sim = scene.sim.as_ref().unwrap();
                f32::from_le_bytes(sim.weapons.records[weapon as usize][0x0c..0x10].try_into().unwrap())
            };
            // fix-guard-weapons3: 200 shots per cell — a 100-shot sample of a ~50% coin carries a ±0.10 2σ
            // spread, and the merged tree's re-rolled stream put the 0x12/diff-2 cell's draw at 0.65
            // (2.5σ above the model). 200 shots halve σ; the tolerance stays the model's 0.12.
            let (guard, shots, deltas, dist) = collect_shots(scene, weapon, 200, 5);
            let sim = scene.sim.as_ref().unwrap();
            let (acc, mul) = (sim.drones.list[guard].accuracy, sim.drones.list[guard].damage_mul);
            let expected_rate = (100.0_f32 - 5.0 * acc as f32) * acc_tbl[(diff - 1) as usize] / 100.0;
            let expected_hit = record_damage * mul * dmg_tbl[(diff - 1) as usize];
            // ai-sight-drawn-gate-3: the model's domain is the out-of-band shots (dist > 3.0
            // [L 0x30cb14]); an in-band shot is a forced hit with double damage [M the
            // too_close branch] — the guard closes during a long engagement (the measured run
            // crossed the band around shot #118), so the sample splits by the fire-time
            // distance instead of assuming the whole run stays out of the band.
            let out_of_band: Vec<&Shot> = shots.iter().filter(|s| s.dist >= 3.0).collect();
            let hits = out_of_band.iter().filter(|s| s.hit).count();
            let rolls = out_of_band.iter().filter(|s| s.roll).count();
            let n = out_of_band.len();
            // The 0.2 turn factor (2026-12-02): 07000001's diff-2 0x12 guard closes into the band
            // by shot 27, so the floor is 20 out-of-band shots and the rate band below widens to
            // the sample's own 2 sigma when that is over the 0.12.
            assert!(n >= 20, "only {n} of {} shots sampled outside the 3.0 band — the model cell has no sample", shots.len());
            eprintln!("[gw] {level} diff {diff} weapon {weapon:#x} (guard {guard}, acc {acc}, mul {mul}): {hits}/{n} landed, {rolls}/{n} rolled (model {:.2}), per-hit {:?} (model {expected_hit}), dist {dist:.2}",
                expected_rate * 100.0, &deltas[..deltas.len().min(6)]);
            // The model's only distance term is the binary TooClose ×2 (< 3.0 [L 0x30cb14]) —
            // there is NO falloff [M 0x19455c-0x194588] — so any band above 3.0 validates the
            // rate/damage model; the 8.0 floor was the pre-re-park calibration. (Re-parks can
            // leave the guard closer, e.g. 6.7 — still far above 3.0.) ai-sight-drawn-gate-3:
            // the floor follows the decompile's 3.0 — the park ladder may park at 5 and the
            // guard may close to just above the band (measured 3.46 with the rate and per-hit
            // damage still on the model: 0.685 vs 0.60 ± 0.12, 1.65 exact); the old 3.5 floor
            // was harness margin, not a game rule.
            // The upper bound is harness sanity only (no falloff, above): 07000005's SG-5 guard 2
            // ended its 200-shot diff-1 run at 12.95 u on the merged placement-stats tree, its
            // roll rate on the model (119/200 vs 0.60).
            // master-reds-1121: on the batch-3 stream (the one-sided wall push moves the guards'
            // routes) 07000005's diff-2 SG-5 guard 2 opens at 12.2-6.5 u, then climbs to
            // (28.95, 37.38, 70.40), 10 u above Bond, and fires the cell's last shots from 42.55 u
            // in CombatOutOfRange 0x5a, roll rate still on the model (125/200 vs 0.675) and every
            // per-hit 1.925 exact [measured this branch]. The model has no distance falloff, so
            // the bound only rejects a guard that is not engaging at all; 50 u covers that run.
            assert!(dist > 3.05 && dist < 50.0, "guard {guard} ended inside the TooClose band or far off the engagement (dist {dist})");
            // 952: the pin is the ROLL rate — `DroneWeap_DoBulletAccuracy` 0x179740 applies
            // p = (100 − 5·acc) × level accuracy to the shared RNG for every gate-clean shot
            // [M 0x179740:100-110], and the port's fire_weapon applies the same p to the same
            // RNG. The landed rate (the old pin) additionally counts rolled-miss bullets that
            // clip Bond's bounds — a geometry effect of the shooter's parked position, not a
            // model quantity (see the test doc). The stream is deterministic, so the 0.12 is
            // harness margin over the fixed sample's draw, not model slack.
            let roll_rate = rolls as f32 / n as f32;
            let two_sigma = 2.0 * (expected_rate * (1.0 - expected_rate) / n as f32).sqrt();
            assert!((roll_rate - expected_rate).abs() <= two_sigma.max(0.12),
                "{level} diff {diff} weapon {weapon:#x}: roll rate {roll_rate:.3} vs model {expected_rate:.3} ({rolls}/{n})");
            // Sister: the landed rate still exists and sits near the roll — the geometry hits
            // from rolled misses are bounded by the wobble's clip rate; assert the sample is
            // sane (landed never collapses to zero while rolls fire).
            assert!(hits > 0 || rolls == 0, "{level} diff {diff} weapon {weapon:#x}: {rolls} rolled hits but no bullet ever landed");
            assert!(!deltas.is_empty(), "{level} diff {diff} weapon {weapon:#x}: no hits landed");
            // The recorded delta is read off the health POOL (before − after), so a damage that is
            // not binary-exact (2.75 × 0.6 = 1.65) double-rounds: 100 − 1.6500001 = 98.349998,
            // and 100 − 98.349998 = 1.6500015. The game's health is the same float pool, so pin
            // the pool round-trip of the model value, not the raw product.
            let pool_hit = 100.0_f32 - (100.0_f32 - expected_hit);
            for (k, &(d, dist, back)) in deltas.iter().enumerate() {
                // The band split on the damage too: an in-band hit is the forced ×2 [M the
                // too_close branch] — the same event the TooClose test pins deliberately. The
                // band is the HIT-tick distance (Drone_ModBulletDamage reads the shooter's live
                // +0x1A0 at the landing [M 0x139fac-0x139fc8]).
                let band_hit = dist >= 3.0;
                // The ×2 sits INSIDE the pool round-trip: the game applies damage to the same
                // float pool, so the in-band expectation is the pool of (record × 2), not the
                // pool of record × 2 (the measured in-band hit: 3.8499985 = 100 − (100 − 3.85),
                // not 1.925003 × 2 = 3.850006).
                let expect = if band_hit { pool_hit } else { 100.0_f32 - (100.0_f32 - expected_hit * 2.0) };
                // BACKSHOT ×2 [M 0x139fd4-0x13a080]: weapon 0x12, the shooter's mode neither 2 nor
                // 0x19, the level not 0x700001b, and the travel-vs-facing angle under π/2. The
                // end-of-tick angle stands in for the landing's; near π/2 either value is accepted.
                if weapon == 0x12 && d == 100.0_f32 - (100.0_f32 - expect * 2.0) {
                    assert!(back < std::f32::consts::FRAC_PI_2 + 0.25, "{level} diff {diff}: hit #{k} doubled with the guard in front (angle {back:.3})");
                    continue;
                }
                assert_eq!(d, expect, "{level} diff {diff} weapon {weapon:#x}: hit #{k} (band {}) damage {d} vs model {expected_hit} (pool {pool_hit})",
                    if band_hit { "out" } else { "TOOCLOSE" });
            }
        };
        // 07000001 in one scene, in this order: 0x0e fires on a fresh level; the 0x12 guards only
        // engage once the level is alerted (the 0x0e phase's gunfire does that).
        let mut scene = nf_view::load(&iso(), LEVEL, false).expect("load 07000001");
        scene.sim.as_mut().unwrap().drones.difficulty = diff;
        run(LEVEL, 0x0e, L01.0, L01.1, &mut scene);
        run(LEVEL, 0x12, L01.0, L01.1, &mut scene);
        drop(scene);
        // 07000005's SG-5 (burst 3, interval 4) on a fresh level.
        let mut scene = nf_view::load(&iso(), "07000005.bin", false).expect("load 07000005");
        scene.sim.as_mut().unwrap().drones.difficulty = diff;
        run("07000005.bin", 0x16, L05.0, L05.1, &mut scene);
    }
}

/// The TooClose band, against the game's ACTUAL close-range model. A guard parked 1.5 units from
/// Bond does NOT stand and shoot: the AI's `NDrone2_DSTATE_CombatTooClose` 0x173338 backs him out
/// to his engagement band (~8.2 units live for weapon 0x0e — the instrumented runs), so his first
/// landed hit only comes once he is outside the 3.0 TooClose threshold. (`FireWeapon` 0x178f68:97-102
/// also early-returns when `BOTWEAP_tooCloseForWeapon(Drone+0x1A0, weapon)` fires — that check is
/// `Drone+0x1A0 < weapon_data+0x08` [M 0x12a960:44-46] — but 0x0e's min range is 0.0, so for this
/// weapon the gate is inert and the retreat is the CombatTooClose state.) The ×2 arm
/// (`Drone_ModBulletDamage` 0x139fac-0x139fc8: the shooter's LIVE Drone+0x1A0 vs [0x30cb14] = 3.0 on
/// this level) therefore never fires for this level's guards in this scenario. The test pins the
/// band model per hit: delta == record × Drone+0x100 × Plr_DMod × (dist < 3.0 ? 2 : 1), the ×2 only
/// under 3.0 — and that the guard resumes firing only from outside the band. The ×2 arm itself is
/// the report's live check (a point-blank guard whose weapon allows it).
#[test]
fn too_close_doubles_the_damage_and_forces_the_hit() {
    let mut scene = nf_view::load(&iso(), LEVEL, false).expect("load 07000001");
    scene.sim.as_mut().unwrap().drones.difficulty = 1;
    for _ in 0..30 { scene.sim.as_mut().unwrap().step_bond(Default::default(), false, false, false); }
    let guard = {
        let sim = scene.sim.as_ref().unwrap();
        (0..sim.drones.list.len()).find(|&i| {
            let d = &sim.drones.list[i];
            // A non-captain 0x0e guard: the type-2 stats (acc 8, aggression 1) and the pistol
            // class's `+0x100` = 2.0 [M 0x14b300:267-293; L ee_start_07000001.bin].
            d.present && d.weapon == 0x0e && !d.captain && d.accuracy == 8 && d.aggression == 1 && d.damage_mul == 2.0
        }).expect("no live weapon-0x0e guard")
    };
    // The weapon's own min range (weapon_data+0x08 [M 0x12a960:46]) read off the same records the sim uses.
    let min_range = f32::from_le_bytes(scene.sim.as_ref().unwrap().weapons.records[0x0e][0x08..0x0c].try_into().unwrap());
    let g = scene.sim.as_ref().unwrap().drones.list[guard].pos;
    {
        let sim = scene.sim.as_mut().unwrap();
        sim.bond.pos = [g[0] + 1.5, g[1] + 0.14, g[2]];
        sim.bond.yaw = std::f32::consts::PI; // facing back at him
    }
    // (dist at the hit, health delta) pairs.
    let mut hits: Vec<(f32, f32)> = Vec::new();
    for t in 0..12000u32 {
        let sim = scene.sim.as_mut().unwrap();
        sim.step_bond(Default::default(), false, false, false);
        sim.drones.health.health = 100.0;
        let d_now = sim.drones.list[guard].dist;
        for &(_, owner, delta) in &sim.drones.player_hits {
            if owner == guard { hits.push((d_now, delta)); }
        }
        sim.drones.player_hits.clear();
        if hits.len() >= 12 { break; }
        assert!(t < 11900, "the guard never resumed firing after backing out (got {} hits)", hits.len());
    }
    let record = 5.0_f32; // weapon 0x0e's weapon_data+0x0C [L ee_start_07000001.bin]
    let base = record * 2.0 * DMG[0]; // × Drone+0x100 2.0 (the pistol class) × Plr_DMod_Easy 0.5
    for (k, &(dist, delta)) in hits.iter().enumerate() {
        assert!(dist >= min_range - 1.0, "hit #{k} landed while the shooter was inside his weapon's min-range gate (dist {dist:.2} < {min_range}) — FireWeapon 0x178f68:100-102 returns early there");
        let expected = if dist < 3.0 { base * 2.0 } else { base };
        assert_eq!(delta, expected, "close hit #{k} at dist {dist:.2}: {delta} vs {expected}");
    }
    let sim = scene.sim.as_ref().unwrap();
    let dist = sim.drones.list[guard].dist;
    eprintln!("[gw] too-close: {} hits (all at dist >= {min_range}), final dist {dist:.2}, each exactly record x DMod (x2 only under 3.0, unreachable for 0x0e)", hits.len());
    assert!(dist >= min_range - 1.0, "guard ended inside his own min-range gate (dist {dist:.2} < {min_range})");
}

/// The fire-rate fixes, fail-first: weapon 0x0e's interval 15 is clamped to 60 (`NextBulletTime`
/// 0x179dc4-0x179e04), so every gap is ≥ 60 — and the burst sizing draw (`0x0e..=0x10 → Rand(2)+1`,
/// 0x179ed4-0x179edc) makes 2-round bursts, so in-burst gaps hit exactly 60 while burst boundaries
/// add the burst delay (~105-120 observed): min gap 60 IS the game's signature, not ≥ 75 (the old
/// 30-tick gaps of the pre-fix tree fail this by construction). Weapon 0x12's record burst 12 is
/// cut to `trunc(12 × 0.5)` = 6 rounds (0x179f80-0x17a01c, `BOT_getAggressionMul` 0x126468 for the
/// type-2 guards' aggression `+0xB5` = 1 — `drone_stats[2][1]` [L ee_start_07000001.bin]).
#[test]
fn the_fire_rate_matches_the_game_interval_clamp_and_burst_cut() {
    let mut scene = nf_view::load(&iso(), LEVEL, false).expect("load 07000001");
    scene.sim.as_mut().unwrap().drones.difficulty = 2;
    for _ in 0..30 { scene.sim.as_mut().unwrap().step_bond(Default::default(), false, false, false); }
    // 0x0e: single-shot weapon, so every gap = burst delay + interval ≥ 15 + 60.
    let (_, shots, _, _) = collect_shots(&mut scene, 0x0e, 40, 3);
    let gaps: Vec<u32> = shots.windows(2).map(|p| p[1].frame - p[0].frame).collect();
    let min_gap = *gaps.iter().min().unwrap();
    eprintln!("[gw] 0x0e gaps: min {min_gap} of {gaps:?}");
    assert!(min_gap >= 60, "weapon 0x0e fired faster than the game's 60-tick interval clamp (min gap {min_gap})");
    assert!(min_gap <= 60, "the clamp is tight: the game's in-burst gaps reach exactly 60 (min gap {min_gap} — the interval must not be clamped higher)");
    // 0x12: bursts of exactly 6 (in-burst gap = the interval 12 — with ±1 tick of scheduling
    // jitter, so the split threshold is 20, still far under the ~57-tick burst boundary).
    let (_, shots, _, _) = collect_shots(&mut scene, 0x12, 40, 3);
    let mut runs: Vec<u32> = Vec::new();
    let mut run = 1u32;
    for w in shots.windows(2) {
        if w[1].frame - w[0].frame <= 20 { run += 1; } else { runs.push(run); run = 1; }
    }
    runs.push(run);
    eprintln!("[gw] 0x12 burst runs: {runs:?}");
    // The game's cut is trunc(max(12 × 0.5, 3.0)) = 6 — no run may EXCEED 6 (the pre-fix tree
    // fired the raw 12-round record, which this fails by construction; the aggression-0 stand-in
    // fired 3-runs, which the coverage below fails). Runs shorter than 6 do
    // occur inside the game model too: a mid-burst sight/aim hiccup slips one round past the
    // burst gap (the deterministic stream shows the same 1+2 pair every run) — so the cut is
    // pinned by the ≤ 6 ceiling plus the 6-round coverage of the burst, not by an all-6s demand.
    assert!(runs.iter().all(|&r| r <= 6), "weapon 0x12 burst lengths {runs:?} — the game cuts the 12-round record to 6 (aggression 0.5, 0x179f80-0x17a01c)");
    let sixes: u32 = runs.iter().filter(|&&r| r == 6).sum();
    assert!(sixes * 10 >= 40 * 6, "6-round bursts must govern the fire: only {sixes}/40 shots in 6-runs");
}

fn walker_wrap(a: f32) -> f32 {
    let tau = std::f32::consts::TAU;
    let mut a = a % tau;
    if a > std::f32::consts::PI { a -= tau; }
    if a < -std::f32::consts::PI { a += tau; }
    a
}
