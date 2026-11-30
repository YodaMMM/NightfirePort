//! mp-perf-16 (agent13): the 16-participant online tick's cost, and the proof that the
//! optimisations left the simulation bit-identical.
//!
//! Two machines (slot 0's and slot 1's, the live match-start setup) tick the SAME fixed input
//! rows (2 walking, shooting humans + 14 bots on 07000023) through `nf_view::net_tick` — the live
//! loop's tick shape. Every tick's hash must agree between the machines, and the fold of all the
//! hashes must equal the digest pinned from the code BEFORE the perf work (commit 420ecfe8): any
//! change to the simulated result (a cached LOS answer that went stale, a re-ordered route query,
//! a hash that skipped a field) changes the digest. The run also prints the per-tick wall time
//! (average / p99 / worst) — `NF_PROFILE=1` adds the per-section breakdown.
//! NF_ISO-gated (the arena loads from the disc).

use nf_game::mp::MpSettings;
use nf_net::NEUTRAL;

fn iso() -> Option<String> {
    std::env::var("NF_ISO").ok()
}

/// The digest of the 3600-tick fixed run's per-tick hashes, measured on the pre-optimisation
/// code (420ecfe8 + profiling scopes only) [L this test, 2026-10-18].
// Re-pinned on the merged MP branch (agents 8/9/10/11/12/14 changed the simulated result on purpose:
// bot objectives, shared world interactions, shared rounds, bot brains in the hash; agent 14 arms
// the bots with the weapon set's first gun and carries the lobby's bot records); agent 13's
// optimisations were proven result-identical against its own base (0xe5ac_fd39_a20a_ac80), and the
// lazy sight line again on the merge (lazy_sight false + the precomputed bit2: the same digest).
// Re-pinned for bot-nav-pit-ramp (0x001c_313c_9be0_b2e1, kills 90 over 3600 ticks): the bots'
// follower is the game's `FollowRoute` link creep now (bots.rs `steer_to`/`follow_route`
// [M 0x15b110/0x159810/0x159f28/0x15a2c8]) — routes end at different ticks, bots die differently;
// the two machines' hashes still agree every tick.
// Re-pinned for net-desync-detail (700w2): the state hash is now the fixed-order fold of named component
// hashes, so its value changed while the simulation did not (the same run: kills 90, as bot-nav-pit-ramp's
// pin; repeatable).
// Re-pinned for mp-bot-weapons (776): the weapon layer's fire fix makes the bots actually fire —
// the port cleared the fire latch in the 0xD0/backoff combat arms (the game never writes +0x3b
// there [M 0x16f390/0x16fc30]), so every re-entry was a fresh `DroneWeap_Fire` whose
// `NextBulletTime` re-pushed the bullet deadline (≥ 60 ticks for weapon 6, [M 0x179d40:26-47])
// beyond the 1-in-3 exit roll's stay [M 0x16f5e8:48-52]: latch set, bots never fired. With the
// latch persisting the deadline survives and the bots shoot while they move (35→38 kills in the
// pinned 3600-tick run, the per-tick hashes still agree on both machines).
// Re-pinned for bot-weapons-finish-3 (0xe371_90cd_8fd7_4271, kills 36 over 3600 ticks): 776b's
// fire fix lands on the merged tree and the bots' sight lines follow the game's aim — the shot
// targets the opponent's position [M 0x125b30/0x178f68; the old −0.3 chest guess is gone], the
// scan's lazy sight runs the perception ack's own chain (segment + vis ≥ 0.7), and the site row
// lost its +0.3 compensation. Bots pick opponents a little more strictly (38→36 kills); the two
// machines' hashes still agree every tick.
// Re-pinned for mp-pickups-visible (700y1): the arena's set pickups now carry the match weapon set's guns
// [M Pickup_CreateFromSet 0x18f1b0] and spin, so the bots take different weapons — kills 36, repeatable; the two
// machines' per-tick hashes still agree.
// Re-pinned for standins-scene-930: an online bot's armour pickup now runs Pickup_Handler's class-2 case 3
// (BOT_vars+0xA4 / the armour byte += amount, capped 50 [M 0x18e650:119-133]) instead of the old +20 health,
// so the fights run differently — kills 37; the two machines' per-tick hashes still agree.
// gas-rng-draws-6 re-pin (the merge of s/gas-rng-draws-5 + master): BOTH parents moved the
// digest, each game-faithfully, and the merged tree carries both:
// (a) gas-rng-draws-2's re-pin: every real `Gas_Init` site consumes the game's draws from the
//     shared stream [M Gas_Init 0x1aacc8:72-80 — spin Rand_FRand 0x1ab060 + sign Rand_Rand
//     0x1ab08c (+ the kind-7 wind draws 0x1ab160/184/1a4); Rand_FRand/Rand_Rand 0x1e3780/
//     0x1e3738 advance the same SEED_X/SEED_Y pair the AI accuracy (DroneWeap_DoBulletAccuracy
//     0x179740) and the bullet spread (Bullet_init 0x12c5a0) draw from], so every bot decision
//     after a puff moves. The pin exists to catch UNintended optimisation drift; this is the
//     intended behaviour change.
// (b) master's local-match-bot-pickups re-pin: the bots' pickup rows read the REGISTERED law —
//     pickGoal skips only a row whose registered object is GONE [M 0x126b88:386-390] — and
//     NDrone2_DSTATE_BotDead zeroes the dead bot's pickup visit rows [M 0x171518:17]; plus the
//     bots' pain/death barks are real shared-stream draws now (`BOT_soundEffect` 0x126618's
//     arms — the one `Rand_Rand(n)` per bark [M 0x1266b4]).
// Measured on the merged tree (gas-rng-draws-6): kills 35, digest 0x986f_90e8_e5d6_b12f — both
// parents' game-faithful changes ride in one stream; the machines' per-tick hashes still agree.
// gas-guard-repin re-pin pending: the master merge (water splash/wading, sighted alert fold)
// rides the same stream — re-measured below after the merge, see the digest update.
// stream-batch re-pin (2026-11-06, the joined gas+guard+muzzle tree): 0x986f_90e8_e5d6_b12f →
// 0xbbb6_911c_6656_9440. Attribution: the run is fixed-input deterministic (2 humans' scripted
// walk + 14 NEUTRAL bots, fixed 60 Hz, no wall clock), so any sim change moves the fold; the
// only sim changes this merge carries are the three lever families — the gas init draws [M
// Gas_Init 0x1aacc8:72-80 + the kind-7 wind 0x1ab138-0x1ab1c8], the guard muzzle-flash
// orientation draws [M DroneWeap_FireWeapon 0x178f68:189-213] and the guard arrival-radii/glass
// levers [M 0x152548:174-181] — and the MP arena exercises all three (bots fire, smoke pops,
// guards/bots use the shared arrival radii). The kills path still runs (35 kills, the sister
// asserts hold); the pin moves, the pin's job (catching an UNintended change) is intact.
/// The 2-humans + 14-bots fixed run's hash fold; the pin's job (catching an UNintended change) is intact.
// stream-join re-pin (2026-11-08): the joined stream branches (spawner waves, guard sight and
// rounds, blasts, aim and use picks) move the bots' shared-stream draws; the same tree gives the
// same digest run to run (two runs, 43 kills, 0x6555_3962_1008_763f). 0xbbb6_911c_6656_9440 →
// 0x6555_3962_1008_763f.
// join-reds-c re-pin: join-final merged the MP batch (bot scan pass, team rows, round timer, world
// grunt) on top of the stream join, whose pin the merge kept; neither side's pin covers the joined
// tree (mp-batch alone pinned 0xd90a_0986_f0c4_fcb1). Two runs on 3c94fa9ea agree, 41 kills.
// 0x6555_3962_1008_763f → 0x823b_c904_7317_1ab5.
// markers-mp-bots re-pinned 2026-11-09: the evidence-backed bot behaviour changes
// (hill goal pos = obj pos [M 0x126b88:295,508-509], arrival 2.0 [M 0x1517d8:50-54],
// strafe drift removal [M 0x16f850:28-59], speed 1.3 [M 0x126568:8-21], the 0xD7
// !stationary gate [M 0x1501a0:60], the case-2 0xD4 tail [M 0x1267a0:56-62], the
// attacker explosive double-score [M 0x126b88:429-441]) deliberately changed the
// simulated result; the pin still guards optimisation determinism.
// mp-match-end re-pin: the setup records carry the game's boot defaults (frag 10 [M 0x1c7e78:29],
// time 600 s [M 0x1c7e78:40 + 0x20ec00:145-146]) and they ride the hash.
// mp-bot-combat-ranges re-pinned 2026-11-10: the bots carry DefaultInit's combat bands now
// (+0xEC = 4.0, +0xF0 = 12+FRand(4), +0xFC = 13+FRand(4)+FRand(4) [M 0x14b300:377-426] —
// ResetMap_Load 0x1d6360:155-157 runs Drone_PostLoad_Init over MP_Start's bots), which adds
// the game's three shared-stream draws per bot at bot_init and moves every combat distance
// decision (the 0xD7 exit bound is the engage band [M 0x16fc30:64-92]); the run stays
// fixed-input deterministic and the sister asserts hold. 0x98d7_b0e7_1a65_d31a →
// 0xe3fb_90fd_011b_bbef (34 kills).
// join-1110-mp: the four mp branches joined (setup defaults + DefaultInit bands + arrival 2.0 /
// raw walk mul + the combat-move draw order) — re-pinned on the joined tree.
// mp-drops: a dead human now drops the held gun (`Player_CheckForDeath` 0x190810:42-56) and a
// match take runs the MP id remap (0x18e650:141-160) and the full online respawn wait
// (0x18e148:183-185) — decompile-backed behaviour changes: 0x29b0_8957_ec71_90d7 (48 kills) →
// 0xa730_a7ac_a608_f75a (36 kills); the machines still agree on every tick.
// mp-drops-draw: the match load reserves inert pickup slots for the dead players' drops (so the
// renderer can draw them); the world hash folds every pickup, so the digest moves with the list
// while the run does not (still 36 kills; with the reservation off the old 0xa730_a7ac_a608_f75a
// comes back exactly): 0xa730_a7ac_a608_f75a -> 0x25c0_6d1e_41bf_5788.
// mp-bot-drops: a dead bot now drops its gun (`DroneWeap_DropWeapon` 0x17a2a0 from the bot death
// states 0x175508 case 3 / 0x1755a8): one `Rand_FRand` per drop on the shared stream, a new
// pickup the takers can reach, and the reservation grows to 2 slots per weapon for every body
// (humans + bots). A behaviour change from the decompile: 0x25c0_6d1e_41bf_5788 (36 kills) ->
// 0xb6fb_5b05_bf9b_0ccc (43 kills); with the bot drop and the bot reservations switched off the
// old value comes back exactly; the machines agree on every tick.
// Re-pinned 2026-11-30 (was 0x8d3c_64a1_8b34_2d54): the 0.1.46 match changes moved the simulated
// result on purpose (bots keep chasing a lost opponent and carry one pickup gun, thrown rounds
// hit bodies, the rocket's direct hit is 1.0, a carrier's death keeps a strike in flight); two
// runs agree.
// Re-pinned for the match pain rules (was 0xbefb_f8c0_e6d6_f2a8): bot rounds drain the armour first
// and falls and blasts skip the difficulty factor [M 0x1902c8:28-134]; two runs agree.
const PINNED_DIGEST: u64 = 0xf6e5_0c68_01ac_5c9f; // re-pinned for collide-push-3 (the game's one-sided cylinder push moves every body's wall contact); was 0xce7d_8e35_58a9_738f; 39 kills, re-pinned for stream batch 1121b on master (the joined bullet-direction, MP-scenario and auto-aim ports over master's bot drops and scenario fixes); was 0xb6fb_5b05_bf9b_0ccc; earlier 0x25c0_6d1e_41bf_5788; earlier 0xa730_a7ac_a608_f75a; // previous note: 48 kills (re-pinned for mp-bot-backoff-2: the CanBackoff probe is the game's (0, 0, −1.8) [M 0x1501a0:57 `0xbfe66666`] scaled by the bot speed mul (a bot's +0xc5 is 0x1e [M 0x14c938 case 0x10]), through the MoveTest, behind the disc anim-state-4 gate; decompile-backed behaviour change, not an optimisation)

