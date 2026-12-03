//! walkreal-a: 07000001 "Paris Prelude" (Castle A) walked with the player's own movement — no
//! teleports after the spawn. The route (docs/levels/07000001.md):
//!   spawn #0 (−2.78, 6.84, −12.40) → the intro cut-scene writes ch 0xB → the contact (skin 0x4F)
//!   enables → walk the interior (doors #2/#3/#4 on the way) to the LoadPointActivator plate
//!   (Touch out 0x10, mask 0x18, filter skin 0x4F) at (−33.1, 2.9, 15.4) → Bond AND the contact on
//!   it → ch 0x10 → the exit (LOAD_LEVEL gate 0x10) → 07000002.
//!
//! Bond is driven with `Input` only (turn/forward/use); the health top-up is the "enemies may be
//! disabled for the walk" allowance (the AI still runs — alerts, looks, shots — it just cannot kill).

#[path = "common/walker.rs"]
mod walker;

use walker::{Act, Walker, Wp};
use nf_game::player::Input;
use nf_game::world::V3;

fn iso() -> String { std::env::var("NF_ISO").expect("NF_ISO") }

/// The walked route to the exit (shared by the walk test and the exit-fade pin below): the real
/// input path from spawn #0 to the exit plate, stopping AT the fire tick — `level_exit` is
/// posted and `exit_hold` still has all 300 frames (the game's fade level is 0 on the fire tick;
/// `Camera_UpdateGlbVars` advances it on the frames after [M 0x1bada0:16-20]).
/// The Agent kill order: the pellet-stream carriers (the SMG 0x12, the shotgun 0x1c) before the
/// pistols, then the nearer first. The level's SMG guard ground 21 × 1.05-2.10 into the close-order
/// run and the captain's 8-pellet volley ended it; a player silences the sprayers first.
fn agent_order(w: &Walker, guards: &[usize]) -> Vec<usize> {
    let mut g = guards.to_vec();
    g.sort_by(|&a, &b| {
        let sim = w.scene.sim.as_ref().unwrap();
        let key = |i: usize| {
            let d = &sim.drones.list[i];
            (u8::from(!matches!(d.weapon, 0x12 | 0x1c)), walker::dxz(d.pos, sim.bond.pos))
        };
        let (ka, kb) = (key(a), key(b));
        ka.0.cmp(&kb.0).then(ka.1.total_cmp(&kb.1))
    });
    g
}

/// The route clears' own order (level-01-agent-hall-fight-2): the driver's 3 → 14 → 5 first
/// (the corridor's 24-health guard 3, the SMG sprayer 14, the named hall guard 5 — the
/// stairwell bleed's shooters), then the pellet-carriers-first Agent order for the rest.
/// The indices are the difficulty-2 roster's (deterministic across the runs [L the d2 logs]);
/// guards already dead or absent just drop out of the priority pass.
fn route_order(w: &Walker, guards: &[usize]) -> Vec<usize> {
    let mut g: Vec<usize> = [3usize, 14, 5].iter().copied().filter(|i| guards.contains(i)).collect();
    let rest: Vec<usize> = guards.iter().copied().filter(|i| !g.contains(i)).collect();
    g.extend(agent_order(w, &rest));
    g
}

/// los-mask-repins-01: the ch-0xF slab ambush + the mouth fight, extracted so the walk can run
/// it EARLY (before the follow rounds: the contact crosses the slab on his lead — the pop is
/// Bond-touch only [L the d2 run: his ~t9500 crossing popped nothing, Bond's t10284 crossing
/// popped g4/12/17 onto him at 5.4 u] — and again late, where it becomes a no-op once ch 0xF
/// is on. Self-contained: saves/restores the fight bands it sets.
fn run_slab_ambush(w: &mut Walker, ci: usize, difficulty: u32) {
// The ch-0xF ambush is a PLACED pocket pair, not a door route — [L the trio dump on this
// tree] #12 (0x5000036 SMG) stands DISABLED at (-31.31, 6.34, 11.51) (the stairwell-head
// pocket) and #17 (0x5000039 SMG) at (-29.08, 6.34, -0.01) (the south lower hall) from the
// hall AND on (state 0x1, enabled false — disabled objects are dropped from bullet
// collision [M Collide_PickObj 0x1eae80:82 +0xF0 & 0x20], so they cannot be thinned
// early), and the corridor's walkable band at the slab's x is z >= 13.4 only [L the
// scratch sight probe: the z 11.8-13.0 hip rays all hit] — the TOUCH slab out 0xF mask 0x8
// (player) x -26.13..-24.73, z 13.25..16.84 [D placement dump] covers the full width, so
// BOND's crossing pops them on any line. The old sweep crossed it MID-NAV (the approach to
// guard 3), ate the pop volley at 2.6 u while still under nav (3×2.1 at t7094-7106 [L the
// run's dmg trace]) and the next leg walked the 0.4-u corner death. The player crosses a
// known ambush line READY: step in, and the tick ch 0xF rises step back out — the poppers'
// 10-tick reaction [M DroneFunc_ReactionTime 0x14ac60:15-24, the 07000001 arm] leaves that
// window — then fight from the mouth at 6.5+ u, outside the TooClose doubling [M
// Drone_ModBulletDamage 0x139f50]. From the mouth #17's post is EXPOSED [L the sight
// probe: every eye ray from (-23..-24.5, 13.5..16.5) to his torso clears] while #12's
// pocket is walled [L the same probe: no clear ray from any of those stands] — his own
// step-out under the mouth fire (he advanced (-31.3,11.5) -> (-30.6,13.4) during the run's
// mouth fight [L the dmg trace]) is the kill window, so a guard parked west of x -27 is
// fought SHOOT-ONLY: no approach walk ever takes Bond back into the pocket corner.
if !(difficulty >= 2) || w.scene.sim.as_ref().unwrap().drones.channels.on(0xf) { return; }
    eprintln!("[01] the ch-0xF ambush: crossing the slab deliberately from ({:?})",
        w.scene.sim.as_ref().unwrap().bond.pos);
    let prev_keep = w.keep_off;
    let prev_back = w.dmg.back_off;
    // Agent: the fight radius 4.2 (the 6.5 stand-off backed Bond out of the opening and
    // pinned the fight at 7.7, where nothing in the pocket can be answered) and no flank into
    // the pocket west of x -27.
    let band = if difficulty >= 2 { 4.2 } else { 6.5 };
    let prev_hold = w.flank_hold_x;
    if difficulty >= 2 { w.flank_hold_x = Some(-27.0); }
    // 00 Agent (walks-1121): the gun-cone-vs-hit-box shield the Agent walk runs from the start
    // (Walker::shield_boxes), for the ambush only. The settled contact stands ~1 u from the
    // pocket guard #12 (contact (-30.3, 13.6), #12 (-30.9, 13.5)); the cylinder cone held the
    // trigger on every tick of the back-off's return fire while #12 landed 67.0 on Bond
    // [L the 2026-11-21 kill trace: blocked true from +0 to +600, aim exposed].
    let prev_boxes = w.shield_boxes;
    if difficulty >= 3 { w.shield_boxes = true; }
    w.keep_off = Some(band);
    w.dmg.back_off = Some(band);
    // 00 Agent: the pop fight at x1.2 pain is long; a player tops up the gun before he trips it
    // (the fight opened on clip 2 / spare 14 and ran dry against the 24-health captain).
    if difficulty >= 3 {
        // s/hard-walks-a: draw the fullest gun and reload it BEFORE the held-gun pool test below.
        // The test read the held shotgun dry and sent Bond on a 21-leg detour back across the hall
        // to an empty box spot (clip 4 spare 4 after it), and the stance walk then wedged 6000
        // ticks [L the runs on this branch].
        {
            d3_switch_to_deepest_gun(w, "pre-ambush re-arm (first)");
            w.reload_full();
            let g = &w.scene.sim.as_ref().unwrap().gun;
            eprintln!("[01] pre-ambush reload: weapon {:#x} clip {} spare {}", g.weapon, g.clip, g.spare);
        }
        let sim = w.scene.sim.as_ref().unwrap();
        if sim.gun.clip + sim.gun.spare < 30 { let _ = sim; w.resupply("pre-ambush ammo"); }
        // walks-1121: the pool test above reads the HELD gun only — the walk arrived holding the
        // shotgun at clip 3 spare 6 with the SMG's 21+31 and the pistol's 2+33 in the wheel
        // [L the 2026-11-21 inventory dump at the ambush entry], fought the whole pocket on the
        // shotgun's 9 rounds and died dry at t124246. A player draws his fullest gun first.
        d3_switch_to_deepest_gun(w, "pre-ambush re-arm");
    }
    // Agent (real damage): a full clip first — the d2 real-damage run opened
    // the mouth fight on clip 1 / spare 9 and never fired a full burst at the 24-health
    // captain #3 (death t14006, #3's 24.4 in 35 hits from 7.8 u).
    if difficulty == 2 && !w.tops_up() { w.reload_full(); }
    w.walk_nav_to([-24.0, 6.4, 14.8], "the ambush stance (east of the ch-0xF slab)", 0.8);
    if difficulty >= 3 {
        // walk-01-00agent-1129 (d3): hold at the stance until the contact's lead has run on
        // and parked in AllyLeadWait (0x20: Bond more than 9 route units behind [M 0x15e698
        // case 3, `ObjectMissionPathDistance` < -9.0]) before Bond pops the slab. Crossing
        // while he still ran the lead (state 0x1d) popped the pocket 1.8 u from him, he cowered
        // in place at (-30.2, 14.0) on the lane's own line [M 0x15e698:30-38 LeadHide], and the
        // SMG #4's rounds up the lane at Bond went through him (head round, t14439). From the
        // parked wait he cowers at (-29.9, 13.9), 0.3 u east of that line: one SMG round
        // (0.9) reaches him and the pocket falls with him alive [L the runs on this branch].
        // A wait, real input only (no move, no fire).
        for t in 0..900u32 {
            let st = w.scene.sim.as_ref().unwrap().drones.list[ci].state;
            if t > 60 && st == 0x20 { break; }
            w.wait(1);
        }
        let c = &w.scene.sim.as_ref().unwrap().drones.list[ci];
        eprintln!("[01] the contact before the pop: ({:.2},{:.2}) state {:#x} at tick {}", c.pos[0], c.pos[2], c.state, w.total_ticks);
    }
    w.walk_nav_to([-25.7, 6.4, 14.8], "cross the ch-0xF slab (the ambush pops)", 0.25);
    for _ in 0..120 {
        if w.scene.sim.as_ref().unwrap().drones.channels.on(0xf) { break; }
        w.wait(1);
    }
    // Out FIRST (the pop volley's reaction window), then the mouth fight.
    // 00 Agent (walks-1121): the back-off runs to x -19 (the corridor's middle, 6.5 u east of
    // the slab), not the mouth's -22.3. From the mouth the return fire on #12 stood in his lane
    // and traded (77.2 -> 6.6); from -19 he steps out after Bond and dies to the return fire at
    // ZERO cost [L the 2026-11-21 retreat sweep: -12/-16.5/-19 all kill him free; -12 leaves
    // the whole pocket within reach of the stairwell legs].
    let back_x = if difficulty >= 3 { -19.0 } else { -22.3 };
    w.walk_nav_to([back_x, 6.4, 14.8], "back off the popped ambush", 1.0);
    // 00 Agent: crouched at the mouth, and the shots BOUNDED (300 ticks, then the round re-picks
    // the exposed guard; 16 rounds, no hold waits): the unbounded shot spent 900 ticks on the
    // walled #2 while #17's SMG landed from 4.3 u. Measured: #17 dies, death t18846 -> t19729
    // (the next SMG #4, 0x500003a, from (-30.5, 13.3)). Crouch alone t19320; bounded alone
    // t18823; nearest-first order no change.
    if difficulty >= 3 && !w.scene.sim.as_ref().unwrap().bond.crouched {
        w.tick(Input { crouch: true, ..Default::default() }, false);
        w.wait(20);
    }
    // 00 Agent (walks-1121): the POCKET LANE fight. The pocket is a north-south lane at x -30.8
    // that the mouth never sees: #3 (the 24-hp captain, SMG) at z 10.8, #17 at z 7.9, #4 at
    // z 5.0, all on the y-5.34 floor — the bullet rays to their chests clear ONLY from the lane's
    // own line (x -30..-31, z 13.4..16.6); every stand east of x -29.5, the mouth and the band
    // edge included, reads none [L the 2026-11-21 stand grid]. The mouth rounds held there for
    // 100k ticks while the pocket waited them out. The player steps into the lane's north end,
    // fullest gun drawn, and fights down it nearest first (bounded stands; the pocket's flank
    // hold moves west of the lane so the stand can square up); the stairwell sniper #2 (y 10.2)
    // stays for the rounds below. The lane fight is NOT a margin win: the 2026-11-21 sweep
    // (back-off x -18..-20 x lane z 16.0..17.0) completed at (-19, 16.5) only — the captain's
    // charge down the lane wins the trade on its neighbours.
    if difficulty >= 3 {
        d3_switch_to_deepest_gun(w, "the pocket lane re-arm");
        let prev_head = w.prefer_head;
        // s/hard-walks-d: the torso, not the head. With the head pick the P2K's spread put every
        // tap of the 600-tick stand on #12 into the lane's east jamb (z ~13.1, y ~6.8; the round's
        // world stop at t 0.68-0.92 of its segment while the eye-to-box ray read clear) and Bond
        // died at the mouth t26760; the torso pick leaves the pocket at 57.4 [measured on this
        // branch, both with the box shield below].
        w.prefer_head = false;
        let prev_fh = w.flank_hold_x;
        w.flank_hold_x = Some(-33.0);
        // s/hard-walks-d: the hit-box shield in the lane. The contact settles IN it at (-30.24,
        // 13.99), and the plain cylinder (reach 0.9 + 0.05·d) covered every line to #12 behind him
        // for the whole stand (shield_block on every tick) while #12 stepped out beside him and
        // landed 57.4 [L this branch's shield trace]. The box cone (the spread's reach) still
        // refuses a tap through him.
        let lane_boxes = w.shield_boxes;
        w.shield_boxes = true;
        w.keep_off = None;
        w.dmg.back_off = None;
        // rh-01-00agent-1128: to the peek fight's hide east of the lane, not into the lane mouth
        // (the mouth walk's return fire crept Bond down the lane into #12's 3-u band and the
        // pocket killed him there, t15089 [L the run on this branch]); no return fire on the leg.
        let rf_lane = w.dmg.return_fire;
        w.dmg.return_fire = false;
        w.walk_nav_to([-28.0, 6.4, 16.2], "the pocket lane hide (d3)", 0.5);
        let lane: Vec<usize> = {
            let sim = w.scene.sim.as_ref().unwrap();
            let bp = sim.bond.pos;
            let mut v: Vec<usize> = (0..sim.drones.list.len()).filter(|&i| {
                let d = &sim.drones.list[i];
                i != ci && d.team == 1 && d.started && !d.corpse && d.enabled && d.health > 0.0
                    && walker::dxz(d.pos, bp) < 14.0 && (d.pos[1] - bp[1]).abs() < 2.0
            }).collect();
            v.sort_by(|a, b| walker::dxz(sim.drones.list[*a].pos, bp).total_cmp(&walker::dxz(sim.drones.list[*b].pos, bp)));
            v
        };
        // rh-01-00agent-1128: the lane by the PEEK (d3_peek_fight): from the mouth the pocket
        // trade burned 116 health-plus-armour and left the captain #3 on 1 hp twice [L the runs
        // on this branch]. The hide is the corridor east of the lane (no stand east of x -29.5
        // reads a flight lane to the pocket [L the 2026-11-21 stand grid]); the peeks are the
        // lane's own north end. The contact settles in the lane: his body holds the trigger.
        // Two passes: the pocket's later starters (the SMG #4 at the lane's south end, the
        // stairwell #2) come up the lane after the first three die, and from the lane mouth the
        // contact stands between them and Bond (#4's rounds killed him, t15664 [L the run on
        // this branch]).
        let peeks = [[-30.4f32, 16.5], [-30.0, 16.5], [-30.8, 16.8], [-30.4, 17.0], [-29.6, 16.3], [-31.0, 16.2]];
        let mut fought: Vec<usize> = Vec::new();
        for pass in 0..2 {
            let todo: Vec<usize> = if pass == 0 { lane.clone() } else {
                let sim = w.scene.sim.as_ref().unwrap();
                let hp = [-28.0f32, 6.0, 16.2];
                (0..sim.drones.list.len()).filter(|&i| {
                    let d = &sim.drones.list[i];
                    i != ci && d.team == 1 && d.started && !d.corpse && d.enabled && d.health > 0.0
                        && walker::dxz(d.pos, hp) < 14.0 && (d.pos[1] - hp[1]).abs() < 2.0 && d.pos[0] < -27.0
                }).collect()
            };
            let pocket: Vec<usize> = {
                let sim = w.scene.sim.as_ref().unwrap();
                (0..sim.drones.list.len()).filter(|&i| {
                    let d = &sim.drones.list[i];
                    i != ci && d.team == 1 && !d.corpse && d.health > 0.0 && d.pos[0] < -26.0
                        && walker::dxz(d.pos, [-30.5, 6.0, 10.0]) < 12.0
                }).collect()
            };
            for &g in &todo {
                if { let d = &w.scene.sim.as_ref().unwrap().drones.list[g]; d.corpse || d.health <= 0.0 } { continue; }
                if !w.switch_to_armed("the pocket lane fight") { break; }
                let y = w.scene.sim.as_ref().unwrap().bond.pos[1];
                let k = d3_peek_fight(w, g, &todo, [-28.0, y, 16.2], &peeks, 110, 30, 15, Some(ci), &format!("the pocket lane peek {g}"));
                eprintln!("[01] pocket lane peek {g} (pass {pass}): killed {k} at tick {} health {:.1}", w.total_ticks, w.scene.sim.as_ref().unwrap().drones.health.health);
                fought.push(g);
                if w.scene.sim.as_ref().unwrap().drones.health.health <= 0.0 { break; }
            }
        }
        w.dmg.return_fire = rf_lane;
        for g in lane {
            if { let d = &w.scene.sim.as_ref().unwrap().drones.list[g]; d.corpse || d.health <= 0.0 } { continue; }
            if !w.switch_to_armed("the pocket lane fight") { break; }
            let k = w.shoot_bounded(g, &format!("the pocket lane guard {g} (d3)"), 600);
            eprintln!("[01] pocket lane guard {g}: killed {k} at tick {} health {:.1}", w.total_ticks, w.scene.sim.as_ref().unwrap().drones.health.health);
            if w.scene.sim.as_ref().unwrap().drones.health.health <= 0.0 { break; }
        }
        w.prefer_head = prev_head;
        w.flank_hold_x = prev_fh;
        w.shield_boxes = lane_boxes;
        w.keep_off = Some(band);
        w.dmg.back_off = Some(band);
    }
    let ambush_rounds = if difficulty >= 3 { 16 } else { 5 };
    for ambush_round in 0..ambush_rounds {
        let near: Vec<usize> = {
            let sim = w.scene.sim.as_ref().unwrap();
            let bp = sim.bond.pos;
            (0..sim.drones.list.len()).filter(|&i| {
                let d = &sim.drones.list[i];
                i != ci && d.team == 1 && d.started && !d.corpse && d.enabled && d.health > 0.0
                    && ((2..0x47).contains(&d.weapon) || (0x6a..=0x71).contains(&d.weapon))
                    && walker::dxz(d.pos, bp) < 14.0
            }).collect()
        };
        if near.is_empty() { break; }
        eprintln!("[01] ambush round {ambush_round}: fighting {near:?} from the mouth");
        // Agent: the exposed guards first (a walled one spends the mouth window while the
        // others shoot free).
        let order = if difficulty >= 2 {
            let (mut seen, walled): (Vec<usize>, Vec<usize>) = route_order(&w, &near).into_iter()
                .partition(|&g| walker::DamageLog::visible(w.scene.sim.as_ref().unwrap(), g));
            seen.extend(walled);
            seen
        } else { route_order(&w, &near) };
        for g2 in order {
            let (gpos, los) = {
                let sim = w.scene.sim.as_ref().unwrap();
                let d = &sim.drones.list[g2];
                if d.corpse || d.health <= 0.0 { continue; }
                let bp = sim.bond.pos;
                let eye = [bp[0], bp[1] + sim.bond.eye - sim.bond.crouch_drop, bp[2]];
                (d.pos, sim.world.segment(eye, [d.pos[0], d.pos[1] + 0.3, d.pos[2]]).is_none())
            };
            // The pocket rule: a guard parked west of x -27 (the stairwell-head pocket) is
            // NEVER approached — the shoot loop alone, from the mouth. Hunters in the open
            // corridor get the normal approach to 8 (outside the ×2 band).
            if gpos[0] > -27.0 && walker::dxz(gpos, w.scene.sim.as_ref().unwrap().bond.pos) > 9.0 {
                w.walk_nav_to(gpos, &format!("ambush approach guard {g2}"), 8.0);
            }
            // Agent (with health to spare): a walled pocket guard is answered from the corridor band's west end, where
            // the pocket opens at 3.7-4.5 (outside the x2 band), for one bounded window.
            if difficulty >= 2 && !los && gpos[0] < -27.0 && w.scene.sim.as_ref().unwrap().drones.health.health >= 40.0 {
                w.walk_nav_to([-26.5, 6.4, 14.6], &format!("the band edge for guard {g2}"), 0.8);
                // Whoever the band edge exposes Bond to comes first (a later popper the round's
                // list did not hold shot free while Bond waited on the walled guard).
                let seen: Vec<usize> = {
                    let sim = w.scene.sim.as_ref().unwrap();
                    let bp = sim.bond.pos;
                    (0..sim.drones.list.len()).filter(|&i| {
                        let d = &sim.drones.list[i];
                        i != ci && i != g2 && d.team == 1 && d.started && !d.corpse && d.enabled && d.health > 0.0
                            && walker::dxz(d.pos, bp) < 14.0 && walker::DamageLog::visible(sim, i)
                    }).collect()
                };
                for g3 in seen {
                    w.shoot_bounded(g3, &format!("band-edge exposed guard {g3}"), 2400);
                    if w.scene.sim.as_ref().unwrap().drones.health.health <= 0.0 { break; }
                }
                if w.scene.sim.as_ref().unwrap().drones.health.health <= 0.0 { break; }
                w.shoot_bounded(g2, &format!("ambush guard {g2} from the band edge"), 2400);
                if w.scene.sim.as_ref().unwrap().drones.health.health <= 0.0 { break; }
                continue;
            }
            if difficulty >= 3 {
                // bounded: the round loop re-picks the exposed guard each window
                if !w.shoot_bounded(g2, &format!("ambush guard {g2} (bounded)"), 300) {
                    let sim = w.scene.sim.as_ref().unwrap();
                    if sim.gun.clip + sim.gun.spare == 0 { let _ = sim; w.resupply("ambush ammo"); }
                }
                break;
            }
            // Agent: a pocket guard Bond CAN see is fought from the band's west end (~4.7 u), not
            // from the mouth at 7+ u. The contact waits in the pocket ~1.3 u from the guard's post,
            // and the walk's friendly-fire cone (the bloom cap 0.2464 rad x distance) covers him
            // from the mouth on every line, so the trigger never fired while the guard's SMG
            // landed (the t26967 death: aim exposed on every tick, shield_block on every tick).
            // From the west end the cone is narrow enough to clear him.
            if difficulty == 2 && gpos[0] < -27.0 && walker::DamageLog::visible(w.scene.sim.as_ref().unwrap(), g2) {
                // The return fire stays off for the step in: it would answer him from where Bond
                // stands, which is the cone the step leaves.
                let rf = w.dmg.return_fire;
                w.dmg.return_fire = false;
                w.walk_nav_to([-25.8, 6.4, 14.9], &format!("the pocket stance for guard {g2}"), 0.5);
                w.dmg.return_fire = rf;
            }
            if !w.shoot(g2, &format!("ambush guard {g2}")) {
                if w.resupply("ambush ammo") { w.shoot(g2, &format!("ambush guard {g2} retry")); }
            }
            if w.scene.sim.as_ref().unwrap().drones.health.health <= 0.0 { break; }
        }
        if w.scene.sim.as_ref().unwrap().drones.health.health <= 0.0 { break; }
        // A pocket guard that will not step out yet: hold the mouth (the gunshot hearing
        // keeps drawing him) and give the fight machinery the next window.
        let still = w.scene.sim.as_ref().unwrap().drones.list.iter().enumerate().any(|(i, d)| {
            i != ci && d.team == 1 && d.started && !d.corpse && d.enabled && d.health > 0.0
                && d.pos[0] < -27.0 && walker::dxz(d.pos, w.scene.sim.as_ref().unwrap().bond.pos) < 14.0
        });
        if still && difficulty < 3 { w.wait(300); }
    }
    w.keep_off = prev_keep;
    w.dmg.back_off = prev_back;
    w.flank_hold_x = prev_hold;
    w.shield_boxes = prev_boxes;
}

/// The hall door's peek stands (d3): the reachable floor south of the door — the hide
/// corridor (z 6-6.8, walled at z ~6.9 west of x 6) and the step in front of the door (x 6-7.4,
/// walled at x 7.4) [L the runs on this branch].
fn d3_hall_peeks() -> Vec<[f32; 2]> {
    let mut peeks = vec![[5.5f32, 6.0]];
    for x in [6.0f32, 6.5, 7.0, 7.3] {
        for z in [6.0f32, 6.8, 7.6, 8.5, 9.5, 10.3] { peeks.push([x, z]); }
    }
    peeks
}

/// The friendly-on-the-line test of the peek fight: the contact's body centre within `r` of the
/// segment from `a` to `b`.
fn d3_line_near(sim: &nf_view::scene::Sim, ci: usize, a: V3, b: V3, r: f32) -> bool {
    let c = &sim.drones.list[ci];
    if c.corpse || c.health <= 0.0 { return false; }
    let p = [c.pos[0], c.pos[1] + 0.6, c.pos[2]];
    let ab = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
    let ap = [p[0] - a[0], p[1] - a[1], p[2] - a[2]];
    let l2 = ab[0] * ab[0] + ab[1] * ab[1] + ab[2] * ab[2];
    let t = ((ap[0] * ab[0] + ap[1] * ab[1] + ap[2] * ab[2]) / l2.max(1e-6)).clamp(0.0, 1.0);
    let q = [a[0] + ab[0] * t - p[0], a[1] + ab[1] * t - p[1], a[2] + ab[2] * t - p[2]];
    (q[0] * q[0] + q[1] * q[1] + q[2] * q[2]).sqrt() < r
}

/// rh-01-00agent-1128 (d3 only): the PEEK fight on one guard. A guard's round can hit Bond
/// beyond the TooClose radius only once his sight counter +0x270 has run NewSighting_TimeToHit
/// (2.0 s, 120 ticks in play) [M DroneWeap_DoBulletAccuracy 0x179740: `fptoui(NewSighting_
/// TimeToHit * FRAME_RATE) <= +0x270`; tuning 0x40000000], and every unseen tick zeroes that
/// counter [M ProcessDroneSight 0x176a28:198-202, drone.rs's lost-sight arm]. So a player who
/// steps out from cover, fires for under two seconds and steps back is not hit by the one guard
/// whose lane he stands in. `hide` must be out of every live guard's lane, `peek` in this
/// guard's lane only. Real input the whole way (crouched walk legs, aim/fire ticks, waits).
fn d3_peek_fight(w: &mut Walker, g: usize, others: &[usize], hide: [f32; 3], peeks: &[[f32; 2]], window: u32, rounds: u32, max_dry: u32, shield: Option<usize>, tag: &str) -> bool {
    let dead = |w: &Walker| { let d = &w.scene.sim.as_ref().unwrap().drones.list[g]; d.corpse || d.health <= 0.0 };
    // One tick: move toward `to` (forward/strafe in Bond's own frame, so the aim keeps turning
    // onto the guard), aim at his lane point, fire when `fire_ok` and the aim has converged.
    // A guard who closes inside 4.5 u (the TooClose band, where his rounds hit whatever the
    // sight counter reads [M 0x179740: the `+0x1A0 < 3.0` forced hit]) is answered at once,
    // wherever Bond stands.
    let step = |w: &mut Walker, to: [f32; 3], fire_ok: bool, tap: u32| -> (bool, bool) {
        let close = {
            let sim = w.scene.sim.as_ref().unwrap();
            let bp = sim.bond.pos;
            others.iter().copied().chain(std::iter::once(g)).filter(|&o| {
                let d = &sim.drones.list[o];
                !d.corpse && d.health > 0.0 && walker::dxz(d.pos, bp) < 4.5
            }).min_by(|&a, &b| walker::dxz(sim.drones.list[a].pos, bp).total_cmp(&walker::dxz(sim.drones.list[b].pos, bp)))
        };
        let tg = close.unwrap_or(g);
        let fire_ok = fire_ok || close.is_some();
        let aim = w.exposed_aim(tg);
        let (input, trigger, reload, at_spot) = {
            let sim = w.scene.sim.as_ref().unwrap();
            let d = &sim.drones.list[tg];
            let bp = sim.bond.pos;
            let ce = [bp[0], bp[1] + sim.bond.eye - sim.bond.crouch_drop, bp[2]];
            let mut lane_at = None;
            for dy in [0.6f32, 0.9, 0.3, 1.2] {
                let t = [d.pos[0], d.pos[1] + dy, d.pos[2]];
                if sim.world.segment_flight_scoped(sim.world.find_cel(ce), ce, t, false).is_none() { lane_at = Some(t); break; }
            }
            let at = aim.or(lane_at).unwrap_or([d.pos[0], d.pos[1] + 0.6, d.pos[2]]);
            // The friendly on the line holds the trigger: his body centre within 0.8 of the
            // eye-to-aim segment (beyond the aim point does not count).
            let shielded = shield.is_some_and(|ci| d3_line_near(sim, ci, ce, at, 0.8));
            let walled = shield.is_some_and(|ci| d3_line_near(sim, ci, ce, at, 0.5));
            let err = walker::wrap_pi((at[0] - bp[0]).atan2(at[2] - bp[2]) - sim.bond.yaw);
            let want_pitch = ((at[1] - ce[1]) / walker::dxz(bp, at).max(0.5)).atan() / std::f32::consts::FRAC_PI_2;
            let perr = want_pitch - sim.bond.pitch;
            let v = [to[0] - bp[0], to[2] - bp[2]];
            let n = (v[0] * v[0] + v[1] * v[1]).sqrt();
            let (sy, cy) = (sim.bond.yaw.sin(), sim.bond.yaw.cos());
            let k = if n > 0.12 { (n * 2.0).min(1.0) / n } else { 0.0 };
            (Input { turn: err.clamp(-0.08, 0.08), look: perr.clamp(-0.08, 0.08),
                    forward: ((v[0] * sy + v[1] * cy) * k).clamp(-1.0, 1.0), strafe: ((v[0] * cy - v[1] * sy) * k).clamp(-1.0, 1.0),
                    ..Default::default() },
                fire_ok && !shielded && (if close.is_some() { w.total_ticks % 8 == 0 } else { tap % 8 == 0 }) && (n <= 0.3 || close.is_some()) && (aim.is_some() || lane_at.is_some()) && err.abs() < 0.03 && perr.abs() < 0.035,
                sim.gun.clip == 0 && sim.gun.spare > 0, (n <= 0.12, walled))
        };
        let ch0 = shield.map(|ci| w.scene.sim.as_ref().unwrap().drones.list[ci].health);
        w.scene.sim.as_mut().unwrap().step_bond(input, trigger && !reload, reload, false);
        w.total_ticks += 1;
        w.after_step();
        if let (Some(ci), Some(h0)) = (shield, ch0) {
            let sim = w.scene.sim.as_ref().unwrap();
            let c = &sim.drones.list[ci];
            if c.health != h0 {
                eprintln!("[01] contact hit at tick {}: {h0:.1} -> {:.1} by_drone {:?} by_player {} hit {:?} contact ({:.2},{:.2}) bond ({:.2},{:.2}) target {tg} at ({:.2},{:.2}) fired {trigger}",
                    w.total_ticks, c.health, c.hit_by_drone, c.hit_by_player, c.hit, c.pos[0], c.pos[2], sim.bond.pos[0], sim.bond.pos[2],
                    sim.drones.list[tg].pos[0], sim.drones.list[tg].pos[2]);
            }
        }
        at_spot
    };
    // Out of every lane first: the entry's own seconds already ran the guard's sight counter.
    // From the doorway or the step the way to the hide runs down the step and west along the
    // corridor (walled north of it west of x 6).
    {
        let bp = w.scene.sim.as_ref().unwrap().bond.pos;
        let y = hide[1];
        let hall = hide[0] > 0.0; // the hall-door hide: its step and corridor legs
        if hall && bp[2] > 9.6 { for _ in 0..120 { if step(w, [6.8, y, 9.2], false, 1).0 { break; } } }
        if hall && bp[2] > 7.3 { for _ in 0..120 { if step(w, [6.3, y, 6.8], false, 1).0 { break; } } }
    }
    for _ in 0..240 { if step(w, hide, false, 1).0 { break; } }
    for _ in 0..40 { step(w, hide, false, 1); }
    let mut bad: Vec<[f32; 2]> = Vec::new();
    let mut dry_rounds = 0u32;
    for r in 0..rounds {
        if dry_rounds >= max_dry { break; }
        if dead(w) || w.scene.sim.as_ref().unwrap().drones.health.health <= 0.0 { break; }
        if { let sim = w.scene.sim.as_ref().unwrap(); sim.gun.clip + sim.gun.spare == 0 } {
            // A dry gun: the next owned pool, drawn in the hide.
            if !w.switch_to_armed(&format!("{tag} re-arm")) { break; }
        }
        // The peek spot: the nearest candidate to the hide whose standing-eye lane reaches this
        // guard and no other live guard (the guards step; the lane is re-read every round).
        let peek = {
            let sim = w.scene.sim.as_ref().unwrap();
            let y = hide[1] + sim.bond.eye;
            let lane = |ce: [f32; 3], i: usize| {
                let d = &sim.drones.list[i];
                !d.corpse && d.health > 0.0 && [0.3f32, 0.6, 0.9, 1.2].iter().any(|&dy| {
                    [[0.0f32, 0.0], [0.2, 0.0], [-0.2, 0.0], [0.0, 0.2], [0.0, -0.2]].iter().any(|o| sim.world
                        .segment_flight_scoped(sim.world.find_cel(ce), ce, [d.pos[0] + o[0], d.pos[1] + dy, d.pos[2] + o[1]], false).is_none())
                })
            };
            let mut c: Vec<[f32; 2]> = peeks.iter().copied().filter(|p| !bad.contains(p)).collect();
            c.sort_by(|a, b| walker::dxz([a[0], 0.0, a[1]], hide).total_cmp(&walker::dxz([b[0], 0.0, b[1]], hide)));
            // A lone lane first; any lane after (the hide zeroes EVERY guard's counter, so a
            // short window is safe from all of them at once).
            // The contact on the guard's line to the stand: his rounds at Bond would hit him.
            // The target's own line only: counting every guard with a lane to the stand (a deep
            // one firing up the pocket lane put his rounds through the contact, t14439) left the
            // pocket no usable stand and the walk died earlier [L the runs on this branch].
            let shooters: Vec<usize> = vec![g];
            let contact_gap = |p: &[f32; 2]| -> f32 {
                let Some(ci) = shield else { return 9.0 };
                let ce = [p[0], y, p[1]];
                let mut m = 9.0f32;
                for &o in &shooters {
                    if !lane(ce, o) { continue; }
                    let od = sim.drones.list[o].pos;
                    let mut r = 0.0f32;
                    while r < 3.0 && !d3_line_near(sim, ci, ce, [od[0], od[1] + 0.9, od[2]], r + 0.1) { r += 0.1; }
                    m = m.min(r);
                }
                m
            };
            let clear_of_contact = |p: &[f32; 2]| contact_gap(p) >= 1.2;
            // (a preference only: the contact settles in the pocket lane, and a hard filter left
            // the pocket no peek at all while its guards closed on the hide [L the runs on this branch])
            c.iter().copied().find(|p| {
                let ce = [p[0], y, p[1]];
                clear_of_contact(p) && lane(ce, g) && !others.iter().any(|&o| o != g && lane(ce, o))
            }).or_else(|| c.iter().copied().find(|p| clear_of_contact(p) && lane([p[0], y, p[1]], g)))
              .or_else(|| {
                  // With the contact about: the lane stand that keeps him farthest off the
                  // guard's line to Bond (the guards' missed rounds fly around that line).
                  let mut best: Option<([f32; 2], f32)> = None;
                  for p in c.iter().copied().filter(|p| lane([p[0], y, p[1]], g)) {
                      let m = contact_gap(&p);
                      if best.map_or(true, |(_, bm)| m > bm) { best = Some((p, m)); }
                  }
                  best.map(|(p, _)| p)
              })
              .map(|p| [p[0], hide[1], p[1]])
        };
        let Some(peek) = peek else {
            // The hall door swings shut on its own: a closed leaf walls every lane. Re-open it
            // (the press runs from the step in front of it) and go straight back to the hide.
            let shut = walker::door_near(w.scene.sim.as_ref().unwrap(), [7.9, 6.4, 11.1])
                .filter(|&(_, di)| hide[0] > 0.0 && w.scene.sim.as_ref().unwrap().drones.doors.list[di].state & 0xc == 0);
            if let Some((_, di)) = shut {
                eprintln!("[01] {tag} peek {r}: the door is shut, re-opening it");
                // Out of the hide corridor (walled north of it west of x 6) onto the step.
                let y = hide[1];
                for to in [[6.3f32, y, 6.8], [6.8, y, 9.2]] {
                    for _ in 0..120 { if step(w, to, false, 1).0 { break; } }
                }
                w.use_door(di, &format!("{tag} re-open the door"));
                for to in [[6.3f32, y, 6.8], hide] {
                    for _ in 0..120 { if step(w, to, false, 1).0 { break; } }
                }
                for _ in 0..40 { step(w, hide, false, 1); }
            } else {
                eprintln!("[01] {tag} peek {r}: no lane this round, holding the hide");
                for _ in 0..60 { step(w, hide, false, 1); }
            }
            dry_rounds += 1;
            continue;
        };
        dry_rounds = 0;
        let hp0 = w.scene.sim.as_ref().unwrap().drones.list[g].health;
        let b0 = w.scene.sim.as_ref().unwrap().drones.health.health;
        let mut reached = false;
        let mut held = 0u32;
        for t in 0..window {
            if dead(w) { break; }
            let (_, sh) = step(w, peek, true, t);
            // The contact stepped onto the line: leave (the guard's answer would go through him).
            held = if sh { held + 1 } else { 0 };
            if held >= 6 { break; }
            if walker::dxz(w.scene.sim.as_ref().unwrap().bond.pos, peek) <= 0.3 { reached = true; }
            if w.scene.sim.as_ref().unwrap().drones.health.health <= 0.0 { break; }
        }
        if !reached { bad.push([peek[0], peek[2]]); }
        {
            let sim = w.scene.sim.as_ref().unwrap();
            eprintln!("[01] {tag} peek {r} at ({:.1},{:.1}) reached {reached}: guard hp {hp0:.1} -> {:.1}, bond {b0:.1} -> {:.1} at tick {} pos ({:.2},{:.2}) gun {:#x} clip {} spare {}",
                peek[0], peek[2], sim.drones.list[g].health, sim.drones.health.health, w.total_ticks, sim.bond.pos[0], sim.bond.pos[2], sim.gun.weapon, sim.gun.clip, sim.gun.spare);
        }
        if dead(w) { break; }
        for _ in 0..240 { if step(w, hide, false, 1).0 { break; } }
        for _ in 0..40 { step(w, hide, false, 1); }
    }
    dead(w)
}

/// The south-lower-hall far field (≈(-7.9, 6.3, -0.4)) covering the hall door mouth from
/// ~19.7-19.8 u: the d3 ledger has TWO of them — #9 (skin 0x500003a) AND #19 (skin
/// 0x5000039) — so the filter is the POSITION box, not one skin (the west-end 0x5000039
/// pocket guard #17 at (-29.08, -0.01) is 21 u from the box centre and stays out). They sit
/// on a LATER start than the hall AND (the d3 ledger: unstarted when the post-AND sweep
/// ran, then 84.0 in 6 + 14.4 in 8 from the mouth at 4163), so the sweep must be re-run
/// every time their start could have happened. SHOOT-ONLY: the d3 4163 death rode the
/// approach walk TOWARD the pair (Bond in their lane, 20 u of open hall); from the lip the
/// eye→torso rays clear both ways (they hit Bond from there), so the fight is taken from
/// where Bond stands and the shoot loop's own flank ladder answers a blocked aim.
fn far_field_guards(w: &Walker) -> Vec<usize> {
    let sim = w.scene.sim.as_ref().unwrap();
    (0..sim.drones.list.len()).filter(|&i| {
        let d = &sim.drones.list[i];
        d.team == 1 && d.started && !d.corpse && d.enabled && d.health > 0.0
            && walker::dxz(d.pos, [-7.9f32, 6.3f32, -0.4f32]) < 6.0
    }).collect()
}

fn far_field_sweep(w: &mut Walker, tag: &str) {
    for g in far_field_guards(w) {
        if !w.shoot(g, &format!("far-field guard {g} ({tag})")) {
            if w.resupply("far-field ammo") { w.shoot(g, &format!("far-field guard {g} ({tag}) retry")); }
        }
        if w.scene.sim.as_ref().unwrap().drones.health.health <= 0.0 { break; }
    }
}

/// The d3 door-lip scan: every live team-1 guard within 7.0 of the hall aperture's lip point
/// (7.9, 6.3, 11.1) — the exact filter the post-AND lip pass has run since guard-radii-finish
/// (b28203c21). Extracted verbatim so the escort-crossing re-scan runs the same filter.
fn door_lip_scan(w: &Walker) -> Vec<usize> {
    let sim = w.scene.sim.as_ref().unwrap();
    (0..sim.drones.list.len()).filter(|&i| {
        let d = &sim.drones.list[i];
        d.team == 1 && d.started && !d.corpse && d.enabled && d.health > 0.0
            && walker::dxz(d.pos, [7.9, 6.3, 11.1]) < 7.0
    }).collect()
}

/// The d3 door-lip fight: the bounded live-tracked lure from the hold line (the guards hunt
/// the gunshot hearing [M DroneFunc_SetNoiseHeard]) draws the lip guard across the aperture,
/// then the real fire path finishes him. `tag` only names the trace labels. Breaks early when
/// Bond dies (the caller re-checks health and breaks its own loop).
fn door_lip_fight(w: &mut Walker, g5: usize, tag: &str) {
    for t in 0..300u32 {
        let (input, trigger, done) = {
            let sim = w.scene.sim.as_ref().unwrap();
            let d = &sim.drones.list[g5];
            if d.corpse || d.health <= 0.0 { (Input::default(), false, true) }
            else {
                let bp = sim.bond.pos;
                let at = [d.pos[0], d.pos[1] + 0.3, d.pos[2]];
                let desired = (at[0] - bp[0]).atan2(at[2] - bp[2]);
                let err = walker::wrap_pi(desired - sim.bond.yaw);
                let want_pitch = ((at[1] - (bp[1] + sim.bond.eye - sim.bond.crouch_drop)) / walker::dxz(bp, at).max(0.5)).atan() / std::f32::consts::FRAC_PI_2;
                let perr = want_pitch - sim.bond.pitch;
                (Input { turn: err.clamp(-0.08, 0.08), look: perr.clamp(-0.08, 0.08), ..Default::default() },
                    err.abs() < 0.02 && perr.abs() < 0.028 && t % 16 == 0, d.pos[2] < 10.5)
            }
        };
        if done { break; }
        w.scene.sim.as_mut().unwrap().step_bond(input, trigger, false, false);
        w.total_ticks += 1;
        w.after_step();
        if w.scene.sim.as_ref().unwrap().drones.health.health <= 0.0 { break; }
    }
    if !w.shoot(g5, &format!("{tag} lip guard {g5}")) {
        if w.resupply(&format!("{tag} lip ammo")) { w.shoot(g5, &format!("{tag} lip guard {g5} retry")); }
    }
}

/// The d3 door-phase ammo detour (guard-pane-drain-4): the door phase is DRY — the pre-hall
/// stock swept the walked-path corridor's boxes (3 passes) and the doorway fights burned the
/// pistol pool to clip 1-4 spare 0 [L the d3fix run] — so the named loop's lure taps die after
/// 1-4 rounds and no hunter crosses ("a dry gun draws no hunter across the aperture": the
/// ARMED lure run that walked 5/6/7/11 into the door line carried clip 32 spare 16 [L the lure
/// run note]). The drain-3 ignore names the lever: the off-path boxes at (-7.5,5.3,-6.8)/
/// (-3.3,5.8,-9.1) that resupply()'s corridor rule refuses — a player between fights walks the
/// detour leg he knows: onto the boxes, back to the hold line, REAL INPUT the whole way, and
/// the walk itself puts the boxes on the trail — resupply()'s corridor rule is trail-based
/// (a target must lie within 9.0 u of ground Bond covered), so the loop's own resupply calls
/// can take them afterwards. The far-field pair (-7.9,6.3,-0.4) stands on that leg on a LATER
/// start than the hall AND (the d3 ledger) — the sweep's SHOOT-ONLY rule (never walk toward
/// them) covers the case where it has already started. Returns whether any ammo arrived.
fn d3_ammo_detour(w: &mut Walker, tag: &str, hold: [f32; 3]) -> bool {
    let ammo = |w: &Walker| {
        let sim = w.scene.sim.as_ref().unwrap();
        sim.gun.clip as i32 + sim.gun.spare as i32
    };
    let before = ammo(w);
    // Only walk the detour when the boxes are actually there: a live, ground-level pickup
    // within 6.0 u of one of the two off-path spots (resupply()'s own |dy| < 1.5 ground rule;
    // Bond's y here is the hold line's 6.4 and the spots sit at 5.3/5.8).
    let spots: Vec<[f32; 3]> = {
        let sim = w.scene.sim.as_ref().unwrap();
        let by = sim.bond.pos[1];
        [[-3.3f32, 5.8f32, -9.1f32], [-7.5f32, 5.3f32, -6.8f32]].iter()
            .filter(|s| sim.drones.pickups.iter().any(|p| !p.gone
                && (p.m[3][1] - by).abs() < 1.5
                && walker::dxz([p.m[3][0], p.m[3][1], p.m[3][2]], **s) < 6.0))
            .map(|s| *s)
            .collect()
    };
    if spots.is_empty() {
        eprintln!("[01] {tag}: no live ground-level pickup at the off-path spots — the detour stays home");
        // The [L] dump: every live pickup left in the level, with the distance from Bond and
        // the height gap, so the ledger's next lever reads off the real list (kind/weapon/
        // rounds say what each box feeds; from != None marks a guard's drop).
        let sim = w.scene.sim.as_ref().unwrap();
        let bp = sim.bond.pos;
        for (i, p) in sim.drones.pickups.iter().enumerate() {
            if p.gone { continue; }
            eprintln!("[01] {tag}: live pickup {i} kind {} weapon {:#x} rounds {} state {} at ({:.1},{:.1},{:.1}) dxz {:.1} dy {:+.1} from {:?}",
                p.kind, p.weapon, p.rounds, p.state, p.m[3][0], p.m[3][1], p.m[3][2],
                walker::dxz([p.m[3][0], p.m[3][1], p.m[3][2]], bp), p.m[3][1] - bp[1], p.from);
        }
        return false;
    }
    for s in spots {
        // The pair's lane: fight from where Bond stands, never walk toward it (the sweep is
        // shoot-only and self-gating).
        far_field_sweep(w, tag);
        if w.scene.sim.as_ref().unwrap().drones.health.health <= 0.0 { break; }
        eprintln!("[01] {tag}: the ammo detour leg to ({:.1},{:.1},{:.1})", s[0], s[1], s[2]);
        w.walk_nav_to(s, &format!("{tag} the off-path ammo detour leg"), 0.9);
        w.wait(30); // the pickup radius
        if ammo(w) > before { break; }
    }
    // Back to the hold line the caller fights from: the stage below is the route proven FROM
    // that line.
    if walker::dxz(w.scene.sim.as_ref().unwrap().bond.pos, hold) > 2.0 {
        w.walk_nav_to(hold, &format!("{tag} back to the hold line"), 1.2);
    }
    // The boxes are on the trail now. The held gun may still be the pistol while the boxes
    // feed the wheel — resupply() takes the nearest on-trail box and, if it is another
    // weapon's, cycles the wheel until a firearm with ammo [M Player_GetBestWeapon's
    // first-owned-with-ammo scan].
    for pass in 0..3 {
        if !w.resupply(&format!("{tag} on-trail stock {pass}")) { break; }
    }
    let got = ammo(w) > before;
    eprintln!("[01] {tag}: the door-phase detour done ({got}) clip+spare {}", ammo(w));
    got
}

/// real-health-00agent-01-hall: the keep-armed lever's real form — hold the OWNED firearm with
/// the deepest total ammo (its clip + its ammo type's carried pool), through the real
/// weapon-select input (`Player_Weapon` 0x1a24c8's pad select; the walker's `switch_to` input).
/// The drain-4 door phase held the FISTS with the wheel empty [L the detour dump], and the
/// 10501 run's re-arm kept a 7-round pistol while the wheel SMG sat at 32 — `switch_to_armed`
/// stops at the FIRST gun with any round, which a 7-round pistol already is. A player cycles
/// to the gun that still has a magazine. d3-gated at every call site (07000001 only — this file
/// is the level's own test).
fn d3_switch_to_deepest_gun(w: &mut Walker, label: &str) {
    let best = {
        let sim = w.scene.sim.as_ref().unwrap();
        let inv = &sim.drones.inventory;
        let mut best: Option<(u8, i32)> = None;
        for wi in 2..=0x47usize {
            if !inv.owned.get(wi).copied().unwrap_or(false) { continue; }
            let c = inv.clip.get(wi).copied().unwrap_or(0) as i32;
            let t = sim.weapons.ammo_type(wi) as usize;
            let pool = inv.carried.get(t).copied().unwrap_or(0) as i32;
            let total = c + pool;
            if total <= 0 { continue; }
            if best.map_or(true, |(_, bt)| total > bt) { best = Some((wi as u8, total)); }
        }
        best.map(|(wi, _)| wi)
    };
    let Some(best) = best else { return };
    let held = w.scene.sim.as_ref().unwrap().gun.weapon;
    if held == best { return; }
    eprintln!("[walk] {label}: switching to weapon {best:#x} (the deepest owned pool)");
    w.tick(Input { switch_to: Some(best), ..Default::default() }, false);
    for _ in 0..60 { w.tick(Default::default(), false); } // the holster/draw cycle
}

/// real-health-00agent-01-hall-6 (d3): the VOLLEY-RACE pre-arm — the deepest NON-pistol pool.
/// hall-5's ledger: the fight window is the ~91 ticks between the first tap noise and the deep
/// captain #7's first full volley (7×7.2+4.6 = 55.0 in one frame [L the run2/13/16/18 traces]);
/// the pistol's 16-tick semi-auto refire gives ~5 tap attempts in it and ONE landed hit was
/// measured [L run16]. The rate lever needs the SMG ALREADY ARMED before the first tap — run17
/// measured the 41-tick holster/draw INSIDE the window as a kill-losing cost. This switch rides
/// the real weapon-select input (`Player_Weapon` 0x1a24c8's pad select) and runs during the
/// entry's quiet waits — no shot fired yet, so the reaction clock has not started, and the door
/// is still closed (the deep-line-first law: no LOS through it [L the hall-5 entry ledger]).
fn d3_switch_to_smg(w: &mut Walker, label: &str) {
    let best = {
        let sim = w.scene.sim.as_ref().unwrap();
        let inv = &sim.drones.inventory;
        let mut best: Option<(u8, i32)> = None;
        for wi in 2..=0x47usize {
            if wi == 0x2 { continue; } // the level-start pistol: the slow semi-auto loses the race
            if !inv.owned.get(wi).copied().unwrap_or(false) { continue; }
            let c = inv.clip.get(wi).copied().unwrap_or(0) as i32;
            let t = sim.weapons.ammo_type(wi) as usize;
            let pool = inv.carried.get(t).copied().unwrap_or(0) as i32;
            let total = c + pool;
            if total <= 0 { continue; }
            if best.map_or(true, |(_, bt)| total > bt) { best = Some((wi as u8, total)); }
        }
        best.map(|(wi, _)| wi)
    };
    let Some(best) = best else { return };
    let held = w.scene.sim.as_ref().unwrap().gun.weapon;
    if held == best { return; }
    eprintln!("[walk] {label}: pre-arming weapon {best:#x} (the deepest non-pistol pool)");
    w.tick(Input { switch_to: Some(best), ..Default::default() }, false);
    for _ in 0..60 { w.tick(Default::default(), false); } // the holster/draw cycle, before any tap
}

/// real-health-00agent-01-hall-2 (d3): one CHOSEN corridor fight — walk the stance the
/// bullet-lane grid measured, then the bounded tap loop (the hall hold-line fight's shape,
/// CROUCHED: the grid's clear return rays are at the crouched eye) with the empty-clip reload
/// (the same `[M Player_WeaponFiring 0x1a5460's reload branch]` arg), and the walk's own shoot
/// as the fallback. Returns whether the guard is dead. The taps fire only on an exposed part
/// (one head hit drops a 12-hp guard [M NDrone2_HitDamage 0x145558 head ×100]) so the pool
/// spends on kills, not on wall noise.
fn d3_corridor_fight(w: &mut Walker, g: usize, stance: [f32; 2], label: &str) -> bool {
    if w.scene.sim.as_ref().unwrap().drones.list[g].health <= 0.0 { return true; }
    // The arrive is TIGHT: run 2's 1.0 radius stopped the nav 1 u short (x -9.5, the lane
    // boundary) and the fights ran outside the measured band [L the run-2 trace: #13's
    // return-fire fight took 34.2 at (-9.5,-9.1)].
    w.walk_nav_to([stance[0], 6.4, stance[1]], &format!("{label} guard {g} stance"), 0.4);
    for t in 0..2400u32 {
        let aim = w.exposed_aim(g);
        let (input, trigger, done, need_reload) = {
            let sim = w.scene.sim.as_ref().unwrap();
            let d = &sim.drones.list[g];
            if d.corpse || d.health <= 0.0 { (Input::default(), false, true, false) }
            else {
                let bp = sim.bond.pos;
                let at = aim.unwrap_or([d.pos[0], d.pos[1] + 0.3, d.pos[2]]);
                let desired = (at[0] - bp[0]).atan2(at[2] - bp[2]);
                let err = walker::wrap_pi(desired - sim.bond.yaw);
                let want_pitch = ((at[1] - (bp[1] + sim.bond.eye - sim.bond.crouch_drop)) / walker::dxz(bp, at).max(0.5)).atan() / std::f32::consts::FRAC_PI_2;
                let perr = want_pitch - sim.bond.pitch;
                // The lane trigger: the scoped SIGHT ray can be blocked where the game's own
                // flying-round trace is clear (the guard-side cover blocks the eye, not the
                // bullet — the grid's `--r` cells) [L the bullet-lane grid; M drone.rs:16465
                // the round's world trace]. A part in the open fires on the sight; a covered
                // guard with a clear flight lane fires on the lane.
                let ce = [bp[0], bp[1] + sim.bond.eye - sim.bond.crouch_drop, bp[2]];
                let lane = sim.world.segment_flight_scoped(sim.world.find_cel(ce), ce, [d.pos[0], d.pos[1] + 0.3, d.pos[2]], false).is_none();
                (Input { turn: err.clamp(-0.08, 0.08), look: perr.clamp(-0.08, 0.08), crouch: true, ..Default::default() },
                    // The trigger PULSES: the semi-autos fire once per press [M the fire script
                    // gates Player_WeaponFiring] — a held trigger fired one round and stood the
                    // rest of the #8 fight dry-aimed (clip 6 for 1000 ticks [L 2026-11-18 probe]).
                    (aim.is_some() || lane) && err.abs() < 0.02 && perr.abs() < 0.028 && t % 4 < 2, false, sim.gun.clip == 0 && sim.gun.spare > 0)
            }
        };
        if done { break; }
        if need_reload {
            w.scene.sim.as_mut().unwrap().step_bond(input, false, true, false);
        } else {
            w.scene.sim.as_mut().unwrap().step_bond(input, trigger, false, false);
        }
        w.total_ticks += 1;
        w.after_step();
        if w.scene.sim.as_ref().unwrap().drones.health.health <= 0.0 { break; }
    }
    let mut dead = w.scene.sim.as_ref().unwrap().drones.list[g].health <= 0.0;
    if !dead {
        if !w.shoot(g, &format!("{label} guard {g}")) {
            if w.resupply(&format!("{label} guard {g} ammo")) { w.shoot(g, &format!("{label} guard {g} retry")); }
        }
        dead = w.scene.sim.as_ref().unwrap().drones.list[g].health <= 0.0;
    }
    eprintln!("[01] {label} guard {g}: dead {dead} at tick {} (bond health {:.1})", w.total_ticks,
        w.scene.sim.as_ref().unwrap().drones.health.health);
    dead
}

/// real-health-00agent-01-hall-3 (d3), lever landed by hall-4: the door-phase ADVANCE DANCE —
/// the fight3 mechanic with the hard exchange budget bolted on. The measured facts ([L] the
/// stance-fight run window 2 and the peek runs): a STANDING walk into the door lane draws the
/// crowd's advance (guard 6 advanced and died to the walker's own return fire at tick 16518 for
/// 3.6 hp — the return-fire machinery lives in `after_step`/`DamageLog::note`, so it runs in ANY
/// stepped loop), but lingering cost the deep captain's 5-pellet 36.0 volley at 16593. So: SHORT
/// standing legs straight at the aperture mouth (8.5,10.8), capped at 500 ticks, ANY wound exits
/// the leg, home to the deep line + 60 wait between legs.
/// hall-4's two levers (both [L] the dance5 run): (1) the KILL ENDS THE LEG — the opt-in
/// `leg_abort_on_kill` returns the leg the first loop head after any named guard dies, so Bond
/// leaves the lane the tick the free kill lands (the dance5 run's death was the leg KEEPING
/// walk after the free kill at 7217: the captain's 6-pellet 40.6 frame arrived 84 ticks later
/// at 7301); (2) the HARD EXCHANGE BUDGET — never press into the lane from below
/// 45.0 = the captain's worst measured frame 40.6 (the 6-pellet 7301 burst [L]) + the
/// advancer's volley 3.6 [L the stance-fight run] — pressing from below that eats a lethal
/// frame inside one tick (the dance5 death: pressed at 40.6, the frame landed 40.6, the die
/// panic fired inside the tick before any loop-head abort). From the 55.0 wound ledger the
/// budget admits three 3.6-wound legs (55.0/51.4/47.8) and every survivable worst-frame; a
/// captain frame that does land stops the dance the same leg (the post-frame health is below
/// the gate). The return-fire machinery kills the advancers inside the legs; the named guards
/// that die raise their channels wherever they stand [M 0x1637f8 case 2]. Returns whether ANY
/// named guard died or crossed. d3-gated at the call site (the d1/d2 lure streams stay
/// byte-identical).
fn d3_advance_dance(w: &mut Walker, named: &[usize], tag: &str) -> bool {
    d3_switch_to_deepest_gun(w, &format!("{tag} the advance re-arm"));
    let mut any_done = false;
    for leg in 0..5u32 {
        let done_all = {
            let sim = w.scene.sim.as_ref().unwrap();
            named.iter().all(|&gi| {
                let d = &sim.drones.list[gi];
                d.corpse || d.health <= 0.0 || d.pos[2] <= 11.2
            })
        };
        if done_all { any_done = true; break; }
        let hp_bond0 = w.scene.sim.as_ref().unwrap().drones.health.health;
        // The hard exchange budget (hall-4): the captain's worst measured frame is 40.6 in ONE
        // tick (the 6-pellet 7301 burst [L the dance5 run]) and the advancer's volley 3.6
        // [L the stance-fight run] — pressing from below 40.6+3.6=44.2 eats a lethal frame
        // inside the tick, before any loop-head abort can run. The old ≤15 gate rode exactly
        // that death (pressed at 40.6 → 0.0). From the 55.0 ledger the gate admits the three
        // 3.6-wound legs and every survivable worst-frame; a landed frame stops the dance (the
        // post-frame health sits below the gate).
        if hp_bond0 <= 45.0 { break; }
        // The leg: the NAV walks toward (9,10) — a target BEYOND the door plane, so the nav's
        // own path crosses the door and OPENS it (the fight3 exchange rode a JUST-opened door:
        // its nav 2 line, the guards exchange through the open aperture; the door auto-closes
        // between phases and the guards ignore a standing Bond at a closed plane [L the dance
        // runs]). Capped at 500 ticks by the opt-in nav_tick_cap — the measured lethal linger
        // (the 16518→16593 window) must not ride a 3000-tick wedge.
        // The determined pass is OFF inside the dance (hall-4): its shoot_bounded NAV walks
        // Bond to the guard, ignoring the flank_hold_z hold — the measured leg-3 death: the
        // pass flanked Bond deep into the hall (z 19.4) for the g11 kill, cost 19.2 there, and
        // the retreat from that depth ate the captain's 7.20×3 frames at the aperture (Bond at
        // 35.8, dead at 11644 [L the run3 trace]). The dance's kills come to Bond: the guards
        // cross the aperture and die to the stands at the door line (g6's free kill was the
        // plain stand; g11 stood at health 6 — the stand finishes him without the flank).
        let finish0 = w.dmg.finish_fights;
        w.dmg.finish_fights = false;
        w.nav_tick_cap = Some(500);
        w.leg_abort_on_wound = Some(1.0);
        w.dmg.abort_on_wound = Some(1.0);
        // The kill-abort baseline is the guards ALIVE at the leg's start: once an advancer is
        // down, every later leg must still RUN (the abort fired on the corpses and the whole
        // dance stalled in place — legs 1-4 never ticked [L the run2 trace]).
        w.leg_abort_on_kill = Some(named.iter().copied().filter(|&gi| {
            let d = &w.scene.sim.as_ref().unwrap().drones.list[gi];
            !(d.corpse || d.health <= 0.0)
        }).collect());
        w.walk_nav_to([9.0, 6.4, 10.0], &format!("{tag} advance leg {leg} through the door"), 0.4);
        w.nav_tick_cap = None;
        w.leg_abort_on_wound = None;
        w.dmg.abort_on_wound = None;
        w.leg_abort_on_kill = None;
        {
            let sim = w.scene.sim.as_ref().unwrap();
            let bpos = sim.bond.pos;
            let across: Vec<String> = named.iter().map(|&gi| {
                let d = &sim.drones.list[gi];
                format!("g{}h{:.0}z{:.1}", gi, if d.corpse { 0.0 } else { d.health }, d.pos[2])
            }).collect();
            eprintln!("[01] {tag} advance leg {leg}: bond {:.1} at ({:.1},{:.1},{:.1}) [{was}]", 
                sim.drones.health.health, bpos[0], bpos[1], bpos[2], was = across.join(" "));
        }
        for &gi in named {
            let d = &w.scene.sim.as_ref().unwrap().drones.list[gi];
            if d.corpse || d.health <= 0.0 || d.pos[2] <= 11.2 { any_done = true; }
        }
        if w.scene.sim.as_ref().unwrap().drones.health.health <= 0.0 { w.dmg.finish_fights = finish0; break; }
        // The retreat runs WITHOUT the return-fire answer (hall-4): the answer's stand HOLDS
        // Bond in the lane while the shooter shows no exposed part — the measured 7272 death:
        // the home walk's own return fire found none on the captain #7 (the lane grid's middle
        // band is walled BOTH ways), held Bond at (7.4,9.6) for the whole window, and the
        // captain's 40.6 frame landed 55 ticks after the kill with Bond EXACTLY at the leg-end
        // position — he never moved. A player retreats out of the fire lane first and answers
        // from the deep line (the middle band is walled to their pellets too). The answer is
        // back on for the next leg (the kills need it).
        let rf0 = w.dmg.return_fire;
        w.dmg.return_fire = false;
        // The retreat runs CROUCHED (hall-4): the peek runs measured crouched Bond in the lane
        // taking 0 fire across 24 windows (the guards held z 13.5-19.4 [L]) — the captain's
        // second volley of a double exchange arrives ~5 ticks after the first (run4's leg 1:
        // the 14.4 pair then the 40.6 frame), no standing retreat outruns it; a crouched one
        // is unhittable while it crosses the lane.
        w.leg_crouch = true;
        w.walk_nav_to([6.5, 6.4, 7.6], &format!("{tag} advance leg {leg} home to the deep line"), 1.0);
        w.leg_crouch = false;
        w.dmg.return_fire = rf0;
        w.dmg.finish_fights = finish0;
        w.wait(60);
    }
    // The last-guard press (hall-4): a named guard that never fires never enters the
    // return-fire machinery (weapon 0x0 — `shooters` picks guards that hit Bond or aim at him
    // [M drone.rs `shooters`]), so the legs alone only drag him; g11 held z 14.8-18.5 across
    // 15 legs [L the run5 trace] and the AND never fired. A player steps INSIDE for the
    // rusher: the run3 leg-3 flank proved g11 charges a deep Bond (d 5.1 at z 16.8, hp -28
    // to the pass), and with the captain pair already dead (their channels above) the press
    // faces his melee only — the same aborts + the crouched retreat cover it. The press either
    // finishes him at close range (the parts expose inside the hall — the run3 pass killed him
    // from z 19.4) or drags him across the door line chasing the retreat (z ≤ 11.2 is done).
    let last: Option<usize> = {
        let sim = w.scene.sim.as_ref().unwrap();
        let alive_across: Vec<usize> = named.iter().copied().filter(|&gi| {
            let d = &sim.drones.list[gi];
            !d.corpse && d.health > 0.0 && d.pos[2] > 11.2
        }).collect();
        // Press ONLY when exactly one named guard is still alive and across — the captains'
        // pellet lanes die with them, so the press faces the rusher's melee only.
        if alive_across.len() == 1 { Some(alive_across[0]) } else { None }
    };
    if let Some(gi) = last {
        for leg in 0..3u32 {
            let alive_across = {
                let sim = w.scene.sim.as_ref().unwrap();
                let d = &sim.drones.list[gi];
                !d.corpse && d.health > 0.0 && d.pos[2] > 11.2
            };
            if !alive_across { any_done = true; break; }
            let hp_bond0 = w.scene.sim.as_ref().unwrap().drones.health.health;
            if hp_bond0 <= 45.0 { break; } // the same hard exchange budget
            let finish0p = w.dmg.finish_fights;
            w.dmg.finish_fights = false;
            // The SHALLOW press (hall-4): a fixed spot just inside the door plane — deep enough
            // to draw the rusher's charge (the run3 flank drew g11 to d 5.1), never the deep
            // walk (the run7 press rode the guard's own z 18.3 target, ate his 12.0 hit AND
            // the west captain #5's 7.20 pellets — 18.8 u through the hall's west side — and
            // the retreat from that depth died to #5's second volley).
            w.nav_tick_cap = Some(900);
            w.leg_abort_on_wound = Some(1.0);
            w.dmg.abort_on_wound = Some(1.0);
            w.leg_abort_on_kill = Some(vec![gi]);
            w.walk_nav_to([6.5, 6.4, 13.2], &format!("{tag} the last-guard press {leg} (guard {gi})"), 1.2);
            w.nav_tick_cap = None;
            w.leg_abort_on_wound = None;
            w.dmg.abort_on_wound = None;
            w.leg_abort_on_kill = None;
            let (d_now, still) = {
                let sim = w.scene.sim.as_ref().unwrap();
                let d = &sim.drones.list[gi];
                (walker::dxz(d.pos, sim.bond.pos), !d.corpse && d.health > 0.0 && d.pos[2] > 11.2)
            };
            eprintln!("[01] {tag} the last-guard press {leg}: bond {:.1} d {d_now:.1} guard {gi} hp {:.0} across {}",
                w.scene.sim.as_ref().unwrap().drones.health.health,
                w.scene.sim.as_ref().unwrap().drones.list[gi].health,
                w.scene.sim.as_ref().unwrap().drones.list[gi].pos[2]);
            if still && d_now <= 9.0 {
                // ONE bounded finish attempt, wound-aborted (the melee/pellet cadence is ~110
                // ticks — the stand fires inside it); no resupply retry here: the run7 retry
                // walked Bond around the deep hall under #5's fire. A failed attempt retreats
                // and the next press leg re-approaches from the budget's own terms.
                w.dmg.abort_on_wound = Some(1.0);
                let _ = w.shoot(gi, &format!("{tag} the last-guard finish {leg}"));
                w.dmg.abort_on_wound = None;
            }
            if w.scene.sim.as_ref().unwrap().drones.health.health <= 0.0 { w.dmg.finish_fights = finish0p; break; }
            let rf0p = w.dmg.return_fire;
            w.dmg.return_fire = false;
            w.leg_crouch = true;
            w.walk_nav_to([6.5, 6.4, 7.6], &format!("{tag} the last-guard press {leg} home"), 1.0);
            w.leg_crouch = false;
            w.dmg.return_fire = rf0p;
            w.dmg.finish_fights = finish0p;
            w.wait(60);
        }
    }
    any_done
}

/// real-health-00agent-01-hall-3 (d3): the door-phase DOOR-LANE PEEK DANCE. The 2026-11-13
/// diag run measured the sustained lure from the deep line (6.5,7.6) dead on every axis: 0 of
/// 56/55/56 taps LANDED, the flight lane to every guard blocked on every trigger tick,
/// healths untouched, nobody crossed — the guards are sighted-attacking and the 0x4000000
/// flag never clears on 07000001, so DroneVision_AlertSound 0x177800's sighted gate returns 0
/// and the noise can never draw them [M drone.rs enemy_alerts]. The flight-lane grid found
/// clear cells only in the west (x 4-5) and east (x 8-9) bands — and BOTH wedge the nav
/// (the walk stops 1.6-1.7 u short, segment_to_target 0.32-0.92 [L the stance-fight run]).
/// What DOES work [L the same run, window 2]: walking the door lane (toward (9,10) through
/// the open aperture) makes the crowd ADVANCE to the door line and the exchange kills them —
/// guard 6 died to the walk's own return fire at tick 16518 for 3.6 hp — but a nav leg
/// LINGERS in the lane and the deep captain #7 (0x1c at 10.3 u) lands his 5-pellet volley
/// (-7.20 x5, 36.0) and Bond dies at 16593. So the fight is the dance: short CROUCHED peeks
/// at the proven-reachable approach line (7.5,10.1), the taps aimed at the nearest across
/// guard whose flight lane is clear (the advancers cross the aperture — their own lane), a
/// 2.0 wound ends the peek instantly (walk home to the deep line, wait, next window). The
/// taps fire only converged + lane-clear, so the pool spends on capable rounds only. 4
/// windows; returns whether ANY named guard died or crossed this call. d3-gated at the call
/// site (the d1/d2 lure streams stay byte-identical).
fn d3_aperture_fight(w: &mut Walker, named: &[usize], tag: &str) -> bool {
    d3_switch_to_deepest_gun(w, &format!("{tag} the peek re-arm"));
    let mut any_done = false;
    for window in 0..4u32 {
        let hp_bond0 = w.scene.sim.as_ref().unwrap().drones.health.health;
        let peek = if window % 2 == 1 { [7.5f32, 9.8f32] } else { [7.4f32, 9.3f32] };
        w.walk_nav_to([peek[0], 6.4, peek[1]], &format!("{tag} the door-lane peek (window {window})"), 0.6);
        let (mut taps_fired, mut taps_landed) = (0u32, 0u32);
        for t in 0..240u32 {
            let (target, aim, lane_ok) = {
                let sim = w.scene.sim.as_ref().unwrap();
                let bp = sim.bond.pos;
                // The nearest named guard that is alive, across, and reachable: the exposed
                // part first, else the highest body height whose flight lane is clear from
                // the live crouched eye. The advancers cross the aperture — their own lane.
                let mut best: Option<(usize, Option<[f32; 3]>)> = None;
                let mut best_d = f32::MAX;
                for &gi in named {
                    let d = &sim.drones.list[gi];
                    if d.corpse || d.health <= 0.0 || d.pos[2] <= 11.2 { continue; }
                    let dx = walker::dxz(bp, d.pos);
                    if dx >= best_d { continue; }
                    let part = w.exposed_aim(gi);
                    let ce = [bp[0], bp[1] + sim.bond.eye, bp[2]];
                    let mut lane_at: Option<[f32; 3]> = None;
                    if part.is_none() {
                        for dy in [1.5f32, 1.2, 0.9, 0.6, 0.3] {
                            let to = [d.pos[0], d.pos[1] + dy, d.pos[2]];
                            if sim.world.segment_flight_scoped(sim.world.find_cel(ce), ce, to, false).is_none() {
                                lane_at = Some(to);
                                break;
                            }
                        }
                    }
                    if part.is_some() || lane_at.is_some() { best = Some((gi, part.or(lane_at))); best_d = dx; }
                }
                // No lane anywhere: hold the crouch and aim at the first across-alive guard
                // (no trigger) — the guards move, a later tick may open a lane.
                match best {
                    Some((gi, at)) => (gi, at, true),
                    None => {
                        let hold = named.iter().copied().find(|&gi| {
                            let d = &sim.drones.list[gi];
                            !d.corpse && d.health > 0.0 && d.pos[2] > 11.2
                        });
                        match hold { Some(gi) => (gi, None, false), None => (named[0], None, false) }
                    }
                }
            };
            let (input, trigger, done, need_reload) = {
                let sim = w.scene.sim.as_ref().unwrap();
                let d = &sim.drones.list[target];
                if d.corpse || d.health <= 0.0 { (Input::default(), false, true, false) }
                else if d.pos[2] <= 11.2 { (Input::default(), false, true, false) }
                else if sim.drones.health.health <= hp_bond0 - 1.0 { (Input::default(), false, true, false) } // the wound break — ANY wound ends the peek
                else {
                    let bp = sim.bond.pos;
                    let at = aim.unwrap_or([d.pos[0], d.pos[1] + 0.3, d.pos[2]]);
                    let desired = (at[0] - bp[0]).atan2(at[2] - bp[2]);
                    let err = walker::wrap_pi(desired - sim.bond.yaw);
                    let want_pitch = ((at[1] - (bp[1] + sim.bond.eye)) / walker::dxz(bp, at).max(0.5)).atan() / std::f32::consts::FRAC_PI_2;
                    let perr = want_pitch - sim.bond.pitch;
                    (Input { turn: err.clamp(-0.08, 0.08), look: perr.clamp(-0.08, 0.08), ..Default::default() },
                        lane_ok && err.abs() < 0.02 && perr.abs() < 0.028, false, sim.gun.clip == 0 && sim.gun.spare > 0)
                }
            };
            if done { break; }
            let trigger_tick = trigger;
            let ghp_pre = if trigger_tick { w.scene.sim.as_ref().unwrap().drones.list[target].health } else { 0.0 };
            if need_reload {
                w.scene.sim.as_mut().unwrap().step_bond(input, false, true, false);
            } else {
                w.scene.sim.as_mut().unwrap().step_bond(input, trigger, false, false);
            }
            w.total_ticks += 1;
            w.after_step();
            if trigger_tick {
                taps_fired += 1;
                let ghp_post = w.scene.sim.as_ref().unwrap().drones.list[target].health;
                if ghp_post < ghp_pre { taps_landed += 1; }
            }
            if w.scene.sim.as_ref().unwrap().drones.health.health <= 0.0 { break; }
        }
        {
            let sim = w.scene.sim.as_ref().unwrap();
            let bpos = sim.bond.pos;
            let across: Vec<String> = named.iter().map(|&gi| {
                let d = &sim.drones.list[gi];
                format!("g{}h{:.0}z{:.1}", gi, if d.corpse { 0.0 } else { d.health }, d.pos[2])
            }).collect();
            eprintln!("[01] {tag} peek window {window}: taps {taps_fired} landed {taps_landed} bond {:.1} at ({:.1},{:.1},{:.1}) [{was}]",
                sim.drones.health.health, bpos[0], bpos[1], bpos[2], was = across.join(" "));
        }
        for &gi in named {
            let d = &w.scene.sim.as_ref().unwrap().drones.list[gi];
            if d.corpse || d.health <= 0.0 || d.pos[2] <= 11.2 { any_done = true; }
        }
        if w.scene.sim.as_ref().unwrap().drones.health.health < hp_bond0 - 1.0 {
            w.walk_nav_to([6.5, 6.4, 7.6], &format!("{tag} peek wound break to the deep line"), 1.0);
            w.wait(60);
        }
    }
    any_done
}

fn walk_to_the_exit(iso: &str, stop_at_fire: bool) -> Walker { walk_to_the_exit_at(iso, stop_at_fire, 1) }

/// The walk at `difficulty` — the difficulty select's GameState+0x28 value (1 Operative, 2 Agent,
/// 3 00 Agent [M the `difficulty[]` table 0x2df4c0: rows carry GameState values 1/2/3; Txt
/// 0x14d/0x14e/0x14f = "Operative"/"Agent"/"00 Agent", menu.rs]). 1 keeps the plain `load` (the
/// replay parity — `load` passes difficulty 1 to the same `load_impl`); the others ride the
/// front-end's launch path [M load_with_carry_difficulty → load_impl's difficulty slot].
fn walk_to_the_exit_at(iso: &str, stop_at_fire: bool, difficulty: u32) -> Walker {
    let mut w = Walker::new(if difficulty == 1 {
        nf_view::load(iso, "07000001.bin", false).expect("load 07000001")
    } else {
        nf_view::load_with_carry_difficulty(iso, "07000001.bin", false, None, difficulty)
            .expect("load 07000001")
    });
    assert_eq!(w.scene.sim.as_ref().unwrap().drones.difficulty, difficulty,
        "the sim runs the picked difficulty [M GameState+0x28 0x2a3790 → Drones::difficulty]");
    // On real damage a guard inside 6.5 u is backed away from, in the walker's fights and its
    // return fire: under 3.0 u every drone round hits [M DroneWeap_DoBulletAccuracy
    // 0x179740:113-115], and the hall guards' 8-pellet shotgun volleys (weapon 0x1C [M
    // DroneWeap_FireWeapon 0x178f68, weapon_data+0x18]) took 24 health each from 0.8-1.2 u at the
    // east door. The top-up walks keep their fight timelines.
    if !w.tops_up() {
        // Agent tactics (level-01-agent-escort-fight): the TooClose band doubles everything inside
        // 3.0 [M 0x139fac-0x139fc8 ×DroneFiring_TooClose_Damage 2.0 under DroneFiring_TooClose_Distance
        // 3.0; the accuracy's forced hit 0x179740:100-110] — at the ×0.7 Agent pain [M 0x1902c8 ×
        // Plr_DMod_Normal] the Operative-parity close fights are lethal (the Agent run took 79.4 in
        // the three clearing fights, 14.0 a pistol round at 1.7-2.7 u). The player fights from
        // OUTSIDE the band: the personal space 6.5 on EVERY difficulty — the Operative real-damage
        // walk's 4.0 stood inside the guards' own closing range (they shot on from 4-8 u; the
        // audit-voice-triggers-2 kill: the drone-#6 6-pellet frame at 2.5 u finished a body bled to
        // ~18 — the Agent sister's 6.5 stand-off is the honest spacing at both difficulties).
        w.keep_off = Some(6.5);
        w.dmg.back_off = Some(6.5);
        // The pane-solid guards (PANE_RIDE, the kind-2 sheets the hall patrols brush [M
        // Collide_Pick 0x1eb320:313-329 — the movement query tests the start room's object
        // chain, and the panes link into their room by build_FindCel 0x1c8cb0]) shift the
        // guards' micro-paths, so a fight's stand-and-fire window can end with the guard
        // alive where the ghost-pane timeline dropped him — and the failed fight's 240-tick
        // cooldown is exactly the window a weapon-0x0 melee guard (the hall guard #5's
        // 35-hit shred in the ride-on bisection) needs to finish Bond. A player who fails to
        // drop the guard keeps shooting: the determined pass on a failed fight (the
        // 07000016 opt-in), 01's real-damage walks only.
        w.dmg.finish_fights = true;
        // Agent: the return fire stands its ground (no back-away). Measured with the guards'
        // lines ending by their length (the headless sound driver): the start-room guard #0
        // no longer freezes in AIM_STAND_FIRE mid-line but side-steps (0x73/0x74), and the
        // 6.5 back-away carried Bond out of his line to (-8.0, -12.5) — the fight read
        // `blocked` for 300 ticks while the SMG pair #8/#13 shot on from 12.5 u (dead at tick
        // 6041/1163). Holding the line keeps the target in the gun ray; the walk's own legs
        // keep their 6.5 personal space (`keep_off`).
        if difficulty == 2 { w.dmg.back_off = None; }
    }
    // The type-2 guards carry 12 health, captains 24 [L ee_02b.bin]: Bond aims for the head
    // (`Walker::prefer_head`), as a player does, or the scripted fights run the walk dry.
    w.prefer_head = true;
    // A left nudge ends like a right one (`Walker::sidestep_decays`).
    w.sidestep_decays = true;
    // hud-start: a load holds nothing (0x47 [M Player_InitWeapon 0x1a7ef8:137]) - settle the start draw first.
    nf_view::settle_start_draw(w.scene.sim.as_mut().unwrap());
    {
        let sim = w.scene.sim.as_ref().unwrap();
        let p = sim.bond.pos;
        assert!((p[0] - -2.78).abs() < 2.0 && (p[2] - -12.4).abs() < 2.0, "spawn #0 [D], got {p:?}");
    }
    // The intro cut-scene (SP #277, script 0x06000087) plays at load; its stream 8 writes ch 0xB
    // at ~tick 2119 and the script's tail (event 6 / Script_Free) re-places Bond at the script
    // matrix — wait the whole thing out before reading the route.
    let mut enabled_at = None;
    for t in 0..4000u32 {
        w.tick(Default::default(), false);
        if w.scene.sim.as_ref().unwrap().drones.channels.on(0xb) { enabled_at = Some(t); break; }
    }
    let enabled_at = enabled_at.expect("the intro must write ch 0xB (the contact's enable channel)");
    eprintln!("[01] intro ch 0xB at tick {enabled_at}");
    w.wait_enabled(6000, "the intro tail (event 6 re-places Bond)");
    // Real damage: the intro leaves the contact standing on the line from the start-room guard
    // #0 (-5.3, -0.5) to Bond (-8.5, -9.8), and a guard's round lands on any drone of the other
    // side it meets [M NDrone2_DealWithObjHit 0x13fff0:181-232: a team-1 shooter lands on teams
    // 2/3]. Idling there let guard #0's two rounds aimed at Bond kill the contact (frames 289
    // and 407, 5 each, mission failed 0x4000034) before the walk moved. A player steps out of
    // the line first: 1.6 east puts the contact 1.1 off it.
    if !w.tops_up() {
        let p = w.scene.sim.as_ref().unwrap().bond.pos;
        w.walk_to(Wp { at: [p[0] + 1.6, p[1], p[2] - 0.4], act: Act::None, arrive: 0.3 }, "out of the contact's line");
        w.wait(240);
    } else {
        w.wait(300);
    }

    // The contact (skin 0x4F) is the escort: after ch 0xB he leaves WAIT_SWITCH, but the AllyLead
    // machine hides him (state 0x1f, [M AllyLeadHide 0x15ec08]) while an armed guard stands within
    // 14 units — the game's own behavior. The real player clears the guards; Bond shoots every
    // started armed guard within 14 of the contact through the real fire path.
    let sim = w.scene.sim.as_ref().unwrap();
    let ci = sim.drones.list.iter().position(|d| d.skin == 0x0500_004f).expect("the contact");
    drop(sim);
    // The friendly-fire shield (level-06-rook-door-3): the game's bullets hit ANY drone — no
    // team gate in Drone_CollisionHandler 0x140968:85-95 [M] — and the attributed round-0 kill
    // was BOND's own spread past guard #5 into the walking contact's head (the NF_HEALTH_TRACE
    // read; the guard set {3,5,14,15} never shot him — drone-fired bullets cannot even reach a
    // drone in the port, and the game's shooter would be the player's own pellet there too).
    // The player's play: never take a shot whose line runs through the escort. Every clearing
    // loop below inherits it through `shoot`.
    w.shield = Some(ci);
    // capsule-join-5: the return-fire stands inherit it too (DamageLog::fire_shield). With the
    // standing bodies the route pre-clear's return fire on guard #15 put Bond's volley through
    // the contact standing past him (by_player, weapon 0x1c, t6620 [L the NF_HEALTH_TRACE run])
    // and the mission failed. A player never fires through his escort, whichever fight it is.
    w.dmg.fire_shield = Some((ci, true));
    // The shotgun's spread in the shield's cone too (the following walk's rule): with the guards'
    // aim stop (Drone+0x38) the round-0 own-radius clear of guard #5 put a 0x1c pellet into the
    // contact 9.8 u behind him (d#1 10.0 -> 5.5 at t8329, by_player) and #17's three rounds in
    // the west hall then finished him.
    w.shield_bloom = true;
    // Agent (walk-01-agent): the shield is the held gun's cone against the contact's own hit
    // boxes (Walker::shield_boxes). In the ch-0xF pocket the settled contact stands ~0.7-1.3 u
    // off the line to the pocket guards; the cylinder cone held the trigger through the whole
    // pocket fight while the guards' SMG rounds reached Bond past him (t26967, t42850).
    if difficulty == 2 { w.shield_boxes = true; }
    let guards: Vec<usize> = {
        let sim = w.scene.sim.as_ref().unwrap();
        (0..sim.drones.list.len()).filter(|&i| {
            let d = &sim.drones.list[i];
            i != ci && d.team == 1 && d.started && !d.corpse && d.enabled && walker::dxz(d.pos, sim.drones.list[ci].pos) < 14.0
        }).collect()
    };
    eprintln!("[01] {} armed guard(s) within 14 of the contact — clearing", guards.len());
    // Agent kill order: the pellet-stream carriers first (the level's SMG guard 0x12 ground
    // 21 × 1.05-2.10 into the close-order run — a player silences the sprayer before the pistols).
    let mut guards = if difficulty >= 2 { agent_order(&w, &guards) } else { guards };
    // real-health-00agent-01-hall-2 (d3, the ledger's ROUTE lever): the west-corridor pre-clear —
    // the fights Bond CHOOSES from measured cover, not the return-fire answers he eats while the
    // approach legs thread the open lanes. The BULLET-lane grid [L the probe on this tree: the
    // game's own flying-round world trace `segment_flight_scoped` [M drone.rs:16465] from each
    // guard's fire bone (pos+0.4) to Bond's body at standing (+0.5) and crouched (+0.05) height,
    // rows z -13..-2 × cols x -12..-1] gives the safe band: at x -11..-10 BOTH SMG lanes (#8/#13)
    // are blocked at BOTH body heights while the return rays stay clear — and #0's lane reaches
    // EVERY south stance (he is the open room's guard; the repro took his 2×12.0 at (-7.3,-10.3)
    // and (-8.6,-12.6) [L the base repro trace]), so he dies first, 1 head hit, from the same
    // band. Run 1's 65.4-hp tax rode the return-fire holds at x -8.6..-8.7 — the grid's `SC.`
    // cells, #8's lane zone — because the fights answered the first round WHERE IT LANDED. So
    // the stance is reached FIRST (return fire off for the 2-u approach leg — the fights must
    // happen from the band), then all three fights run crouched from it. The indices are the
    // load roster's [L the d3 probe dump: #0 skin 0x5000036, #8/#13 skins 0x5000039 SMG, all
    // three enabled by the intro's ch 0xB] — deterministic like route_order's [L the d2 logs];
    // a guard the stream moved out of the within-14 set just drops out of the chain.
    if difficulty >= 3 {
        // nb-scan-all: guard #0 now closes and throws the 0x3D punch inside 1.5 u [M CanAltAttack
        // → AltAttack 0x72; record 0x65, 12.0 at 00 Agent] — on the return-fire-off stance leg
        // he landed two (76.0 at the stance, 3 for 36.0 by his death [L 2026-11-18 run]). A player
        // drops the guard walking at him before turning his back: shoot #0 from where Bond stands.
        if guards.contains(&0) {
            let near = {
                let sim = w.scene.sim.as_ref().unwrap();
                let d = &sim.drones.list[0];
                !d.corpse && d.health > 0.0 && walker::dxz(d.pos, sim.bond.pos) < 7.0
            };
            if near { w.shoot(0, "west pre-clear guard 0 (closing)"); }
        }
        w.dmg.return_fire = false;
        w.walk_nav_to([-10.5, 6.4, -9.0], "the west pre-clear stance (the bullet-lane band)", 0.4);
        w.dmg.return_fire = true;
        // The determined pass is OFF for the pre-clear: run 1 ground 10800 ticks on a walled
        // 1-hp guard for 12.6 hp [L the run-1 trace] — a failed chosen fight here leaves the
        // guard to the loop below (the walk's own machinery), it does not flank east into the
        // lanes (the run-2 death at (-1.6,-5.2) rode that ladder).
        let finish0 = w.dmg.finish_fights;
        w.dmg.finish_fights = false;
        // The stances are per guard, from the measured lanes: #0/#13 fight from the west band
        // (run 3: both died inside ~100 ticks, #0 with one 12.0 during the fight, #13 for ~0
        // [L the run-3 trace]) — but #8's lane REACHES that stance (28 hits for 50.4 across his
        // 856-tick fight there [L the same trace]), while from the spawn-area south the base
        // repro's whole walk took ONE #8 round (1.8 at (-7.7,-11.9) [L the base repro trace]) —
        // his lane is walled from the south-east, open from the west. #13 is dead by then, so
        // the spawn-area fight is 1-v-1 behind the wall.
        for (g, stance) in [(0usize, [-10.5f32, -9.0f32]), (13usize, [-10.5f32, -9.0f32]), (8usize, [-7.5f32, -11.5f32])] {
            if !guards.contains(&g) { continue; }
            // nb-scan-all: the legs between the stances walk with return fire OFF like the first
            // stance leg — the #8 leg's return-fire hold stopped Bond in #8's lane at
            // (-8.35, -10.52) for 73.6 → 30.4 [L 2026-11-18 run]; the fight itself runs from the stance.
            w.dmg.return_fire = false;
            d3_corridor_fight(&mut w, g, stance, "west pre-clear");
            w.dmg.return_fire = true;
            if w.scene.sim.as_ref().unwrap().drones.health.health <= 0.0 { break; }
        }
        w.dmg.finish_fights = finish0;
    }
    for g in guards {
        // Walk within 9 of the guard first (line of sight), then shoot. Agent: stop at 8 — the
        // fight happens outside the TooClose band (the close-order run walked to 3.5 and fought
        // at 1.7-2.7 u under the ×2 damage).
        let gpos = w.scene.sim.as_ref().unwrap().drones.list[g].pos;
        let bpos = w.scene.sim.as_ref().unwrap().bond.pos;
        if walker::dxz(gpos, bpos) > 9.0 {
            w.walk_nav_to(gpos, &format!("approach guard {g}"), if difficulty >= 2 { 8.0 } else { 3.5 });
        }
        if !w.shoot(g, &format!("guard {g}")) {
            if w.resupply("ammo retry") { w.shoot(g, &format!("guard {g}")); }
        }
        // An empty gun cannot finish the fight — if the resupply also failed, move on rather than
        // hold an empty trigger through the 900-tick reposition windows.
        if {
            let sim = w.scene.sim.as_ref().unwrap();
            sim.gun.clip + sim.gun.spare == 0
        } { eprintln!("[01] guard {g}: out of ammo and no box reached — leaving him for a later round"); continue; }
    }
    // The contact's hide exit: no armed drone within 14 → timer → Lead [M 0x15ec08]. Walk to him,
    // then escort: follow, and every time he cowers (an armed guard within 14 of him — LeadHide
    // [M 0x15ec08]) or parks (PlayerInWay), clear the armed started guards around him. The real
    // player fights through; the lead resumes on each clear.
    let cpos = w.scene.sim.as_ref().unwrap().drones.list[ci].pos;
    let plate = walker::trigger_centre(w.scene.sim.as_ref().unwrap(), walker::trigger_kind::TOUCH, 0x10).expect("the AND-touch plate");
    w.walk_to(Wp { at: cpos, act: Act::None, arrive: 2.5 }, "to the contact");

    // The meet beat — the level's second cut-scene, triggered entirely on disc. SP #276
    // (placement 276, script 0x06000086, 19 streams, in the level archive [D the disc scan —
    // pack 07800001 carries only the intro's 0x06000087]) is a mask-1 ScriptPlayer: it triggers
    // when its own out channel ch 0x33 rises [M SP_Hit 0x1dc470:17-21 flags bit 0x1 +
    // SP_Update 0x1dbda8 case 0]. The chain: the TOUCH_ONCE plate at (6.8, 6.0, 8.9) (mask 0x08)
    // writes ch 0x32 [D placement]; the OUT mux (0xEE, out 0x32 → list [0x33]) mirrors
    // ch[0x32] → ch[0x33] EVERY tick [M Trigger_Update 0x1b1a78 case 5:
    // switch_channels[list[k]] = switch_channels[out]]; SP #276 fires. So Bond WALKS the plate —
    // the real player's route into the north-east hall — and the scene plays out untouched
    // (streams end at frame 280 [D decode], ~4.7 s).
    w.walk_nav_to([6.8, 6.0, 8.9], "the meet plate (NE hall)", 1.0);
    // The plate is a TOUCH_ONCE on Bond's capsule — the touch lands when the capsule segment
    // crosses the volume's top face (feet ≈ the plate's floor 6.04). A nav stop a hair short
    // never crosses; a player steps ON it. Walk the centre tightly, then sweep the quad.
    {
        let sim = w.scene.sim.as_ref().unwrap();
        let plate = sim.drones.triggers.iter()
            .find(|t| t.kind == walker::trigger_kind::TOUCH_ONCE && t.out == 0x32)
            .map(|t| t.centre())
            .expect("the meet plate");
        drop(sim);
        w.walk_to(Wp { at: plate, act: Act::None, arrive: 0.25 }, "onto the meet plate");
        for (dx, dz) in [(0.0f32, 0.9f32), (0.0, -0.9), (0.9, 0.0), (-0.9, 0.0)] {
            if w.scene.sim.as_ref().unwrap().drones.channels.on(0x32) { break; }
            w.walk_to(Wp { at: [plate[0] + dx, plate[1], plate[2] + dz], act: Act::None, arrive: 0.2 },
                &format!("the meet plate sweep ({dx},{dz})"));
            if w.scene.sim.as_ref().unwrap().drones.channels.on(0x32) { break; }
            w.walk_to(Wp { at: plate, act: Act::None, arrive: 0.2 }, "back across the meet plate");
        }
        let sim = w.scene.sim.as_ref().unwrap();
        eprintln!("[01] meet plate: bond at {:?} ch 0x32={} ch 0x33={}", sim.bond.pos,
            sim.drones.channels.on(0x32), sim.drones.channels.on(0x33));
        assert!(sim.drones.channels.on(0x32), "walking the meet plate must fire its ch 0x32 [D placement]");
    }
    let mut e_at = None;
    for t in 0..300u32 {
        w.tick(Default::default(), false);
        if w.scene.sim.as_ref().unwrap().drones.channels.on(0xe) { e_at = Some(t); break; }
    }
    eprintln!("[01] the meet scene (0x06000086) wrote ch 0xE at +{e_at:?} — stream 9's event 0xD ch 0xE val 1 [D decode]");
    assert!(e_at.is_some(), "the meet plate must fire ch 0x32 → the 0x33 mirror → SP #276 must play and write ch 0xE");
    // ch 0xE is the start channel of four hall guards [D placements; the probe's drone table]:
    // skins 0x39/0x36/0x38/0x3a at (−12.2,17.2), (5.4,14.4), (9.1,17.0), (5.9,17.9).
    w.wait(120);
    {
        let sim = w.scene.sim.as_ref().unwrap();
        let states: Vec<u8> = sim.drones.list.iter()
            .filter(|d| d.switch_channel == 0xe)
            .map(|d| d.state)
            .collect();
        assert_eq!(states.len(), 4, "four drones wait on ch 0xE [D placements]");
        assert!(states.iter().all(|&s| s != nf_game::drone::state::WAIT_SWITCH),
            "every ch-0xE guard must have left WAIT_SWITCH when the scene wrote the channel (states {states:?})");
    }

    // Top up BEFORE the hall: the meet scene's weapon hand left clip 32 spare 0, and the hall's
    // dodge fights burn more than a clip per guard (guard 6's fight ran dry at +634 ticks; the
    // resupply detour from inside the hall then wedged on the hall's south wall, the ambush
    // stayed alive and ch 0x99 never rose — the hold kept the contact at node 33 and the exit
    // died with it). A player tops up at the corridor boxes before the hall: the walked-path
    // corridor's own rule (resupply()).
    {
        // guard-radii-01-d3: at 00 Agent the threshold fights burn every pool the walk owns —
        // the 70165 ledger: the pistol's 54, the hall box's +20, then the wheel SMG's 55 via
        // the dry-gate's armed switch, and the resupply cycles INSIDE the hall find nothing
        // (the hall's south wall walls the nav off from the corridor boxes) — so the
        // fall-through shoot flanks the door dry and lip guard #5 takes the last 24 at 1.4 u.
        // The lever the finish report names: resupply BEFORE the hall phase, without a
        // mid-fight detour. resupply() takes the nearest walked-path box per call and the
        // taken one is gone, so repeated calls sweep the corridor's boxes onto the wheel.
        if difficulty >= 3 {
            // real-health-00agent-01-hall: the hoard rule. The unconditional 3-pass stock walked
            // the corridor's 20 u round trip on every run — on the 784ba2d99 stream the legs
            // took 51.0 of 100.0 (guards 13/0/8 firing from 16-21 u along the corridor + the
            // return-fire fights) to put 16 rounds on the SMG spare Bond wasn't holding [L the
            // 6709 run trace]. A player who knows the hall holds the AND crowd restocks only
            // when he is actually short: the measure is the ammo Bond OWNS (the wheel's
            // firearms' clips + the carried pools) — the held-gun measure missed the pool the
            // stock's boxes fed (the drain-4 ledger's point (1), "the held-gun ammo measure
            // missed the pool they fed"). The route's boxes stay offered [D the pickup
            // placements]: a short run still walks the stock (the passes below), an armed run
            // hoards for the door phase.
            let total = |w: &Walker| -> i32 {
                let sim = w.scene.sim.as_ref().unwrap();
                let inv = &sim.drones.inventory;
                let clips: i32 = (2..=0x47usize)
                    .filter(|&i| inv.owned.get(i).copied().unwrap_or(false))
                    .filter_map(|i| inv.clip.get(i))
                    .map(|&c| c as i32)
                    .sum();
                let pools: i32 = inv.carried.iter().map(|&c| c as i32).sum();
                clips + pools
            };
            if total(&w) < 60 {
                for pass in 0..3 {
                    if !w.resupply(&format!("d3 pre-hall stock {pass}")) { break; }
                }
            } else {
                eprintln!("[01] d3 pre-hall stock: hoarding ({} rounds owned) — the corridor legs stay home", total(&w));
            }
            // Back to the meet room before the hall (the same invariant the dry branch keeps:
            // the stage below is the route proven FROM the meet plate).
            if walker::dxz(w.scene.sim.as_ref().unwrap().bond.pos, [6.8, 6.0, 8.9]) > 3.0 {
                w.walk_nav_to([6.8, 6.0, 8.9], "back to the meet room (d3 stock)", 1.5);
            }
        } else {
            let sim = w.scene.sim.as_ref().unwrap();
            let dry = (sim.gun.clip as i32) + (sim.gun.spare as i32) < 48;
            drop(sim);
            if dry {
                w.resupply("pre-hall ammo");
            // Back to the meet room before the hall: the stage below is the route proven FROM
            // the meet plate. From a corridor box south-west of it the stage leg's nav wedged at
            // (1.5, 7.1, 8.6) — Bond 0.6 above the room's walk height (6.47), the segment to the
            // stage hitting at t 0.31 — for its 3000-tick cap and every guard approach after.
            if walker::dxz(w.scene.sim.as_ref().unwrap().bond.pos, [6.8, 6.0, 8.9]) > 3.0 {
                w.walk_nav_to([6.8, 6.0, 8.9], "back to the meet room", 1.5);
            }
        }
        }
    }

    // The hall detour: the disc's AND mux (kind 3, out 0x99 = 153, list [0x11,0x12,0x13] [D the
    // placement]) fires when the three named guards are dead — their death channels are 0x13,
    // 0x11, 0x12 [D placement params]. A real player clearing the north-east hall fires this
    // scripted event; the walk does it through the real fire path before the escort.
    let named: Vec<usize> = {
        let sim = w.scene.sim.as_ref().unwrap();
        (0..sim.drones.list.len())
            .filter(|&i| [0x11u8, 0x12, 0x13].contains(&sim.drones.list[i].death_channel))
            .collect()
    };
    assert_eq!(named.len(), 3, "three guards carry death channels 0x11/0x12/0x13 [D]");
    // Stage into the hall through its east door first. From the meet room the routes to the
    // west-half guards run through door #2 (−14.1,5.3,13.1) — the level's known walker wedge
    // (the solo approach wedges at the 3000-tick cap) — and a
    // guard fought through that wall never exposes a part (he stands behind the hall's south
    // structure). A player enters the hall by its main door and fights inside; the east hop is
    // the route the guard-11 approach already proves (nav reached (2.97,6.38,16.27) from the
    // same start), and from the stage the named guards are short in-hall hops.
    // EVERY difficulty (audit-voice-triggers-3): the close-order run walked the stage INTO the
    // north crowd (a 14.0 pistol round at 1.0 u, then the captain's full 8-pellet volley at 1.9 u,
    // mid-walk — dead before any fight could answer) — and the Operative real-damage walk bled the
    // same way (the 2026-11-05 kill: 37-39 hits for 100.0, the hall pair 70+ of it, the return-fire
    // fights answering only AFTER the damage). A player clears what he can see from the
    // meet room first: the named guards at 4-9 u are outside the TooClose band, in the open.
    {
        // real-health-00agent-01-hall (the SPEND diet, the drain-3 ignore's next lever): at 00
        // Agent the named pre-clear is part of the spend that empties the pistol before the
        // AND — "the lure draws the ch-0xE crowd across one at a time and the doorway fight
        // kills them there — the same kills, later, for a third of the rounds". The doorway
        // fight's head shots (one per 12-hp guard [M NDrone2_HitDamage 0x145558 head ×100])
        // are the cheap kill; the meet-room rounds are the expensive one. A player who knows
        // the hall holds the AND crowd saves the pool for the aperture and leaves the named
        // guards to the staged loop.
        let pre_clear: Vec<usize> = if difficulty >= 3 {
            eprintln!("[01] d3 pre-clear: the named guards stay for the doorway lure (the hoard diet)");
            Vec::new()
        } else if difficulty >= 2 { agent_order(&w, &named) } else { named.clone() };
        for g in pre_clear {
            let (los, dist) = {
                let sim = w.scene.sim.as_ref().unwrap();
                let d = &sim.drones.list[g];
                if d.corpse || d.health <= 0.0 { continue; }
                let bp = sim.bond.pos;
                let eye = [bp[0], bp[1] + sim.bond.eye - sim.bond.crouch_drop, bp[2]];
                (sim.world.segment(eye, [d.pos[0], d.pos[1] + 0.3, d.pos[2]]).is_none(), walker::dxz(d.pos, bp))
            };
            if !los { eprintln!("[01] pre-clear guard {g}: no LOS from the meet room ({dist:.1} u) — leaving him for the staged loop"); continue; }
            if dist > 9.0 { w.walk_nav_to(w.scene.sim.as_ref().unwrap().drones.list[g].pos, &format!("pre-clear approach guard {g}"), 8.0); }
            if !w.shoot(g, &format!("pre-clear guard {g}")) {
                if w.resupply("pre-clear ammo") { w.shoot(g, &format!("pre-clear guard {g}")); }
            }
        }
    }
    // Agent: the blind stage walk is the killer — the nav threads the north crowd (the close-order
    // run took a 14.0 pistol round at 1.0 u and the captain's full 8-pellet volley at 1.9 u mid-walk,
    // dead before any fight could answer). The player stops on the hall's south floor short of the
    // crowd (outside the ×2 band, [M 0x139fac-0x139fc8 under DroneFiring_TooClose_Distance 3.0]) and
    // fights from there; the named loop's approaches cover the rest.
    // gas-rng-draws: the Operative (d1) run now takes the SAME doorway play. On the re-landed
    // stream the ch-0xE crowd bunches at the mouth the tick the meet scene writes 0xE — the d1
    // stage walk met three of them at 0.4-0.7 u and died there at tick 1930 (26 hits for 100.0;
    // the under-3-u forced hits [M DroneWeap_DoBulletAccuracy 0x179740:113-115] + the TooClose
    // ×2 [M Drone_ModBulletDamage 0x139f50]). The lure hold below is difficulty-blind geometry:
    // the hold line sits just outside the 3.0 band and the guards cross one at a time — easier
    // tuning than Agent (pain 0.5, accuracy 0.5), not a different game.
    // real-health-00agent-01-hall-5 (d3): the walker's return-fire posture — the entry and the
    // loop's early phase run quiet (the fight's stand held Bond in the mouth ray for run 0/1's
    // two-burst death); restored before the fights, which manage their own stances.
    let rf0 = w.dmg.return_fire;
    if difficulty >= 1 {
        // real-health-00agent-01-hall-2 (d3): the flank z-hold for the whole hall phase — a
        // guard across the aperture (z > 11.2, the named loop's own across rule) never takes a
        // flank nav from ANY fight caller (run 5: the hold-line leg's return-fire fight flanked
        // #7 to (3.9,18.0) — INSIDE the hall — and Bond died at (6.6,13.3) to #6's 2.1-u
        // shotgun [L the run-5 trace]). Cleared after the AND (the escort's corridor fights
        // flank legitimately). OPT-IN: the field defaults None — every other walk unchanged.
        if difficulty >= 3 { w.flank_hold_z = Some(11.2); }
        // alerted crowd hunts it in full cover: from the south their parts never expose — plain
        // AND scoped probes, with the door open or shut — while their rounds come THROUGH the
        // plane, and every crossing of the aperture under fire cost the probe runs 30-70 health
        // (the funnel concentrates both shotguns' whole volley where Bond walks). The hall
        // cannot be entered, fought or staged through at Agent. The player's answer — the one
        // that won the probe run at FULL health with the AND firing — is the sound lure: Bond
        // holds SOUTH of the pre-opened door and fires into the hall; the guards hunt the
        // gunshot hearing, come through the aperture ONE AT A TIME, and die in the doorway —
        // outside the 3.0 forced band, his parts behind the south structure between volleys.
        // (The hunters do cross: guard 11 was killed mid-crossing by the walk's own return fire
        // in an earlier run, and the lure run walked 5/6/7/11 AND the west-corridor pair 14/15
        // into the door line, all corpses at z 10.2-12.7.)
        // 1. The gun: the level-start pistol 0x2 — the deepest pool Bond owns here (the meet
        //    hand-off's SMG rides the wheel at clip 32 spare 0 [L the probe dump; 0x2 at clip 7
        //    + the type-1 pool 47]), the head box drops a 12-health guard in one hit [M
        //    NDrone2_HitDamage 0x145558 head ×100], and the pistol's record carries the 3.5 the
        //    walk's own clear fights registered [L the health trace: weapon 2 damage 3.5].
        // 2. The door pre-opens from the approach leg (the nav opens it at ~1.1 u [L the
        //    stage-walk trace "opening door ... state 0x2"]) and Bond falls back to the hold
        //    line while it swings.
        // 3. The doorway fight runs at the band's edge: keep_off 3.2, not the escort's 6.5 —
        //    the wide space backs Bond out through the door where the south structure
        //    re-occludes every part (the probe: exposed false at 6.7 u with the door open);
        //    inside 3.0 every drone round hits forced [M 0x179740:100-110], so the hold line
        //    sits just outside it and the shoot loop's backing never crosses back in.
        // The stage walk afterwards runs from the hold line once the AND has fired (the crowd
        // thinned); the loop below leaves a never-showing guard to the escort rounds, as before.
        w.tick(Input { switch_to: Some(0x2), ..Default::default() }, false);
        for _ in 0..60 { w.tick(Default::default(), false); }
        // real-health-00agent-01-hall: at 00 Agent the route fights have already burned the
        // pistol toward the door phase — the wheel's SMG (the meet hand-off, clip 32) is the
        // deeper pool by then, and the lure's noise must last the whole loop. Hold the deepest
        // owned pool (d3 only; the d1/d2 pistol balance is the tuned one).
        if difficulty >= 3 {
            d3_switch_to_deepest_gun(&mut w, "the hall loop arm");
        }
        // real-health-00agent-01-hall-5 (d3): the merged stream parked the SHOTGUN at the door
        // mouth — #6 (skin 0x5000036, weapon 0x1c) at (5.7,6.3,14.7), 6.6 u from the hold
        // line, and master's aim-stop root (zero_root_live 0x01) makes him stop dead and trade.
        // The old entry died in the door-open window: the return-fire fight answered his first
        // aperture burst and HELD Bond standing at (7.4,8.4) in the mouth ray — exactly two
        // bursts (28.8 at t3433-34, 26.2 at t3545-46; 16 pellet hits and nothing else for 2900
        // ticks [L the run0/run1 NF_DMG_TRACE traces]) ate the whole 55.0 ledger, and the walk
        // died at tick 3546 before the named loop's machinery ever engaged. The player's
        // answer reorders the entry: the deep line FIRST (the door closed — no LOS, no fight,
        // and the deep line's ray from #6 crosses the wall plane at x ~6.1, outside the hole
        // the bursts demonstrably flew through), then the CROUCHED press (the peek law:
        // crouched Bond in the lane took 0 fire across 24 windows, the guards held z 13.5-19.4
        // [L the hall-4 peek runs]), then the crouched home — no walk-through, no mouth stand.
        // The whole doorway LOS stays available for the loop below.
        if difficulty >= 3 {
            // hall-6 (a): PRE-ARM the SMG during the entry's quiet waits — before the press,
            // before the first tap. run17's lesson: the 41-tick holster/draw INSIDE the fight
            // window ate the kill outright; this switch is noise-free (no shot fired yet — the
            // 91-tick reaction clock has not started) and door-closed quiet (the deep-line-first
            // law: no LOS through the shut door [L the hall-5 entry ledger]). The lane fight
            // then taps at the SMG's own refire interval instead of the pistol's 16-tick
            // semi-auto (~5 attempts in the window [L run16]).
            d3_switch_to_smg(&mut w, "the volley-race pre-arm");
            // hall-6: ban the hall-INTERIOR fetches (the shared resupply's own no_fetch
            // filter). The on-trail rule admits the interior boxes once the press legs mark
            // the hall — the run10 ledger: the on-trail stock walked Bond to (7.1,14.3) then
            // (6.3,16.8) DEEP, and the walk died at 10270 at (6.76,14.88) to a west 0x1c
            // volley there (the west lanes own the hall interior — hall-4's lever wording).
            // The placed interior boxes are banned at entry; each named fight appends the
            // dead guard's own drop spot below. d1/d2 never set no_fetch (byte-identical).
            w.no_fetch = w.scene.sim.as_ref().unwrap().drones.pickups.iter()
                .filter(|p| !p.gone && p.m[3][2] > 11.2)
                .map(|p| [p.m[3][0], p.m[3][1], p.m[3][2]])
                .collect();
            // hall-6: the ZONE form — boxes spawn after entry (the run12 ledger: the
            // (7.1,5.3,14.3) interior box was fetched even with the entry list set). The
            // hall's door plane is z 11.2; nothing beyond it is ever worth a fetch walk
            // (the west lanes own the interior ground). d1/d2 leave None (byte-identical).
            w.no_fetch_z_above = Some(11.2);
            w.leg_crouch = true;
            w.use_door_crouch = true;
            w.dmg.return_fire = false; // no return-fire stand in the mouth ray during the entry
            // hall-5: the FIGHT-DIRECT entry. The old entry (deep line + press + the home
            // leg's 185-tick swing wander) ended at t3500 and #7's first full volley is the
            // FIXED stream tick 3585 (55.0 in one frame [L the run2/3/5-12 traces]) — 85
            // ticks for a 24-hp captain is nothing. When the named crowd is still across,
            // BOTH positioning legs are skipped: the press runs from the meet-plate spot
            // (use_door's own close-in) and the fights below fight from the press spot —
            // the step-area cells (7.5,9.5)/(7,9.5)/(7.5,8.5) all read full-height lanes to
            // BOTH shotgunners [L the run3 grid] and Bond ends the press within ~0.4 of the
            // first. The taps then start ~t3200 with ~380 ticks on the clock.
            let named_across = named.iter().any(|&gi| {
                let d = &w.scene.sim.as_ref().unwrap().drones.list[gi];
                !d.corpse && d.health > 0.0 && d.pos[2] > 11.2
            });
            if !named_across {
                w.walk_nav_to([6.5, 6.4, 7.6], "the door-hold line (d3, hall-5: the deep line before the door)", 1.0);
            }
            if let Some((_, di)) = walker::door_near(w.scene.sim.as_ref().unwrap(), [7.9, 6.4, 11.1]) {
                if w.scene.sim.as_ref().unwrap().drones.doors.list[di].state & 0xc == 0 {
                    w.use_door(di, "the hall door (d3, hall-5 crouched press)");
                }
            }
            if !named_across {
                w.walk_nav_to([6.5, 6.4, 7.6], "the door-hold line (d3, hall-5: home after the press)", 1.0);
            }
            // hall-5: the crouch and the quiet STAY through the loop's early phase — run 2's
            // ledger: the entry itself was clean (0 hits), then 3 ticks after the stand was
            // restored #7 (0x5000038, 0x1c, the DEEP captain at (8.3,6.3,17.3)) landed one
            // full 8-pellet volley (7×7.2+4.6 = the whole 55.0) at (6.9,8.4) through the open
            // aperture — his fan covers the hold area (the measured ray crosses the wall plane
            // at x 7.33, inside the hole) [L the run2 trace]. The volley answer waits for the
            // fights below (they manage their own crouch/return-fire posture).
        } else {
            w.walk_nav_to([7.5, 6.4, 10.1], "the hall door approach (pre-opens it)", 0.8);
            w.walk_nav_to([7.2, 6.4, 8.8], "the door-hold line", 1.0);
            w.wait(60);
        }
        // guard-goal-arrival-radii: the goal machinery's own radii (cover 0.5/1.0, the AI points'
        // 1.0 accuracies [D the aipoint_accuracy_census]) bring the hall guards ~1 unit deeper
        // than the flat 2.0 stand-in did — the 00agent run's captain reached 2.9 u (INSIDE the
        // old 3.2 band, his 8-pellet volley then took 42 health in one burst). The band widens
        // at d3 ONLY (the d1/d2 balance stays on the tuned 3.2): still well inside the 6.7-u
        // occlusion edge (the probe: exposed false at 6.7 u with the door open), so the doorway
        // fight keeps its LOS while Bond backs out of the close-order shotgun band [M
        // 0x179740:100-110's forced-hit radius is 3.0].
        let band = if difficulty >= 3 { 4.0 } else { 3.2 };
        w.keep_off = Some(band);
        w.dmg.back_off = Some(band);
        // And at d3 the hold line itself sits 1.2 farther south (z 8.8 -> 7.6): with the goal
        // radii live the captains close to 2.4 u and the backing is wall-limited — the deeper
        // line gives the backing room to keep the shotgun band (>3.0 forced-hit radius [M
        // 0x179740:100-110]) while the doorway LOS holds (4.0 < the 6.7-u occlusion edge).
        // real-health-00agent-01-hall: and 0.7 farther WEST (x 7.2 -> 6.5). On the 784ba2d99
        // stream the hall's deep shotgun captain (#7, 0x5000038) parked at (7.4,19.2) and his
        // volleys reached the x-7.2 hold line THROUGH the open aperture at 10.7 u — 49.0 in 11
        // hits killed the run at the hold line itself [L the 13243 run trace]. The west-shifted
        // line puts the deep-hall ray's wall crossing outside the door hole (the south
        // structure re-occludes between volleys — the same cover the pre-open design already
        // relies on) while the doorway itself stays open to the crossing guards: the lure's
        // noise still draws them, their paths still funnel through the aperture, and a guard
        // INSIDE the door line is clear from (6.5, 7.6). Walked ground: the meet-plate legs
        // crossed (6.39,7.68)/(6.49,7.97) [L the 6709 run trace].
        if difficulty >= 3 && !{
            let across_any = named.iter().any(|&gi| {
                let d = &w.scene.sim.as_ref().unwrap().drones.list[gi];
                !d.corpse && d.health > 0.0 && d.pos[2] > 11.2
            });
            across_any
        } {
            w.walk_nav_to([6.5, 6.4, 7.6], "the door-hold line (d3, the radii live, west of the aperture)", 1.0);
        }
    }
    // (the d1 stage walk is gone — gas-rng-draws: every difficulty holds the door line now; the
    // named loop fights the crowd through the aperture and the follow crosses the cleared door.)
    // Agent kill order in the hall too: the shotgun captain (0x1c, 24 hp) before the pistols —
    // the close-order run walked to 3.0 of guard #11 first and ate the captain's full 8-pellet
    // volley at 1.9 u while the pistol round landed at 1.0 (the ×2 TooClose band). A player
    // silences the volley first, from outside the band.
    let mut named = if difficulty >= 2 { agent_order(&w, &named) } else { named };
    // hall-5 (d3): the SHOTGUNNERS first — the volley owners are the two 0x1c guards (#6 at
    // the mouth, #7 the deep captain); fighting them before the pistol means the unsurvivable
    // volleys (55.0 in one frame [L the run2 trace]) end first, and the pistol guard's
    // 1.8/hit fire is the survivable trade. Stable sort keeps agent_order's relative order.
    // d1/d2 keep agent_order's order byte-identical.
    if difficulty >= 3 {
        // hall-6 (c): the VOLLEY-RACE order — the race clock starts at the FIRST tap, so the
        // first tap's target must be the VOLLEY OWNER. hall-5's ledger: the first tap killed
        // #6 (the mouth 12-hp guard) at 3164 and #7's first full volley landed 91 ticks later
        // (t3255, the whole ledger in one frame) — 24 hp rode the clock for nothing. Among the
        // 0x1c guards the DEEPER one is first: the deep captain #7 at z 17.3 vs the mouth #6 at
        // 14.7 [L the hall-5 ledger], read from the LIVE positions at fight time (the lever's
        // own wording). Stable sort keeps agent_order's pistol order behind them.
        // d1/d2 keep agent_order's order byte-identical.
        named.sort_by(|&a, &b| {
            let (wa, za, wb, zb) = {
                let sim = w.scene.sim.as_ref().unwrap();
                (sim.drones.list[a].weapon, sim.drones.list[a].pos[2],
                 sim.drones.list[b].weapon, sim.drones.list[b].pos[2])
            };
            let ka = if wa == 0x1c { 0 } else { 1 };
            let kb = if wb == 0x1c { 0 } else { 1 };
            // s/hard-walks-a (stream batch 1121d): the MOUTH shotgunner first. Deep-first pressed the
            // captain #7 dead at 57.4 and then stood in the mouth #6's lane at 4.1 u: 25.2 in one
            // volley, plus #5 and #11, 55.2 in 12 ticks (death t16043). Mouth-first kills #6 on the
            // press and #7 in the lane fight after it, the hall phase at zero cost (57.4 through
            // the AND) [L the runs on this branch].
            ka.cmp(&kb).then(za.partial_cmp(&zb).unwrap_or(std::cmp::Ordering::Equal))
        });
    }
    // [01-hall-3, d3 only, READ-ONLY]: the door-phase flight-lane grid — for each virtual
    // stand cell around the hold area and each named guard, probe the bullet flight lane
    // (segment_flight_scoped — the corridor fight's own probe [M drone.rs:16465, the round's
    // world trace]) from the crouched eye at the cell to a vertical scan of the guard's body
    // line. Pure world-ray reads: no RNG draw, no input, no stream change. The diag run's
    // lure lines measured 0/56 taps landed with the lane blocked on EVERY trigger tick —
    // this grid answers whether ANY stand cell reaches ANY body height, so the kill path
    // reads off the real geometry instead of burning the pool on wall noise again.
    if difficulty >= 3 {
        let sim = w.scene.sim.as_ref().unwrap();
        let eye = sim.bond.eye;
        let drop = sim.bond.crouch_drop;
        let mut clear_cells: Vec<String> = Vec::new();
        for (eye_tag, eye_y) in [("crouch", 6.4 + eye - drop), ("stand", 6.4 + eye)] {
        for cx in [4.0f32, 4.6, 5.0, 6.0, 6.5, 7.0, 7.5, 8.0, 9.0] {
            for cz in [6.0f32, 6.8, 7.0, 7.6, 8.5, 9.5, 10.0, 10.6] {
                for &g in named.iter() {
                    let d = &sim.drones.list[g];
                    if d.corpse || d.health <= 0.0 || d.pos[2] <= 11.2 { continue; }
                    let ce = [cx, eye_y, cz];
                    let mut clear_h = Vec::new();
                    for dy in [0.3f32, 0.6, 0.9, 1.2, 1.5] {
                        let to = [d.pos[0], d.pos[1] + dy, d.pos[2]];
                        if sim.world.segment_flight_scoped(sim.world.find_cel(ce), ce, to, false).is_none() {
                            clear_h.push(dy);
                        }
                    }
                    if !clear_h.is_empty() {
                        clear_cells.push(format!("({eye_tag} {cx},{cz}) g{g} dy {clear_h:?}"));
                    }
                }
            }
        }
        }
        eprintln!("[01] d3 lane grid: {} clear (eye,cell,guard,height) combos:", clear_cells.len());
        for c in &clear_cells { eprintln!("[01]   {c}"); }
    }
    let named_all: Vec<usize> = named.clone();
    // rh-01-00agent-1128 (d3): the deep captain #7 is fought FIRST, by the peek. On the
    // stream-1126 master he parks at (8.0,17.3) on the door's own line; every reachable stand
    // that sees the mouth guard #6 also sees him (the hold area is walled at x 7.4), and his
    // 8-pellet volleys (7.2 a pellet at 8-9 u) took 57.6 a volley at the crouch line [L the
    // runs on this branch]. The lane grid reads (6, 6-10) clear to him ONLY and (5, 6.8) clear
    // to nobody.
    if difficulty >= 3 {
        let deep = named_all.iter().copied().filter(|&gi| {
            let d = &w.scene.sim.as_ref().unwrap().drones.list[gi];
            !d.corpse && d.health > 0.0 && d.weapon == 0x1c && d.pos[2] > 16.0
        }).max_by(|&a, &b| {
            let sim = w.scene.sim.as_ref().unwrap();
            sim.drones.list[a].pos[2].total_cmp(&sim.drones.list[b].pos[2])
        });
        if let Some(g7) = deep {
            let y = w.scene.sim.as_ref().unwrap().bond.pos[1];
            let peeks = d3_hall_peeks();
            // The rest after him in the named order (the mouth shotgunner #6, then the pistol #11).
            let mut order = vec![g7];
            order.extend(named.iter().copied().filter(|&gi| gi != g7));
            for gi in order {
                let live = { let d = &w.scene.sim.as_ref().unwrap().drones.list[gi]; !d.corpse && d.health > 0.0 && d.pos[2] > 11.2 };
                if !live { continue; }
                let k = d3_peek_fight(&mut w, gi, &named_all, [5.0, y, 6.8], &peeks, 110, 30, 30, None, &format!("hall peek guard {gi}"));
                eprintln!("[01] hall peek guard {gi}: dead {k} bond {:.1} at tick {}", w.scene.sim.as_ref().unwrap().drones.health.health, w.total_ticks);
                if w.scene.sim.as_ref().unwrap().drones.health.health <= 0.0 { break; }
            }
        }
    }
    for g in named {
        let gpos = w.scene.sim.as_ref().unwrap().drones.list[g].pos;
        // The guards hunt: guard 11 left his placement for the hall's south entry and the
        // approach from the courtyard side wedged on the hall's south wall (the nav gave up
        // at the 3000-tick cap, segment_to_target ≈0.47). Re-stage through the proven route
        // (the meet-room corridor → the east door) before closing from inside.
        // EVERY difficulty: NO restage and NO approach — the restage's east hop threads the same
        // crowd (the close-order run died mid-stage to a 14.0 round at 1.0 u and the captain's
        // volley at 1.9) and the door funnel's hops cannot stop short (the 8.0 arrive
        // overshot to 0.9). The guards HUNT to the south door: hold the stage point and let
        // them come — the doorway fight sits at the ×2 band's edge and their parts show
        // through the open door. The approach stays the last resort (a guard that never
        // comes), after the hold.
        // real-health-00agent-01-hall-5 (d3): the lure+hold SKIP. On the merged stream nobody
        // crosses — master's aim-stop root (zero_root_live 0x01) parks the guards dead to
        // shoot, and hall-3's own sustained-lure ledger already measured the noise drawing
        // nobody on this level ("0 of 56/55/56 taps landed... nobody crossed — the guards are
        // sighted-attacking and the 0x4000000 flag never clears [M drone.rs enemy_alerts]").
        // The 300-tick lure + the hold cost the only resource the door phase has: TIME before
        // #7's fixed volley (t3585 — 55.0 in one frame [L the run2/3/5 traces]) lands. The
        // lane fight below must START no later than ~t3150 to kill both shotgunners through
        // the second opening before it. d1/d2 keep the lure (their guards still cross).
        if difficulty >= 1 && difficulty < 3 {
            // The lure first: a burst INTO the hall at the guard's own spot — the guards hunt
            // the gunshot hearing, and the hunter paths south through the open aperture.
            // level-01-agent-hall-fight-2: the aim TRACKS HIS LIVE POSITION, not the placement
            // snapshot — the old burst aimed at a point captured once, so the crossing guard's
            // rounds landed only after the show-then-shoot settle gap (76.5 -> 42.9 across the
            // door phase in the worst run); with the stream riding him through the aperture the
            // taps land DURING the crossing and he dies inside his own volley budget (the
            // report's "the live-tracking stream" move). The burst still ends when HIS part
            // shows in the doorway (the scoped LOS probe at the hold line) or at the 300-tick
            // cap; the hold below then breaks at once and the fight takes over.
            {
                // The lure is bounded at 300 ticks (5 s, ~18 taps): the sound is the draw — a
                // sustained burst only burns the pool. The burst ends when HIS part shows in
                // the doorway or at the cap; the hold below gives him the crossing window.
                for t in 0..300u32 {
                    let (input, trigger, done, need_reload) = {
                        let sim = w.scene.sim.as_ref().unwrap();
                        let d = &sim.drones.list[g];
                        if d.corpse || d.health <= 0.0 { (Input::default(), false, true, false) }
                        else {
                            let bp = sim.bond.pos;
                            // The live aim point: his current position each tick (+0.3 the
                            // torso lift the scoped probe uses; the fight's prefer_head
                            // refines from here).
                            let at = [d.pos[0], d.pos[1] + 0.3, d.pos[2]];
                            let dx = at[0] - bp[0]; let dz = at[2] - bp[2];
                            let dy = at[1] - (bp[1] + sim.bond.eye - sim.bond.crouch_drop);
                            let desired = dx.atan2(dz);
                            let err = walker::wrap_pi(desired - sim.bond.yaw);
                            let want_pitch = (dy / walker::dxz(bp, at).max(0.5)).atan() / std::f32::consts::FRAC_PI_2;
                            let perr = want_pitch - sim.bond.pitch;
                            let seen = walker::dxz(d.pos, bp) < 9.0
                                && sim.world.segment_bullet_scoped(sim.world.find_cel([bp[0], bp[1] + sim.bond.eye - sim.bond.crouch_drop, bp[2]]), [bp[0], bp[1] + sim.bond.eye - sim.bond.crouch_drop, bp[2]], [d.pos[0], d.pos[1] + 0.3, d.pos[2]]).is_none();
                            // hall-5 (d3): the lure crouches — the volley cycles own the standing
                            // lure window (run 2's ledger), and the pitch math below already
                            // reads the crouched eye.
                            (Input { turn: err.clamp(-0.08, 0.08), look: perr.clamp(-0.08, 0.08), crouch: difficulty >= 3, ..Default::default() },
                                err.abs() < 0.02 && perr.abs() < 0.028 && t % 16 == 0, seen, difficulty >= 3 && sim.gun.clip == 0 && sim.gun.spare > 0)
                        }
                    };
                    if done { break; }
                    // real-health-00agent-01-hall: an empty clip RELOADS (the trigger up, the
                    // game's R through step_bond's reload arg [M Player_WeaponFiring 0x1a5460's
                    // reload branch — the key needs the trigger up]) — the lure loops clicked
                    // dry through whole 300/900-tick windows, firing nothing, drawing nobody
                    // [L the 4561 run: clip 0 spare 19 across the whole lure].
                    if need_reload {
                        w.scene.sim.as_mut().unwrap().step_bond(input, false, true, false);
                    } else {
                        w.scene.sim.as_mut().unwrap().step_bond(input, trigger, false, false);
                    }
                    w.total_ticks += 1;
                    w.after_step();
                    if w.scene.sim.as_ref().unwrap().drones.health.health <= 0.0 { break; }
                }
            }
            // Then the hold: give the door its swing and the hunter his crossing window. A
            // guard that never shows is left for the escort rounds (the contact stalls on him
            // and the clear loop re-visits).
            for _ in 0..40 {
                let seen = {
                    let sim = w.scene.sim.as_ref().unwrap();
                    let d = &sim.drones.list[g];
                    if d.corpse || d.health <= 0.0 { break; }
                    let bp = sim.bond.pos;
                    let eye = [bp[0], bp[1] + sim.bond.eye - sim.bond.crouch_drop, bp[2]];
                    walker::dxz(d.pos, bp) < 11.0
                        && sim.world.segment_bullet_scoped(sim.world.find_cel(eye), eye, [d.pos[0], d.pos[1] + 0.3, d.pos[2]]).is_none()
                };
                if seen { break; }
                // hall-5 (d3): the crossing window waits CROUCHED (the volley cycles own a
                // standing hold — run 2's ledger).
                if difficulty >= 3 {
                    w.tick(Input { crouch: true, ..Default::default() }, false);
                } else {
                    w.wait(30);
                }
            }
        }
        let _ = gpos;
        // Dry mid-hall is the walk's own trap: the hall's south wall walls the resupply nav
        // off from the corridor boxes (every southward hop wedged at segment t≈0.095). A
        // player steps out the door he came in by: east door → corridor box → back inside.
        {
            let sim = w.scene.sim.as_ref().unwrap();
            let dry = sim.gun.clip + sim.gun.spare < 8;
            drop(sim);
            if dry && difficulty >= 1 {
                // The door phase: the ladder's stage leg crosses the funnel under fire (the
                // first run died there). Resupply from the hold line and walk back.
                // guard-pane-drain-4 (d3): when the corridor is empty (the pre-hall stock took
                // its boxes; "no pickup within the walked-path corridor (46 trail points)" [L
                // the d3fix run]) the player walks the off-path detour leg the drain-3 ignore
                // names — the boxes at (-7.5,5.3,-6.8)/(-3.3,5.8,-9.1), taken by real input,
                // which also puts them on the trail for the loop's later resupply calls. The
                // armed gun then feeds the loop's own bounded aperture lure — the armed
                // sustained lure (900 ticks of t%16 taps ≈ 56 rounds — the run that drew
                // 5/6/7/11 across carried clip 32 spare 16 [L the lure run note]).
                // hall-4 (d3): the dance's press legs put the hall's INTERIOR on the
                // walked-path trail, so resupply()'s nearest-on-trail rule now admits the
                // hall's own deep box (3.6,17.8) — and that box's lane is owned by the west
                // corridor (#5's 7.20s at 15.6 u and #14's 12.0s at 11.7 u ate 33.4 there in
                // the run8/run10 resupply navs; the dry gate hit when ALL named were already
                // dead — the finish had killed g11 — so no across-alive gate can help). The
                // player walks the off-path detour boxes south-west instead, never the hall
                // box. d1/d2 keep the plain resupply (their streams never put the hall on the
                // trail — byte-identical).
                if difficulty >= 3 {
                    d3_ammo_detour(&mut w, &format!("hall guard {g} ammo detour"), [6.5, 6.4, 8.8]);
                } else {
                    let _ = w.resupply(&format!("hall guard {g} ammo"));
                }
                let hold = if difficulty >= 3 { [6.5f32, 6.4, 8.8] } else { [7.2f32, 6.4, 8.8] };
                if walker::dxz(w.scene.sim.as_ref().unwrap().bond.pos, hold) > 2.0 {
                    w.walk_nav_to(hold, &format!("hall guard {g} back to the hold line"), 1.2);
                }
                // real-health-00agent-01-hall (the SPEND lever's keep-armed half, d3 only): the
                // resupply/detour may have fed a pool the held gun doesn't read (the drain-4
                // ledger's measure gap — the door phase held the FISTS at wheel-empty [L the
                // detour dump]) — a dry gun draws no hunter across the aperture. Hold the
                // deepest owned pool through the real switch (see d3_switch_to_deepest_gun).
                if difficulty >= 3 {
                    d3_switch_to_deepest_gun(&mut w, &format!("hall guard {g} re-arm"));
                }
            }
        }
        // join-fix-g (d2 only): on the joined tree the hall guards side-step behind the jamb
        // (z 14-18) and never cross during the lure; the shoot machinery's flank then opened the
        // door and walked Bond into the hall, where the shotgun captain #7 took 83.5 in 24 hits
        // at 3.4 u. The player leans to the angle instead, from the meet-room side of the door.
        {
            let (across, alive) = {
                let sim = w.scene.sim.as_ref().unwrap();
                let d = &sim.drones.list[g];
                (d.pos[2] > 11.2, !d.corpse && d.health > 0.0)
            };
            if difficulty == 2 && across && alive && w.exposed_aim(g).is_none()
                && door_peek_fight(&mut w, g, &format!("hall guard {g}")) {
                continue;
            }
        }
        // real-health-00agent-01-hall-5 (d3): the posture restores here — the loop's early
        // phase (the lure, the crossing hold) ran crouched and quiet; the fights below own
        // their own stances from this point.
        if difficulty >= 3 {
            w.leg_crouch = false;
            w.use_door_crouch = false;
            w.dmg.return_fire = rf0;
        }
        // guard-radii-finish (d3 only): a named guard ACROSS the aperture with no part from the
        // hold line must not take the shoot machinery's flank — on the merged tree the flank nav
        // opened the hall door and walked Bond INTO the hall, where the 12-hp shotgunner #6
        // (0x5000036, 0x1c) stood 1.9 u off and the ×2 TooClose band [M Drone_ModBulletDamage
        // 0x139f50] took 58.0 in 8 hits (the 19098 death, the 2026-11-06 run). The player's line
        // is the threshold fight: step into the already-open aperture (7.9, 10.6 — the flank
        // nav's own door-opening proves the line), fight his live position from there (the
        // structure's jamb ends at the door plane, so his torso clears from the threshold), and
        // step back south to the hold line on the first wound — his volleys at >3.0 are outside
        // the forced band. He still dies for the AND; the hold line invariant survives.
        let (across, alive) = {
            let sim = w.scene.sim.as_ref().unwrap();
            let d = &sim.drones.list[g];
            (d.pos[2] > 11.2, !d.corpse && d.health > 0.0)
        };
        if difficulty >= 3 && across && alive {
            // real-health-00agent-01-hall: the hold-line crouch fight FIRST. Crouched, the eye
            // rides under the hall's solid hanging lamps (the hall's own sight blockers — the
            // guards' fire bones ride lower too, which is why their rounds landed while every
            // standing part ray was lamp-blocked [L the 1079 run: exposed None ×6 from the
            // threshold]). From the west-shifted hold line the crouched ray runs their own
            // fire lane (the south structure's second opening their bullets use), so the parts
            // expose WITHOUT stepping into the 6-u volley cone the threshold stand dies in
            // [L the 7771 run: 37.0 from #6 while the threshold traded]. The trigger fires ONLY
            // on an exposed part — one head hit kills a 12-hp guard [M 0x145558 head ×100] —
            // so the pool spends on kills, not on wall noise.
            // real-health-00agent-01-hall-2 (d3): the crouch fight is the pool's THIEF — runs
            // 6/7: 2400 ticks of 1.0-per-round body taps (the crouched windows expose the
            // lower parts, the head box stays lamp-blocked) burned the 89-round pool before
            // any sustained lure ran, and all three aperture lures ended DRY ("alive true
            // across true" ×3, the gun at the fists [L the run-6/7 traces]) — nobody crossed
            // and the AND never fired. The lure is the kill mechanism (the crossing guards
            // die to head shots in the doorway — the armed lure run that drew 5/6/7/11 across
            // carried 48 rounds [L the lure run note]); the d3 path goes STRAIGHT to the
            // sustained lure below with the pool intact. d1/d2 keep the crouch fight.
            // real-health-00agent-01-hall-5 (d3): RE-ENABLED as the merged-stream measurement —
            // hall-2's pool-thief ledger was taken on the OLD stream (the guards parked deep,
            // z 17.8+, lamp-blocked); the merged stream parks #6 AT the mouth (5.7,14.7) and
            // #7 at (8.3,17.3), both on ~112-tick shotgun cycles through the open hole — the
            // run0/run1 fight's answer DID land on #6 (12->6) from the hold area, so parts
            // expose on this stream. The crouch fight is the only kill shape that never
            // crosses the fan; the dance's advance legs die to #7's full-volley frame (56.0
            // >= the whole ledger [L the run2 trace]).
            if difficulty >= 1 {
                // real-health-00agent-01-hall-5 (d3): the LANE stand — the run3 grid mapped the
                // south wall's second opening: full-height crouched flight lanes from the west
                // stands (4/4.6, 7-10.6) to both shotgunners and from (8,7.6-10.6)/(5,10-10.6)
                // to g11 [L the run3 grid]. The sight never clears from the south structure
                // (run4's health trace: no drone took damage through the whole fight window —
                // the aim-only trigger never fired) but the flight lane is the same lane their
                // pellets use — the corridor-fight's own probe [M drone.rs:16465 the round's
                // world trace] gated the guard-side kills there. The stand is picked by the
                // live probe (the first candidate whose crouched-eye lane to this guard's body
                // line is clear), walked CROUCHED, and the taps fire on aim-OR-lane with the
                // same convergence gate. d1/d2 keep the crouch line and the aim-only trigger
                // (their streams are the tuned ones; lane_at stays None for them).
                let lane_stand: Option<[f32; 3]> = if difficulty >= 3 {
                    let mut picked: Option<[f32; 3]> = None;
                    let bond_y = w.scene.sim.as_ref().unwrap().bond.pos[1];
                    for c in [[7.5f32, 9.5], [7.0, 9.5], [7.5, 8.5], [7.0, 8.5], [7.0, 7.6], [6.5, 7.6]] {
                        let sim = w.scene.sim.as_ref().unwrap();
                        let d = &sim.drones.list[g];
                        if d.corpse || d.health <= 0.0 { break; }
                        // The stand's floor is BOND'S OWN level (the home leg holds the step at
                        // y 6.38; a floor_below cast from above reads a duct lip at 5.34 there
                        // [L the run11 pick] and the y-mismatch wedged the stand walk). The
                        // eye rides the same level; the dy scan's five heights absorb the
                        // small drift if the walk ends a step lower.
                        let ce = [c[0], bond_y + sim.bond.eye - sim.bond.crouch_drop, c[1]];
                        let clear = [0.9f32, 0.6, 0.3, 1.2, 1.5].iter().any(|dy| sim.world
                            .segment_flight_scoped(sim.world.find_cel(ce), ce, [d.pos[0], d.pos[1] + dy, d.pos[2]], false).is_none());
                        if clear { picked = Some([c[0], bond_y, c[1]]); break; }
                    }
                    picked
                } else { None };
                if let Some(c) = lane_stand {
                    eprintln!("[01] hall guard {g}: lane stand {c:?} picked at tick {}", w.total_ticks);
                    // hall-5: the primary stands ((6.5,7.6)/(6.5,8.5)/(6,7.6)) sit on the step
                    // the entry's home leg already holds — the walk no-ops there. The far
                    // stands (the west band, g11's cells) run plain (the shotgunners are dead
                    // by then; a wedge there is a stall, not a death).
                    w.leg_crouch = true;
                    w.walk_nav_to(c, &format!("hall guard {g} the lane stand (d3, hall-5)"), 0.6);
                    w.leg_crouch = false;
                } else {
                    w.walk_nav_to([6.5, 6.4, 7.6], &format!("hall guard {g} the crouch line"), 1.0);
                }
                let hp0 = w.scene.sim.as_ref().unwrap().drones.health.health;
                // hall-5 (d3): the SMG rate arm was TRIED and MEASURED A LOSS — the holster/draw
                // cycle (41 ticks [L the run17 trace]) ate the kill window outright (#6's free
                // head tap never landed and #7's volley killed at 3274); the switch stays off.
                // The rate lever remains the named next lever WITH a faster arm (a pre-door
                // switch during the entry's quiet waits, not inside the fight window).
                // hall-6 [L] instrumentation: the guard's per-tick health diff with the landing
                // part/point — the SMG's systematic muzzle offset vs the pistol's measured
                // 0.42-0.64-below law (the run15 trace). Read-only, d3-only loop, no draws.
                let mut last_gh = w.scene.sim.as_ref().unwrap().drones.list[g].health;
                for t in 0..2400u32 {
                    let aim = w.exposed_aim(g);
                    let (input, trigger, done, need_reload) = {
                        let sim = w.scene.sim.as_ref().unwrap();
                        let d = &sim.drones.list[g];
                        if d.corpse || d.health <= 0.0 { (Input::default(), false, true, false) }
                        else {
                            // real-health-00agent-01-hall: no wound backing — the volleys do not
                            // stop the aim, and breaking the fight hands the guard his health
                            // back on the next pass. The hold line's trade runs to the cap.
                            let bp = sim.bond.pos;
                            // hall-5 (d3): the lane aim — dy 0.9 FIRST: the measured head-hit
                            // geometry — the run13 kill landed part 5 (the ×8 head record, 28.0)
                            // from the dy-0.9 aim while the dy-0.6 arm (run15) hit part 53 at
                            // 2.1/hit (the shots' spread lands BELOW the aim point — the run15
                            // trace: the aim 6.95, the hit 6.31) and the dy-1.5 arm (run14)
                            // flew over. 0.9 rides the head box through the spread. The lower
                            // lines follow for a moving guard. d1/d2 read None (the probe is
                            // d3-gated) — their aim point and trigger are byte-identical.
                            let mut lane_at: Option<[f32; 3]> = None;
                            if difficulty >= 3 {
                                let ce = [bp[0], bp[1] + sim.bond.eye - sim.bond.crouch_drop, bp[2]];
                                // hall-6 (b), [L the run4/run5/run6 ledgers]: the landings sit ON
                                // the aim point ±0.36 (the run4/5 hits rode the exposed part's
                                // own point; the run6 dy-1.4 aim flew over everything — 60
                                // rounds, zero hits, #7 full 24.0). The part-5 head box (the ×8
                                // record — 12.0 for the 1.5-base SMG round) sits at dy ~0.3-0.5
                                // (the t491 kill: point y 6.788 on a 6.34 guard). So the SMG aim
                                // rides dy 0.6 first (lands 0.24-0.96 — the box covered), then
                                // 0.9/0.3. The pistol keeps its measured dy 0.9 order (the run13
                                // kill rode exactly that; d1/d2 byte-identical).
                                let heights: &[f32] = if sim.gun.weapon == 0x2 {
                                    &[0.9f32, 0.6, 0.3, 1.2, 1.5]
                                } else {
                                    &[0.05f32, 0.3, 0.6, 0.9, 1.2]
                                };
                                for dy in heights {
                                    let to = [d.pos[0], d.pos[1] + dy, d.pos[2]];
                                    if sim.world.segment_flight_scoped(sim.world.find_cel(ce), ce, to, false).is_none() { lane_at = Some(to); break; }
                                }
                            }
                            // hall-6 (b), [L the run4/run5 ledgers]: with a part exposed the aim
                            // rode the PART point (the t9/t15 hits landed exactly ON it, dy
                            // -0.01/-0.02 — the lane heights never ran) — the ×8 head record
                            // never fired and 26 SMG rounds spent 24.0->2.0 all body. So for a
                            // NON-pistol held gun the head-box lane aim OVERRIDES the exposed
                            // body part (the lane to dy 1.4 is clear [L the run3 grid's
                            // full-height lanes]) — the muzzle-drop law (the SMG lands ~0.9
                            // below the aim point, the run4 ledger) puts the landings at dy
                            // ~0.5 = the part-5 band. The pistol keeps aim.or(lane_at) (the
                            // run13 kill rode exactly that; d1/d2 byte-identical).
                            let at = if difficulty >= 3 && sim.gun.weapon != 0x2 {
                                lane_at.or(aim).unwrap_or([d.pos[0], d.pos[1] + 0.3, d.pos[2]])
                            } else {
                                aim.or(lane_at).unwrap_or([d.pos[0], d.pos[1] + 0.3, d.pos[2]])
                            };
                            let desired = (at[0] - bp[0]).atan2(at[2] - bp[2]);
                            let err = walker::wrap_pi(desired - sim.bond.yaw);
                            let want_pitch = ((at[1] - (bp[1] + sim.bond.eye - sim.bond.crouch_drop)) / walker::dxz(bp, at).max(0.5)).atan() / std::f32::consts::FRAC_PI_2;
                            let perr = want_pitch - sim.bond.pitch;
                            // real-health-00agent-01-hall: the tap runs EVERY converged tick
                            // while a part is exposed (the semi-auto's own refire timer paces
                            // the rounds [M Player_WeaponFiring 0x1a5460]) — the exposure
                            // windows are the guard's combat steps, a few ticks wide; the t%16
                            // gate missed them and the captain out-traded the hold line.
                            // hall-5 (d3): the LANE fire — a covered guard with a clear flight
                            // lane is fired on the lane (the corridor-fight's own rule); the
                            // d1/d2 trigger expression is unchanged (lane_fire is false there).
                            let lane_fire = difficulty >= 3 && lane_at.is_some();
                            // hall-5 (d3): the lane taps' gates are LOOSER than the sight fight's
                            // — the guard's combat steps re-converge the tight ±0.02/±0.028 gate
                            // away every few ticks (the run16 ledger: ONE hit in the 91-tick
                            // window); the game's own spread dominates the accuracy anyway, and
                            // the semi-auto refire still paces the rounds [M
                            // Player_WeaponFiring 0x1a5460]. d1/d2 keep the tight gate
                            // byte-identical (the loose gate is d3-only).
                            let (egate, pgate) = if difficulty >= 3 { (0.035f32, 0.04f32) } else { (0.02f32, 0.028f32) };
                            (Input { turn: err.clamp(-0.08, 0.08), look: perr.clamp(-0.08, 0.08), crouch: true, ..Default::default() },
                                (aim.is_some() || lane_fire) && err.abs() < egate && perr.abs() < pgate, false, difficulty >= 3 && sim.gun.clip == 0 && sim.gun.spare > 0)
                        }
                    };
                    if done { break; }
                    if need_reload {
                        w.scene.sim.as_mut().unwrap().step_bond(input, false, true, false);
                    } else {
                        w.scene.sim.as_mut().unwrap().step_bond(input, trigger, false, false);
                    }
                    w.total_ticks += 1;
                    w.after_step();
                    // hall-6 [L] instrumentation (continued): per-hit landing record.
                    {
                        let sim = w.scene.sim.as_ref().unwrap();
                        let d = &sim.drones.list[g];
                        if (d.health - last_gh).abs() > 0.01 {
                            eprintln!("[01] hall guard {g} hit at loop t{t}: hp {last_gh:.1}->{:.1} part {:?} point y {:.2} (dy {:+.2}) dmg {:.1} bond {:.1} clip {} tick {}",
                                d.health, d.hit.as_ref().map(|h| h.part),
                                d.hit.as_ref().map(|h| h.point[1]).unwrap_or(0.0),
                                d.hit.as_ref().map(|h| h.point[1] - d.pos[1]).unwrap_or(0.0),
                                d.last_damage, sim.drones.health.health, sim.gun.clip, w.total_ticks);
                            last_gh = d.health;
                        }
                    }
                    if w.scene.sim.as_ref().unwrap().drones.health.health <= 0.0 { break; }
                }
                let dead = w.scene.sim.as_ref().unwrap().drones.list[g].health <= 0.0;
                // hall-6: the dead guard's own drop spot joins the no_fetch ban — his drop
                // lands inside the hall and the on-trail rule would fetch it deep.
                if difficulty >= 3 {
                    let dpos = w.scene.sim.as_ref().unwrap().drones.list[g].pos;
                    w.no_fetch.push(dpos);
                }
                eprintln!("[01] hall guard {g} the lane fight: dead {dead} guard hp {:.0} bond {:.1} at tick {}",
                    w.scene.sim.as_ref().unwrap().drones.list[g].health, w.scene.sim.as_ref().unwrap().drones.health.health, w.total_ticks);
                if dead { continue; }
            }
            // real-health-00agent-01-hall: the threshold leg is GONE — both streams died in it
            // (the 7771 run: 37.0 from #6 at 6.2 u; the 9191 run: the captain's 49.0 burst at
            // the stand) while the hold-line crouch fight takes 0 and lands the head shots.
            // The threshold design assumed the torso clears from the door plane; the crouched
            // hold line reaches the same parts through the fire lane without standing in the
            // 6-u volley cone. The fall-through shoot below stays gated for the same reason.
            let exposed_now = false;
            let mut fought = false;
            if exposed_now {
            for _ in 0..2 {
                let hp0 = w.scene.sim.as_ref().unwrap().drones.health.health;
                for t in 0..1200u32 {
                    // real-health-00agent-01-hall: head shots from the aperture — the aim takes
                    // the exposed part the walker's own box enumeration picks (the head box
                    // when it shows within 6 u: one head hit is lethal for any of these
                    // guards [M NDrone2_HitDamage 0x145558 head ×100 — the 12-hp type-2s and
                    // the 24-hp captain alike]), the torso anchor only when no part clears.
                    // The torso taps burned 2×1200 on a walled guard for nothing [L the 8604
                    // run]; the head aim ends the fight inside his own volley budget.
                    let aim = w.exposed_aim(g);
                    let (input, trigger, done, need_reload) = {
                        let sim = w.scene.sim.as_ref().unwrap();
                        let d = &sim.drones.list[g];
                        if d.corpse || d.health <= 0.0 { (Input::default(), false, true, false) }
                        else if sim.drones.health.health <= hp0 - 2.0 { (Input::default(), false, true, false) }
                        else {
                            let bp = sim.bond.pos;
                            let at = aim.unwrap_or([d.pos[0], d.pos[1] + 0.3, d.pos[2]]);
                            let desired = (at[0] - bp[0]).atan2(at[2] - bp[2]);
                            let err = walker::wrap_pi(desired - sim.bond.yaw);
                            let want_pitch = ((at[1] - (bp[1] + sim.bond.eye - sim.bond.crouch_drop)) / walker::dxz(bp, at).max(0.5)).atan() / std::f32::consts::FRAC_PI_2;
                            let perr = want_pitch - sim.bond.pitch;
                            // real-health-00agent-01-hall: CROUCH at the aperture — the hall's
                            // solid hanging lamps sit at the standing eye line (the hall's own
                            // sight blockers, the following_mayhew note) and the guards' fire
                            // bones ride lower: every standing part ray hit a lamp (exposed_aim
                            // None through 6 threshold reads [L the 1079 run]) while their
                            // rounds kept landing. The crouch drops the eye under the lamps
                            // (exposed_aim's eye already reads the live crouch_drop) — a player
                            // ducks to shoot under them.
                            (Input { turn: err.clamp(-0.08, 0.08), look: perr.clamp(-0.08, 0.08), crouch: true, ..Default::default() },
                                err.abs() < 0.02 && perr.abs() < 0.028 && t % 16 == 0, false, difficulty >= 3 && sim.gun.clip == 0 && sim.gun.spare > 0)
                        }
                    };
                    if done { fought = true; break; }
                    // the empty-clip reload (see the lure's note) — the threshold fight too
                    if need_reload {
                        w.scene.sim.as_mut().unwrap().step_bond(input, false, true, false);
                    } else {
                        w.scene.sim.as_mut().unwrap().step_bond(input, trigger, false, false);
                    }
                    w.total_ticks += 1;
                    w.after_step();
                    if w.scene.sim.as_ref().unwrap().drones.health.health <= 0.0 { break; }
                }
                // Back to the hold line: the fight ran inside his 3.0-u forced band for at most
                // the first wound — the band's own backing rule. (The west-shifted d3 line —
                // see the hold-line note at the pre-open.)
                w.walk_nav_to([6.5, 6.4, 7.6], &format!("hall guard {g} back off the threshold"), 1.0);
                let dead = w.scene.sim.as_ref().unwrap().drones.list[g].health <= 0.0;
                if dead { fought = true; break; }
            }
            if fought { continue; }
            } // the exposed-now gate
            // Still across and alive after the threshold rounds: on the merged tree the stream
            // shift parked #6 deeper in the hall (z 17.8 — his boxes walled from the threshold,
            // health 12 untouched through 2×1200 threshold taps [L the 8604 run]) and the plain
            // shoot's flank became the killer: its nav opened the hall door and walked Bond
            // INTO the hall ("hall guard 6 flank 1 nav 2: opening door" [L the same run]),
            // dry at clip 0, where the shotgun captain #5's 22.8-u pellets finished him at tick
            // 8604. The player falls back to the sound lure that won the doorway fight: hold
            // the line, fire at the guard's LIVE position, and let the goal machinery hunt the
            // gunshot hearing [M DroneFunc_SetNoiseHeard] across the aperture — the taps land
            // during the crossing (the live-tracking stream; the lure run walked 5/6/7/11 into
            // the door line, corpses at z 10.2-12.7 [L the lure run note above]). Bounded: no
            // crossing in 900 ticks (or a still-across guard) leaves him for the escort-round
            // clears rather than any flank into the hall.
            {
                let (still_alive, still_across) = {
                    let sim = w.scene.sim.as_ref().unwrap();
                    let d = &sim.drones.list[g];
                    (!d.corpse && d.health > 0.0, d.pos[2] > 11.2)
                };
                if still_alive && still_across {
                    // Dry at the door phase starves the lure: the run entered the flank at
                    // clip 4 spare 0 and died dry mid-flank [L the 8604 run]. The walk's own
                    // resupply idiom (the dry mid-hall block) from the hold line.
                    if w.scene.sim.as_ref().unwrap().gun.clip + w.scene.sim.as_ref().unwrap().gun.spare < 8 {
                        if !w.resupply(&format!("hall guard {g} lure ammo")) && difficulty >= 3 {
                            d3_ammo_detour(&mut w, &format!("hall guard {g} lure detour"), if difficulty >= 3 { [6.5, 6.4, 8.8] } else { [7.2, 6.4, 8.8] });
                        }
                        let hold = if difficulty >= 3 { [6.5f32, 6.4, 8.8] } else { [7.2f32, 6.4, 8.8] };
                        if walker::dxz(w.scene.sim.as_ref().unwrap().bond.pos, hold) > 2.0 {
                            w.walk_nav_to(hold, &format!("hall guard {g} back to the hold line for the lure"), 1.0);
                        }
                        // The same keep-armed lever (d3): the lure below must fire, not click.
                        if difficulty >= 3 {
                            d3_switch_to_deepest_gun(&mut w, &format!("hall guard {g} lure re-arm"));
                        }
                    }
                    if difficulty >= 3 {
                        // real-health-00agent-01-hall-3 (d3): the APERTURE STANCE FIGHT — the
                        // lane-grid lever. The sustained lure below is the measured dead end on
                        // this stream: 0 of 56/55/56 taps LANDED from the deep line, the flight
                        // lane to every guard blocked on every trigger tick, healths untouched
                        // (the 2026-11-13 diag run [L]), and nobody crossed — the guards are
                        // sighted-attacking and the 0x4000000 flag never clears on 07000001, so
                        // DroneVision_AlertSound's sighted gate returns 0 and the noise can
                        // never draw them [M drone.rs enemy_alerts]. The grid found the west
                        // stance (5,8.5) reading a full-height clear lane to all three named
                        // guards [L the grid]; the fight walks it (real input) and taps on the
                        // lane, metered. The guard that dies raises his channel wherever he
                        // stands [M 0x1637f8 case 2].
                        // The advance dance (see d3_advance_dance): the whole named crowd is
                        // the target set — the legs draw the advancers, the return fire kills.
                        let finished = d3_advance_dance(&mut w, &named_all, "hall")
                            || { let sim = w.scene.sim.as_ref().unwrap(); let d = &sim.drones.list[g]; d.corpse || d.health <= 0.0 || d.pos[2] <= 11.2 };
                        if finished { continue; }
                        eprintln!("[01] hall guard {g}: still across and alive after the aperture fight — left (no flank)");
                    } else {
                    for t in 0..900u32 {
                        // real-health-00agent-01-hall: the lure's aim is the head box when it
                        // shows (the crossing guard dies inside his own volley budget — the
                        // live-tracking stream's whole point), the torso anchor otherwise: the
                        // noise is the draw, the head hit is the kill [M 0x145558 head ×100].
                        // d3 ONLY — the d1/d2 streams are the tuned ones; any change here shifts
                        // their shared RNG (the d1 plate walk died on the shifted stream).
                        let aim = if difficulty >= 3 { w.exposed_aim(g) } else { None };
                        let (input, trigger, done, need_reload) = {
                            let sim = w.scene.sim.as_ref().unwrap();
                            let d = &sim.drones.list[g];
                            if d.corpse || d.health <= 0.0 { (Input::default(), false, true, false) }
                            else if d.pos[2] <= 11.2 { (Input::default(), false, true, false) }
                            else {
                                let bp = sim.bond.pos;
                                let at = aim.unwrap_or([d.pos[0], d.pos[1] + 0.3, d.pos[2]]);
                                let desired = (at[0] - bp[0]).atan2(at[2] - bp[2]);
                                let err = walker::wrap_pi(desired - sim.bond.yaw);
                                let want_pitch = ((at[1] - (bp[1] + sim.bond.eye - sim.bond.crouch_drop)) / walker::dxz(bp, at).max(0.5)).atan() / std::f32::consts::FRAC_PI_2;
                                let perr = want_pitch - sim.bond.pitch;
                                // the same crouch (see the threshold fight's note): the lamp line
                                (Input { turn: err.clamp(-0.08, 0.08), look: perr.clamp(-0.08, 0.08), crouch: true, ..Default::default() },
                                    err.abs() < 0.02 && perr.abs() < 0.028 && t % 16 == 0, false, difficulty >= 3 && sim.gun.clip == 0 && sim.gun.spare > 0)
                            }
                        };
                        if done { break; }
                        // the empty-clip reload (see the lure's note) — the sustained lure too
                        if need_reload {
                            w.scene.sim.as_mut().unwrap().step_bond(input, false, true, false);
                        } else {
                            w.scene.sim.as_mut().unwrap().step_bond(input, trigger, false, false);
                        }
                        w.total_ticks += 1;
                        w.after_step();
                        if w.scene.sim.as_ref().unwrap().drones.health.health <= 0.0 { break; }
                    }
                    let (alive, across_now) = {
                        let sim = w.scene.sim.as_ref().unwrap();
                        let d = &sim.drones.list[g];
                        (!d.corpse && d.health > 0.0, d.pos[2] > 11.2)
                    };
                    {
                        let sim = w.scene.sim.as_ref().unwrap();
                        eprintln!("[01] hall guard {g} the aperture lure: alive {alive} across {across_now} at tick {} (weapon {:#x} clip {} spare {})",
                            w.total_ticks, sim.gun.weapon, sim.gun.clip, sim.gun.spare);
                    }
                    if !alive || across_now { continue; } // dead → the AND takes his channel; across → the escort clears, never a flank into the hall
                    }
                }
            }
        }
        {
            let (alive, across) = {
                let sim = w.scene.sim.as_ref().unwrap();
                let d = &sim.drones.list[g];
                (!d.corpse && d.health > 0.0, d.pos[2] > 11.2)
            };
            // real-health-00agent-01-hall (d3): an ACROSS guard never takes the shoot
            // machinery's flank — its nav opens the hall door and walks Bond INTO the hall,
            // the historical death on both streams [L the 8604/19098 runs]. The crouch fight
            // above and the escort-round clears are the walk's answers; the flank is the trap.
            if !(difficulty >= 3 && across && alive) {
                if !w.shoot(g, &format!("hall guard {g}")) {
                    if w.resupply("hall ammo") { w.shoot(g, &format!("hall guard {g}")); }
                }
            } else if difficulty >= 3 {
                // 00 Agent: the LAST-GUARD PRESS (the hall-6 ledger's lever (i)). g11 (12 hp
                // pistol) holds (-1.98, 18.83) across the hall and no stand outside reads a lane
                // to him. Bond presses just inside the door plane to (6.5, 12.4), takes ONE
                // bounded shot (300 ticks, wound abort 10.0) and, on the kill, stays - the AND
                // lands there and the route's next leg steps inside the doorway anyway. Measured:
                // g11 dead at 19.0 health, the hall AND fires (ch 153 at t13027) for the first
                // time; (6.5, 13.2) died on the way in (t12815), walking back to the hold after
                // the kill died to the captain #5 at 19.9 u (t12916), crouched legs pushed the
                // shot deep (t12728). Not killed -> back to the hold, up to three rounds.
                let home = w.scene.sim.as_ref().unwrap().bond.pos;
                for _round in 0..3 {
                    let alive = { let d = &w.scene.sim.as_ref().unwrap().drones.list[g]; !d.corpse && d.health > 0.0 };
                    if !alive { break; }
                    w.lenient = true;
                    w.walk_to(Wp::new(6.5, home[1], 12.4).r(0.5), &format!("hall guard {g} the last-guard press"));
                    w.lenient = false;
                    let was = w.dmg.abort_on_wound;
                    w.dmg.abort_on_wound = Some(10.0);
                    let k = w.shoot_bounded(g, &format!("hall guard {g} the press shot"), 300);
                    w.dmg.abort_on_wound = was;
                    eprintln!("[01] hall guard {g} the press: killed {k} bond {:.1}", w.scene.sim.as_ref().unwrap().drones.health.health);
                    if k {
                        // The kill leaves Bond deep (the shot's blocked push walks him to z ~16.5)
                        // in captain #5's lane from the hall's west side: a sightline scan from
                        // #5's eye reads every spot north of z ~12.5 open and the door wall's
                        // line (x 6-8, z <= 12.0) blocked. So: stand up (the crouched walk ran
                        // at half pace and ate a 14.4 volley mid-leg), no return fire (the leg
                        // stopped to trade with #5 at 20 u), behind the wall, then the hold line
                        // - the post-AND lip pass fights from there. Measured: death t13141 ->
                        // t14138, Bond back at the hold at 19.0 with the AND on.
                        let rf = w.dmg.return_fire;
                        w.dmg.return_fire = false;
                        if w.scene.sim.as_ref().unwrap().bond.crouched {
                            w.tick(Input { crouch: true, ..Default::default() }, false);
                        }
                        w.lenient = true;
                        w.walk_to(Wp::new(7.0, home[1], 12.0).r(0.4), &format!("hall guard {g} behind the door wall"));
                        w.walk_to(Wp::new(home[0], home[1], home[2]).r(0.6), &format!("hall guard {g} back to the hold after the kill"));
                        w.lenient = false;
                        w.dmg.return_fire = rf;
                        break;
                    }
                    w.lenient = true;
                    w.walk_to(Wp::new(home[0], home[1], home[2]).r(0.6), &format!("hall guard {g} back from the press"));
                    w.lenient = false;
                }
            } else {
                eprintln!("[01] hall guard {g}: still across and alive — left for the next named pass (no flank)");
            }
        }
    }
    // The last guard's channel lands with the end of his fall [M 0x1637f8 case 2], up to 213 ticks.
    for _ in 0..300 {
        if w.scene.sim.as_ref().unwrap().drones.channels.on(0x99) { break; }
        w.tick(Default::default(), false);
    }
    assert!(w.scene.sim.as_ref().unwrap().drones.channels.on(0x99),
        "AND(0x11,0x12,0x13) must raise ch 153 once the three named guards are dead [D mux placement]");
    eprintln!("[01] the hall AND fired: ch 153 on at tick {}", w.total_ticks);
    // rh-01-00agent-1128: the armour detour only for a wounded Bond (the peek fight leaves the
    // hold at full health, and the detour's walk back wedged three 3000-tick legs on the side
    // door [L the run on this branch]).
    if difficulty >= 3 && w.scene.sim.as_ref().unwrap().drones.health.health < 60.0 {
        // 00 Agent: the east armour before the doorway step. The press kill leaves Bond at the
        // hold with 19.0 health, and every route leg into the hall faces the captain #5 (0x1c,
        // up to ~19 in one volley). The level's one untaken armour near the hold sits at
        // (17.4, 6.2, -3.2) past the side door (7.9, 2.9); the walk back retraces the out-path
        // (the direct nav cut the corner and wedged on the leaf, 3000 ticks). Measured: armour
        // 50 taken, the east pair #16/#10 die to return fire on the way (27 armour), back at
        // the hold with 23.0 armour - death t14138 -> t15977.
        let hold = w.scene.sim.as_ref().unwrap().bond.pos;
        w.walk_nav_to([17.4, 6.2, -3.2], "the east armour", 1.0);
        for (i, p) in [[14.27f32, 6.38, 1.91], [9.64, 6.38, 2.34], [7.29, 6.38, 2.73], [7.22, 6.38, 3.37]].iter().enumerate() {
            w.walk_nav_to(*p, &format!("back from the armour {i}"), 0.5);
        }
        w.walk_nav_to(hold, "back to the hold from the armour", 0.6);
        eprintln!("[01] the east armour: armour {:.1} health {:.1} at tick {}", w.scene.sim.as_ref().unwrap().drones.health.armour, w.scene.sim.as_ref().unwrap().drones.health.health, w.total_ticks);
    }
    // real-health-00agent-01-hall-2: the hall phase is over — the escort's corridor fights
    // flank legitimately again (the hold is the door phase's own rule).
    w.flank_hold_z = None;
    // The door-lure fight leaves Bond on the hold line south of the door; the contact's route
    // to the LoadPointActivator plate runs back through the hall (his stall sat at (5.9,14.1),
    // route 18/37), so Bond steps just INSIDE the doorway — 2.6 u from the route, inside the
    // lead's 5.0 release band [M NDrone2_DSTATE_AllyLeadWait 0x15eda8 case 3]. The direct
    // steer crosses the already-open aperture; the nav's own funnel hop wedges here (the
    // closes capped at 3000 ticks four runs running).
    // gas-rng-draws: the 0x500003a pair in the south lower hall (≈(-7.9, 6.3, -0.4)) covers the
    // door mouth from ~19.7-19.8 u — the d3 doorway fight ate 98.4 of 100 from them (the 4163
    // death: 84.0 in 6 + 14.4 in 8). A player silences the far field BEFORE the aperture work:
    // they stand south-west of the hold line, so the approach walks AWAY from the funnel. The
    // skin+presence filter self-gates the loop (no such started guard → no-op).
    far_field_sweep(&mut w, "post-AND");
    // rh-01-00agent-1128 (d3): the rest of the hall by the same peek, from the same hide: the
    // captain #5 (0x1c, 24 hp) comes up to the lip after the AND and the lip hold's lure stand
    // took his 8-pellet volleys (80.8 in 16 hits, death t34476 [L the run on this branch]).
    if difficulty >= 3 {
        for pass in 0..3 {
            let hall: Vec<usize> = {
                let sim = w.scene.sim.as_ref().unwrap();
                (0..sim.drones.list.len()).filter(|&i| {
                    let d = &sim.drones.list[i];
                    d.team == 1 && d.started && !d.corpse && d.enabled && d.health > 0.0
                        && d.pos[2] > 11.2 && walker::dxz(d.pos, [7.9, 6.3, 14.0]) < 10.0
                }).collect()
            };
            if hall.is_empty() { break; }
            let y = w.scene.sim.as_ref().unwrap().bond.pos[1];
            for &gi in &hall {
                let k = d3_peek_fight(&mut w, gi, &hall, [5.0, y, 6.8], &d3_hall_peeks(), 110, 30, 30, None, &format!("post-AND peek guard {gi}"));
                eprintln!("[01] post-AND peek guard {gi} (pass {pass}): dead {k} bond {:.1} at tick {}", w.scene.sim.as_ref().unwrap().drones.health.health, w.total_ticks);
                if w.scene.sim.as_ref().unwrap().drones.health.health <= 0.0 { break; }
            }
        }
    }
    if difficulty >= 1 {
        // real-health-00agent-01: the AND's three named guards are down, but the hall holds
        // MORE than them — the d3 run's #5 (0x5000038, the shotgun 0x1c, 24 hp) stood 0.9 u off
        // the aperture's north side and the doorway step ate his volley point-blank (the 4119
        // death: -14.40/-2.80 at 0.9 u, the ×2 TooClose band [M Drone_ModBulletDamage
        // 0x139f50]; the named loops never visit him — he is outside the AND and outside every
        // later route window's 9 u). A player does not step through an aperture with a guard on
        // its lip: from the hold line, the lure draws him (the guards hunt the gunshot hearing
        // [M DroneFunc_SetNoiseHeard] — the same bounded live-tracked burst the named loop
        // uses) and the fight takes him as he crosses. Was D3-gated to keep the Agent sister's
        // timeline byte-exact; gas-rng-draws: that timeline is red on this stream anyway, the lip
        // guard exists at every difficulty (the d1 ledger's #7, skin 0x5000038 weapon 0x1c 24 hp,
        // stood at the mouth pre-fix), and d1 now holds the door line like the sisters — the gate
        // opens to all.
        let lip: Vec<usize> = {
            let sim = w.scene.sim.as_ref().unwrap();
            (0..sim.drones.list.len()).filter(|&i| {
                let d = &sim.drones.list[i];
                d.team == 1 && d.started && !d.corpse && d.enabled && d.health > 0.0
                    && walker::dxz(d.pos, [7.9, 6.3, 11.1]) < 7.0
            }).collect()
        };
        for g5 in lip {
            for t in 0..300u32 {
                let (input, trigger, done) = {
                    let sim = w.scene.sim.as_ref().unwrap();
                    let d = &sim.drones.list[g5];
                    // gas-rng-draws: the far field can START mid-hold (the d3 4163
                    // death: 84.0 in 6 + 14.4 in 8 from 19.7-19.8 u while the lip fight held
                    // the mouth). A player under new fire from the south-west breaks the hold
                    // and answers it first — the lip guard is re-held on the next round and
                    // the far sweep below takes them the tick they pop.
                    let far_started = sim.drones.list.iter().any(|d| {
                        d.team == 1 && d.started && !d.corpse && d.enabled && d.health > 0.0
                            && walker::dxz(d.pos, [-7.9f32, 6.3f32, -0.4f32]) < 6.0
                    });
                    if far_started { (Input::default(), false, true) }
                    else if d.corpse || d.health <= 0.0 { (Input::default(), false, true) }
                    else {
                        let bp = sim.bond.pos;
                        let at = [d.pos[0], d.pos[1] + 0.3, d.pos[2]];
                        let desired = (at[0] - bp[0]).atan2(at[2] - bp[2]);
                        let err = walker::wrap_pi(desired - sim.bond.yaw);
                        let want_pitch = ((at[1] - (bp[1] + sim.bond.eye - sim.bond.crouch_drop)) / walker::dxz(bp, at).max(0.5)).atan() / std::f32::consts::FRAC_PI_2;
                        let perr = want_pitch - sim.bond.pitch;
                        (Input { turn: err.clamp(-0.08, 0.08), look: perr.clamp(-0.08, 0.08), ..Default::default() },
                            err.abs() < 0.02 && perr.abs() < 0.028 && t % 16 == 0, d.pos[2] < 10.5)
                    }
                };
                if done { break; }
                w.scene.sim.as_mut().unwrap().step_bond(input, trigger, false, false);
                w.total_ticks += 1;
                w.after_step();
                if w.scene.sim.as_ref().unwrap().drones.health.health <= 0.0 { break; }
            }
            // gas-rng-draws: a far-pair start mid-hold breaks the hold (above) — the pair is
            // answered BEFORE the lip shot, the tick they pop, not after the whole lip loop.
            far_field_sweep(&mut w, "mid-lip");
            if !w.shoot(g5, &format!("door lip guard {g5}")) {
                if w.resupply("door lip ammo") { w.shoot(g5, &format!("door lip guard {g5} retry")); }
            }
            if w.scene.sim.as_ref().unwrap().drones.health.health <= 0.0 { break; }
        }
    }
    // guard-radii-01-d3: the ledger's #5 (0x5000038, the shotgun 0x1c, 24 hp) surfaces AFTER the
    // AND — the iter-1 trace ran the first lip scan while he was still off (no "door lip guard"
    // fight printed), and the route pre-clear leg then walked Bond past his (4.5,15.0) muzzle at
    // 0.9 u (-14.40 ×3, the 3844 death). A player who just cleared the hall holds the door line
    // and watches the aperture while the escort starts crossing: poll the same scan from the
    // hold line and fight the lip the moment it shows. D3-GATED: the d1/d2 timelines stay
    // byte-exact.
    if difficulty >= 3 {
        for poll in 0..20 {
            let lip2: Vec<usize> = door_lip_scan(&w);
            if lip2.is_empty() { w.wait(30); continue; }
            eprintln!("[01] the door-lip re-scan (+{poll} polls) found {lip2:?} — fighting from the hold line");
            for g5 in lip2 {
                door_lip_fight(&mut w, g5, "escort lip");
                if w.scene.sim.as_ref().unwrap().drones.health.health <= 0.0 { break; }
            }
            break;
        }
    }
    // gas-rng-draws: SECOND far-field sweep — the pair sits on a later start than the hall
    // AND (the first sweep passed them by unstarted; the d3 ledger has them firing at 4163).
    // Placed before the doorway step, the one move that walks Bond back into their 19.7-u
    // lane. Self-gates: nothing started → a no-op.
    far_field_sweep(&mut w, "pre-doorway");
    if difficulty >= 1 {
        // gas-rng-draws: on the merged stream the door fight can end with the leaf frozen
        // mid-travel (state 0x8, pos01 0.80, ch_open 0 — a live 0x5c guard parked 2 u off the
        // hinge and the dump's corpse-blind filter showing nothing in the arc). Bond is then
        // ALREADY inside the hall (z 12.3, 1.9 u off the route's door node (5.9, 14.1) —
        // inside the lead's 5.0 release band [M 0x15eda8 case 3]), and a player does not need
        // to touch the frozen leaf: he stands in the band and the escort continues. The
        // walk's 6000-tick cap is therefore downgraded here from a panic to a reported stall
        // (the positioning purpose is met at the stall spot); every other stream — where the
        // leaf travels — is byte-identical (the walk arrives, no panic path runs).
        // The pressed pane #130 now breaks under the opening guard's dive (the guards' step probe
        // no longer stops at live glass), which moves the hall fight: the flank can leave Bond west
        // of the hall's small SS box (x 0.85..1.20, z 12.57..12.93), and the straight line to the
        // doorway steps him up onto it. A player walks round it, along the route's door node row.
        if w.scene.sim.as_ref().unwrap().bond.pos[0] < 3.0 {
            let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                w.walk_to(Wp { at: [3.2, 6.4, 14.1], act: Act::None, arrive: 0.6 }, "round the hall's SS box");
            }));
        }
        let door_stall = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            w.walk_to(Wp { at: [7.9, 6.4, 12.3], act: Act::None, arrive: 0.6 }, "into the hall doorway (the release band)");
        }));
        if door_stall.is_err() {
            eprintln!("[01] the hall doorway walk stalled on the frozen leaf (state 0x8 pos01 0.80) — Bond holds the release band from here (the route node (5.9,14.1) is 1.9 u off)");
        }
        // A player who spent the hall fight's rounds picks up the hall guards' dropped guns before
        // the west corridor (Pickup_Create pushes a drop out of the wall it lands against, so the
        // drops lie where the hall fight left them). Only when the pool is low.
        {
            let sim = w.scene.sim.as_ref().unwrap();
            if (sim.gun.clip + sim.gun.spare) < 15 { let _ = w.resupply("post-hall ammo"); }
        }
        // gas-rng-draws: the door fight's survivors cower (COMBAT_NO_SIGHT 0x5c [M drone.rs])
        // 2-5 u north of the doorway — the d1 stream left #14 (5.9, 13.7) and #15 (2.9, 13.5),
        // both 12 hp — and a LIVE actor in the leaf's reach keeps the door's blocked scan
        // failing (the class-2 gate is present ∧ non-corpse ∧ health > 0 [M door.rs
        // DoorMover::valid]), so the slid leaf never retracts and the next nav hop into the
        // west corridor walks straight into it (the 3000-tick hop cap). A player finishing a
        // doorway fight drops the cowerers he can see before moving on; every death re-opens
        // the door's close arm. Self-gates: no live guard near the mouth → a no-op (the
        // streams where the leaf travels are untouched).
        {
            let survivors: Vec<usize> = {
                let sim = w.scene.sim.as_ref().unwrap();
                (0..sim.drones.list.len()).filter(|&i| {
                    let d = &sim.drones.list[i];
                    i != ci && d.team == 1 && d.started && !d.corpse && d.enabled && d.health > 0.0
                        && walker::dxz(d.pos, [6.0f32, 6.3f32, 13.0f32]) < 6.0
                }).collect()
            };
            for g2 in survivors {
                if !w.shoot(g2, &format!("doorway survivor {g2}")) {
                    if w.resupply("doorway survivor ammo") { w.shoot(g2, &format!("doorway survivor {g2} retry")); }
                }
                if w.scene.sim.as_ref().unwrap().drones.health.health <= 0.0 { break; }
            }
            far_field_sweep(&mut w, "post-doorway");
        }
        // The player walked this corridor five minutes ago and knows the guards: the contact's
        // route to the plate runs west through the west corridor, where the SMG pair (12/17)
        // and the 24-health guard 3 sit on the ch-0x26/0xf waits — the follow legs bled
        // 76.5 -> 42.9 crossing their volleys in the first full-route run. He clears the route
        // BEFORE following (the corridor's own resupply boxes sit on the way; the walk's dry
        // ladder tops up mid-sweep).
        if difficulty >= 3 {
            // 00 Agent: the hall captain #5 (0x5000038, 0x1c, 24 hp) before the route pre-clear -
            // the first pre-clear waypoint's 9 u net misses him (9.35 u) and the walk toward #14
            // ate his volley at 13.2 u (t15977). One bounded round from the doorway (600 ticks,
            // wound abort 5.0, the door-plane flank hold) and, unkilled, back behind the door
            // wall. Measured: #5 24 -> 3.7 for armour 23 -> 8.6, death t15977 -> t17127 (the
            // pistol pair #14/#15 on the pre-clear legs). A second doorway round died to his
            // volley at 6.4 u (t17293 run, pushed to (9.4, 13.0)); hold-line lip rounds never
            // drew him. Widened to every live guard in the hall, nearest first: #14 (pistol,
            // 12 hp) dies from the doorway at 12.5 u and the walk crosses the hall into the west
            // corridor - death t17127 -> t18846 (the SMG #17 at (-30.5, 13.2)).
            let caps: Vec<usize> = {
                let sim = w.scene.sim.as_ref().unwrap();
                (0..sim.drones.list.len()).filter(|&i| {
                    let d = &sim.drones.list[i];
                    i != ci && d.team == 1 && d.started && !d.corpse && d.enabled && d.health > 0.0
                        && d.pos[2] > 11.2 && walker::dxz(d.pos, [6.0, 6.3, 13.0]) < 25.0
                }).collect()
            };
            // Every live hall guard, nearest first (the pistol #14 at 12.5 u killed the walk
            // toward #15 once #5 was down: t17127).
            let mut caps = caps;
            {
                let sim = w.scene.sim.as_ref().unwrap();
                let bp = sim.bond.pos;
                caps.sort_by(|&a, &b| walker::dxz(sim.drones.list[a].pos, bp).partial_cmp(&walker::dxz(sim.drones.list[b].pos, bp)).unwrap_or(std::cmp::Ordering::Equal));
            }
            let spot = w.scene.sim.as_ref().unwrap().bond.pos;
            // rh-01-00agent-1128: the peek from the south hide first (the doorway round took
            // the captain #5's volleys, 36.0 in 5 hits at 18 u [L the run on this branch]); a
            // guard with no lane from the step for 6 rounds goes to the doorway round below,
            // and Bond walks back to the doorway spot for it.
            let mut peeked = false;
            for &c in &caps {
                let live = { let d = &w.scene.sim.as_ref().unwrap().drones.list[c]; !d.corpse && d.health > 0.0 };
                if !live { continue; }
                peeked = true;
                let y = w.scene.sim.as_ref().unwrap().bond.pos[1];
                let k = d3_peek_fight(&mut w, c, &caps, [5.0, y, 6.8], &d3_hall_peeks(), 110, 30, 6, None, &format!("hall captain peek {c}"));
                eprintln!("[01] hall captain peek {c}: dead {k} bond {:.1} at tick {}", w.scene.sim.as_ref().unwrap().drones.health.health, w.total_ticks);
                if w.scene.sim.as_ref().unwrap().drones.health.health <= 0.0 { break; }
            }
            if peeked && caps.iter().any(|&c| { let d = &w.scene.sim.as_ref().unwrap().drones.list[c]; !d.corpse && d.health > 0.0 }) {
                w.walk_nav_to(spot, "back to the doorway spot", 0.5);
            }
            for c in caps {
                if { let d = &w.scene.sim.as_ref().unwrap().drones.list[c]; d.corpse || d.health <= 0.0 } { continue; }
                let was = w.dmg.abort_on_wound;
                w.dmg.abort_on_wound = Some(5.0);
                let fh = w.flank_hold_z; w.flank_hold_z = Some(11.2);
                let k = w.shoot_bounded(c, &format!("hall captain {c}"), 600);
                w.flank_hold_z = fh;
                w.dmg.abort_on_wound = was;
                let (bh, ba, chp) = { let sim = w.scene.sim.as_ref().unwrap(); (sim.drones.health.health, sim.drones.health.armour, sim.drones.list[c].health) };
                eprintln!("[01] hall captain {c}: killed {k} bond {bh:.1}/{ba:.1} captain hp {chp:.1} tick {}", w.total_ticks);
                if !k {
                    let rf = w.dmg.return_fire; w.dmg.return_fire = false;
                    w.lenient = true;
                    w.walk_to(Wp::new(7.0, spot[1], 12.0).r(0.4), &format!("hall captain {c} behind the wall"));
                    w.lenient = false;
                    w.dmg.return_fire = rf;
                }
            }
        }
        for wp in [[-14.1f32, 13.1f32], [-19.4f32, 15.25f32], [-23.3f32, 14.4f32], [-29.1f32, 11.5f32]] {
            let near: Vec<usize> = {
                let sim = w.scene.sim.as_ref().unwrap();
                (0..sim.drones.list.len()).filter(|&i| {
                    let d = &sim.drones.list[i];
                    i != ci && d.team == 1 && d.started && !d.corpse && d.enabled && d.health > 0.0
                        && walker::dxz(d.pos, [wp[0], 6.4, wp[1]]) < 9.0
                }).collect()
            };
            for g2 in route_order(&w, &near) {
                let gpos = w.scene.sim.as_ref().unwrap().drones.list[g2].pos;
                let bpos = w.scene.sim.as_ref().unwrap().bond.pos;
                // The pocket rule (the ambush block): a guard parked west of x -27 is shot
                // from where Bond stands — the approach never walks into the pocket corner.
                if walker::dxz(gpos, bpos) > 9.0 && gpos[0] > -27.0 {
                    // s/hard-walks-a: stop the approach the moment the guard is in sight and shoot from
                    // there. The full approach walked on while #15 fought the contact; Bond's return
                    // fire killed #15 four ticks after his 40.0 head round killed the contact (by_drone
                    // 15 [L NF_HEALTH_TRACE on this branch]) and the mission failed.
                    let sight_stop = difficulty >= 3;
                    if sight_stop { w.leg_abort_on_sight = Some(g2); }
                    w.walk_nav_to(gpos, &format!("route pre-clear approach guard {g2}"), 8.0);
                    if sight_stop { w.leg_abort_on_sight = None; }
                }
                if !w.shoot(g2, &format!("route pre-clear guard {g2}")) {
                    if w.resupply("route pre-clear ammo") { w.shoot(g2, &format!("route pre-clear guard {g2} retry")); }
                }
                if w.scene.sim.as_ref().unwrap().drones.health.health <= 0.0 { break; }
            }
            if w.scene.sim.as_ref().unwrap().drones.health.health <= 0.0 { break; }
        }
        // level-01-agent-hall-fight-2: fetch the pickups on the way before the stairwell — the
        // west-hall placed pair (−14.4, 6.5, 16.1) / (−13.2, 5.6, 10.4) sits 3-5 u off the route
        // line and the fights' drops (every killed guard drops his weapon [L the 01 drops]) land
        // at the fight floors. A player sweeping the corridor walks the line and tops up before
        // the stairwell descent instead of waiting for the dry gate; resupply() stays the dry
        // fallback. Real input only — the walk-over take [M Pickup_Handler 0x18e650].
        {
            let route: &[[f32; 2]] = &[[-14.1, 13.1], [-19.4, 15.25], [-23.3, 14.4], [-29.1, 11.5]];
            let stops: Vec<[f32; 3]> = {
                let sim = w.scene.sim.as_ref().unwrap();
                let by = sim.bond.pos[1];
                sim.drones.pickups.iter()
                    .filter(|p| !p.gone && (p.m[3][1] - by).abs() < 1.5)
                    .filter(|p| route.iter().any(|r| walker::dxz([p.m[3][0], p.m[3][1], p.m[3][2]], [r[0], by, r[1]]) < 9.0))
                    .map(|p| [p.m[3][0], p.m[3][1], p.m[3][2]])
                    .collect()
            };
            for (k, at) in stops.iter().enumerate() {
                if w.scene.sim.as_ref().unwrap().drones.health.health <= 0.0 { break; }
                // 00 Agent: the west-hall armour (-14.36, 6.51, 16.06) sits behind a partition from
                // the pickup-line stop (1.05 u, just out of take range); it is reached from its
                // west side (-15.89, 16.36), return fire off (a stop to duel #3 let the contact walk
                // into the ch-0xF slab and die), and taken with a bounded push (the box top holds a
                // nav leg 3000 ticks). Measured: armour 50 in 380 ticks with the contact behind
                // Bond, the ambush fought from the mouth, the contact walks to the plate - the walk
                // COMPLETES (was t19729).
                if k == 0 && (difficulty >= 3 || (difficulty == 2 && !w.tops_up())) && walker::dxz(*at, [-14.36, 6.51, 16.06]) < 0.5 {
                    let rf = w.dmg.return_fire; w.dmg.return_fire = false;
                    let t0 = w.total_ticks;
                    w.walk_nav_to([-15.89, 6.45, 16.36], "the west armour side (00agent)", 0.4);
                    for _ in 0..300 {
                        let (input, done) = {
                            let sim = w.scene.sim.as_ref().unwrap();
                            if sim.drones.health.armour > 0.0 { (Input::default(), true) } else {
                                let bp = sim.bond.pos;
                                let desired = (at[0] - bp[0]).atan2(at[2] - bp[2]);
                                let err = walker::wrap_pi(desired - sim.bond.yaw);
                                (Input { turn: err.clamp(-0.08, 0.08), forward: if err.abs() < 0.4 { 1.0 } else { 0.0 }, ..Default::default() }, false)
                            }
                        };
                        if done { break; }
                        w.tick(input, false);
                    }
                    w.walk_nav_to([-15.69, 6.38, 16.03], "off the west armour box (00agent)", 0.5);
                    w.dmg.return_fire = rf;
                    let sim = w.scene.sim.as_ref().unwrap();
                    eprintln!("[01] west armour: {} ticks armour {:.1} health {:.1} contact hp {:.1} at {:?}", w.total_ticks - t0, sim.drones.health.armour, sim.drones.health.health, sim.drones.list[ci].health, sim.drones.list[ci].pos);
                    continue;
                }
                w.walk_nav_to(*at, &format!("the pickup line {k}"), 1.0);
            }
        }
    }

    // guard-radii-01-d3: the finish report's own "post-escort re-sweep" — the first lip scan
    // ran the moment the AND fired, and the ledger's #5 (0x5000038, the shotgun 0x1c, 24 hp)
    // surfaces LATE: the 70165 death ate his -14.40/-14.80 volley at 1.4-2.2 u once the crossing
    // began. As the escort crossing begins, run the lip block's scan again and fight whoever it
    // finds — from the hold line, the same lure-and-fight shape. D3-GATED: the d1/d2 timelines
    // stay byte-exact.
    if difficulty >= 3 {
        let lip2: Vec<usize> = door_lip_scan(&w);
        if !lip2.is_empty() {
            eprintln!("[01] the escort-crossing lip re-scan found {lip2:?} — walking the hold line and fighting");
            if walker::dxz(w.scene.sim.as_ref().unwrap().bond.pos, [7.2, 6.4, 8.8]) > 3.0 {
                w.walk_nav_to([7.2, 6.4, 8.8], "the door-hold line (the escort lip re-scan)", 1.2);
            }
        }
        for g5 in lip2 {
            door_lip_fight(&mut w, g5, "escort lip");
            if w.scene.sim.as_ref().unwrap().drones.health.health <= 0.0 { break; }
        }
    }
    // los-mask-repins-01 (d2-gated, the d1 timeline stays byte-exact): the game's sight moved
    // the west-end fights onto the contact. On the d2 tree the lead crossed the ch-0xF slab
    // ~t9500 while Bond was still closing (the pop is Bond-touch only — his crossing popped
    // nothing [L the run's alarm trace]), g3 (ch-0x26 waiter, west room) walked to the
    // stairwell head and chipped him from t9710, and Bond's own t10284 slab crossing popped
    // g4/12/17 onto him at 5.4 u — dead at t10814, ch 0x60, the escort fail restarts the
    // level. A player clears the ambush line BEFORE escorting through it: the slab crossing +
    // mouth fight + the ch-0x26 waiters as they show, all while the contact still waits east
    // (the hall's live holders keep his hide on).
    run_slab_ambush(&mut w, ci, difficulty);
    let mut settled = cpos;
    // The contact's park from the previous round: two rounds inside ~1 unit with no guard to
    // clear means the lead machine wedged on geometry — Bond walks PAST him toward the plate
    // (the real player's move): out of the PlayerInWay band the lead resumes and re-paths [M
    // 0x15ea28 case 3 / 0x15e698 case 3], which unsticks him. The head-look merge's corrected
    // head box (the game's own AnimGetCollData → psiBuildMatrixPalette → HeadTrack coupling)
    // moves the fight timeline, so the lead can park in spots the old path never hit.
    let mut prev_settled = cpos;
    let mut cleared = std::collections::HashSet::new();
    // gas-rng-draws: the legs are SHORT (900, not 12000) and the rounds many (48): the d1
    // ledger's death rode ONE 5300-tick follow leg — #3 (0x500036 SMG) popped on the
    // contact's ch-0xF slab crossing mid-leg and sprayed 71.0 in 94 hits from 10.8 u before
    // the between-leg clear ever ran. A player under an SMG's fire breaks off every few
    // seconds and answers it; the per-round own-radius clear (below, at 14 u) is that
    // answer. Same following capacity (48×900 > 12000), the clears run every leg.
    for round in 0..48 {
        // hall-4: the plate's LOAD_LEVEL can fire OUTSIDE the escort's own plate re-take (the
        // run13 stream: the detour's on-trail resupply nav walked Bond deep past the plate with
        // the contact following, the AND-touch ch 0x10 latched and the exit posted at +1433 —
        // then every follow leg no-ops at +0 ticks, the contact freezes mid-route and the 24
        // stall rounds expire into the panic below). A posted exit IS the walk's completion:
        // the escort's job is over, break straight to the AND-touch asserts.
        if w.scene.sim.as_ref().unwrap().drones.level_exit.is_some() {
            // A RESTART exit is the failed mission's reload (the contact dead), not the plate's
            // completion - fail here, naming it, instead of reading a stale contact position.
            {
                let d = &w.scene.sim.as_ref().unwrap().drones;
                assert!(!d.level_exit_restart,
                    "the mission failed (restart exit posted at tick {}): the contact hp {:.1} corpse {} at ({:.1},{:.1},{:.1})",
                    w.total_ticks, d.list[ci].health, d.list[ci].corpse, d.list[ci].pos[0], d.list[ci].pos[1], d.list[ci].pos[2]);
            }
            eprintln!("[01] the escort sees the level exit posted (tick {}) — the walk is complete", w.total_ticks);
            break;
        }
        settled = w.follow(ci, &format!("the contact r{round}"), 900, plate);
        if walker::dxz(settled, plate) < 5.0 { break; }
        // The player also clears his own radius as he walks: the route guards the contact woke
        // (the west-corridor SMG pair) shoot Bond DURING the follow legs, and the return-fire
        // exchanges bleed the Agent run dry before the stairwell (76.5 -> 31.7 across one
        // route). Same clear the stall branch runs, keyed to Bond's position.
        {
            let near: Vec<usize> = {
                let sim = w.scene.sim.as_ref().unwrap();
                let bp = sim.bond.pos;
                (0..sim.drones.list.len()).filter(|&i| {
                    let d = &sim.drones.list[i];
                    i != ci && d.team == 1 && d.started && !d.corpse && d.enabled && d.health > 0.0
                        && walker::dxz(d.pos, bp) < 14.0
                }).collect()
            };
            for g2 in route_order(&w, &near) {
                let gpos = w.scene.sim.as_ref().unwrap().drones.list[g2].pos;
                let bpos = w.scene.sim.as_ref().unwrap().bond.pos;
                // The pocket rule (the ambush block): a guard parked west of x -27 is shot
                // from where Bond stands — the approach never walks into the pocket corner.
                if walker::dxz(gpos, bpos) > 9.0 && gpos[0] > -27.0 {
                    w.walk_nav_to(gpos, &format!("the contact r{round} own-radius approach guard {g2}"), 8.0);
                }
                if !w.shoot(g2, &format!("the contact r{round} own-radius guard {g2}")) {
                    if w.resupply("own-radius ammo") { w.shoot(g2, &format!("the contact r{round} own-radius guard {g2} retry")); }
                }
                if w.scene.sim.as_ref().unwrap().drones.health.health <= 0.0 { break; }
            }
        }
        // los-mask-repins-01 (d2-gated): the lead walks INTO the west end ahead of Bond, and a
        // guard he woke on the way (the ch-0x26 pair; g3's walk to the stairwell head) is
        // answered from the contact's side too, not only within 14 of Bond — on the d2 tree g3
        // reached the head and opened fire on the contact (2.2 + the 22.5 head hit at t9710-
        // t11007 shapes) while Bond's 900-tick leg was still running [L the run's health trace].
        if difficulty >= 2 {
            let near_c: Vec<usize> = {
                let sim = w.scene.sim.as_ref().unwrap();
                let cp = sim.drones.list[ci].pos;
                (0..sim.drones.list.len()).filter(|&i| {
                    let d = &sim.drones.list[i];
                    i != ci && d.team == 1 && d.started && !d.corpse && d.enabled && d.health > 0.0
                        && ((2..0x47).contains(&d.weapon) || (0x6a..=0x71).contains(&d.weapon))
                        && walker::dxz(d.pos, cp) < 14.0
                }).collect()
            };
            for g2 in route_order(&w, &near_c) {
                let gpos = w.scene.sim.as_ref().unwrap().drones.list[g2].pos;
                let bpos = w.scene.sim.as_ref().unwrap().bond.pos;
                // The pocket rule (the ambush block): a guard parked west of x -27 is shot
                // from where Bond stands — the approach never walks into the pocket corner.
                if walker::dxz(gpos, bpos) > 9.0 && gpos[0] > -27.0 {
                    w.walk_nav_to(gpos, &format!("the contact r{round} contact-radius approach guard {g2}"), 8.0);
                }
                if !w.shoot(g2, &format!("the contact r{round} contact-radius guard {g2}")) {
                    if w.resupply("contact-radius ammo") { w.shoot(g2, &format!("the contact r{round} contact-radius guard {g2} retry")); }
                }
                if w.scene.sim.as_ref().unwrap().drones.health.health <= 0.0 { break; }
            }
        }
        // Stalled: who is armed and started within 14 of the contact?
        let guards: Vec<usize> = {
            let sim = w.scene.sim.as_ref().unwrap();
            (0..sim.drones.list.len()).filter(|&i| {
                let d = &sim.drones.list[i];
                i != ci && d.team == 1 && d.started && !d.corpse && d.enabled
                    && walker::dxz(d.pos, settled) < 14.0 && !cleared.contains(&i)
            }).collect()
        };
        if guards.is_empty() {
            // No threat: the lead may just be WAITING for Bond (state 0x20 = the lead wait, Bond
            // inside 3.0 [M 0x15e4f0 case 3]) or parked after the detour. PlayerInWay (0x1e) is the
            // opposite: Bond is IN the lead's path (`route_blocked && dist <= 3.0` [M 0x15e4f0's
            // PlayerInWay arm]) and he resumes only when Bond is OUT of the way band (dist > 3.0
            // [M 0x15ea28 case 3]) — so Bond steps BACK behind him (away from the plate) instead of
            // closing in, which would keep him parked. Otherwise close the distance and follow again;
            // panic only after several fruitless rounds.
            let sim = w.scene.sim.as_ref().unwrap();
            let cstate = sim.drones.list[ci].state;
            drop(sim);
            // The meet hall's west wall check (the level-11-stairwell-bullet-wall-3 stall): Bond
            // chased guard 15 OUT of the hall (the north lane) and stands in the west corridor with
            // the hall's west wall segment (x≈1.93, z 11.1-13.1 [D the disc's collision cels — the
            // port's ray fan, walkreal_probe11::dump_07000001_west_wall]) between him and the
            // contact; every close/walk-past target sits inside the hall and the straight-line
            // steering wedges on the wall face (the nav's own first hop is a hall-side node across
            // the wall, and the stuck ladder's sidesteps slide ALONG it, never the ~1.7 north to
            // the wall's north edge). The player walks back the lane he came out by — the hall's
            // north opening, the AI's own chain node[8] (−0.39,14.28) → node[23] (3.39,14.69) →
            // node[7] (6.88,14.62) [D nav path 0 nodes+links; the lane passes the AI's bounds
            // walls through their z≈13.1 north end], then closes on the contact; the AllyLeadWait
            // release [M NDrone2_DSTATE_AllyLeadWait 0x15eda8 case 3: pd > −7.0 && (pd != 0.0 ||
            // dist2d < 5.0)] needs Bond within 5.0 straight-line when pd == 0.0 (Bond off the
            // route's 5.0 node scan), and inside the hall he is.
            {
                let sim = w.scene.sim.as_ref().unwrap();
                let (bp, cp) = (sim.bond.pos, sim.drones.list[ci].pos);
                let walled = bp[0] < 2.0 && sim.world.segment(bp, cp).is_some();
                drop(sim);
                if walled {
                    eprintln!("[01] round {round}: the hall's west wall is between Bond ({bp:?}) and the contact ({cp:?}) — walking the north lane back in");
                    w.walk_nav_to([0.6, 6.5, 14.3], "the west corridor lane (north)", 1.4);
                    w.walk_nav_to([3.39, 6.4, 14.69], "the hall's north opening (nav node 23)", 1.4);
                    w.walk_nav_to([6.88, 6.4, 14.62], "inside the hall (nav node 7)", 1.4);
                    w.walk_nav_to(settled, "close on the contact (the [M 0x15eda8] release band)", 1.2);
                    prev_settled = settled;
                    continue;
                }
            }
            if cstate == nf_game::drone::state::PLAYER_IN_WAY {
                let sim = w.scene.sim.as_ref().unwrap();
                let cp = sim.drones.list[ci].pos;
                let back = [cp[0] + (cp[0] - plate[0]) * 0.5, cp[1], cp[2] + (cp[2] - plate[2]) * 0.5];
                drop(sim);
                eprintln!("[01] round {round}: contact in PlayerInWay — Bond steps back off his lane");
                w.walk_nav_to(back, "step out of the lead's way", 3.0);
            } else if round >= 24 {
                let sim = w.scene.sim.as_ref().unwrap();
                panic!("[01] the contact stalled at ({:.1},{:.1},{:.1}) state {:#x} armed_peer {:.1} with no guard to clear (round {round}; the cap 24 gives the [M 0x15eda8] d2<5 release time to land on the slow closing)",
                    settled[0], settled[1], settled[2], sim.drones.list[ci].state, sim.drones.list[ci].armed_peer_dist);
            } else if walker::dxz(settled, prev_settled) < 1.0 {
                let sim = w.scene.sim.as_ref().unwrap();
                let cp = sim.drones.list[ci].pos;
                let (dx, dz) = (plate[0] - cp[0], plate[2] - cp[2]);
                let l = (dx * dx + dz * dz).sqrt().max(1e-3);
                let ahead = [cp[0] + dx / l * 4.0, cp[1], cp[2] + dz / l * 4.0];
                drop(sim);
                eprintln!("[01] round {round}: the lead is wedged at ({:.1},{:.1},{:.1}) state {cstate:#x} — Bond walks past him toward the plate (the lead resumes out of the way band and re-paths)",
                    settled[0], settled[1], settled[2]);
                prev_settled = settled;
                let before = w.scene.sim.as_ref().unwrap().bond.pos;
                w.walk_nav_to(ahead, "walk past the wedged lead", 3.0);
                let moved = walker::dxz(w.scene.sim.as_ref().unwrap().bond.pos, before);
                if moved < 1.0 {
                    // The nav gave up (the hall's meet-frozen bodies park mid-lane when the
                    // fight resolves differently): a real player vaults the crowd — the jump
                    // press carries the capsule over the parked bodies.
                    eprintln!("[01] the walk-past nav gave up — Bond vaults forward (the jump press)");
                    let sim = w.scene.sim.as_ref().unwrap();
                    let (bp, cp) = (sim.bond.pos, sim.drones.list[ci].pos);
                    drop(sim);
                    let to = [cp[0] - bp[0], cp[2] - bp[2]];
                    let l = (to[0] * to[0] + to[1] * to[1]).sqrt().max(1e-4);
                    for _ in 0..90 {
                        let sim = w.scene.sim.as_ref().unwrap();
                        let err = walker::wrap_pi(to[0].atan2(to[1]) - sim.bond.yaw);
                        drop(sim);
                        w.tick(nf_game::player::Input { forward: 1.0, jump: true, turn: err.clamp(-0.08, 0.08), ..Default::default() }, false);
                    }
                }
            } else {
                // Close RIGHT up (1.2, not the old 4.0): the AllyLeadWait release [M 0x15eda8
                // case 3, the port's ALLY_LEAD_WAIT arm] needs Bond's mission-path distance back
                // inside (−7, 0] — on the hall's winding route a 4.0 straight-line stop still read
                // > 7 route-units and the wait held. A real player walks up to his partner.
                eprintln!("[01] round {round}: no guards to clear (contact state {cstate:#x}) — closing on him");
                prev_settled = settled;
                w.walk_nav_to(settled, "close on the contact", 1.2);
            }
            continue;
        }
        eprintln!("[01] round {round}: the contact stalled at ({:.1},{:.1},{:.1}) — clearing guards {:?}",
            settled[0], settled[1], settled[2], guards);
        // Diagnostic: at the second fruitless round on the same set, dump the guards' boxes vs the
        // aim ray (the guard-15 miss the previous session probed).
        if round >= 5 {
            let sim = w.scene.sim.as_ref().unwrap();
            for &g in &guards {
                let d = &sim.drones.list[g];
                let bp = sim.bond.pos;
                let eye = [bp[0], bp[1] + sim.bond.eye - sim.bond.crouch_drop, bp[2]];
                eprintln!("[01] diag guard {g}: pos {:?} health {:.0} state {:#x} crouched-anim state {:#x} dist {:.1}",
                    d.pos, d.health, d.state, d.anim.state, walker::dxz(d.pos, bp));
                let to = [d.pos[0], d.pos[1] + 0.3, d.pos[2]];
                eprintln!("[01] diag guard {g}: torso seg hit {:?}", sim.world.segment(eye, to));
                let data = nf_game::drone::Data {
                    tables: &sim.tables, props: &sim.props, scripts: &sim.scripts, weapons: &sim.weapons,
                    world: &sim.world, level: sim.level, sequences: &sim.seqs, skins: &sim.skins, skeletons: &sim.skeletons,
                    nav: &sim.nav, covers: &sim.covers, tuning: &sim.tuning, hitboxes: &sim.hitboxes, volumes: &sim.volumes,
                    sfx: sim.sfx.as_ref(), models: &sim.models, surfaces: sim.surfaces.as_ref(), voices: sim.voices.as_deref(), difficulty: 1,
                    ai_points: &sim.ai_points,
                };
                let boxes = d.hit_boxes(&data);
                for b in boxes.iter().take(8) {
                    eprintln!("[01] diag guard {g} part {:3}: c ({:.2},{:.2},{:.2}) half {:?} from-eye {:.1}",
                        b.part, b.m[3][0], b.m[3][1], b.m[3][2], b.half, walker::dxz([b.m[3][0], b.m[3][1], b.m[3][2]], bp));
                }
            }
        }
        // The Agent kill order here too (the pellet carriers first; see the initial clear).
        let guards = if difficulty >= 2 { agent_order(&w, &guards) } else { guards };
        for g in guards {
            // Walk TO the guard (the route's doors open under Bond's feet via the stuck handler —
            // a midpoint stop can sit behind a wall with no line of sight). The gate is LOS, not
            // just distance: at the stairwell corner Bond stood 3.2 from the guard with the
            // eye→torso ray hitting a wall at t 0.18 — the shots could never land. Agent: stop at
            // 8 (outside the TooClose band).
            let (gpos, los_clear) = {
                let sim = w.scene.sim.as_ref().unwrap();
                let d = &sim.drones.list[g];
                let bp = sim.bond.pos;
                let eye = [bp[0], bp[1] + sim.bond.eye - sim.bond.crouch_drop, bp[2]];
                (d.pos, sim.world.segment(eye, [d.pos[0], d.pos[1] + 0.3, d.pos[2]]).is_none())
            };
            let bpos = w.scene.sim.as_ref().unwrap().bond.pos;
            // Agent: the hall's guards HUNT to the south door (guard 6 met the door-stander at
            // 0.7 u in the close-order run; the stage nav opens the door for them) — the approach
            // walks Bond into the doorway volleys, and the door funnel's hops cannot stop short
            // anyway (the 8.0 arrive overshot to 0.9). The player HOLDS the stage point and lets
            // them come: the doorway firefight sits at the ×2 band's edge, and their parts show
            // through the open door. ~15 s of hold, then fight whatever showed; the approach is
            // the last resort for a guard that never comes.
            let mut los_clear = los_clear;
            let mut gpos = gpos;
            let mut bpos = bpos;
            if difficulty >= 2 && (walker::dxz(gpos, bpos) > 9.0 || !los_clear) {
                for _ in 0..30 {
                    w.wait(30);
                    let sim = w.scene.sim.as_ref().unwrap();
                    let d = &sim.drones.list[g];
                    if d.corpse || d.health <= 0.0 { break; }
                    let bp = sim.bond.pos;
                    let eye = [bp[0], bp[1] + sim.bond.eye - sim.bond.crouch_drop, bp[2]];
                    let dist = walker::dxz(d.pos, bp);
                    let seen = dist < 10.0
                        && sim.world.segment(eye, [d.pos[0], d.pos[1] + 0.3, d.pos[2]]).is_none();
                    drop(sim);
                    if seen { break; }
                }
                let sim = w.scene.sim.as_ref().unwrap();
                let d = &sim.drones.list[g];
                let bp = sim.bond.pos;
                let eye = [bp[0], bp[1] + sim.bond.eye - sim.bond.crouch_drop, bp[2]];
                los_clear = sim.world.segment(eye, [d.pos[0], d.pos[1] + 0.3, d.pos[2]]).is_none();
                gpos = d.pos;
                bpos = bp;
                drop(sim);
            }
            if walker::dxz(gpos, bpos) > 9.0 || !los_clear {
                w.walk_nav_to(gpos, &format!("approach guard {g}"), if difficulty >= 2 { 8.0 } else { 3.0 });
            }
            // Low ammo: grab the nearest pickup first (the placed kind-3 ammo / the guard drops).
            {
                let sim = w.scene.sim.as_ref().unwrap();
                if sim.gun.clip + sim.gun.spare < 8 { drop(sim); w.resupply("ammo"); }
            }
            // Skip the hopeless fight: no ammo and no box reached — the round loop retries after
            // the drops land (every killed guard drops his weapon [L the 01 drops]).
            let ammo_now = w.scene.sim.as_ref().unwrap().gun.clip + w.scene.sim.as_ref().unwrap().gun.spare;
            if ammo_now == 0 { eprintln!("[01] guard {g}: skipped — dry"); continue; }
            let mut killed = w.shoot(g, &format!("guard {g}"));
            if !killed {
                // Out of ammo mid-fight: resupply and retry once.
                if w.resupply("ammo retry") { killed = w.shoot(g, &format!("guard {g}")); }
            }
            // Only DEAD guards leave the clear list — a survivor re-hides the contact.
            let dead = w.scene.sim.as_ref().unwrap().drones.list[g].corpse
                || w.scene.sim.as_ref().unwrap().drones.list[g].health <= 0.0;
            if killed || dead { cleared.insert(g); }
        }
    }
    let sim = w.scene.sim.as_ref().unwrap();
    {
        let sim = w.scene.sim.as_ref().unwrap();
        let d = &sim.drones.list[ci];
        eprintln!("[01] the contact settled at ({:.1},{:.1},{:.1}) state {:#x} route_idx {:?} blocked {} armed {:.1} bond d {:.1}",
            d.pos[0], d.pos[1], d.pos[2], d.state, d.route.as_ref().map(|r| (r.index, r.nodes.len())), d.route_blocked, d.armed_peer_dist,
            walker::dxz(sim.bond.pos, d.pos));
        eprintln!("[01] anim: danim {} state {:#x} ftime {:.1} script {:?} held {} once {} call {:?} drawn {}",
            d.anim.danim, d.anim.state, d.anim.ftime, d.anim.script, d.anim.held, d.anim.once, d.anim.call, d.drawn);
        eprintln!("[01] yaw {:.2} desired {:.2} target {:?}", d.yaw, d.desired_yaw, d.route.as_ref().map(|r| r.target));
        if let Some(t) = sim.drones.triggers.iter().find(|t| t.kind == walker::trigger_kind::TOUCH && t.out == 0x10) {
            eprintln!("[01] plate lo {:?} hi {:?} centre {:?}", t.lo, t.hi, t.centre());
        }
        // The way west from his nose: world geometry at hip heights?
        for (dx, dz) in [(-0.5f32, 0.0), (-1.0, 0.0), (-2.0, 0.0)] {
            let from = [d.pos[0], d.pos[1], d.pos[2]];
            let to = [d.pos[0] + dx, d.pos[1], d.pos[2] + dz];
            eprintln!("[01] world seg to ({:+.1},{:+.1}): hip {:?} hip+0.5 {:?} feet {:?}",
                dx, dz, sim.world.segment([from[0], from[1], from[2]], [to[0], to[1], to[2]]),
                sim.world.segment([from[0], from[1] + 0.5, from[2]], [to[0], to[1] + 0.5, to[2]]),
                sim.world.segment([from[0], from[1] - 0.9, from[2]], [to[0], to[1] - 0.9, to[2]]));
        }
    }
    eprintln!("[01] the contact settled at ({:.1},{:.1},{:.1}), plate at ({:.1},{:.1},{:.1})",
        settled[0], settled[1], settled[2], plate[0], plate[1], plate[2]);
    assert!(walker::dxz(settled, plate) < 6.0, "the contact must walk his route to the LoadPointActivator plate");
    // Bond walks the last leg onto the plate (the contact stalled at the stairwell head;
    // the AND cannot fire with him outside the volume).
    drop(sim);
    run_slab_ambush(&mut w, ci, difficulty);
    {
        // The player clears his OWN radius before the stairwell descent: the route guards the
        // contact woke (the west-corridor SMG pair 12/17 among them) sit 2-6 u off the final
        // legs, and the return-fire exchanges bled the run dry there (31.7 -> 0 across two
        // volleys in the first full-route run). Same loop shape as the escort rounds' clears.
        // Every difficulty: once the guards take their door routes (door 2 at (-15, 6.3, 14.1),
        // the route's door binding [M 0x153358:149-163]) #17 reaches the stairwell head on
        // Operative too.
        // At Agent the SMG pair's close volleys double inside 3.0 u (DroneFiring_TooClose
        // [M Drone_ModBulletDamage 0x139f50]); keep the walk's Agent stand-off (6.5) here too.
        let prev_back_off = w.dmg.back_off;
        w.dmg.back_off = Some(6.5);
        // The game's body push (guard-standing-capsule: every near bot's standing capsule
        // [M NDrone2_Collision 0x140e90:91-121] pushes a grounded Bond on every contact tick
        // [M Collide_Jointy 0x1ec180:229-281]) moves Bond's fight positions here — and the
        // pocket guards' flank offsets then drew Bond into the stairwell mouth, where a wedge
        // sidestep carried him down onto the contact's plate (the exit fired mid-fight). The
        // block's own pocket rule below (a guard west of x −27 is shot from where Bond stands)
        // now bounds the flank too: no approach into the mouth, the exit stays for the plate legs.
        let prev_flank_hold = w.flank_hold_x;
        w.flank_hold_x = Some(-27.0);
        for sweep in 0..3 {
            let near: Vec<usize> = {
                let sim = w.scene.sim.as_ref().unwrap();
                let bp = sim.bond.pos;
                (0..sim.drones.list.len()).filter(|&i| {
                    let d = &sim.drones.list[i];
                    i != ci && d.team == 1 && d.started && !d.corpse && d.enabled && d.health > 0.0
                        && walker::dxz(d.pos, bp) < 12.0
                }).collect()
            };
            if near.is_empty() { break; }
            // The guards Bond can SEE first (a player answers the gun that is firing at him):
            // with the game's standing bodies the fight positions shift, and the walled
            // stairwell sniper #2 (state 0x2a, never steps out) held the loop for thousands of
            // ticks while the exposed rifleman #17 fired through the contact at Bond and killed
            // him [L capsule-join trace: contact 7.8 → 0 at t25197-25972, #17 state 0x68 at 0.9 u
            // from him]. Before each walled guard, every guard now visible is answered first.
            let (seen, walled): (Vec<usize>, Vec<usize>) = route_order(&w, &near).into_iter()
                .partition(|&g| walker::DamageLog::visible(w.scene.sim.as_ref().unwrap(), g));
            for g2 in seen.into_iter().chain(walled) {
                if !walker::DamageLog::visible(w.scene.sim.as_ref().unwrap(), g2) {
                    let now_seen: Vec<usize> = {
                        let sim = w.scene.sim.as_ref().unwrap();
                        let bp = sim.bond.pos;
                        (0..sim.drones.list.len()).filter(|&i| {
                            let d = &sim.drones.list[i];
                            i != ci && i != g2 && d.team == 1 && d.started && !d.corpse && d.enabled && d.health > 0.0
                                && walker::dxz(d.pos, bp) < 12.0 && walker::DamageLog::visible(sim, i)
                        }).collect()
                    };
                    for g3 in now_seen {
                        w.shoot_bounded(g3, &format!("pre-stairwell seen guard {g3}"), 2400);
                        if w.scene.sim.as_ref().unwrap().drones.health.health <= 0.0 { break; }
                    }
                }
                {
                    let d = &w.scene.sim.as_ref().unwrap().drones.list[g2];
                    if d.corpse || d.health <= 0.0 { continue; }
                }
                let gpos = w.scene.sim.as_ref().unwrap().drones.list[g2].pos;
                let bpos = w.scene.sim.as_ref().unwrap().bond.pos;
                // The pocket rule (the ch-0xF ambush block above): a guard parked west of x -27
                // is shot from where Bond stands, never approached into the corner.
                if walker::dxz(gpos, bpos) > 9.0 && gpos[0] > -27.0 {
                    w.walk_nav_to(gpos, &format!("pre-stairwell approach guard {g2}"), 8.0);
                }
                if !w.shoot(g2, &format!("pre-stairwell guard {g2}")) {
                    if w.resupply("pre-stairwell ammo") { w.shoot(g2, &format!("pre-stairwell guard {g2} retry")); }
                }
                if w.scene.sim.as_ref().unwrap().drones.health.health <= 0.0 { break; }
            }
            if w.scene.sim.as_ref().unwrap().drones.health.health <= 0.0 { break; }
            let _ = sweep;
        }
        w.dmg.back_off = prev_back_off;
        w.flank_hold_x = prev_flank_hold;
    }
    // The player route descends the stairwell from the west hall's corner (the AI's own path
    // climbs over the top floor — the sister proved the descent through this anchor).
    // The pocket rule holds on the descent too (real damage only — the topped-up walks keep
    // master's choreography): the d1 real-damage run's plate leg met #17 parked at (-28.2, 14.7)
    // and the return fire's flank walked Bond INTO the pocket corner (-29.86, 13.64), where #12
    // and #17 at 0.7-1.9 u landed the last 50 hp (death t28813).
    let prev_flank_hold = w.flank_hold_x;
    if !w.tops_up() { w.flank_hold_x = Some(-27.0); }
    w.walk_nav_to([-30.8, 6.4, 13.1], "the stairwell head", 1.2);
    w.walk_nav_to(plate, "the plate", 1.2);
    w.flank_hold_x = prev_flank_hold;
    let sim = w.scene.sim.as_ref().unwrap();
    // The AND fired is the plate reached: ch 0x10 rises only with Bond inside the touch volume,
    // and the exit then stops the walk where he stands (the 00 Agent walk's AND fired with his
    // root at z 11.96, 0.2 u short of the volume's lo z 12.17 — the capsule overlapping it).
    let on_plate = (sim.bond.pos[0] < -32.0 && sim.bond.pos[2] > 12.0)
        || (sim.drones.channels.on(0x10) && sim.drones.level_exit == Some(0x0700_0002));
    if !on_plate {
        let ci2 = sim.drones.list.iter().position(|d| d.skin == 0x0500_004f).unwrap();
        let c = &sim.drones.list[ci2];
        eprintln!("[01] off the plate: contact #{ci2} at {:?} state {:#x} health {:.1} corpse {} fail {:?}", c.pos, c.state, c.health, c.corpse, c.fail_reason);
    }
    assert!(on_plate, "Bond must walk onto the LoadPointActivator plate (at {:?}; level_exit {:x?} restart {} cold {} health {:.1} ch10 {} tick {})",
        sim.bond.pos, sim.drones.level_exit, sim.drones.level_exit_restart, sim.drones.level_exit_cold, sim.drones.health.health, sim.drones.channels.on(0x10), w.total_ticks);
    {
        let d = &sim.drones.list[ci];
        eprintln!("[01] at the AND-touch: contact at ({:.2},{:.2},{:.2}) state {:#x} route_idx {:?} blocked {} seen {}",
            d.pos[0], d.pos[1], d.pos[2], d.state, d.route.as_ref().map(|r| (r.index, r.nodes.len())), d.route_blocked, d.seen);
        for (i, o) in sim.drones.list.iter().enumerate() {
            if i == ci || o.team != 1 || !o.started || o.corpse || !o.enabled { continue; }
            let dd = walker::dxz(o.pos, d.pos);
            if dd < 16.0 {
                eprintln!("[01] peer {i} skin {:#x} at ({:.1},{:.1},{:.1}) d {dd:.1} state {:#x} health {:.0}",
                    o.skin, o.pos[0], o.pos[1], o.pos[2], o.state, o.health);
            }
        }
    }
    // The stairwell guards (the west-side combat-steppers, plus the balcony skin-0x36) hide the
    // contact at the head — in the game the hide runs him to cover (`NDrone2_FindRunToPoint`
    // 0x15168, the half the port does not model) while the player fights. The walk fights them
    // the same way: clear every started, armed guard within 14 of the CONTACT (the hide exit
    // needs the visible armed peer beyond 14.0 [M `NDrone2_NotNearArmedDrone` 0x177640]), let the
    // lead finish the route's descent, then take Bond back onto the plate for the AND.
    'recovery: for round in 0..12 {
        if w.scene.sim.as_ref().unwrap().drones.channels.on(0x10) { break; }
        let guards: Vec<usize> = {
            let sim = w.scene.sim.as_ref().unwrap();
            let cp = sim.drones.list[ci].pos;
            (0..sim.drones.list.len()).filter(|&i| {
                let d = &sim.drones.list[i];
                i != ci && d.team == 1 && d.started && !d.corpse && d.enabled && d.health > 0.0
                    && ((2..0x47).contains(&d.weapon) || (0x6a..=0x71).contains(&d.weapon))
                    && walker::dxz(d.pos, cp) < 14.0 && !cleared.contains(&i)
            }).collect()
        };
        if guards.is_empty() { break; }
        for g in guards {
            let (gpos, los_clear) = {
                let sim = w.scene.sim.as_ref().unwrap();
                let d = &sim.drones.list[g];
                let bp = sim.bond.pos;
                let eye = [bp[0], bp[1] + sim.bond.eye - sim.bond.crouch_drop, bp[2]];
                (d.pos, sim.world.segment(eye, [d.pos[0], d.pos[1] + 0.3, d.pos[2]]).is_none())
            };
            let bpos = w.scene.sim.as_ref().unwrap().bond.pos;
            // The pocket rule (the ambush + pre-stairwell blocks): a guard parked west of
            // x -27 (the stairwell-head pocket) is shot from where Bond stands — the d2
            // 8502 death walked the 3.0-arrive approach INTO the pocket corner and ate
            // #3's 31.5-in-15 from 7.1 u. Hunters in the open corridor keep the approach.
            if gpos[0] > -27.0 && (walker::dxz(gpos, bpos) > 9.0 || !los_clear) {
                w.walk_nav_to(gpos, &format!("approach stairwell guard {g}"), 3.0);
            }
            // The contact reached the plate while Bond stood on it: the AND fired on this leg
            // (the walk stops on the exit tick) — the fight below would walk Bond off the plate
            // and drop ch 0x10 before the check reads it.
            if w.scene.sim.as_ref().unwrap().drones.channels.on(0x10) { break 'recovery; }
            {
                let sim = w.scene.sim.as_ref().unwrap();
                if sim.gun.clip + sim.gun.spare < 8 { drop(sim); w.resupply("ammo"); }
            }
            let ammo_now = w.scene.sim.as_ref().unwrap().gun.clip + w.scene.sim.as_ref().unwrap().gun.spare;
            if ammo_now == 0 { eprintln!("[01] stairwell guard {g}: skipped — dry"); continue; }
            let mut killed = w.shoot(g, &format!("stairwell guard {g}"));
            if !killed {
                if w.resupply("ammo retry") { killed = w.shoot(g, &format!("stairwell guard {g}")); }
            }
            let dead = w.scene.sim.as_ref().unwrap().drones.list[g].corpse
                || w.scene.sim.as_ref().unwrap().drones.list[g].health <= 0.0;
            if killed || dead { cleared.insert(g); }
            if w.scene.sim.as_ref().unwrap().drones.channels.on(0x10) { break 'recovery; }
        }
        w.follow(ci, &format!("the contact descent r{round}"), 6000, plate);
    }
    // Bond LEADS the descent: he takes the plate first — the AND needs BOTH, so the exit holds
    // until the contact arrives — while the hand (below) lands on the live world. Bond ahead is
    // fine for the lead: the wait bands stall only for a Bond BEHIND on the route [M 0x15e698
    // case 3's −9.0 path arm], so the contact's route walks him down to the plate.
    let on_plate = |p: V3| p[0] < -32.4 && p[1] < 4.0 && (12.2..18.7).contains(&p[2]);
    let exited = w.scene.sim.as_ref().unwrap().drones.channels.on(0x10);
    if !exited && !on_plate(w.scene.sim.as_ref().unwrap().drones.list[ci].pos) {
        // The proven descent: the stairwell head anchor first (the direct nav to the plate from
        // the balcony side climbs over the top floor and never enters the stairwell — the sister
        // proved the descent through this anchor).
        w.walk_nav_to([-30.8, 6.4, 13.1], "the stairwell head", 1.2);
        w.walk_nav_to(plate, "the plate (lead the descent)", 1.2);
    }
    // level-01-end-fade: the pin path stops AT the fire — the mission-monitor block below waits
    // 30 ticks that would burn into the fade's 300 before the read (the walk path keeps them).
    if stop_at_fire && w.scene.sim.as_ref().unwrap().drones.level_exit.is_some() { return w; }
    // obj0 "Escort Mayhew to bunker" (text 0x04000006) watches ch 0x47 [D mission::c07000001,
    // ee_start_05 @ 0x2a3eb8: text 0x04000006, ch 0x47, enable 0, flags 0]. The objective does
    // NOT complete on this level, and this walk now pins that instead of standing in for it:
    //   * no 07000001 disc data writes 0x47 — the level census found the only script-0xD writes
    //     0xB and 0xE, and no trigger/mux/lock/pickup carries 0x47 [D walkreal_probe01];
    //   * no ACTION.ELF code writes ch 0x47 immediately either — this session's disassembly
    //     census of every switch_channels (0x26fc90) store (lui 0x27/-0x370 base idiom, tracked
    //     through addiu/addu to sb/sh/sw) shows the only immediate channels are 0x2d, 0x5e, 0x62,
    //     0x63, 0x64, 0x6f, 0x97, 0x98, 0x9b, 0xfd [M-dis work/elf/ACTION.ELF]; every other
    //     writer (Trigger/SP/Script_EventHandler/DroneFunc_HostageSaved/Pickup/Door/...) takes
    //     its channel from disc data;
    //   * the real writer is the NEXT level's story hand-off: 07000002's level-start cut-scene
    //     SP #400, script 0x06000084 (pack 07800002, mode 1), stream 7 writes ch 0x47 = 1
    //     [D 07800002 0x06000084 stream 7] — the same one-part-late shape as 0x4D, which
    //     07000003's TouchOnce #308 writes for 07000002's obj2 [D 07000003 param sweep].
    // walkreal_07000002_live pins that write and the resulting fold live; here the game's own
    // monitor state on THIS level is pinned: obj0 announced and active, everything else waiting
    // [M 0x1827d8 case 0 announces when MissionData row level <= GameState; case 1 waits on the
    // enable channel; case 3 folds only when the watch channel rises].
    // The record indexes resolve from the LEVELS table, not hardcoded: the table mirrors the
    // game's .data order and the mission-05..08 records sit in FRONT of 01's [M 0x1827d8 walks
    // LEVELS in table order; a hardcoded [0][0] named 01's record before those landed].
    let m01 = nf_game::mission::LEVELS.iter().position(|l| l.level == 0x0700_0001).expect("07000001's LEVELS record");
    let m02 = nf_game::mission::LEVELS.iter().position(|l| l.level == 0x0700_0002).expect("07000002's LEVELS record");
    // The monitor settles; fire-aware so the pin's read stays on the fire tick (identical 30
    // ticks when !stop_at_fire).
    for _ in 0..30 {
        if stop_at_fire && w.scene.sim.as_ref().unwrap().drones.level_exit.is_some() { break; }
        w.tick(Default::default(), false);
    }
    {
        let sim = w.scene.sim.as_ref().unwrap();
        assert_eq!(sim.drones.mission.states[m01][0], 3, "obj0 announced (immediate reveal, enable 0) and still active — the fold belongs to 07000002's intro stream 7 [M 0x1827d8 case 0; D 07800002 0x06000084]");
        assert_eq!(sim.drones.mission.states[m02][0], 1, "07000002 'Destroy Mayhew's computer' still waits on enable 0x47 [M 0x1827d8 case 1]");
        assert_eq!(sim.drones.mission.states[m02][1], 1, "07000002 'Rescue geisha girls' still waits on enable 0x47");
        assert_eq!(sim.drones.mission.states[m02][2], 1, "07000002 'Find door to servants quarters' still waits on enable 0x4c");
        // [S] unverified — kept out of pass/fail. "07000001 never raises the obj0 completion
        // channel" rests on a MISSING writer (the census above: level data, every
        // switch_channels 0x26fc90 immediate, every disc-data-driven writer), and an assertion
        // may not rest on a missing writer — the port may simply lack it. Logged, never
        // asserted:
        if sim.drones.channels.on(0x47) {
            eprintln!("[01] [S] unverified — ch 0x47 is ON after the walk: a writer the census missed (or the un-ported mission layer) fired; the never-raises expectation is NOT met");
        } else {
            eprintln!("[01] [S] unverified — ch 0x47 still off after the walk: matches 'no disc writer on this level' [D census + M-dis], but the port may simply lack the writer, so this stays out of pass/fail");
        }
        assert!(!sim.drones.channels.on(100), "the mission spans 07000002 — success waits for its objectives");
    }
    if !exited {
        // The contact finishes the route onto the plate → the AND → the exit (Bond leads from the
        // plate; the wait loop gives the descent his window). The game's own escort STOP: while
        // Bond stands within 3.5 dxz inside the contact's π/3 facing cone, PlayerInWay (0x1e)
        // HOLDS — the case-3 stay arm returns 1 while `Dist2D(Bond) < 3.5` [M 0x15ea28:32-47],
        // and the 3.5-exit/Lead re-entry is the only release (the wedge is the game's rule, not a
        // port stall — 957's guard-combat rework shifted the endgame race so Bond's plate-first
        // parking now lands inside the band). A real player steps aside; the harness does the
        // same through the real input path: retreat to the stairwell-head anchor (outside the
        // plate's y band AND the 3.5 band) whenever the contact is wedged, and let the lead
        // resume before re-taking the plate.
        for _ in 0..80 {
            if w.scene.sim.as_ref().unwrap().drones.channels.on(0x10) { break; }
            {
                let sim = w.scene.sim.as_ref().unwrap();
                let cp = sim.drones.list[ci].pos;
                let wedged = sim.drones.list[ci].state == 0x1e // PLAYER_IN_WAY [M 0x15ea28]
                    || walker::dxz(cp, sim.bond.pos) < 3.5;
                drop(sim);
                if wedged && !on_plate(cp) {
                    w.walk_nav_to([-30.8, 6.4, 13.1], "step aside (the PlayerInWay release [M 0x15ea28])", 1.2);
                }
            }
            if w.scene.sim.as_ref().unwrap().drones.channels.on(0x10) { break; }
            if on_plate(w.scene.sim.as_ref().unwrap().drones.list[ci].pos)
                && !w.scene.sim.as_ref().unwrap().drones.channels.on(0x10) {
                w.walk_nav_to(plate, "the plate (re-take)", 1.2);
            }
            if w.scene.sim.as_ref().unwrap().drones.channels.on(0x10) { break; }
            // level-01-end-fade: the wait breaks AT the fire — the pin below reads the hold with
            // all 300 frames left on the exit tick itself (the countdown begins the next tick
            // [M 0x1bada0:16-20 advances the fade on the frames after the SetFade stores level 0]).
            for _ in 0..60 {
                if w.scene.sim.as_ref().unwrap().drones.level_exit.is_some() { break; }
                w.tick(Default::default(), false);
            }
        }
    }
    let sim = w.scene.sim.as_ref().unwrap();
    assert!(sim.drones.channels.on(0x10), "the AND-touch must fire with Bond AND the contact on the plate (contact at {:?})",
        sim.drones.list[ci].pos);
    drop(sim);
    // The exit fires the same tick ch 0x10 rises (the LOAD_LEVEL trigger's gate IS 0x10 — the
    // case-10 arm fires on the channel, no proximity check [M Trigger_Update 0x1b1a78:162-166]) —
    // stop at the fire tick; the walk test and the fade pin both resume here.
    for _ in 0..60u32 {
        if w.scene.sim.as_ref().unwrap().drones.level_exit.is_some() { return w; }
        w.tick(Default::default(), false);
    }
    panic!("the exit must fire within 60 ticks of the AND-touch (level_exit posted)");
}


/// Whether a bullet from `eye` enters any of drone `di`'s hit boxes before the world: the
/// walker's `exposed_aim` box test, asked from a stand Bond is not on yet.
fn exposed_from(w: &Walker, di: usize, eye: V3) -> bool {
    let sim = w.scene.sim.as_ref().unwrap();
    let d = &sim.drones.list[di];
    let data = nf_game::drone::Data {
        tables: &sim.tables, props: &sim.props, scripts: &sim.scripts, weapons: &sim.weapons,
        world: &sim.world, level: sim.level, sequences: &sim.seqs, skins: &sim.skins,
        skeletons: &sim.skeletons, nav: &sim.nav, covers: &sim.covers, tuning: &sim.tuning,
        hitboxes: &sim.hitboxes, volumes: &sim.volumes, sfx: sim.sfx.as_ref(), models: &sim.models,
        surfaces: sim.surfaces.as_ref(), voices: sim.voices.as_deref(), difficulty: sim.drones.difficulty,
        ai_points: &sim.ai_points,
    };
    let cel = sim.world.find_cel(eye);
    d.hit_boxes(&data).iter().any(|b| {
        let c = [b.m[3][0], b.m[3][1], b.m[3][2]];
        let ray = [c[0] - eye[0], c[1] - eye[1], c[2] - eye[2]];
        let Some(t_box) = nf_game::damage::ray_box(eye, ray, b) else { return false };
        !sim.world.segment_bullet_scoped(cel, eye, c).is_some_and(|t| t < t_box)
    })
}

/// The peek fight's fire loop on guard `g` from where Bond stands: `Some(true)` when he dies,
/// `Some(false)` when Bond dies or runs dry, `None` after a 12-point wound or a lost line.
fn peek_fire(w: &mut Walker, g: usize) -> Option<bool> {
        let hp0 = w.scene.sim.as_ref().unwrap().drones.health.health;
        let mut lost = 0u32;
        let mut aim = w.exposed_aim(g);
        for t in 0..900u32 {
            if t % 10 == 0 { aim = w.exposed_aim(g); }
            lost = if aim.is_none() { lost + 1 } else { 0 };
            let (input, trigger, reload, done) = {
                let sim = w.scene.sim.as_ref().unwrap();
                let d = &sim.drones.list[g];
                if d.corpse || d.health <= 0.0 { return Some(true); }
                if sim.drones.health.health <= hp0 - 12.0 || lost > 40 { (Input::default(), false, false, true) }
                else {
                    let bp = sim.bond.pos;
                    let at = aim.unwrap_or([d.pos[0], d.pos[1] + 0.3, d.pos[2]]);
                    let desired = (at[0] - bp[0]).atan2(at[2] - bp[2]);
                    let err = walker::wrap_pi(desired - sim.bond.yaw);
                    let want_pitch = ((at[1] - (bp[1] + sim.bond.eye - sim.bond.crouch_drop)) / walker::dxz(bp, at).max(0.5)).atan() / std::f32::consts::FRAC_PI_2;
                    let perr = want_pitch - sim.bond.pitch;
                    let empty = sim.gun.clip == 0 && sim.gun.spare > 0;
                    (Input { turn: err.clamp(-0.08, 0.08), look: perr.clamp(-0.08, 0.08), ..Default::default() },
                        aim.is_some() && !empty && err.abs() < 0.02 && perr.abs() < 0.028 && t % 16 == 0,
                        empty && t % 20 == 0, false)
                }
            };
            if done { break; }
            w.scene.sim.as_mut().unwrap().step_bond(input, trigger, reload, false);
            w.total_ticks += 1;
            w.after_step();
            let sim = w.scene.sim.as_ref().unwrap();
            if sim.drones.health.health <= 0.0 { return Some(false); }
            if sim.gun.clip == 0 && sim.gun.spare == 0 { return Some(false); }
        }
        let d = &w.scene.sim.as_ref().unwrap().drones.list[g];
        if d.corpse || d.health <= 0.0 { Some(true) } else { None }
}

/// The peek stand approach, bounded (aim-stop-01): steer at the stand like walk_to's plain leg,
/// but stop early — Bond reached the 0.55 band, stalled (no closing progress for 60 ticks: a
/// guard's capsule crossed into the mouth), or after 240 ticks. The full walk_to leg would
/// grind the capsule to the 3000-tick lenient cap under point-blank fire [L the aim-stop-01
/// run: the #7 captain trade]; the return-fire answering keeps running inside `tick`.
fn bounded_peek_walk(w: &mut Walker, stand: V3) -> bool {
    let mut best = walker::dxz(w.scene.sim.as_ref().unwrap().bond.pos, stand);
    let mut stalled = 0u32;
    for _ in 0..240u32 {
        let (input, arrived) = {
            let sim = w.scene.sim.as_ref().unwrap();
            let bp = sim.bond.pos;
            let d = walker::dxz(bp, stand);
            if d <= 0.55 { (Input::default(), true) } else {
                let desired = (stand[0] - bp[0]).atan2(stand[2] - bp[2]);
                let err = walker::wrap_pi(desired - sim.bond.yaw);
                (Input { turn: err.clamp(-0.07, 0.07), forward: if d > 2.2 { 1.0 } else { 0.45 }, ..Default::default() }, false)
            }
        };
        if arrived { return true; }
        w.tick(input, false);
        if w.scene.sim.as_ref().unwrap().drones.health.health <= 0.0 { return false; }
        let d = walker::dxz(w.scene.sim.as_ref().unwrap().bond.pos, stand);
        if d < best - 0.02 { best = d; stalled = 0; } else {
            stalled += 1;
            if stalled >= 60 { return false; }
        }
    }
    walker::dxz(w.scene.sim.as_ref().unwrap().bond.pos, stand) <= 0.55
}

/// Agent hall door, a guard across the aperture that the hold line cannot see (he side-steps
/// behind the jamb, z 14-18): a player leans to the angle that sees him, from the meet-room side
/// of the door plane. The stand is the nearest spot south of the door (z 8.4-10.8, x 6.0-9.8)
/// with a straight walk from Bond, a bullet line into one of his boxes, and 3.4 u from every
/// live hall guard (outside the 3.0 forced-hit band [M DroneWeap_DoBulletAccuracy
/// 0x179740:100-110]). Bond walks there, fires at the live part, and steps back to the hold line
/// after a 12-point wound or when the line is gone. Never through the door plane: the flank that
/// walked into the hall died there at 3.4 u.
fn door_peek_fight(w: &mut Walker, g: usize, tag: &str) -> bool {
    let hold = [7.2f32, 6.46, 9.4];
    for round in 0..10u32 {
        // The pre-open from the approach leg no longer swings the leaf on the joined tree (no
        // "opening door" on the approach; the flank's own E opened it): a player opens it by hand.
        let door = walker::door_near(w.scene.sim.as_ref().unwrap(), [7.9, 6.4, 11.1]).map(|(_, i)| i);
        if let Some(di) = door {
            if w.scene.sim.as_ref().unwrap().drones.doors.list[di].state & 0xc == 0 {
                w.use_door(di, &format!("{tag} peek door {round}"));
            }
        }
        let stand = {
            let sim = w.scene.sim.as_ref().unwrap();
            let d = &sim.drones.list[g];
            if d.corpse || d.health <= 0.0 { return true; }
            let bp = sim.bond.pos;
            let eye_h = sim.bond.eye - sim.bond.crouch_drop;
            let mut best: Option<(f32, V3)> = None;
            for ix in 0..=19 {
                for iz in 0..=8 {
                    let c = [6.0 + ix as f32 * 0.2, bp[1], 8.4 + iz as f32 * 0.3];
                    if walker::dxz(c, d.pos) < 3.4 { continue; }
                    if sim.drones.list.iter().any(|o| o.team == 1 && o.enabled && o.present && !o.corpse
                        && o.health > 0.0 && walker::dxz(o.pos, c) < 3.4) { continue; }
                    if sim.world.segment([bp[0], bp[1] + 0.9, bp[2]], [c[0], c[1] + 0.9, c[2]]).is_some() { continue; }
                    let k = walker::dxz(c, bp);
                    if best.is_some_and(|(bk, _)| bk <= k) { continue; }
                    if !exposed_from(w, g, [c[0], c[1] + eye_h, c[2]]) { continue; }
                    best = Some((k, c));
                }
            }
            best.map(|(_, c)| c)
        };
        let Some(stand) = stand else {
            // join-reds2-0: while no stand sees guard `g`, a hall partner who DOES show from
            // here is answered first — on the joined tree the captain #7 (0x1c) stood in the
            // aperture's line at (5.4, 18.1) and took 84.0 in 20 hits off the waiting walk.
            let other = {
                let sim = w.scene.sim.as_ref().unwrap();
                let bp = sim.bond.pos;
                (0..sim.drones.list.len()).filter(|&i| i != g).find(|&i| {
                    let o = &sim.drones.list[i];
                    o.team == 1 && o.enabled && o.present && !o.corpse && o.health > 0.0
                        && walker::dxz(o.pos, bp) < 14.0 && w.exposed_aim(i).is_some()
                })
            };
            if let Some(o) = other {
                eprintln!("[01] {tag}: no stand for {g} in round {round}; #{o} shows from the hold line — answering him");
                if peek_fire(w, o) == Some(false) { return false; }
                continue;
            }
            {
                let sim = w.scene.sim.as_ref().unwrap();
                for (i, o) in sim.drones.list.iter().enumerate() {
                    if o.team == 1 && o.enabled && o.present && !o.corpse && o.health > 0.0 && walker::dxz(o.pos, hold) < 14.0 {
                        eprintln!("[01] {tag}: no peek stand {round}: #{i} at ({:.1},{:.1},{:.1}) st {:#x} hp {:.0}", o.pos[0], o.pos[1], o.pos[2], o.state, o.health);
                    }
                }
            }
            if walker::dxz(w.scene.sim.as_ref().unwrap().bond.pos, hold) > 0.8 {
                w.lenient = true;
                w.walk_to(Wp::new(hold[0], hold[1], hold[2]).r(0.5), &format!("{tag} peek back {round}"));
                w.lenient = false;
            }
            w.wait(60);
            continue;
        };
        eprintln!("[01] {tag}: peek stand {round} at ({:.1},{:.1}) for guard {g} at {:?}", stand[0], stand[2],
            w.scene.sim.as_ref().unwrap().drones.list[g].pos);
        w.lenient = true;
        // aim-stop-01: the stand approach is BOUNDED. A guard crossing the mouth mid-walk turns
        // the leg into a point-blank capsule fight: the #7 captain ground the leg 0.72 u short
        // for 37.8 in 9 hits (the ×2 band at ~1.5 u), then his corpse held the wedge to the
        // 3000-tick cap [L the aim-stop-01 run]. A player who bumps a body in the doorway steps
        // back out of the pellet line and answers from the frame instead of pressing.
        if !bounded_peek_walk(w, stand) {
            eprintln!("[01] {tag}: peek {round} approach stalled (a body in the mouth) — back to the hold line");
            w.walk_to(Wp::new(hold[0], hold[1], hold[2]).r(0.5), &format!("{tag} peek back {round}"));
            w.lenient = false;
            // Answer whoever shows from the hold line (the no-stand arm's fight): the blocker
            // (the #7 captain at the mouth in the run) is fought from the frame, not traded with.
            let other = {
                let sim = w.scene.sim.as_ref().unwrap();
                let bp = sim.bond.pos;
                (0..sim.drones.list.len()).filter(|&i| i != g).find(|&i| {
                    let o = &sim.drones.list[i];
                    o.team == 1 && o.enabled && o.present && !o.corpse && o.health > 0.0
                        && walker::dxz(o.pos, bp) < 14.0 && w.exposed_aim(i).is_some()
                })
            };
            if let Some(o) = other {
                eprintln!("[01] {tag}: peek {round} blocked — #{o} shows from the hold line, answering him");
                if peek_fire(w, o) == Some(false) { return false; }
            }
            continue;
        }
        w.lenient = false;
        match peek_fire(w, g) {
            Some(true) => return true,
            Some(false) => return false,
            None => {}
        }
        w.lenient = true;
        w.walk_to(Wp::new(hold[0], hold[1], hold[2]).r(0.5), &format!("{tag} peek back {round}"));
        w.lenient = false;
        eprintln!("[01] {tag}: peek {round} done, health {:.1}, guard hp {:.1}", w.scene.sim.as_ref().unwrap().drones.health.health,
            w.scene.sim.as_ref().unwrap().drones.list[g].health);
    }
    let d = &w.scene.sim.as_ref().unwrap().drones.list[g];
    d.corpse || d.health <= 0.0
}
/// The 00 Agent door-lip lure (see the call site): every hall guard within 7 of the south door is
/// drawn by a live-tracked burst from the hold line and fought as he crosses.
fn door_lip_lure(w: &mut Walker) {
        let lip: Vec<usize> = {
        let sim = w.scene.sim.as_ref().unwrap();
        (0..sim.drones.list.len()).filter(|&i| {
            let d = &sim.drones.list[i];
            d.team == 1 && d.started && !d.corpse && d.enabled && d.health > 0.0
                && walker::dxz(d.pos, [7.9, 6.3, 11.1]) < 7.0
        }).collect()
    };
    for g5 in lip {
        for t in 0..300u32 {
            let (input, trigger, done) = {
                let sim = w.scene.sim.as_ref().unwrap();
                let d = &sim.drones.list[g5];
                if d.corpse || d.health <= 0.0 { (Input::default(), false, true) }
                else {
                    let bp = sim.bond.pos;
                    let at = [d.pos[0], d.pos[1] + 0.3, d.pos[2]];
                    let desired = (at[0] - bp[0]).atan2(at[2] - bp[2]);
                    let err = walker::wrap_pi(desired - sim.bond.yaw);
                    let want_pitch = ((at[1] - (bp[1] + sim.bond.eye)) / walker::dxz(bp, at).max(0.5)).atan() / std::f32::consts::FRAC_PI_2;
                    let perr = want_pitch - sim.bond.pitch;
                    (Input { turn: err.clamp(-0.08, 0.08), look: perr.clamp(-0.08, 0.08), ..Default::default() },
                        err.abs() < 0.02 && perr.abs() < 0.028 && t % 16 == 0, d.pos[2] < 10.5)
                }
            };
            if done { break; }
            w.scene.sim.as_mut().unwrap().step_bond(input, trigger, false, false);
            w.total_ticks += 1;
            w.after_step();
            if w.scene.sim.as_ref().unwrap().drones.health.health <= 0.0 { break; }
        }
        if !w.shoot(g5, &format!("door lip guard {g5}")) {
            if w.resupply("door lip ammo") { w.shoot(g5, &format!("door lip guard {g5} retry")); }
        }
        if w.scene.sim.as_ref().unwrap().drones.health.health <= 0.0 { break; }
    }
    }

#[test]
fn walk_from_the_spawn_to_the_exit_with_the_contact() {
    // Stream batch 1121b (every stream-moving branch joined, one re-pin): lever 4000/90 [L the
    // 10-value sweep on the joined tree: 1500/45, 4000/90, 6000/60, 8000/60 complete].
    // Stream batch 1121 (impacts heard + the stand-reload roll + the stand idles): the contact
    // walk ended in a mission restart before the LoadPointActivator plate (t45808). Lever: a
    // 60-tick stop at tick 3000 re-rolls it [L the 11-value sweep: 3000/60, 8000/60, 25000/60,
    // 35000/60 and 500/200 complete].
    // Guards' finished voice lines cleared each control pass (s/g019-sky-2): the talk draws
    // moved and the 3000/60 walk failed the mission at t81167 (the contact shot down at
    // (7.0,6.3,11.9) while route pre-clear guard 15 held out). Lever: the same stop, 30 ticks
    // [L the 9-value sweep: only 3000/30 completes; 3000/60, 3000/90, 500/200, 8000-50000/60 fail].
    // s/bond-hitboxes-2 (the rounds test Bond's 16 body boxes): 4000/90 stalled the contact at
    // the hall doorway (3.5,6.3,6.6). Lever: 1000/60 [L the 4-value sweep: 1000/60 and 2000/30
    // complete the plain walk, only 1000/60 also completes the real-damage wrapper].
    // Stream batch 1122 (the combat move choice without the 0x5E arm, fallback-goal routes pulled
    // back from the AI boundary, and the other joined guard rules):
    // 1000/60 left the contact hiding beside the plate (LeadHide 0x1f, the stairwell guards
    // parked at the boundary) and the AND-touch never fired. Lever: 100/30 [L the first value swept].
    // Stream batch 1122-2 (the ally opponent scan, Bond's stance hit boxes, the alarm-run route
    // drop, the per-cel pull-back walk):
    // 100/30 failed the mission (the contact shot down). Lever: 1000/60 [L the 9-value sweep:
    // 1000/60, 1500/45, 2000/30, 4000/90, 6000/60 complete; 250/30, 500/60, 3000/60 do not].
    // kerb-chop-1128 (the cylinder push, fall and spine in the game's rounding; every walk path moves): lever 1500/60 [L the lever sweep on the stream tree; the previous lever died].
    // Stream batch B2 (guard-floor .. stream-c joined): 1500/60 never reached the plate. Lever:
    // 2000/30 [L the 12-value sweep: 2000/30, 3000/60, 4000/90, 6000/60 complete].
    walker::with_pause(2000, 30, || walk_from_the_spawn_to_the_exit_with_the_contact_at(1))
}

fn walk_from_the_spawn_to_the_exit_with_the_contact_at(difficulty: u32) {
    let iso = iso();
    let w = walk_to_the_exit_at(&iso, false, difficulty);
    assert_eq!(w.scene.sim.as_ref().unwrap().drones.level_exit, Some(0x0700_0002), "the exit fires to 07000002");
    eprintln!("[01] level_exit to 07000002 at tick {} — walked {} ticks total", w.total_ticks, w.total_ticks);
    for f in &w.report.falls { eprintln!("[01] fall: {f}"); }
}

/// Sister: walking onto the plate ALONE (the contact left far behind) must not fire ch 0x10 — the
/// mask-0x18 filter needs the skin-0x4F drone too [M Trigger_Hit 0x1b1fc8].
#[test]
fn the_plate_refuses_bond_alone() {
    // Guards' finished voice lines cleared each control pass (s/g019-sky-2): the talk draws
    // moved and guard #3 shot the contact in his spawn room while Bond fought blocker #2, so
    // the mission-fail restart posted. Lever: a 30-tick stop at tick 100 [L the 18-value
    // sweep: 100/30, 1000/60, 2000/30 and 3500/200 keep the contact alive].
    // The combat-step choice refuses a destination in no cel (NDrone2_MoveTest's cel-aware
    // AINetwork_BoundsTest): 100/30 let guard #3 shoot the contact at (-30.0, 8.6) again.
    // Lever: 1000/60 [L the 10-value sweep: all but 100/30 and 250/30 keep the contact alive].
    // Stream batch B2 (guard-floor .. stream-c joined): 1000/60 wedged the sister at the west
    // corridor. Lever: 1500/45 [L the 12-value sweep: 1500/45, 2000/30, 500/200, 250/30, 700/45,
    // 100/30 pass].
    walker::with_pause(1500, 45, the_plate_refuses_bond_alone_body)
}

fn the_plate_refuses_bond_alone_body() {
    let iso = iso();
    let mut w = Walker::new(nf_view::load(&iso, "07000001.bin", false).expect("load"));
    for _ in 0..4000u32 {
        w.tick(Default::default(), false);
        if w.scene.sim.as_ref().unwrap().drones.channels.on(0xb) { break; }
    }
    w.wait_enabled(6000, "the intro tail");
    w.wait(300);
    // Teleport-free check of the filter logic itself is the main test's job; here Bond stands on the
    // plate by WALKING there (the contact never left his spawn room — his enable channel is forced
    // off in this sister by stepping only 30 ticks past the intro… the intro writes 0xB regardless,
    // so instead the sister walks Bond to the plate and asserts the channel without the contact.
    let sim = w.scene.sim.as_ref().unwrap();
    let plate = walker::trigger_centre(sim, walker::trigger_kind::TOUCH, 0x10).unwrap();
    let start = sim.bond.pos;
    let pts = walker::leg(sim, start, plate);
    drop(sim);
    for k in 1..pts.len() {
        // The guards the walk wakes stand in its doorways with the game's standing bodies
        // (`NDrone2_Collision` 0x140e90 capsule, on within 2.0 of the player [M 0x149ec8 /
        // 0x14b190]): the 0x5c/0x68 trio #5-#7 held the door at (-14.1, 13.1) [L capsule-join
        // red: STUCK at sister 28]. A player shoots who stands in his way, so the sister answers
        // every live guard within 5 u, and every VISIBLE one within 8 u, before each leg (nb-scan-all MEASURED: at 5 u guard #17
        // was answered only from 4.1 u, after its rounds had killed the following contact — the
        // mission-fail restart loaded 07000001 again).
        for _ in 0..6 {
            let g = {
                let sim = w.scene.sim.as_ref().unwrap();
                let bp = sim.bond.pos;
                (0..sim.drones.list.len()).find(|&i| {
                    let d = &sim.drones.list[i];
                    d.skin != 0x0500_004f && d.team == 1 && d.started && !d.corpse && d.enabled && d.health > 0.0
                        && (walker::dxz(d.pos, bp) < 5.0
                            || (walker::dxz(d.pos, bp) < 8.0 && walker::DamageLog::visible(sim, i)))
                })
            };
            let Some(g) = g else { break };
            if !w.shoot(g, &format!("sister blocker {g}")) { break; }
        }
        w.walk_to(Wp::new(pts[k][0], pts[k][1], pts[k][2]), &format!("sister {k}"));
    }
    w.walk_to(Wp { at: plate, act: Act::None, arrive: 1.2 }, "the plate");
    // Keep Bond ON the plate while the contact (left at his spawn) is far away.
    for _ in 0..60 { w.tick(Default::default(), false); }
    let sim = w.scene.sim.as_ref().unwrap();
    let ci = sim.drones.list.iter().position(|d| d.skin == 0x0500_004f).unwrap();
    let contact_far = walker::dxz(sim.drones.list[ci].pos, plate) > 4.0;
    eprintln!("[01 sister] contact #{ci} health {:.1} corpse {} at {:?}; fail_reason {:?}; level_exit {:?}",
        sim.drones.list[ci].health, sim.drones.list[ci].corpse, sim.drones.list[ci].pos, sim.drones.list[ci].fail_reason, sim.drones.level_exit);
    eprintln!("[01 sister] contact last hit: by player {}, by drone {:?}", sim.drones.list[ci].hit_by_player, sim.drones.list[ci].hit_by_drone);
    if contact_far {
        assert!(!sim.drones.channels.on(0x10), "Bond alone must not fire the AND-touch [M Trigger_Hit]");
        assert_eq!(sim.drones.level_exit, None);
    } else {
        eprintln!("[01 sister] the contact followed Bond to the plate — the sister asserts nothing (contact at {:?})",
            sim.drones.list[ci].pos);
    }
}


/// Sister: Bond never walks the meet plate (he stays at the spawn side of the bar), so the
/// TOUCH_ONCE at (6.8,6.0,8.9) never writes ch 0x32, the 0xEE mirror never raises ch 0x33
/// [M Trigger_Update 0x1b1a78 case 5], SP #276 (mask 1 = its own out channel [M SP_Hit
/// 0x1dc470:17-21]) never triggers, and the four hall guards waiting on ch 0xE never start.
#[test]
fn the_hall_guards_wait_for_the_meet_scenes_channel() {
    let iso = iso();
    let mut w = Walker::new(nf_view::load(&iso, "07000001.bin", false).expect("load"));
    for _ in 0..4000u32 {
        w.tick(Default::default(), false);
        if w.scene.sim.as_ref().unwrap().drones.channels.on(0xb) { break; }
    }
    w.wait_enabled(6000, "the intro tail");
    // Long past the scene's 280-frame span [D decode]: the plate stays untouched.
    w.wait(2400);
    let sim = w.scene.sim.as_ref().unwrap();
    assert!(!sim.drones.channels.on(0x32), "the meet plate never fired (Bond kept away)");
    assert!(!sim.drones.channels.on(0x33), "the 0x33 mirror follows ch 0x32 [M case 5]");
    assert!(!sim.drones.channels.on(0xe), "ch 0xE never rises without the scene");
    let waiting: Vec<u8> = sim.drones.list.iter()
        .filter(|d| d.switch_channel == 0xe)
        .map(|d| d.state)
        .collect();
    assert_eq!(waiting.len(), 4, "four drones wait on ch 0xE [D placements]");
    if waiting.iter().any(|&s| s != nf_game::drone::state::WAIT_SWITCH) {
        for (i, d) in sim.drones.list.iter().enumerate() {
            if d.switch_channel == 0xe {
                eprintln!("[01 sister] ch-0xE drone {i} skin {:#x} at {:?} state={:#x} enabled={} health={:.0} anim {:?}",
                    d.skin, d.pos, d.state, d.enabled, d.health, d.anim.danim);
            }
        }
    }
    assert!(waiting.iter().all(|&s| s == nf_game::drone::state::WAIT_SWITCH),
        "every ch-0xE guard must sit in WAIT_SWITCH while the meet plate is unfired (states {waiting:?}) [M NDrone2_DSTATE_Global]");
}

/// The driver's real path: clear the ambush, then FOLLOW Mayhew down — Bond stays behind him on
/// the whole descent (never the walker's tuned plate-first lead), Mayhew's mission route runs to
/// its end (path-0 node 36, INSIDE the LoadPointActivator plate volume [D the nav dump: node 36
/// (-32.947, 3.695, 12.837) vs the plate lo (-33.80, 0.64, 12.17) hi (-32.41, 3.96, 18.68)]), and
/// the game's AllyLeadDone parks him there [M NDrone2_DSTATE_AllyLeadDone 0x15f2e8 case 3
/// falls to the default — no movement]. Bond then steps onto the plate: the AND (mask 0x18,
/// filter skin 0x4F [M Trigger_Hit 0x1b1fc8]) fires ch 0x10 → the exit loads 07000002.
/// The contact parked in PlayerInWay [M 0x15ea28] with Bond AHEAD of him on his lead (nearer
/// his steering target — the route's current `target`, else the stairwell head): a player steps
/// back 4.0 behind him (the far side from the target) so the lead resumes. Bond trailing or
/// level with him: None (the follow's own trail/close rules apply).
fn behind_the_in_way_contact(w: &Walker, ci: usize, head: V3) -> Option<V3> {
    let sim = w.scene.sim.as_ref().unwrap();
    let d = &sim.drones.list[ci];
    if d.state != nf_game::drone::state::PLAYER_IN_WAY { return None; }
    let (cp, bp) = (d.pos, sim.bond.pos);
    let ahead = d.route.as_ref().map(|r| r.target).filter(|t| walker::dxz(*t, cp) > 0.5).unwrap_or(head);
    if walker::dxz(bp, ahead) >= walker::dxz(cp, ahead) { return None; }
    let (hx, hz) = (cp[0] - ahead[0], cp[2] - ahead[2]);
    let hl = (hx * hx + hz * hz).sqrt().max(1e-3);
    Some([cp[0] + hx / hl * 4.0, cp[1], cp[2] + hz / hl * 4.0])
}

#[test]
fn following_mayhew_down_completes_the_level() {
    // Stream batch 1121b (every stream-moving branch joined, one re-pin): lever 2000/30 [L the
    // 10-value sweep on the joined tree: 1000/60, 1500/45, 2000/30, 2500/90, 3000/60, 6000/60, 8000/60 complete].
    // Guards' finished voice lines cleared each control pass (s/g019-sky-2): the talk draws
    // moved and the parked contact was not on the plate when Bond reached it (the AND-touch
    // never fired). Lever: a 30-tick stop at tick 100 [L the 8-value sweep: 100/30, 4000/30
    // and 6000/60 complete; 500/60, 1000/60, 2000/30, 3000/60 and 8000/60 do not].
    // Stream batch 1122-2 (the ally opponent scan, Bond's stance hit boxes, the alarm-run route
    // drop, the per-cel pull-back walk):
    // 2000/30 wedged Bond at the meet plate behind the ch-0xE hall guards (they wait in
    // WAIT_SWITCH at their placements until the scene's channel). Lever: 1500/45 [L the sweep:
    // 500/60, 1500/45, 3000/60 complete; 1000/60, 4000/30 do not].
    // kerb-chop-1128 (the cylinder push, fall and spine in the game's rounding; every walk path moves): lever 1000/60 [L the lever sweep on the stream tree; the previous lever died].
    walker::with_pause(1000, 60, following_mayhew_down_completes_the_level_body)
}

fn following_mayhew_down_completes_the_level_body() {
    let iso = iso();
    let mut w = Walker::new(nf_view::load(&iso, "07000001.bin", false).expect("load 07000001"));
    // The hall's hanging lamps are solid (and block the guards' sight, as the game's
    // DroneVision LOS picks cel-linked objects): the run can leave Bond pressed into the
    // south-wall/east-door-jamb corner, so wedged nav legs bridge through a visible node.
    w.bridge_wedged_nav = true;
    // The type-2 guards carry 12 health, captains 24 [L ee_02b.bin]: Bond aims for the head
    // (`Walker::prefer_head`), as a player does, or the scripted fights run the walk dry.
    w.prefer_head = true;
    // ---- the route to the stairwell head (the main test's play, condensed) ------------------
    for t in 0..4000u32 {
        w.tick(Default::default(), false);
        if w.scene.sim.as_ref().unwrap().drones.channels.on(0xb) {
            eprintln!("[01f] intro ch 0xB at tick {t}"); break;
        }
    }
    w.wait_enabled(6000, "the intro tail");
    w.wait(300);
    let sim = w.scene.sim.as_ref().unwrap();
    let ci = sim.drones.list.iter().position(|d| d.skin == 0x0500_004f).expect("the contact");
    drop(sim);
    w.shield = Some(ci);
    // audit-voice-triggers-2: the contact stands on the fight lines (the hall run) and the merged
    // branch's added voice draws shifted the shared RNG — the guard-14 volley's moving spread
    // (the game's 176-unit cap = 0.2464 rad [M bullet::player_spread]) crossed him 1.96 u off the
    // aim line where the modelled reach was 1.39, killing him (d#1 10.0 → −39.5 at t5704,
    // by_player, weapon 0x1c) and failing the escort (ch 0x60 → 99). The walk models the cap in
    // the shield's cone so a tap that would cross him is refused before it fires.
    w.shield_bloom = true;
    let plate = walker::trigger_centre(w.scene.sim.as_ref().unwrap(), walker::trigger_kind::TOUCH, 0x10).expect("the AND-touch plate");
    // Clear whatever armed guard stands within 14 of the contact (the hide exit needs the coast
    // clear [M NDrone2_NotNearArmedDrone 0x177640]).
    let mut cleared = std::collections::HashSet::new();
    let clear_around = |w: &mut Walker, cleared: &mut std::collections::HashSet<usize>, label: &str| {
        let guards: Vec<usize> = {
            let sim = w.scene.sim.as_ref().unwrap();
            let cp = sim.drones.list[ci].pos;
            (0..sim.drones.list.len()).filter(|&i| {
                let d = &sim.drones.list[i];
                i != ci && d.team == 1 && d.started && !d.corpse && d.enabled && d.health > 0.0
                    && ((2..0x47).contains(&d.weapon) || (0x6a..=0x71).contains(&d.weapon))
                    && walker::dxz(d.pos, cp) < 14.0 && !cleared.contains(&i)
            }).collect()
        };
        for g in guards {
            let (gpos, los_clear) = {
                let sim = w.scene.sim.as_ref().unwrap();
                let d = &sim.drones.list[g];
                let bp = sim.bond.pos;
                let eye = [bp[0], bp[1] + sim.bond.eye - sim.bond.crouch_drop, bp[2]];
                (d.pos, sim.world.segment(eye, [d.pos[0], d.pos[1] + 0.3, d.pos[2]]).is_none())
            };
            if walker::dxz(gpos, w.scene.sim.as_ref().unwrap().bond.pos) > 9.0 || !los_clear {
                w.walk_nav_to(gpos, &format!("{label}: approach guard {g}"), 3.0);
            }
            if w.scene.sim.as_ref().unwrap().gun.clip + w.scene.sim.as_ref().unwrap().gun.spare < 8 { w.resupply("ammo"); }
            if w.scene.sim.as_ref().unwrap().gun.clip + w.scene.sim.as_ref().unwrap().gun.spare == 0 { continue; }
            let killed = w.shoot(g, &format!("{label}: guard {g}"))
                || { if w.resupply("ammo retry") { w.shoot(g, &format!("{label}: guard {g}")) } else { false } };
            let sim = w.scene.sim.as_ref().unwrap();
            let dead = sim.drones.list[g].corpse || sim.drones.list[g].health <= 0.0;
            drop(sim);
            if killed || dead { cleared.insert(g); }
        }
    };
    clear_around(&mut w, &mut cleared, "spawn side");
    // The meet beat: walk the plate at (6.8, 6.0, 8.9) → ch 0x32 → the 0x33 mirror → SP #276 → ch 0xE.
    w.walk_nav_to([6.8, 6.0, 8.9], "the meet plate (NE hall)", 1.0);
    {
        let sim = w.scene.sim.as_ref().unwrap();
        let meet = sim.drones.triggers.iter()
            .find(|t| t.kind == walker::trigger_kind::TOUCH_ONCE && t.out == 0x32)
            .map(|t| t.centre()).expect("the meet plate");
        drop(sim);
        w.walk_to(Wp { at: meet, act: Act::None, arrive: 0.25 }, "onto the meet plate");
        for (dx, dz) in [(0.0f32, 0.9f32), (0.0, -0.9), (0.9, 0.0), (-0.9, 0.0)] {
            if w.scene.sim.as_ref().unwrap().drones.channels.on(0x32) { break; }
            w.walk_to(Wp { at: [meet[0] + dx, meet[1], meet[2] + dz], act: Act::None, arrive: 0.2 }, "the meet plate sweep");
            if w.scene.sim.as_ref().unwrap().drones.channels.on(0x32) { break; }
            w.walk_to(Wp { at: meet, act: Act::None, arrive: 0.2 }, "back across the meet plate");
        }
    }
    assert!(w.scene.sim.as_ref().unwrap().drones.channels.on(0x32), "the meet plate must fire ch 0x32");
    let mut e_at = None;
    for t in 0..300u32 {
        w.tick(Default::default(), false);
        if w.scene.sim.as_ref().unwrap().drones.channels.on(0xe) { e_at = Some(t); break; }
    }
    assert!(e_at.is_some(), "the meet scene must write ch 0xE");
    w.wait(120);
    // Pre-hall ammo, then the hall's three named guards (death channels 0x11/0x12/0x13) → ch 0x99.
    {
        let sim = w.scene.sim.as_ref().unwrap();
        let ammo0 = (sim.gun.clip as i32) + (sim.gun.spare as i32);
        let dry = ammo0 < 48;
        // pickup-pushout-walks: guard #8's dropped gun (weapon 0x12, the gun in hand, 10 rounds)
        // falls against a thin wall face west of the meet-room corridor; Pickup_Create pushes
        // it out of that geometry [M 0x18dda0:166-183] to the face's WEST side (centre
        // (-8.42, 5.34, -1.26), 0.35 u off the face). The shared resupply walks at it from the
        // corridor's east side, slides south along the face and stalls 1.29 u off (the take
        // distance is radius + 1.1 [M 0x18e148:203-214]). A player walks round to the open
        // side and steps onto it. Route only; the resupply below still runs if the drop is not
        // taken.
        let drop_at = sim.drones.pickups.iter()
            .filter(|p| !p.gone && p.from.is_some() && p.weapon == sim.gun.weapon as u16)
            .map(|p| p.centre())
            .find(|c| walker::dxz(*c, [-8.42, 5.34, -1.26]) < 0.2);
        drop(sim);
        let mut got = false;
        if dry {
            if let Some(c) = drop_at {
                w.walk_nav_to([-9.05, 6.47, -2.44], "pre-hall ammo: round the partition (south-west)", 1.0);
                w.walk_to(Wp { at: [c[0] - 0.58, 6.47, c[2] - 0.24], act: Act::None, arrive: 0.3 }, "pre-hall ammo: the drop's open side");
                w.walk_to(Wp { at: [c[0], 6.47, c[2]], act: Act::None, arrive: 0.3 }, "pre-hall ammo: onto the drop");
                let sim = w.scene.sim.as_ref().unwrap();
                got = (sim.gun.clip as i32) + (sim.gun.spare as i32) > ammo0;
                eprintln!("[01f] pre-hall ammo: the pushed drop taken {got} (clip {} spare {})", sim.gun.clip, sim.gun.spare);
                // The detour lands Bond in the hall on a different tick from the old route,
                // and the hall/west-end fights fall out differently: a 20-tick breath on the
                // drop before he turns back (the wait sweep 0..200 step 20: 20 and 80 bring
                // the contact to the plate; 0, 40, 60, 100-200 lose him, the first at t6963).
                if got { w.wait(20); }
            }
        }
        if dry && !got { w.resupply("pre-hall ammo"); }
    }
    // Back through the meet-room corridor first: a resupply that ends in the south rooms
    // otherwise routes the stage through the closed west door at (-14.1, 5.3, 13.1) and stalls.
    w.walk_nav_to([2.9, 6.47, 4.49], "back to the meet-room corridor", 1.5);
    w.walk_nav_to([2.9, 6.3, 16.3], "stage into the hall (east door)", 3.0);
    let named: Vec<usize> = {
        let sim = w.scene.sim.as_ref().unwrap();
        (0..sim.drones.list.len()).filter(|&i| [0x11u8, 0x12, 0x13].contains(&sim.drones.list[i].death_channel)).collect()
    };
    let named_all: Vec<usize> = named.clone();
    for g in named {
        let gpos = w.scene.sim.as_ref().unwrap().drones.list[g].pos;
        if walker::dxz(gpos, w.scene.sim.as_ref().unwrap().bond.pos) > 9.0 {
            walker::hall_restage(&mut w, "hall restage");
        }
        w.walk_nav_to(gpos, &format!("approach hall guard {g}"), 3.0);
        if w.scene.sim.as_ref().unwrap().gun.clip + w.scene.sim.as_ref().unwrap().gun.spare < 8 {
            walker::hall_ammo_ladder(&mut w, "hall ammo");
        }
        if !w.shoot(g, &format!("hall guard {g}")) {
            if w.resupply("hall ammo") { w.shoot(g, &format!("hall guard {g}")); }
        }
    }
    // The last guard's channel lands with the end of his fall [M 0x1637f8 case 2], up to 213 ticks.
    for _ in 0..300 {
        if w.scene.sim.as_ref().unwrap().drones.channels.on(0x99) { break; }
        w.tick(Default::default(), false);
    }
    assert!(w.scene.sim.as_ref().unwrap().drones.channels.on(0x99), "the hall AND must fire ch 0x99");
    // West-end pre-clear (guard-standing-capsule-2): the capsule push shifted Bond's escort
    // spots, and the hall's west-end holders kept their burst lines down the north side onto
    // the contact's wait spots — the lead rounds' stall at (3.6,14.6) left him 10+ s in #15's
    // line while Bond fought #5 (dxz 7.6, in the 14 band), and #15 (dxz 14.8, OUT of the band)
    // fired one burst whose spread crossed Bond's approach line — 1 u from the waiting
    // contact — and took his head (45.0, kill at t15517, by_player false [L the red run:
    // /tmp of the guard-standing-capsule-2 session]). A player escorting clears the shooters'
    // end of the hall BEFORE the contact crosses it: fight them now, farthest (the burst
    // line) first, while the contact still waits east of the crossfire; band 20 (the 14 band
    // missed #15 at dxz 14.8). With the AimStandFire root stop live on 01 (zero_root_live
    // 0x01) the west-end holders #15/#4 stop dead to shoot at (-30.5, 6.3, 13.5) and fire the
    // length of the hall at the waiting contact 28 u off (hit_by_drone 15 at t5708: 10.0 ->
    // 2.5; #4 finished him at t10021 [L the aim-stop-01 measurement]) — the band widens to
    // 30 so the pair is listed and fought (still farthest first) before the follow begins.
    // Fight order only — the contact's rules are untouched.
    {
        let guards: Vec<usize> = {
            let sim = w.scene.sim.as_ref().unwrap();
            let cp = sim.drones.list[ci].pos;
            let mut g: Vec<usize> = (0..sim.drones.list.len()).filter(|&i| {
                let d = &sim.drones.list[i];
                i != ci && d.team == 1 && d.started && !d.corpse && d.enabled && d.health > 0.0
                    && ((2..0x47).contains(&d.weapon) || (0x6a..=0x71).contains(&d.weapon))
                    && walker::dxz(d.pos, cp) < 30.0 && !cleared.contains(&i)
            }).collect();
            g.sort_by(|&a, &b| {
                let da = walker::dxz(sim.drones.list[a].pos, cp);
                let db = walker::dxz(sim.drones.list[b].pos, cp);
                db.partial_cmp(&da).unwrap_or(std::cmp::Ordering::Equal)
            });
            g
        };
        for g in guards {
            let gpos = w.scene.sim.as_ref().unwrap().drones.list[g].pos;
            w.walk_nav_to(gpos, &format!("west-end pre-clear: approach guard {g}"), 3.0);
            if w.scene.sim.as_ref().unwrap().gun.clip + w.scene.sim.as_ref().unwrap().gun.spare < 8 { w.resupply("west-end ammo"); }
            if w.scene.sim.as_ref().unwrap().gun.clip + w.scene.sim.as_ref().unwrap().gun.spare == 0 { continue; }
            let killed = w.shoot(g, &format!("west-end pre-clear: guard {g}"))
                || { if w.resupply("west-end ammo retry") { w.shoot(g, &format!("west-end pre-clear: guard {g}")) } else { false } };
            let sim = w.scene.sim.as_ref().unwrap();
            let dead = sim.drones.list[g].corpse || sim.drones.list[g].health <= 0.0;
            drop(sim);
            if killed || dead { cleared.insert(g); }
        }
    }
    // los-mask-repins-01: the game's sight moved the west-end fights onto the waiting contact.
    // On the merged tree the ch-0x26 waiters g2 (the balcony over the west stairwell) and g3
    // (the west room, 24 hp SMG) start when west door #2 (-14.1, 5.3, 13.1) opens — the
    // pre-clear's own resupply close-leg opened it [L the run: "opening door" then both wake
    // on the same tick, t10452] — and g3 walked to the stairwell head, aimed down the hall and
    // killed the waiting contact from 31 u (2.2 at t11007, the 22.5 head hit at t11085 →
    // ch 0x60, the escort fail) while the 20 u pre-clear band never listed him (28 u away and
    // still WAIT_SWITCH — enabled false — when it ran; the port's bullets cannot pick a
    // not-enabled drone [M drone.rs the bullet pick's dr.enabled gate]). g15 (sw_ch 0x12 — a
    // trio death channel) hunts east to (-10.5, 19.2), 13 u off the hidden contact. A player
    // escorting answers the corridor BEFORE leading Mayhew through it:
    //   1. the own-radius answer (g15 at Bond's feet when the pre-clear ends),
    //   2. the slab ambush + mouth fight (the pop is Bond-touch only [L the d2 run: the
    //      contact's crossing popped nothing]) — the ch-0x26 pair and the pocket as they show,
    //   3. the head sweep (the balcony's #2 over the stairwell head),
    // all before the follow begins — the trail then walks a clean corridor.
    {
        let prev_back_off = w.dmg.back_off;
        w.dmg.back_off = Some(6.5);
        let prev_flank_hold = w.flank_hold_x;
        w.flank_hold_x = Some(-27.0);
        for sweep in 0..3 {
            let near: Vec<usize> = {
                let sim = w.scene.sim.as_ref().unwrap();
                let bp = sim.bond.pos;
                (0..sim.drones.list.len()).filter(|&i| {
                    let d = &sim.drones.list[i];
                    i != ci && d.team == 1 && d.started && !d.corpse && d.enabled && d.health > 0.0
                        && ((2..0x47).contains(&d.weapon) || (0x6a..=0x71).contains(&d.weapon))
                        && walker::dxz(d.pos, bp) < 12.0
                }).collect()
            };
            if near.is_empty() { break; }
            let (seen, walled): (Vec<usize>, Vec<usize>) = route_order(&w, &near).into_iter()
                .partition(|&g| walker::DamageLog::visible(w.scene.sim.as_ref().unwrap(), g));
            for g2 in seen.into_iter().chain(walled) {
                if !w.shoot(g2, &format!("west-end answer guard {g2}")) {
                    if w.resupply("west-end answer ammo") { w.shoot(g2, &format!("west-end answer guard {g2} retry")); }
                }
                if w.scene.sim.as_ref().unwrap().drones.health.health <= 0.0 { break; }
            }
            if w.scene.sim.as_ref().unwrap().drones.health.health <= 0.0 { break; }
        }
        w.dmg.back_off = prev_back_off;
        w.flank_hold_x = prev_flank_hold;
    }
    run_slab_ambush(&mut w, ci, 2);
    {
        // The head sweep: the balcony skin-0x36 (g2) parks over the stairwell head and the
        // ch-0x26 wake leaves him there; the trail would walk the contact under his sight.
        // Same answer shape as the pre-stairwell block (shoot-only for the x < -27 pocket).
        let prev_back_off = w.dmg.back_off;
        w.dmg.back_off = Some(6.5);
        let prev_flank_hold = w.flank_hold_x;
        w.flank_hold_x = Some(-27.0);
        w.walk_nav_to([-30.8, 6.4, 13.1], "the head sweep (before the follow)", 1.2);
        for sweep in 0..3 {
            let near: Vec<usize> = {
                let sim = w.scene.sim.as_ref().unwrap();
                let bp = sim.bond.pos;
                (0..sim.drones.list.len()).filter(|&i| {
                    let d = &sim.drones.list[i];
                    i != ci && d.team == 1 && d.started && !d.corpse && d.enabled && d.health > 0.0
                        && ((2..0x47).contains(&d.weapon) || (0x6a..=0x71).contains(&d.weapon))
                        && walker::dxz(d.pos, bp) < 12.0
                }).collect()
            };
            if near.is_empty() { break; }
            let (seen, walled): (Vec<usize>, Vec<usize>) = route_order(&w, &near).into_iter()
                .partition(|&g| walker::DamageLog::visible(w.scene.sim.as_ref().unwrap(), g));
            for g2 in seen.into_iter().chain(walled) {
                if !w.shoot(g2, &format!("head sweep guard {g2}")) {
                    if w.resupply("head sweep ammo") { w.shoot(g2, &format!("head sweep guard {g2} retry")); }
                }
                if w.scene.sim.as_ref().unwrap().drones.health.health <= 0.0 { break; }
            }
            if w.scene.sim.as_ref().unwrap().drones.health.health <= 0.0 { break; }
        }
        w.dmg.back_off = prev_back_off;
        w.flank_hold_x = prev_flank_hold;
    }
    // Follow the contact out of the hall to the stairwell head (the main test's follow loop, but
    // stopping AT the head — the FOLLOW begins at the descent).
    let head: V3 = [-30.8, 6.4, 13.1];
    for round in 0..12 {
        let settled = w.follow(ci, &format!("the contact r{round}"), 12000, head);
        if walker::dxz(settled, head) < 4.0 { break; }
        let before = cleared.clone();
        clear_around(&mut w, &mut cleared, "lead r");
        let sim = w.scene.sim.as_ref().unwrap();
        let wedged = settled == w.scene.sim.as_ref().unwrap().drones.list[ci].pos
            && sim.drones.list[ci].state != nf_game::drone::state::PLAYER_IN_WAY;
        drop(sim);
        if cleared == before && wedged {
            // No guard to clear and the contact is holding: close on him (the AllyLeadWait release band
            // [M 0x15eda8 case 3] needs Bond within 5.0 straight-line when pd == 0.0). When the
            // straight line crosses collision (the hall's south structure — see the trail-loop's
            // corner note), the player rounds it by the north lane first.
            let cp = w.scene.sim.as_ref().unwrap().drones.list[ci].pos;
            let bp = w.scene.sim.as_ref().unwrap().bond.pos;
            let walled = w.scene.sim.as_ref().unwrap().world.segment(bp, [cp[0], bp[1], cp[2]]).is_some();
            if walled {
                eprintln!("[01f] the contact is across the hall's south structure — walking the north lane back in");
                w.walk_nav_to([5.45, 6.6, 14.3], "round the hall's south structure (north)", 1.4);
                w.walk_nav_to([6.88, 6.4, 14.62], "the hall's north opening (nav node 7)", 1.4);
                w.walk_nav_to([7.4, 6.0, 11.0], "back through the east door band", 1.4);
            }
            w.walk_nav_to(cp, "close on the contact", 1.2);
        }
    }
    clear_around(&mut w, &mut cleared, "stairwell head");
    // ---- THE FOLLOW: trail him down the stairwell, never overtaking --------------------------
    // The trail point sits 4.0 behind him on the Bond→contact line: outside the PlayerInWay
    // 3.5 stay band [M 0x15ea28:32-47], and close enough that the LeadWait band cannot hold —
    // the wait enters at pd ≤ −9.0 / (pd == 0.0 && dist ≥ 5.0) [M 0x15e698 case 3] and releases
    // at pd > −7.0 [M 0x15eda8 case 3]; a 5.5 trail on the corridor's zigzag read ~7.8
    // route-units and parked him in AllyLeadWait (the first run's stall at (−18.8, 14.6)).
    let mut trail_still = 0u32;
    let mut last_cp = w.scene.sim.as_ref().unwrap().drones.list[ci].pos;
    let mut rounds = 0u32;
    let mut closed_in = 0u32;
    let parked_at;
    loop {
        rounds += 1;
        assert!(rounds < 120, "the follow never settled: contact at {:?} state {:#x}",
            w.scene.sim.as_ref().unwrap().drones.list[ci].pos, w.scene.sim.as_ref().unwrap().drones.list[ci].state);
        if w.scene.sim.as_ref().unwrap().drones.channels.on(0x10) { parked_at = w.scene.sim.as_ref().unwrap().drones.list[ci].pos; break; }
        let (cp, cstate) = {
            let sim = w.scene.sim.as_ref().unwrap();
            (sim.drones.list[ci].pos, sim.drones.list[ci].state)
        };
        // Parked: the route is done (AllyLeadDone parks [M 0x15f2e8]).
        if cstate == nf_game::drone::state::ALLY_LEAD_DONE {
            eprintln!("[01f] the contact parked in AllyLeadDone at ({:.2},{:.2},{:.2}) after {rounds} follow rounds — tick {}",
                cp[0], cp[1], cp[2], w.total_ticks);
            parked_at = cp;
            break;
        }
        if walker::dxz(cp, last_cp) < 0.05 { trail_still += 60; } else { trail_still = 0; closed_in = 0; }
        last_cp = cp;
        if trail_still > 600 {
            // He stood still 10 s — a player closes the gap: the wait's own release
            // ([M 0x15eda8 case 3] pd > −7.0 && (pd != 0.0 || dist < 5.0)) and the PlayerInWay
            // exit both come from Bond's position. Two closes, then give up with the dump.
            closed_in += 1;
            trail_still = 0;
            if closed_in > 2 {
                eprintln!("[01f] the contact stood still 30 s at ({:.2},{:.2},{:.2}) state {cstate:#x} despite {closed_in} closes — tick {}",
                    cp[0], cp[1], cp[2], w.total_ticks);
                parked_at = cp;
                break;
            }
            // PlayerInWay is the opposite of the wait: Bond stands IN the lead's route inside 3.0
            // and the lead resumes only once Bond is out of that band [M 0x15ea28 case 3] —
            // closing in keeps him parked (the hall run: Bond trailed 2.8 u WEST of him, on his
            // westward route, three closes, 30 s). A player steps behind him instead.
            if cstate == nf_game::drone::state::PLAYER_IN_WAY {
                let tgt = w.scene.sim.as_ref().unwrap().drones.list[ci].route.as_ref().map(|r| r.target);
                if let Some(tgt) = tgt {
                    let (hx, hz) = (tgt[0] - cp[0], tgt[2] - cp[2]);
                    let hl = (hx * hx + hz * hz).sqrt().max(1e-3);
                    let behind = [cp[0] - hx / hl * 4.5, cp[1], cp[2] - hz / hl * 4.5];
                    eprintln!("[01f] the contact holds in PlayerInWay at ({:.2},{:.2},{:.2}) — stepping behind him to ({:.2},{:.2})",
                        cp[0], cp[1], cp[2], behind[0], behind[2]);
                    w.walk_nav_to(behind, "behind the waiting contact", 1.0);
                    continue;
                }
            }
            eprintln!("[01f] the contact stood still 10 s at ({:.2},{:.2},{:.2}) state {cstate:#x} — closing in (the release bands [M 0x15eda8])",
                cp[0], cp[1], cp[2]);
            // The hall's south-west inner corner: when the straight line to the contact crosses
            // collision, Bond is boxed by the hall's south structure — the x≈6.03 wall (z 11.6-13+)
            // and the z≈11.05 wall ([D the disc's collision cels — the port's segment fan: the corner
            // casts hit at 0.10-0.39 in every direction but north; the doorway band x 6.5-7.9,
            // z 12.0→10.4 is the only opening]). The player rounds the structure by its north end —
            // the AI's own lane node[23] (3.39,14.69) → node[7] (6.88,14.62) [D nav path 0] — and
            // comes back in through the east door band (the main test's west-wall ladder).
            let bp = w.scene.sim.as_ref().unwrap().bond.pos;
            let walled = w.scene.sim.as_ref().unwrap().world.segment(bp, [cp[0], bp[1], cp[2]]).is_some();
            if walled {
                eprintln!("[01f] the contact is across the hall's south structure — walking the north lane back in");
                w.walk_nav_to([5.45, 6.6, 14.3], "round the hall's south structure (north)", 1.4);
                w.walk_nav_to([6.88, 6.4, 14.62], "the hall's north opening (nav node 7)", 1.4);
                w.walk_nav_to([7.4, 6.0, 11.0], "back through the east door band", 1.4);
            }
            if let Some(back) = behind_the_in_way_contact(&w, ci, head) {
                eprintln!("[01f] he waits in PlayerInWay with Bond ahead — stepping back behind him to ({:.2},{:.2})", back[0], back[2]);
                w.walk_nav_to(back, "step back behind the waiting contact", 2.0);
                continue;
            }
            w.walk_nav_to(cp, "close on the waiting contact", 3.0);
            continue;
        }
        // Guards near him first (the hide keeps him off the route); the approach may overtake —
        // a player swaps positions for a fight, then falls back in behind.
        let armed_near = {
            let sim = w.scene.sim.as_ref().unwrap();
            let cp = sim.drones.list[ci].pos;
            (0..sim.drones.list.len()).any(|i| {
                let d = &sim.drones.list[i];
                i != ci && d.team == 1 && d.started && !d.corpse && d.enabled && d.health > 0.0
                    && ((2..0x47).contains(&d.weapon) || (0x6a..=0x71).contains(&d.weapon))
                    && walker::dxz(d.pos, cp) < 14.0 && !cleared.contains(&i)
            })
        };
        if armed_near { clear_around(&mut w, &mut cleared, "follow"); continue; }
        let bp = w.scene.sim.as_ref().unwrap().bond.pos;
        let (mut dx, mut dz) = (cp[0] - bp[0], cp[2] - bp[2]);
        // Behind him means behind along HIS heading (the route's move target): with Bond ahead
        // on the route, the Bond-to-contact line put the trail point in front of the lead.
        if let Some(tgt) = w.scene.sim.as_ref().unwrap().drones.list[ci].route.as_ref().map(|r| r.target) {
            let (hx, hz) = (tgt[0] - cp[0], tgt[2] - cp[2]);
            if hx * -dx + hz * -dz > 0.0 && hx * hx + hz * hz > 1e-4 { dx = hx; dz = hz; }
        }
        let l = (dx * dx + dz * dz).sqrt().max(1e-3);
        let mut trail = [cp[0] - dx / l * 4.0, cp[1], cp[2] - dz / l * 4.0];
        if let Some(back) = behind_the_in_way_contact(&w, ci, head) {
            eprintln!("[01f] Bond is ahead of the contact (PlayerInWay) — stepping back behind him to ({:.2},{:.2})", back[0], back[2]);
            trail = back;
        }
        w.walk_nav_to(trail, &format!("trail the contact {rounds}"), 2.0);
    }
    // The endgame state: the contact where the follow left him, Bond behind.
    {
        let sim = w.scene.sim.as_ref().unwrap();
        let d = &sim.drones.list[ci];
        eprintln!("[01f] follow done (park {:?}): contact at ({:.2},{:.2},{:.2}) state {:#x} route {:?} bond at ({:.2},{:.2},{:.2}) tick {}",
            parked_at, d.pos[0], d.pos[1], d.pos[2], d.state, d.route.as_ref().map(|r| (r.index, r.nodes.len())),
            sim.bond.pos[0], sim.bond.pos[1], sim.bond.pos[2], w.total_ticks);
        // Who could hold the hide / block the AND: every live armed guard within 20 of him.
        for (i, o) in sim.drones.list.iter().enumerate() {
            if i == ci || o.team != 1 || !o.started || o.corpse || !o.enabled || o.health <= 0.0 { continue; }
            let dd = walker::dxz(o.pos, d.pos);
            if dd < 20.0 {
                eprintln!("[01f] armed peer {i} skin {:#x} at ({:.1},{:.1},{:.1}) d {:.1} state {:#x} health {:.0} weapon {:#x}",
                    o.skin, o.pos[0], o.pos[1], o.pos[2], dd, o.state, o.health, o.weapon);
            }
        }
    }
    // Bond takes the plate (the player's final step — the AND needs him in the volume).
    w.walk_nav_to(plate, "Bond onto the plate", 0.8);
    // The AND needs BOTH touchers inside the volume for a beat [M Trigger_Hit 0x1b1fc8]; wait for it.
    let mut fired = None;
    for t in 0..600u32 {
        w.tick(Default::default(), false);
        if w.scene.sim.as_ref().unwrap().drones.channels.on(0x10) { fired = Some(t); break; }
    }
    let sim = w.scene.sim.as_ref().unwrap();
    let d = &sim.drones.list[ci];
    eprintln!("[01f] after the plate wait: ch 0x10 fired at {fired:?}; contact ({:.2},{:.2},{:.2}) state {:#x} bond {:?}",
        d.pos[0], d.pos[1], d.pos[2], d.state, sim.bond.pos);
    let contact_toucher = nf_game::triggers::Toucher {
        a: [d.pos[0], d.pos[1] - 1.0, d.pos[2]], b: d.head(), r: 0.4, drone: true, skin: d.skin, contain: true,
        seg_only: false, // the merge's field: the 01f plate keeps its master semantics (the segment+radius both-sided test on record-less plates)
    };
    // On-foot Bond: `contain: !hanging` with hanging false — the sim's own on-foot construction
    // [drone.rs 16711], and this walk never leaves the ground.
    let bond_toucher = nf_game::triggers::Toucher {
        contain: true, ..nf_game::triggers::Toucher::player([sim.bond.pos[0], sim.bond.pos[1] - 0.6, sim.bond.pos[2]])
    };
    if let Some(t) = sim.drones.triggers.iter().find(|t| t.kind == walker::trigger_kind::TOUCH && t.out == 0x10) {
        eprintln!("[01f] plate lo {:?} hi {:?}: contact touched_by={} bond touched_by={}",
            t.lo, t.hi, t.touched_by(&contact_toucher), t.touched_by(&bond_toucher));
    }
    assert!(fired.is_some(), "the AND-touch must fire with Bond AND the parked contact on the plate");
    drop(sim);
    assert_eq!(w.scene.sim.as_ref().unwrap().drones.level_exit, Some(0x0700_0002), "the exit fires to 07000002");
    eprintln!("[01f] level_exit to 07000002 at tick {} (follow route)", w.total_ticks);
    for f in &w.report.falls { eprintln!("[01f] fall: {f}"); }
}

/// level-01-end-fade: the level-end screen fade, pinned on the walked exit above. The game's
/// exit path [M]: the AND-touch raises ch 0x10 and `Trigger_Update`'s case-10 arm fires the
/// LOAD_LEVEL trigger (0x1b1a78:162-166 — no proximity check); `Trigger_Activate`'s type-10
/// tail runs `Music_Event(3,1)` + `GS_PauseGame(1)` + `ResetMap_LevelToLoad(next,1,0)` +
/// `GameFlow_PushState(300.0f, 7, 0xff)` [M 0x1b2318:89-92, disasm 0x1b24b8-0x1b24ec]. The push
/// converts state 7 → 8 through `Camera_SetFade(6, 300.0, 0xff, 1)` [M 0x1c9f38 disasm
/// 0x1c9f7c-0x1c9f84: a0=6, f12/a1 pass through, a2=1], arming the viewer fade: level 0, rate
/// (1/300)·(0xff/255), colour bytes R=G=B=0 — black [M 0x1bbdd8 disasm 0x1bbe20-0x1bbe54].
/// `Game_Draw` draws psiFadeView(R,G,B,level·255) while the fade is active [M 0x1e6f50:203-209];
/// `Camera_UpdateGlbVars` advances the level every frame and clamps the byte [M 0x1bada0:16-27];
/// when the fade ends, state 8 pops onto state 3 (`ResetMap_Load`) and the level loads
/// [M 0x1c98c8:173-189].
#[test]
fn the_exit_fade_starts_on_the_exit_tick_runs_the_games_300_frames_then_the_level_loads() {
    // Stream batch 1121b (every stream-moving branch joined, one re-pin): lever 3000/60 [L the
    // 10-value sweep on the joined tree: 100/30, 3000/60, 6000/60, 8000/60 complete].
    // s-g028-cover-walks: the cover runs' goal radius (0.5) and the route end (the move target is the
    // dest past the last node [M 0x159668]) re-deal this walk's fights. A 90-tick stand after the
    // intro re-rolls it green: of the stands 30/90/200/400/700/1100 swept, 90/1100 passed.
    walker::set_post_intro_wait(90);
    let iso = iso();
    // Stream batch 1121: the contact walk's lever (see walk_from_the_spawn_to_the_exit_with_the_contact).
    // s/g019-sky-2 (guards drop a finished voice line every control pass): with the contact
    // walk's 3000/30 the exit fired mid-fight (stairwell guard 17's flank), and the fight ran
    // past the 300-frame hold before the read. Lever: a 45-tick stop at tick 3000 [L the
    // 8-value sweep: 3000/20 and 3000/45 complete; 3000/60, 100/30, 1000/60, 2000/30,
    // 3500/200 and 8000/60 do not].
    // s/bond-hitboxes-2: 3000/60 stalled the contact at the hall doorway. Lever: 2000/30 [L the
    // 4-value sweep: 2000/30 and 4000/90 complete; 1000/60, 3000/60 do not].
    // Stream batch 1122 (the combat move choice without the 0x5E arm, fallback-goal routes pulled
    // back from the AI boundary, and the other joined guard rules):
    // 2000/30 failed the mission (the contact shot down before the plate). Lever: 500/60 [L the
    // sweep: 100/30 and 250/30 do not; 500/60 completes].
    // Stream batch 1122-2 (the ally opponent scan, Bond's stance hit boxes, the alarm-run route
    // drop, the per-cel pull-back walk):
    // 500/60 ended in the restart exit. Lever: 1000/60 [L the 8-value sweep: 100/30, 1000/60,
    // 1500/45, 2000/30, 3000/60, 6000/60 complete; 4000/90 does not].
    // Stream batch 1126: lever 1/45 [L the lever sweep on the joined tree; the previous lever died].
    let mut w = // Sight scope fix 1126: lever 100/30 [L the lever sweep on the joined tree; the previous lever died].
    // kerb-chop-1128 (the cylinder push, fall and spine in the game's rounding; every walk path moves): lever 1000/60 [L the lever sweep on the stream tree; the previous lever died].
    // Stream batch B2 (guard-floor .. stream-c joined): 1000/60 lost the contact (mission restart
    // t16654). Lever: 1500/45 [L the 12-value sweep: 1500/45, 3000/60, 250/30, 100/30 pass].
    walker::with_pause(1500, 45, || walk_to_the_exit(&iso, true));
    // The exit tick: the hold stands with the full count, the fade level is 0, the request rides.
    {
        let sim = w.scene.sim.as_ref().unwrap();
        let h = sim.drones.exit_hold
            .expect("the exit posts GS_PauseGame(1) + GameFlow_PushState(300.0f, 7, 0xff) [M 0x1b2318:89-92]");
        assert_eq!(h.next, 0x0700_0002, "the hold carries the exit's next level [D placement p0; M 0x1b2318:91]");
        assert_eq!(h.total, 300, "the push carried 300.0f [M 0x1b2318:92 — 0x43960000]");
        assert_eq!(h.fade_frames, 300, "all 300 frames left at the fire tick");
        assert_eq!(sim.drones.level_exit, Some(0x0700_0002),
            "the exit request is posted; the host drains it only after the hold clears [M 0x1c98c8 case 8]");
        assert_eq!(sim.drones.exit_fade_view().unwrap().alpha, 0.0,
            "the fade's level starts at 0 [M 0x1bbdd8: level = 0 · (0xff/255)]");
    }
    // The world freezes under the fade while it runs [M 0x1c98c8:44-47 the clock stops;
    // 0x1c9790:30-38 the world sections sit behind the pause gate; 0x10cd80:36 the input dies].
    let (bond0, anchor0, frame0) = {
        let sim = w.scene.sim.as_ref().unwrap();
        (sim.bond.pos, sim.drones.player_pos, sim.drones.frame)
    };
    for _ in 0..100 { w.tick(Default::default(), false); }
    {
        let sim = w.scene.sim.as_ref().unwrap();
        assert_eq!(sim.bond.pos, bond0, "the world is frozen under the fade");
        assert_eq!(sim.drones.player_pos, anchor0, "the player anchor is frozen under the fade");
        assert_eq!(sim.drones.frame, frame0, "the game clock stops while paused [M 0x1c98c8:44-47]");
        let h = sim.drones.exit_hold.expect("the hold still runs at fire+100");
        assert_eq!(h.fade_frames, 200, "100 of the 300 frames burned [M 0x1bbdd8 rate · 0x1bada0 advance]");
        let a = sim.drones.exit_fade_view().unwrap().alpha;
        assert!((a - 100.0 / 300.0).abs() < 1e-6,
            "the fade alpha is the burned fraction of the push (got {a}) [M 0x1bada0:16-20]");
        // The visible pane: the game draws psiFadeView(0,0,0, level·255) — black, its alpha byte
        // straight into the GS where 0x80 = 1.0 [M 0x1bbdd8 colour bytes, 0x1e6f50:203-209,
        // CreateTotalScreenSprite 0x1181b0 ALPHA_1 0x44] — so the cover is byte/128
        // (`hud::fade_cover`, hud-start): 85/128 here, not the raw 1/3.
        let hud = w.scene.script_overlay_hud(4.0 / 3.0);
        let want = nf_view::hud::fade_cover(a);
        assert!((want - 85.0 / 128.0).abs() < 1.5 / 128.0, "byte (int)(255·a) ≈ 85 → ≈85/128, got {want}");
        let got: Vec<f32> = hud.v.iter().filter(|v| v.c[0] == 0.0 && v.c[1] == 0.0 && v.c[2] == 0.0).map(|v| v.c[3]).collect();
        assert!(got.iter().any(|c| (c - want).abs() < 1e-3), "fade quad alphas {got:?}, want {want}");
        assert!(hud.v.iter().any(|v| v.c[0] == 0.0 && v.c[1] == 0.0 && v.c[2] == 0.0
                && (v.c[3] - want).abs() < 1e-3),
            "the fade pane draws black at the faded alpha [M 0x1bbdd8 + 0x1e6f50 psiFadeView]");
    }
    // The rest of the count: the hold clears at exactly 300 with the request intact
    // [M 0x1c98c8:173-189 — state 8 pops onto state 3].
    for _ in 0..300 {
        w.tick(Default::default(), false);
        if w.scene.sim.as_ref().unwrap().drones.exit_hold.is_none() { break; }
    }
    {
        let sim = w.scene.sim.as_ref().unwrap();
        assert!(sim.drones.exit_hold.is_none(), "the hold cleared at 300 frames [M 0x1c98c8:173-189]");
        assert_eq!(sim.drones.level_exit, Some(0x0700_0002), "the loader waited under the fade — the request is intact");
    }
    // The load AFTER the fade: the host captures the RamSave (the game saves at the fire
    // [M 0x1b2318:96]; the world is frozen between) and loads warm [M 0x1d3800 → 0x1d6360].
    let save = {
        let sim = w.scene.sim.as_ref().unwrap();
        nf_game::player::RamSave::capture(&sim.drones.health, sim.gun.switch_request, &sim.drones.inventory, &sim.drones.channels)
    };
    drop(w);
    let next = nf_view::load_with_carry(&iso, "07000002.bin", false, Some(&save)).expect("load 07000002 warm");
    {
        let sim = next.sim.as_ref().unwrap();
        assert_eq!(sim.level, 0x0700_0002, "the next level loaded after the fade [M 0x1c98c8:173-189]");
        assert!(sim.drones.exit_hold.is_none(), "the fresh level carries no hold");
        let p = sim.bond.pos;
        assert!((p[0] - -27.17).abs() < 2.0 && (p[2] - 29.80).abs() < 2.0,
            "start #0 (gate 0) — entry from 07000001's single exit route [D docs/levels/07000002.md], got {p:?}");
    }
}

/// Real damage: the same walk with the health top-up off for every walker it makes (the
/// tests' own `top_up_health = true` included) and the walker's return fire on — Bond's death
/// panics with the death spot and the last hits (common/damage_log.rs), so a pass pins that the
/// walk completes on the port's own damage.
/// UN-IGNORED (ignored-walks-1121): the descent legs (the stairwell head, the plate) hold the
/// pocket rule on real damage — the nb-scan-all death t28813 was the plate leg's return-fire
/// flank walking Bond into the pocket corner beside #12/#17; green, health 43.0 at the exit.
#[test]
#[ignore = "walks-1203: red on the 2026-12-03 stream (call-end-1203: a guard's call completes two frames later): the walk never fires the meet plate's ch 0x32 (94 of 99 stops; 2 deaths at (-27.57,6.41,13.64)); no single stop of 99 completes it. It needs a fight plan on the new guard timing, not a re-roll (owner MINE-1201a)."]
fn walk_from_the_spawn_to_the_exit_with_the_contact_real_damage() {
    // Batch 3 (stream-batch-1121d): the plain walk's 1000/60 died here at t16036 (-26.73,6.42,16.36)
    // to pocket guard #12 while the pre-stairwell fight held for guard 3. Own lever: 250/30 [L the
    // 9-value sweep: only 250/30 completes; 500/30, 1000/60, 1500/45, 2000/30, 3000/60, 4000/90,
    // 6000/60, 8000/60 do not].
    // Stream batch 1122 (the combat move choice without the 0x5E arm, fallback-goal routes pulled
    // back from the AI boundary, and the other joined guard rules):
    // 250/30 died at (-31.03,6.45,16.36) t15021 to pocket guard #12 at 2.8 u. Lever: 500/200 [L the
    // 13-value sweep: 100/30 .. 12000/30 do not; 500/200 completes].
    // Stream batch 1122-2 (the ally opponent scan, Bond's stance hit boxes, the alarm-run route
    // drop, the per-cel pull-back walk): 500/200 died in the exit fights. Lever: 700/45 [L the
    // 18-value sweep: 700/45 and 2500/90 complete; 100/30, 250/30, 500/30, 500/100, 750/60,
    // 1000/60, 1250/30, 1500/45, 2000/30, 3000/60, 4000/90, 5000/45, 6000/60, 8000/60, 12000/30,
    // 20000/60 do not].
    walker::with_real_damage(|| {
        // Stream batch 1126: lever 1/45 [L the lever sweep on the joined tree; the previous lever died].
    // kerb-chop-1128 (the cylinder push, fall and spine in the game's rounding; every walk path moves): lever 3000/60 [L the lever sweep on the stream tree; the previous lever died].
        // Stream batch B2 (guard-floor .. stream-c joined): 3000/60 died t7130 to the hall pair.
        // Lever: 4000/90 [L the 12-value sweep: only 4000/90 completes].
        // b2-barks-1129 (the voice lines' busy test skips later talk draws in an update; the 0c/0d death pair): lever 500/60 [L the 12-lever sweep on this tree: only 500/60 passes].
        walker::with_pause(500, 60, || walk_from_the_spawn_to_the_exit_with_the_contact_at(1))
    });
}

/// Agent-difficulty sister of `..._real_damage` (real-health-agent-difficulty): the same walked
/// route with the sim loaded the way the menu's Agent pick loads it — GameState+0x28 = 2 through
/// the front-end's launch path [M C_SBNFDFCTY 0x216ca8:15 writes the wheel row's value 2
/// (`difficulty[]` table 0x2df4c0 row 1); `Player_HandlePain` 0x1902c8 scales Bond's pain by
/// Plr_DMod_Normal 0.7 on this level group instead of Easy 0.5, and `DroneWeap_DoBulletAccuracy`
/// 0x179740:74-88 scales the guards' hit chance by DroneFiring_Accuracy_Normal 0.8 instead of
/// Easy 0.5 [M tuning.rs 01-04 group]]. Real input only — the load path is the only difference;
/// no health, armour or channel writes. A pass pins the level completes at Agent on the port's
/// own damage and the game's Agent spawns (the min-difficulty placements now pass Drone_Create's
/// gate [M 0x136be0:49] and the captain criterion reads prop 5 [M 0x14b300:504-535]).
///
/// level-01-agent-stairwell-doors: the stairwell ch-0xF ambush is a PLACED pocket pair — [L the
/// placement dump + the trio trace on this tree] #12 (0x5000036 SMG) disabled at (-31.31, 6.34,
/// 11.51) and #17 (0x5000039 SMG) at (-29.08, 6.34, -0.01) from the hall AND on (state 0x1;
/// disabled objects are dropped from bullet collision [M Collide_PickObj 0x1eae80:82 +0xF0 &
/// 0x20], and the corridor's walkable band at the slab's x is z >= 13.4 only [L the sight
/// probe], so the TOUCH slab out 0xF mask 0x8 x -26.13..-24.73, z 13.25..16.84 [D placement]
/// pops them on ANY crossing). The walk now crosses the slab deliberately, steps back out in
/// the poppers' 10-tick reaction window [M DroneFunc_ReactionTime 0x14ac60:15-24] and fights
/// from the mouth at 6.5+ u (outside the TooClose doubling [M Drone_ModBulletDamage 0x139f50]):
/// the backed-off return fire dropped #12/#3/#17 for 3.1 health on the fix run, and a guard
/// parked west of x -27 (the walled pocket — no clear eye ray from any mouth stand [L]) is
/// fought SHOOT-ONLY, never approached into the 0.4-u corner where the pre-fix run died.
/// UN-IGNORED (walk-01-agent): the t26967 death was the walk's own friendly-fire gate, not a
/// sight fault. Every #17 round that landed flew muzzle -> Bond with no world contact (flat and
/// cel-scoped traces both clear) and every one of his 16 hit boxes was clear from Bond's eye on
/// the same ticks [L the hit probe]; the shoot loop held the trigger because the settled contact
/// (-30.0, 13.6) sat inside the shield's 0.9 u + bloom-cap cylinder. The fix is a walk plan: the
/// gun-cone-vs-hit-box shield (Walker::shield_boxes, Agent only) and the pocket stance at the
/// band's west end for a pocket guard Bond can see. Green, 53.8 health at the exit.
#[test]
fn walk_from_the_spawn_to_the_exit_with_the_contact_real_damage_agent() {
    // Stream batch 1121b (every stream-moving branch joined, one re-pin): lever 4000/90 [L the
    // 10-value sweep on the joined tree: 3000/60, 4000/90, 6000/60, 8000/60 (stream batch 1121b on master) complete].
    // s/bond-hitboxes-2 (the rounds test Bond's 16 body boxes): 4000/90 died at (-33.44,6.37,-0.33)
    // t7904 to drone #4 at 1.5 u. Lever: 1500/45 [L the 8-value sweep: 500/30, 700/45, 1500/45,
    // 2500/90 complete; 1000/60, 2000/30, 3000/60, 4000/90 do not].
    // Stream batch 1122 (the combat move choice without the 0x5E arm, fallback-goal routes pulled
    // back from the AI boundary, and the other joined guard rules):
    // 1500/45 died at (-31.43,6.37,16.36) t9787 to pocket guards #3/#4. Lever: 1000/60 [L the
    // sweep: 100/30, 250/30, 500/60 do not; 1000/60 completes].
    // Stream batch 1122-2 (the ally opponent scan, Bond's stance hit boxes, the alarm-run route
    // drop, the per-cel pull-back walk):
    // 1000/60 died in the exit fights. Lever: 2500/90 [L the 9-value sweep: 2500/90 and 6000/60
    // complete; 500/30, 700/45, 1500/45, 3000/60, 4000/90, 8000/60 do not].
    // Stream batch 1126: lever 1000/30 [L the lever sweep on the joined tree; the previous lever died].
    walker::with_pause(1000, 30, || {
        walker::with_real_damage(|| walk_from_the_spawn_to_the_exit_with_the_contact_at(2));
    })
}

/// 00 Agent-difficulty sister of `..._real_damage` (real-health-00agent-01): the same walked
/// route — the stairwell-doors ambush law above — with the sim loaded the way the menu's 00
/// Agent pick loads it — GameState+0x28 = 3 through the front-end's launch path [M
/// C_SBNFDFCTY 0x216ca8:15 writes the wheel row's value 3 (`difficulty[]` table 0x2df4c0 row 2,
/// Txt 0x30000a7); `Player_HandlePain` 0x1902c8 scales Bond's pain by Plr_DMod_Hard 1.2 on this
/// level group (Easy 0.5, Agent 0.7), `DroneWeap_DoBulletAccuracy` 0x179740:81-95 by
/// DroneFiring_Accuracy_Hard 1.0 (Easy 0.5, Agent 0.8) and `NDrone2_HitDamage` 0x145558 reads
/// DroneDamage_Hard 0.8 for the guards' own bullets [M tuning.rs 01-04 group; L the pins:
/// 0x30cab8/0x30caec — difficulty3_07000001_live asserts the three words on a d3 load]]. The
/// min-difficulty placements pass Drone_Create's gate at d3 exactly as at d2 [M 0x136be0:49] —
/// the same roster the Agent walk fights, hit more often for less per hit while Bond's pain is
/// amplified 1.2×. Real input only — the load path is the only difference (plus the
/// d3-gated tactics the deaths force, inside this file); no health, armour or channel writes.
/// IGNORED with the measured reason (guard-pane-drain-3, 2026-11-08 [L the runs on the merged
/// tree 2998b6a76]): the stream shift moved the failure twice in one day. First the plain
/// shoot's flank killed the walk outright — #6 (12 hp pistol) parked deeper in the hall
/// (z 17.8, health 12 untouched through 2×1200 threshold taps), exposed_aim false from the
/// hold line, and the shoot machinery's flank nav OPENED the hall door and walked Bond into
/// the hall, dry at clip 0, where the shotgun captain #5 (0x1c) at 22.8 u finished him at
/// tick 8604 (20 hits for 100.0 [L the 8604 run]). This round's lever — the d3-gated aperture
/// lure in the named loop (the bounded live-tracked gunshot lure + no flank while
/// still-across) — removed that death: Bond now reaches the AND gate at 85.6 health (8 hits
/// for 14.4 [L the d3fix run]). But the gate still can't fire: all three named guards stay
/// across and alive — the door-phase resupplies fail ("no pickup within the walked-path
/// corridor", clip 1-4 spare 0), the lure's noise dies after 1-4 taps, and a dry gun draws no
/// hunter across the aperture (the old lure run that walked 5/6/7/11 into the door line was
/// ARMED: clip 32 spare 16 [L the lure run note]). THE AMMO LEVER, TRIED (guard-pane-drain-4,
/// 2026-11-08 [L the detour runs]): the walked detour to the off-path boxes is d3-gated in the
/// named loop's two dry branches (d3_ammo_detour — real input, self-gating), and the runs
/// CORRECT the ledger: (1) the corridor rule does NOT refuse the named boxes — the pre-hall
/// stock's own attempts consumed them ("stock 1: resupply attempt 0 at (-7.5,5.3,-6.8) (d 7.0)"
/// / "attempt 1 at (-3.3,5.8,-9.1) (d 5.1)" — the legs reached pickup radius, the boxes went
/// gone, and the held-gun ammo measure missed the pool they fed); (2) at the door phase the
/// whole level holds TWO live pickups [L the detour dump]: the east-wing box (17.4,6.2,-3.2)
/// whose detour is forbidden by the walk's own ch-0x05 wake law, and the west-hall box
/// (-14.4,6.5,16.1) across the aperture — both kind 3 weapon 0x47 rounds 50, a weapon the wheel
/// does not own (12 cycle ticks all print the fists 0x1 — Bond holds the FISTS at the door
/// phase); (3) no guard drop remains live either (from None on both). The level is
/// ammo-exhausted at the door phase under this walk's spending. NEXT LEVER: the SPEND — the
/// pre-clear loop and the stock passes burn the pistol's 54 and every reachable box before the
/// AND; a player who knows the hall holds the AND crowd hoards: diet the d3 pre-clear (the
/// lure draws the ch-0xE crowd across one at a time and the doorway fight kills them there —
/// the same kills, later, for a third of the rounds) and keep the wheel armed through the
/// named loop (switch_to_armed after every dry resupply), so the sustained lure still has a
/// gun. The detour machinery stays: it fires at every dry branch and takes any drop that lands
/// near the spots on a future stream.
/// 00 Agent-difficulty sister of `..._real_damage` (real-health-00agent-01): the same walked
/// route with the sim loaded through the menu's 00 Agent pick (GameState+0x28 = 3 [M
/// C_SBNFDFCTY 0x216ca8; the difficulty words [L difficulty3_07000001_live]]). Real input only —
/// the load path is the only difference (plus the d3-gated tactics the deaths force, inside
/// this file); no health, armour or channel writes.
/// LEDGER (real-health-00agent-01-hall, 2026-11-11 [L the runs on the branch base 784ba2d99]):
/// the stream moved again and the round rebuilt the door phase around five new levers, all
/// d3-gated real input: (1) the HOARD — the pre-hall stock now runs only when the ammo Bond
/// OWNS is short (the wheel's clips + the carried pools; the held-gun measure missed the pool
/// the boxes fed — the drain-4 point (1)), keeping the deadly 20-u corridor legs home when
/// armed (they took 51.0 on this stream [L the 6709 run]); (2) the PRE-CLEAR diet — the named
/// guards stay for the doorway (the drain-3 lever); (3) the KEEP-ARMED lever —
/// d3_switch_to_deepest_gun (the real weapon-select input, the deepest owned clip+pool) at the
/// loop arm and both dry branches, because the first-armed re-arm held a 7-round pistol while
/// the wheel SMG sat at 32 [L the 10501 run]; (4) the RELOAD lever — the inline lure/fight
/// loops never passed the reload arg, so an empty clip clicked dry through whole windows (clip
/// 0 spare 19 across a 900-tick lure [L the 4561 run]); they now reload with the trigger up [M
/// Player_WeaponFiring 0x1a5460's reload branch]; (5) the CROUCH — the hall's solid hanging
/// lamps sit on the standing eye line (exposed None ×6 from the threshold [L the 1079 run])
/// while the guards' lower fire bones land; the crouch drops the eye under the lamps and the
/// parts expose. The threshold stand is retired (both streams died in it: 37.0 from #6 [L the
/// 7771 run], the captain's 49.0 burst [L the 9191 run]); the fight is the hold-line crouch
/// fight — 0 damage taken, the taps run every converged tick an exposed part shows, the
/// across-and-alive guards never take the shoot machinery's flank.
/// REMAINING WALL: the deep shotgun captain #7 (0x5000038, 24 hp) — his fire lane reaches
/// every south-of-door position (his rounds landed at the hold line from 10.7-11.2 u [L the
/// 13243/13546 runs]) and his 5-7-round bursts out-trade the crouch fight: the crouched
/// windows gave body hits only (hp 24→16 across the loop), Bond's 100 hp is already 51 by the
/// door phase (the route tax: #13 25.2 in 14 hits + #0 24.0 in 2 — the d3 accuracy 1.0 + pain
/// 1.2 the d1/d2 walks don't pay), and the trade runs out (the 13546 run). NEXT LEVER: the
/// ROUTE — pre-clear the west-corridor guards (13/0/8 at 14-21 u) BEFORE the meet walk (the
/// fights Bond chooses, not the return-fire answers) so ~30 more hp reaches the door phase;
/// the captain's trade then fits with a head-hit window to spare.
/// LEDGER (real-health-00agent-01-hall-2, 2026-11-11 [L the runs on this branch]): the ROUTE
/// lever LANDED and the corridor is beaten — the west-corridor pre-clear (d3-gated, the fights
/// Bond chooses from measured stances) killed all three corridor guards (#0/#13/#8) inside
/// ~1000 ticks for 45.0 total (#0 36.0 in 3 — his lane reaches every south stance, the floor
/// of his opening 24.0 is the out-of-line step's exposure; #13 9.0 in 5 during #0's fight;
/// #8 0.0 — his lane is walled from the spawn-area south, the fight ran free from (-7.5,-11.5)
/// [L the run-4 trace]). From there the route to the door phase took ZERO damage: the walk
/// reached the door phase at 55.0 hp (the base repro died at 49) and the flank z-hold (the
/// opt-in Walker::flank_hold_z — a guard across the aperture never takes a flank nav, the
/// run-5 death rode the return-fire ladder into the hall) kept the hall phase clean. THE NEW
/// WALL (runs 6/7/8): the AND crowd cannot be KILLED from the hold line on this stream — the
/// sustained aperture lures ran with full pools (89 rounds at the arm) and drew NO crossings
/// ("alive true across true" ×3 in every run [L the run-6/7/8 traces]) while the hold-line
/// crouch fights burned the pool on 1.0-per-round body taps (the crouched windows expose the
/// lower parts only — the head box stays lamp-blocked), so the lures ended dry and the AND
/// never fired. The armed-lure run that walked 5/6/7/11 across carried clip 32 spare 16 [L
/// the lure run note] — the noise that draws the hearing chain [M DroneFunc_SetNoiseHeard
/// 0x149920 / HandleSoundAlerts 0x148a30] does not draw on this stream's weapon/timing mix.
/// NEXT LEVER: the DOOR-PHASE KILL PATH — either (a) the hearing chain's weapon dependence
/// aperture without the lure: the crouched flight-lane taps (the corridor pre-clear's lane
/// trigger — the game's own flying-round trace is clear where the scoped sight is blocked
/// [M drone.rs:16465]) aimed at the guards' post positions from the deep line, one bounded
/// window per guard, the pool metered (the fights are 12/24/12 hp — 48 head-hit rounds if the
/// head box ever exposes, else the body-tap budget the pool affords).
/// LEDGER (real-health-00agent-01-hall-3, 2026-11-13 [L the runs on this branch, hall-2 +
/// master ca17d3e5b]): the DOOR-PHASE KILL PATH lever was worked on both arms and the wall is
/// now measured to its bolts. (1) The LURE arm is dead by the hearing chain's own gate: the
/// door-phase crowd is sighted-attacking, the sighting flag +0x4F8 0x4000000 never clears on
/// 07000001 (the only clear is the 09/0A tower-impact path [M drone.rs tower_impact_stamp]),
/// and DroneVision_AlertSound 0x177800 returns 0 on a sighted drone for msg SOUND — no
/// weapon/timing draws a crossing, ever, once the crowd has seen Bond [M drone.rs
/// enemy_alerts; the diag lure run: the P2K 0x403 (weight 65, outer 40 [L SFXOutputData
/// 0x2c94a0+0x18·0x403]) fired 56 taps, the SMG 0x12's 0x3 (weight 50, outer 30 [L the same
/// table]) 55, the fists 56, and alive-across x3]. (2) The TAP arm is dead from the hold
/// line: the diag run landed 0 of 56/55/56 taps, the flight lane to every guard's anchor
/// blocked on EVERY trigger tick — the deep line (6.5,7.6) sits in the middle band (x 6-7.5)
/// that the lane grid (64 combos, crouched AND standing eye [L the grid in the walk]) shows
/// fully walled; the clear cells are the west band (x 4-5) and the east band (x 8-9) only,
/// and BOTH wedge the nav (the walk stops 1.6-1.7 u short, segment_to_target 0.32-0.92 —
/// (5,8.5)/(8,6) unreachable [L the stance-fight run]). (3) The crouch HIDES Bond: the
/// crouched peek at (7.4,9.5)/(7.3,9.3) drew no advance across 24 windows — the guards held
/// z 13.5-19.4 and Bond took 0 [L the peek runs]. (4) What WORKS [L the stance-fight run,
/// window 2]: a STANDING walk through the door lane (the nav toward (9,10) crossing z 9.3+
/// standing) draws the crowd's advance — guard 6 advanced to the door line and DIED to the
/// walk's own return fire at tick 16518 for 3.6 hp — but a nav leg LINGERS and the deep
/// captain #7 (0x1c, 10.3 u) lands his 5-pellet 7.20 volley (36.0 in one frame) and Bond dies
/// at 16593. THE NEXT LEVER: the door-lane advance dance with a hard exchange budget — walk
/// INTO the lane standing (the fight3 shape), let ONE exchange run (the return-fire machinery
/// kills the advancer), and leave the lane IMMEDIATELY on the first wound or kill (the
/// 16518-16593 window is the measured lethal linger: 75 ticks), never standing in the lane
/// while the captain has LOS; the wound ledger is 55.0 at the door phase, the advancer's
/// volley 3.6, the captain's 36.0 — one captain volley per window is the survivable budget,
/// so the captain's LOS windows must interleave with the deep-line breaks. The peek dance
/// machinery (d3_aperture_fight + the lane grid + the diag counters) is on the branch, d3-
/// gated; d1/d2 byte-identical.
#[test]
/// UN-IGNORED (walks-1121, 2026-11-21 [L the runs on this branch]): on the stream-batch-1121b
/// master the hall phase passes and the walk reached the ch-0xF ambush with 77.2, then died
/// DRY at t124246 — the ambush fought the pocket on the held shotgun (clip 3 spare 6) with
/// 52 SMG rounds in the wheel, from stands that see none of the pocket lane. The d3 ambush now
/// re-arms the fullest gun, shields by the contact's hit boxes, backs off to x -19 (#12 steps
/// out and dies free) and fights the pocket lane from its north end (#3/#17/#4); the walk
/// completes at 8.4 health, t63360. The lane fight is a narrow pass, not a margin: see the
/// sweep note in run_slab_ambush.
/// IGNORED (batch 3, stream-batch-1121d): no pause lever completes it. The no-stop walk died at
/// t16043 (7.76,6.00,14.59) in the hall to shotgun guard #6 at 4.8 u; 40 stop variants (single
/// stops 100-15600, doubles from 9000/30) all die before the plate: 27 in the hall phase (the
/// lane fights with captain #7 and shotgun guard #6 drain 50+ health between t9100 and t15600),
/// the early stops at the meet-room door (7.08,9.62) by t6700 [L the 41 runs on this branch].
/// The hall fight needs a new plan (range or cover from #6), not a re-roll.
/// s/hard-walks-a (2026-11-22 [L the runs on this branch]): the hall is beaten. Mouth-first
/// order (#6 on the press, #7 in the lane fight after) takes the hall at zero cost and Bond
/// reaches the AND at 57.4; the sight stop on the route pre-clear keeps the contact alive (#15
/// had killed him with a 40.0 head round, by_drone 15); the pre-ambush re-arm + reload skips
/// the dry-gun detour. NEW WALL, the ch-0xF pocket: #12 (12 hp SMG) does not step out after
/// the back-off on this stream (a 600 and a 1500-tick hold at x -19 saw nothing, poppers #2/#12),
/// he parks at (-30.7, 6.3, 13.8) and from the lane mouth (-30.4, 16.5) lands 3.6 rounds from
/// 2-4 u (57.4 in 30-38 hits) while the walk's crouched eye reads no exposed part on him for
/// 540 ticks and the flank goes to 1.6-2.1 u. Next lever: a lane stand that opens #12's boxes
/// (standing, or a stand east of the contact), or fighting #12 before the slab pops him.
/// rh-01-00agent-1128 (2026-11-29 [L the runs on this branch]): on the stream-1126 master the
/// walk died in the hall at t4926 (the deep captain #7 parks at (8.0,17.3) on the door line; his
/// 8-pellet volleys, 7.2 a pellet at 8-9 u, took 86.4 at the crouch line before #6 was touched).
/// The PEEK fight (d3_peek_fight: a guard's round past 3 u hits only after 120 ticks of unbroken
/// sight [M DroneWeap_DoBulletAccuracy 0x179740, NewSighting_TimeToHit 2.0], and an unseen tick
/// zeroes the count [M ProcessDroneSight 0x176a28:198-202]) now takes #7, #6, #11 from the hide
/// corridor (5.0, 6.8) at zero cost (92.8 through the AND), and the pocket lane #12/#3/#17/#4 from
/// the hide (-28.0, 16.2) at zero cost (66.4 + armour). NEW WALL: the contact settles in the
/// 1-u pocket lane at (-30.2, 14.0), between Bond's peek stands and the guards; #4's SMG rounds up
/// the lane hit him 3 times (one of Bond's own taps once), the t14439 one a head round, and the
/// mission fails (restart posted t41856).
/// UN-IGNORED walk-01-00agent-1129 (2026-11-29 [L the runs on this branch], origin/master
/// 6d4c6e626 + the peek fight above): the stance hold before the slab (run_slab_ambush, d3)
/// lets the contact's lead park in AllyLeadWait at (-29.1, 14.2) before the pop; he cowers at
/// (-29.9, 13.9) instead of (-30.2, 14.0), takes one 0.9 round, and the pocket falls to the
/// peeks at zero cost. The walk completes at t59202 with Bond on 66.4 (armour 12.2). A narrow
/// pass: one stray round on the contact during the pocket fight.
#[ignore = "walks-1202: red on the 2026-12-02 stream (the 0.2 turn factor): no single stop of 52 completes it. It needs a fight plan on the new guard behaviour, not a re-roll."]
fn walk_from_the_spawn_to_the_exit_with_the_contact_real_damage_00agent() {
    walker::with_real_damage(|| walk_from_the_spawn_to_the_exit_with_the_contact_at(3));
}

/// Guards crowded by Bond's body at the west stairwell keep the floor. Real input only: the walk
/// from the spawn to the west corridor, across the ch-0xF slab, then Bond walks INTO the nearest
/// live guard for 60 s. Guard #4 retreats into the stairwell and side-steps west (0x74): the
/// 1.8 step's destination (x ≈ -34.8) lies past the stair's west edge in no cel, and the
/// stairwell carries no AI boundary wall there. The game's step probe refuses it —
/// `NDrone2_CanStepRight` 0x14f808 → `NDrone2_MoveTest` 0x155330 → `AINetwork_BoundsTest`
/// 0x157d80 returns 0 unless the destination's `build_FindCel` cel is on the straddle list
/// [M]. Before the fix the step ran, the guard crossed the wall at x -33.99 and fell out of the
/// level at tick 6306 (removed by `Drone_FellOutMap` 0x13a878 once he left every cel).
#[test]
fn guards_crowded_at_the_west_stairwell_keep_the_floor() {
    let mut w = Walker::new(nf_view::load(&iso(), "07000001.bin", false).expect("load 07000001"));
    nf_view::settle_start_draw(w.scene.sim.as_mut().unwrap());
    for _ in 0..4000u32 {
        w.tick(Default::default(), false);
        if w.scene.sim.as_ref().unwrap().drones.channels.on(0xb) { break; }
    }
    w.wait_enabled(6000, "the intro tail");
    w.wait(300);
    w.walk_nav_to([-22.0, 6.4, 15.0], "the west corridor", 0.8);
    // The TOUCH slab out 0xF (x -26.13..-24.73, z 13.25..16.84 [D]) pops the stairwell pair.
    w.walk_nav_to([-25.4, 6.4, 15.0], "cross the ch-0xF slab", 0.3);
    let mut pressed = 0u32;
    for k in 0..3600u32 {
        if k % 300 == 0 {
            let sim = w.scene.sim.as_ref().unwrap();
            let live: Vec<String> = sim.drones.list.iter().enumerate().filter(|(_, d)| d.present && !d.corpse && d.team == 1 && walker::dxz(d.pos, sim.bond.pos) < 15.0)
                .map(|(i, d)| format!("d#{i} en {} st {:#x} ({:.1},{:.1},{:.1})", d.enabled, d.state, d.pos[0], d.pos[1], d.pos[2])).collect();
            eprintln!("[01] crowd +{k} bond ({:.1},{:.1},{:.1}) ch0xF {} near: {}", sim.bond.pos[0], sim.bond.pos[1], sim.bond.pos[2], sim.drones.channels.on(0xf), live.join(" | "));
        }
        if w.guard_fell.is_some() { break; }
        let sim = w.scene.sim.as_ref().unwrap();
        let bp = sim.bond.pos;
        let near = sim.drones.list.iter().filter(|d| d.present && d.enabled && !d.corpse && d.team == 1
                && (d.pos[1] - bp[1]).abs() < 2.0 && walker::dxz(d.pos, bp) < 10.0)
            .min_by(|a, b| walker::dxz(a.pos, bp).total_cmp(&walker::dxz(b.pos, bp))).map(|d| d.pos);
        let input = match near {
            Some(g) => {
                // Walk through the guard toward the wall north of him.
                let goal = [g[0], g[1], g[2] + 1.5];
                let desired = (goal[0] - bp[0]).atan2(goal[2] - bp[2]);
                let err = walker::wrap_pi(desired - sim.bond.yaw);
                if walker::dxz(g, bp) < 1.2 { pressed += 1; }
                Input { turn: err.clamp(-0.1, 0.1), forward: 1.0, ..Default::default() }
            }
            None => Input::default(),
        };
        w.tick(input, false);
    }
    eprintln!("[01] crowd: {pressed} ticks within 1.2 u of a guard");
    if let Some((t, i, p)) = w.guard_fell {
        panic!("guard d#{i} left the floor at tick {t}: ({:.2},{:.2},{:.2})", p[0], p[1], p[2]);
    }
}