const TICKS: u32 = 3600;

/// A walking, shooting player (the mp_bots_moving_live walk + a shot every 12 ticks on the
/// handgun in the middle third of every 600 ticks).
fn walk(t: u32, slot: usize) -> nf_net::Input {
    let mut i = NEUTRAL;
    let ph = t + slot as u32 * 97;
    i.forward = if ph % 240 < 200 { 1.0 } else { -0.5 };
    i.strafe = if ph % 150 < 30 { 0.8 } else if ph % 150 < 45 { -0.8 } else { 0.0 };
    i.turn = if ph % 180 < 60 { 0.03 } else if ph % 180 < 90 { -0.02 } else { 0.0 };
    i.look = if ph % 120 < 20 { 0.01 } else if ph % 120 < 40 { -0.01 } else { 0.0 };
    i.jump = ph % 211 == 0;
    i.crouch = ph % 307 == 0;
    i.held = 2;
    i.shot = (200..400).contains(&(t % 600)) && t % 12 == slot as u32;
    i
}

fn settings() -> MpSettings {
    let mut s = MpSettings::deathmatch(0x0700_0023);
    s.human_count = 2;
    s.player_count = 2;
    s.bot_count = 14;
    s.total_players = 16;
    s.seed = 0x0bed_0bad;
    s.time_limit = 10 * 60;
    s
}

fn machine(path: &str, s: &MpSettings, slot: usize) -> nf_view::scene::Scene {
    let arena = format!("{:08x}.bin", s.level_code);
    let mut scene = nf_view::load_mp_carry(path, &arena, false, None, s.clone()).expect("arena loads");
    let sim = scene.sim.as_mut().expect("sim");
    sim.net_rng = Some(nf_game::drone::Rng::new(0x5eed_0b0b ^ (slot as u32).wrapping_mul(0x9e37_79b9)));
    sim.swap_local_slot(slot);
    scene
}

fn fold(d: u64, h: u64) -> u64 {
    (d ^ h).wrapping_mul(0x0000_0100_0000_01b3).rotate_left(7)
}

#[test]
fn sixteen_participants_fixed_run_digest_is_pinned() {
    let Some(path) = iso() else { eprintln!("skip: NF_ISO not set"); return };
    let s = settings();
    let mut a = machine(&path, &s, 0);
    let mut b = machine(&path, &s, 1);
    assert_eq!(a.sim.as_ref().unwrap().mp_bot_count(), 14);
    let mut digest = 0xcbf2_9ce4_8422_2325u64;
    let mut hashes = Vec::with_capacity(TICKS as usize);
    let mut ta = Vec::with_capacity(TICKS as usize);
    for t in 0..TICKS {
        let row: [nf_net::Input; nf_net::MAX_AGENTS] = std::array::from_fn(|sl| if sl < 2 { walk(t, sl) } else { NEUTRAL });
        let t0 = std::time::Instant::now();
        let ha = nf_view::net_tick(a.sim.as_mut().unwrap(), &row, 0);
        ta.push(t0.elapsed().as_secs_f64() * 1000.0);
        let hb = nf_view::net_tick(b.sim.as_mut().unwrap(), &row, 1);
        assert_eq!(ha, hb, "tick {t}: the two machines disagree");
        digest = fold(digest, ha);
        hashes.push(ha);
    }
    let sa = a.sim.as_ref().unwrap();
    let kills: i32 = sa.mp.as_ref().unwrap().game.slots.iter().map(|s| s.kills).sum();
    let mut sorted = ta.clone();
    sorted.sort_by(|x, y| x.total_cmp(y));
    let avg = ta.iter().sum::<f64>() / ta.len() as f64;
    eprintln!(
        "[perf16] {TICKS} ticks, 2 humans + 14 bots: net_tick avg {avg:.3} ms, p50 {:.3}, p99 {:.3}, max {:.3}; kills {kills}; digest {digest:#018x}",
        sorted[sorted.len() / 2], sorted[sorted.len() * 99 / 100], sorted[sorted.len() - 1]
    );
    assert!(kills > 0, "the run exercises the combat/death paths");
    // Sister 1: the digest sees every tick — dropping one tick's hash changes it.
    let skipped = hashes.iter().enumerate().filter(|(i, _)| *i != 1800).fold(0xcbf2_9ce4_8422_2325u64, |d, (_, h)| fold(d, *h));
    assert_ne!(skipped, digest);
    // Sister 2: a body's yaw is hashed (a hair's turn of one replica changes the tick hash).
    let sb = b.sim.as_mut().unwrap();
    let h0 = sb.net_state_hash(1);
    if let Some(r) = sb.mp_bonds[0].as_mut() { r.yaw += 1e-3; }
    assert_ne!(sb.net_state_hash(1), h0);
    if PINNED_DIGEST != 0 {
        assert_eq!(digest, PINNED_DIGEST, "the optimisations changed the simulated result");
    }
}

/// The early-out sight predicates answer exactly what the full nearest-hit searches' `is_none()`
/// answered, on the real arena: 20000 segments between points around the bot bodies' walk (the
/// fixed run's positions, jittered), long and short, blocked and clear.
#[test]
fn early_out_segments_match_the_full_search() {
    let Some(path) = iso() else { eprintln!("skip: NF_ISO not set"); return };
    let s = settings();
    let mut a = machine(&path, &s, 0);
    let mut pts: Vec<[f32; 3]> = Vec::new();
    for t in 0..900 {
        let row: [nf_net::Input; nf_net::MAX_AGENTS] = std::array::from_fn(|sl| if sl < 2 { walk(t, sl) } else { NEUTRAL });
        nf_view::net_tick(a.sim.as_mut().unwrap(), &row, 0);
        if t % 30 == 0 { pts.extend(a.sim.as_ref().unwrap().mp_bot_positions()); }
    }
    let w = &a.sim.as_ref().unwrap().world;
    let mut x = 0x1234_5678u32;
    let mut rnd = || { x ^= x << 13; x ^= x >> 17; x ^= x << 5; x };
    let (mut blocked, mut blocked_b) = (0, 0);
    for _ in 0..20000 {
        let p = pts[rnd() as usize % pts.len()];
        let q = pts[rnd() as usize % pts.len()];
        let j = |r: u32| (r % 2000) as f32 / 1000.0 - 1.0;
        let from = [p[0] + j(rnd()), p[1] + j(rnd()), p[2] + j(rnd())];
        let to = [q[0] + j(rnd()), q[1] + j(rnd()) - 0.4, q[2] + j(rnd())];
        let full = w.segment(from, to).is_none();
        assert_eq!(w.segment_clear(from, to), full, "segment {from:?} -> {to:?}");
        // The guard-vision ray is the masked walk (the 0xa27 class drops class-0x10 paper and
        // glass [M Collide_Intersect 0x1ebaa8:314-316]): its full search is `segment_masked`.
        assert_eq!(w.line_of_sight(from, to, nf_game::world::LOS_GUARD_VISION), w.segment_masked(from, to).is_none(),
            "guard-vision segment {from:?} -> {to:?}");
        let full_b = w.segment_surface_bullet(from, to).is_none();
        assert_eq!(w.segment_bullet_clear(from, to), full_b, "bullet segment {from:?} -> {to:?}");
        blocked += (!full) as u32;
        blocked_b += (!full_b) as u32;
    }
    eprintln!("[perf16] 20000 segments: {blocked} blocked (bullet class {blocked_b})");
    // Sister: the sample exercises both answers.
    assert!(blocked > 1000 && blocked < 19000, "blocked {blocked}");
}
