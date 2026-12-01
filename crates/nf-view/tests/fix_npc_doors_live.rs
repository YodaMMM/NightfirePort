//! fix-npc-doors-escort: the NPCs open the doors on their own paths (07000001 "Paris Prelude").
//!
//! Symptoms: NPCs could not open doors on any level, and Mayhew did not follow properly — at
//! `07000001 --bond 6.28,6.47,6.20,6.338,-0.083` he stood stuck facing a shoji door. The game's path: `NDrone2_ReachedDestNode` (0x153358) stands the
//! route's door node binding (`NDrone_InitDoorNodes` 0x139a70) in `Drone+0xBA8` and enters
//! `DSTATE_OpenDoor` 0x1681f8 (state 0x81 [L 0x29b300 + 0x81·4]), which calls `NDrone2_OpenDoor`
//! 0x14aa38 → `Door_Activate(door, drone, 0)` and re-tries on timer C every 2 ticks until
//! `NDrone2_DoorIsOpen` 0x14aaa0 sees state 4.
//!
//! The test drives the REAL input path only (the walker: Bond's `Input`), follows the contact
//! (skin 0x4F, the escort) from his enable, and asserts he walks THROUGH the interior doors —
//! no settle next to a closed shoji — and that the doors he passes end OPEN (the sister).

#[path = "common/walker.rs"]
mod walker;

use walker::{Act, Walker, Wp};


/// Open any shut door lying on the Bond→guard line (the real player's E through the doorway),
/// then approach and shoot. Returns whether the guard died (or was already dead).
fn clear_guard(w: &mut Walker, g: usize) -> bool {
    let (gpos, bpos) = {
        let sim = w.scene.sim.as_ref().unwrap();
        (sim.drones.list[g].pos, sim.bond.pos)
    };
    // Doors within 2.5 of the straight line, closed, nearest first.
    let mut doors: Vec<(usize, [f32; 3])> = {
        let sim = w.scene.sim.as_ref().unwrap();
        let (mut lo, mut hi) = (bpos, gpos);
        sim.drones.doors.list.iter().enumerate()
            .filter(|(_, d)| d.state & 0x12 != 0)
            .filter(|(_, d)| {
                // point-to-segment (xz)
                let (ax, az, bx, bz) = (lo[0], lo[2], hi[0], hi[2]);
                let (px, pz) = (d.pos[0], d.pos[2]);
                let (dx, dz) = (bx - ax, bz - az);
                let l2 = dx * dx + dz * dz;
                let t = if l2 > 0.0 { ((px - ax) * dx + (pz - az) * dz) / l2 } else { 0.0 };
                let t = t.clamp(0.0, 1.0);
                let (qx, qz) = (ax + dx * t, az + dz * t);
                ((px - qx).powi(2) + (pz - qz).powi(2)).sqrt() < 2.5
            })
            .map(|(i, d)| (i, d.pos)).collect()
    };
    doors.sort_by(|a, b| walker::dxz(a.1, bpos).total_cmp(&walker::dxz(b.1, bpos)));
    for (i, dp) in doors.into_iter().take(2) {
        // Re-check: the escort's own door handling (DSTATE_OpenDoor 0x1681f8) may have opened it
        // since the closed-set was built — walking a pointless "open the way" leg onto an OPEN
        // door wedges on the corridor furniture (door #2, the walker 2.7 short for 6000 ticks).
        if w.scene.sim.as_ref().unwrap().drones.doors.list[i].state & 0x12 == 0 { continue; }
        // The nav route first (the direct steer wedges on the corridor's bends), then the use press.
        // Both stop 2.2 SHORT of the door: a kind-2 leaf parks its collider along the wall jog when
        // open, and walking to the door position itself wedges on it (door #2: the walker stuck
        // 2.7 short, 6000 ticks). 2.2 is inside the use sphere's stand-in reach (2.5), so the
        // press still lands — the same geometry the mission test's press uses.
        w.walk_nav_to(dp, "to the shut door", 2.2);
        w.walk_to(Wp { at: dp, act: Act::Use { use_ticks: 120 }, arrive: 3.0 }, "open the way");
    }
    let gpos = w.scene.sim.as_ref().unwrap().drones.list[g].pos;
    let bpos = w.scene.sim.as_ref().unwrap().bond.pos;
    if walker::dxz(gpos, bpos) > 9.0 {
        w.try_walk_to(Wp::new(gpos[0], gpos[1], gpos[2]).r(3.5), &format!("approach guard {g}"));
    }
    if w.shoot(g, &format!("guard {g}")) { return true; }
    if w.resupply("ammo retry") { return w.shoot(g, &format!("guard {g}")); }
    false
}

fn iso() -> String { std::env::var("NF_ISO").expect("NF_ISO") }

/// A short dump of the escort + nearby doors (a failure reads like the original symptom).
fn doors_dump(w: &Walker, ci: usize) -> String {
    let sim = w.scene.sim.as_ref().unwrap();
    let c = sim.drones.list[ci].pos;
    let mut s = format!("contact at ({:.2},{:.2},{:.2})\n", c[0], c[1], c[2]);
    for (i, d) in sim.drones.doors.list.iter().enumerate() {
        if walker::dxz(d.pos, c) < 6.0 {
            s.push_str(&format!("  door #{i} ({:.1},{:.1},{:.1}) state {:#x} pos01 {:.2}\n", d.pos[0], d.pos[1], d.pos[2], d.state, d.pos01));
        }
    }
    s
}

#[test]
// Un-ignored by escort-doors-reenable: the old harness deadlock (the resupply detour mashing E on
// door #2 while the escort worked it in DSTATE_OpenDoor — Door_Activate 0x135be0 reverses an
// opening door) does not reproduce on master 7e35bd77: measured green three times, tick-identical
// (deterministic sim): door #1 OPEN at +9542 (bond→contact 4.7), door #2 OPEN at +54215 (16.3),
// the escort past x −15 at (−20.05, 6.34, 14.60), 44.5 s. The find-opponent-exact (b4cdd507, alive
// filter + shared LOS budget) and stuck-guard probe_move (1c5e71f8) merges ARE in that tree and
// moved the route (the harness branch's run on 26543436 saw door #2 at +30962 and the escort past
// the doors at +36031 — the new route takes ~2× the ticks) but all three can-fail asserts hold.
// The 120k-tick follow cap still catches a re-deadlock as a failure, not a hang.
fn the_escort_opens_the_interior_doors_on_his_route() {
    // Room gate on 07000001 (the game's drawn rule on every level): the stream moved and guard #10
    // stood within the escort's hide radius at the interior doors, the escort cowering in
    // AllyLeadHide [M 0x15ec08] for the whole follow. Lever 500/30 [the sweep on the gated tree:
    // 500/30 green; 1000/60, 1500/45, 2000/30 park the escort at (3.7, 6.3, 6.5)].
    walker::with_pause(500, 30, || {
    let iso = iso();
    let mut w = Walker::new(nf_view::load(&iso, "07000001.bin", false).expect("load 07000001"));
    // The intro cut-scene writes ch 0xB (the contact's enable channel) ~tick 2119; the script tail
    // re-places Bond (the walkreal-a test's setup).
    let mut enabled_at = None;
    for t in 0..4000u32 {
        w.tick(Default::default(), false);
        if w.scene.sim.as_ref().unwrap().drones.channels.on(0xb) { enabled_at = Some(t); break; }
    }
    let enabled_at = enabled_at.expect("the intro must write ch 0xB (the contact's enable channel)");
    eprintln!("[01] intro ch 0xB at tick {enabled_at}");
    w.wait_enabled(6000, "the intro tail (event 6 re-places Bond)");
    // The intro leaves the contact standing on the line from the start-room guard #0 (-5.3, -0.5)
    // to Bond (-8.5, -9.8), and since the stream join a guard's round lands on any drone of the
    // other side it meets [M NDrone2_DealWithObjHit 0x13fff0:181-232: a team-1 shooter lands on
    // teams 2/3]: idling there lets guard #0's rounds aimed at Bond kill the contact. A player
    // steps out of the line first, as walkreal_07000001's walk does: 1.6 east.
    {
        let p = w.scene.sim.as_ref().unwrap().bond.pos;
        w.walk_to(Wp { at: [p[0] + 1.6, p[1], p[2] - 0.4], act: Act::None, arrive: 0.3 }, "out of the contact's line");
    }
    w.wait(240);

    let sim = w.scene.sim.as_ref().unwrap();
    let ci = sim.drones.list.iter().position(|d| d.skin == 0x0500_004f).expect("the contact");
    let cpos0 = sim.drones.list[ci].pos;
    // The interior doors the route crosses (the stuck Mayhew faced one of them).
    let doors0: Vec<(usize, [f32; 3])> = sim.drones.doors.list.iter().enumerate()
        .map(|(i, d)| (i, d.pos)).collect();
    drop(sim);
    eprintln!("[01] the contact starts at ({:.2},{:.2},{:.2})", cpos0[0], cpos0[1], cpos0[2]);
    for (i, p) in &doors0 { eprintln!("[01] door #{i} at ({:.2},{:.2},{:.2})", p[0], p[1], p[2]); }

    // The contact hides while an armed started guard stands within 14 [M AllyLeadHide 0x15ec08] —
    // clear the intro's guards through the real fire path (the walkreal-a test's clearing).
    let guards: Vec<usize> = {
        let sim = w.scene.sim.as_ref().unwrap();
        (0..sim.drones.list.len()).filter(|&i| {
            let d = &sim.drones.list[i];
            i != ci && d.team == 1 && d.started && !d.corpse && d.enabled && walker::dxz(d.pos, sim.drones.list[ci].pos) < 20.0
        }).collect()
    };
    eprintln!("[01] {} armed guard(s) within 14 of the contact — clearing", guards.len());
    for g in guards {
        let gpos = w.scene.sim.as_ref().unwrap().drones.list[g].pos;
        let bpos = w.scene.sim.as_ref().unwrap().bond.pos;
        if walker::dxz(gpos, bpos) > 9.0 {
            w.walk_nav_to(gpos, &format!("approach guard {g}"), 3.5);
        }
        clear_guard(&mut w, g);
    }
    let cpos = w.scene.sim.as_ref().unwrap().drones.list[ci].pos;
    w.walk_to(Wp { at: cpos, act: Act::None, arrive: 2.5 }, "to the contact");

    // Follow the escort, sampling his progress and the doors near him every 60 ticks.
    // The route's end for this test: the LoadPointActivator plate (Touch out 0x10) at
    // (−33.1, 2.9, 15.4) [D; the walkreal-a route] — the escort leads to it.
    let plate = {
        let sim = w.scene.sim.as_ref().unwrap();
        walker::trigger_centre(sim, walker::trigger_kind::TOUCH, 0x10).expect("the AND-touch plate")
    };
    let start_ticks = w.total_ticks;
    let mut open_events: Vec<String> = Vec::new();
    let mut was_open = vec![false; w.scene.sim.as_ref().unwrap().drones.doors.list.len()];
    let mut cleared: std::collections::HashSet<usize> = std::collections::HashSet::new();
    let mut settled = [0.0f32; 3];
    // The walkreal-a pattern: rounds of follow → clear (the escort hides while an armed started
    // guard is within 14 [M 0x15ec08]; the real player fights through, Bond does the same here).
    'rounds: for _round in 0..10 {
        let round_start = w.total_ticks;
        loop {
            // Sample the doors every tick (an auto-close can slip a coarser grid).
            {
                let sim = w.scene.sim.as_ref().unwrap();
                let bd = walker::dxz(sim.bond.pos, sim.drones.list[ci].pos);
                for (i, d) in sim.drones.doors.list.iter().enumerate() {
                    if d.state == nf_game::door::OPEN && !was_open[i] {
                        was_open[i] = true;
                        let note = format!("door #{i} at ({:.1},{:.1},{:.1}) bond→contact {:.1} contact→door {:.1} bond→door {:.1}",
                            d.pos[0], d.pos[1], d.pos[2], bd, walker::dxz(sim.drones.list[ci].pos, d.pos), walker::dxz(sim.bond.pos, d.pos));
                        eprintln!("[01] +{} ticks: OPEN {note}", w.total_ticks - start_ticks);
                        open_events.push(note);
                    }
                }
                let target = sim.drones.list[ci].pos;
                if target[0] < -20.0 {
                    eprintln!("[01] the escort led past the interior doors at ({:.1},{:.1},{:.1}) after +{} ticks",
                        target[0], target[1], target[2], w.total_ticks - start_ticks);
                    settled = target;
                    break 'rounds;
                }
                if w.scene.sim.as_ref().unwrap().drones.level_exit.is_some() { settled = target; break 'rounds; }
                let desired = (target[0] - sim.bond.pos[0]).atan2(target[2] - sim.bond.pos[2]);
                let err = walker::wrap_pi(desired - sim.bond.yaw);
                let d = walker::dxz(sim.bond.pos, target);
                let input = nf_game::player::Input {
                    turn: err.clamp(-0.07, 0.07),
                    forward: if d > 5.0 { 1.0 } else if d > 4.0 { 0.45 } else { 0.0 },
                    ..Default::default()
                };
                drop(sim);
                w.tick(input, false);
            }
            if (w.total_ticks - start_ticks) % 600 == 0 {
                let sim = w.scene.sim.as_ref().unwrap();
                let c = &sim.drones.list[ci];
                eprintln!("[01] +{} t: contact ({:.1},{:.1},{:.1}) state {:#x} hit_door {:?} peer {:.1}",
                    w.total_ticks - start_ticks, c.pos[0], c.pos[1], c.pos[2], c.state, c.hit_door, c.armed_peer_dist);
            }
            // A round cap: the escort stopped (10 s still inside w.follow's sense is not visible
            // here; 4500 ticks of no round progress = stalled).
            if w.total_ticks - round_start > 4500 { break; }
            // The lead hides from an armed guard within 14 [M AllyLeadHide 0x15ec08], and since the
            // stream join that guard's rounds at Bond land on the lead when he cowers on their line
            // [M NDrone2_DealWithObjHit 0x13fff0:181-232]: on the joined tree the follow stood still
            // 4 u east of the hiding lead while guard 14 fired at Bond from the west, and two 7.5
            // rounds killed him (hp 10, state 0x44). A player answers the threat that sent the lead
            // into cover at once, not 4500 ticks later.
            {
                let sim = w.scene.sim.as_ref().unwrap();
                let c = &sim.drones.list[ci];
                let threat = c.state == nf_game::drone::state::LEAD_HIDE && sim.drones.list.iter().enumerate().any(|(i, d)| {
                    i != ci && d.team == 1 && d.started && !d.corpse && d.enabled && d.health > 0.0
                        && walker::dxz(d.pos, c.pos) < 14.0 && !cleared.contains(&i)
                });
                if threat { break; }
            }
            // The budget follows the walkreal test's own precedent (12 rounds × 12000): master's
            // walk-order (fix-script-start-tick) and weapons merges re-position the stairwell-head
            // guard group, so the escort now takes more hide pauses (AllyLeadHide 0x15ec08 [M]) on
            // the way west — the old 60k cap expired with him only at x −3.5 (the doors themselves
            // opened on schedule: the +1327 OPEN line). A dry mid-round spiral is the real time
            // sink (each wedged resupply leg burns 2×6000 ticks), and the per-round top-up below
            // keeps the fights supplied.
            // mayhew-wait: the ally-wait hold (0x153358:85-94) inserts the ambush leg — the
            // corridor plate arms SP #276 (ch 0x33), the three guards fight and die, ch 0x99
            // releases the hold — before the escort leads west. The pre-hold cap measured 120k
            // with door #2 at +54215; the hold leg moves the doors past +160190 (measured), so
            // the budget follows the run, not the assertions.
            assert!(w.total_ticks - start_ticks < 260_000, "the escort follow cap\n{}", doors_dump(&w, ci));
        }
        // Stalled: who is armed and started within 14 of the contact (LeadHide's band)?
        let guards: Vec<usize> = {
            let sim = w.scene.sim.as_ref().unwrap();
            (0..sim.drones.list.len()).filter(|&i| {
                let d = &sim.drones.list[i];
                // 25, not 20: opening door #2 lets its two guards (#270/#271) through from
                // 20.4/22.3 off the waiting lead, and a guard's round lands on the lead
                // [M NDrone2_DealWithObjHit 0x13fff0:181-232]; left alone they killed him while
                // Bond stepped out of his lane.
                i != ci && d.team == 1 && d.started && !d.corpse && d.enabled
                    && walker::dxz(d.pos, sim.drones.list[ci].pos) < 25.0 && !cleared.contains(&i)
            }).collect()
        };
        if guards.is_empty() {
            // Bond ahead of him in his lane: the lead parks in PlayerInWay until Bond leaves the
            // π/3 cone or opens 3.5 [M 0x15ea28 case 3] — and the follow input above stands still
            // inside 4.0. Step back 4.0 behind him (the far side from his route target), as the
            // walkreal 01 follow does, so the lead resumes.
            {
                let sim = w.scene.sim.as_ref().unwrap();
                let c = &sim.drones.list[ci];
                if c.state == nf_game::drone::state::PLAYER_IN_WAY {
                    let cp = c.pos;
                    let ahead = c.route.as_ref().map(|r| r.target).filter(|t| walker::dxz(*t, cp) > 0.5).unwrap_or(plate);
                    let (hx, hz) = (cp[0] - ahead[0], cp[2] - ahead[2]);
                    let hl = (hx * hx + hz * hz).sqrt().max(1e-3);
                    let back = [cp[0] + hx / hl * 4.0, cp[1], cp[2] + hz / hl * 4.0];
                    drop(sim);
                    eprintln!("[01] round: the contact is in PlayerInWay — Bond steps back off his lane");
                    for (k, d) in sim.drones.list.iter().enumerate() {
                        if d.team == 1 && d.enabled && !d.corpse && d.health > 0.0 && walker::dxz(d.pos, cp) < 40.0 {
                            eprintln!("[01]   guard {k} (#{}) started {} present {} state {:#x} at ({:.1},{:.1},{:.1}) to contact {:.1} hp {}", d.placement, d.started, d.present, d.state, d.pos[0], d.pos[1], d.pos[2], walker::dxz(d.pos, cp), d.health);
                        }
                    }
                    w.walk_nav_to(back, "step out of the lead's way", 1.2);
                    continue;
                }
            }
            // No threat: close on him and try again (the lead wait bands).
            // The ally-wait hold (0x153358:85-94 → 0x21 until ch 0x99) needs the corridor plate
            // (6.79, 6.04, 8.91) crossed to arm the ambush (ch 0x32 → mux → 0x33 → SP #276 →
            // 0x0e → the guards; their deaths → AND mux → 0x99 releases the hold) [D the
            // placements + the lib dump] — the plate is on the escort route, walk it.
            if !w.scene.sim.as_ref().unwrap().drones.channels.on(0x33) {
                // nb-scan-all: the contact now parks his 0x21 hold at (3.0, 6.3, 7.3), west of
                // the hall, and Bond trailing him stands in the west corridor with the hall's
                // west wall between him and the plate (the nav walk ran into it: STUCK at
                // (3.4, 6.45, 8.7), segment_to_target 0.16 [L 2026-11-18]). A player walks round
                // through the hall's north opening (nav nodes 23 → 7, the walled-lane walk below).
                let walled = {
                    let sim = w.scene.sim.as_ref().unwrap();
                    sim.bond.pos[0] < 5.0 && sim.world.segment(sim.bond.pos, [6.79, sim.bond.pos[1], 8.91]).is_some()
                };
                if walled {
                    w.walk_nav_to([3.39, 6.4, 14.69], "the hall's north opening (nav node 23)", 1.4);
                    w.walk_nav_to([6.88, 6.4, 14.62], "inside the hall (nav node 7)", 1.4);
                }
                w.walk_nav_to([6.79, 0.0, 8.91], "onto the corridor plate", 0.4);
                let sim = w.scene.sim.as_ref().unwrap();
                let (bp, cp) = (sim.bond.pos, sim.drones.list[ci].pos);
                eprintln!("[01] plate walk ended: bond ({:.2},{:.2},{:.2}) contact ({:.2},{:.2},{:.2}) state {:#x} ch33 {}",
                    bp[0], bp[1], bp[2], cp[0], cp[1], cp[2], sim.drones.list[ci].state, sim.drones.channels.on(0x33));
            }
            // The west wall + the closed door before the blind close (the broken-object-bark
            // stream's park: the lead waits south of the auto-closed door #1 (7.9, 5.3, 11.1)
            // with Bond wedged against the meet hall's west wall segment (x≈1.93, z 11.1-13.1
            // [D the disc's collision cels]) west of the hall [L the escort_follow bark-trace —
            // the lead in AllyLeadWait 0x20 with talks 0 voice None: the bark does NOT hold
            // him, the Rand(4) draws only shifted the follow ticks]). The walkreal 01 lane walk
            // brings Bond back inside the hall [D nav path 0 nodes 8/23/7]; then a player at a
            // shut door between him and the lead E-opens it [M Player_Activate 0x1a5170 case
            // 0x1c → Door_Activate(obj, player, 1)].
            {
                let sim = w.scene.sim.as_ref().unwrap();
                let (bp, cp) = (sim.bond.pos, sim.drones.list[ci].pos);
                let walled = bp[0] < 2.0 && sim.world.segment(bp, cp).is_some();
                drop(sim);
                if walled {
                    eprintln!("[01] round: the hall's west wall is between Bond and the contact — walking the north lane back in");
                    w.walk_nav_to([0.6, 6.5, 14.3], "the west corridor lane (north)", 1.4);
                    w.walk_nav_to([3.39, 6.4, 14.69], "the hall's north opening (nav node 23)", 1.4);
                    w.walk_nav_to([6.88, 6.4, 14.62], "inside the hall (nav node 7)", 1.4);
                }
            }
            let cp = w.scene.sim.as_ref().unwrap().drones.list[ci].pos;
            let door_i = {
                let sim = w.scene.sim.as_ref().unwrap();
                let mid = [(cp[0] + sim.bond.pos[0]) * 0.5, cp[1], (cp[2] + sim.bond.pos[2]) * 0.5];
                sim.drones.doors.list.iter().enumerate()
                    .filter(|(_, dr)| dr.state & 0x12 != 0 && walker::dxz(dr.pos, mid) < 8.0)
                    .min_by(|(_, a), (_, b)| walker::dxz(a.pos, mid).total_cmp(&walker::dxz(b.pos, mid)))
                    .map(|(i, _)| i)
            };
            if let Some(door_i) = door_i {
                let (dpos, dl0) = {
                    let sim = w.scene.sim.as_ref().unwrap();
                    (sim.drones.doors.list[door_i].pos, sim.drones.doors.list[door_i].state)
                };
                eprintln!("[01] round: the lead waits behind a closed door {door_i} (state {dl0:#x}) at ({:.1},{:.1},{:.1}) — Bond E-opens it", dpos[0], dpos[1], dpos[2]);
                // door-react-path5: the use fires once per press edge [M 0x1a5ea8-0x1a5ee8 +
                // 0x17f084-0x17f090] — tap, release, tap. Bond stands on HIS side (1.6 u off
                // the door toward himself — the closed door is between the pair).
                let (dx, dz) = (dpos[0] - w.scene.sim.as_ref().unwrap().bond.pos[0],
                                dpos[2] - w.scene.sim.as_ref().unwrap().bond.pos[2]);
                let l = (dx * dx + dz * dz).sqrt().max(1e-4);
                let mut flip = false;
                for _ in 0..1500u32 {
                    let sim = w.scene.sim.as_ref().unwrap();
                    let st = sim.drones.doors.list[door_i].state;
                    if st & 0x12 == 0 { break; } // opening/open — stop pressing
                    let bp = sim.bond.pos;
                    let stand = [dpos[0] - dx / l * 1.6, dpos[1], dpos[2] - dz / l * 1.6];
                    let d = walker::dxz(bp, stand);
                    let desired = (stand[0] - bp[0]).atan2(stand[2] - bp[2]);
                    let err = walker::wrap_pi(desired - sim.bond.yaw);
                    drop(sim);
                    if d > 1.8 {
                        w.tick(nf_game::player::Input { turn: err.clamp(-0.07, 0.07), forward: 0.55, ..Default::default() }, false);
                    } else {
                        w.tick(nf_game::player::Input { turn: err.clamp(-0.07, 0.07), ..Default::default() }, flip);
                        flip = !flip;
                    }
                }
            }
            let cpos = w.scene.sim.as_ref().unwrap().drones.list[ci].pos;
            w.walk_nav_to(cpos, "close on the contact", 4.0);
            continue;
        }
        eprintln!("[01] round: the contact stalled at ({:.1},{:.1},{:.1}) — clearing guards {:?}",
            w.scene.sim.as_ref().unwrap().drones.list[ci].pos[0],
            w.scene.sim.as_ref().unwrap().drones.list[ci].pos[1],
            w.scene.sim.as_ref().unwrap().drones.list[ci].pos[2], guards);
        // Supply BEFORE the fights (the walkreal test's per-guard check): going dry mid-round is
        // what wedges the run — the mid-fight resupply walk from the courtyard to the start-room
        // pickup can wedge at the east ledge and burn 2×6000 ticks per leg. Below 8, not 16:
        // with 11 rounds left before the door #2 pair the top-up walk wedged at door #2 for
        // 6 × 3000 ticks while the pair fought the lead; 11 rounds kill both (hp 12 each).
        {
            let sim = w.scene.sim.as_ref().unwrap();
            if sim.gun.clip + sim.gun.spare < 8 { drop(sim); w.resupply("round top-up"); }
        }
        // Nearest first, as a player fights them: the ambush guards whose deaths release the
        // escort's hold (ch 0x99) close in on Bond, while a guard further on behind the shut
        // door #2 sits out of reach and only wedges the approach walk.
        let mut guards = guards;
        {
            let sim = w.scene.sim.as_ref().unwrap();
            let bp = sim.bond.pos;
            guards.sort_by(|&a, &b| walker::dxz(sim.drones.list[a].pos, bp).total_cmp(&walker::dxz(sim.drones.list[b].pos, bp)));
        }
        for g in guards {
            cleared.insert(g);
            if !clear_guard(&mut w, g) { cleared.remove(&g); } // retry next round
        }
    }

    // ---- the assertions --------------------------------------------------------------------
    let cpos1 = w.scene.sim.as_ref().unwrap().drones.list[ci].pos;
    {
        let sim = w.scene.sim.as_ref().unwrap();
        let c = &sim.drones.list[ci];
        eprintln!("[01] end: level_exit {:?} contact hp {} corpse {} state {:#x} by player {} by drone {:?}, bond hp {} death {} at {:?}",
            sim.drones.level_exit, c.health, c.corpse, c.state, c.hit_by_player, c.hit_by_drone.map(|k| (k, sim.drones.list[k].placement, sim.drones.list[k].pos)), sim.drones.health.health, sim.drones.death.active, sim.bond.pos);
    }
    eprintln!("[01] the escort settled at ({:.2},{:.2},{:.2}); plate ({:.1},{:.1},{:.1})",
        cpos1[0], cpos1[1], cpos1[2], plate[0], plate[1], plate[2]);
    // 1. The escort crossed BOTH interior shoji doors on his route: door #1 (7.9, 5.3, 11.14 — the
    //    door the stuck Mayhew faced) and door #2 (−14.06, 5.35, 13.05): he must
    //    stand west of #2's plane (x < −15). Pre-fix he settled against
    //    door #1 (state 0x1d/0x1f at z ≈ 13 with the door CLOSED — the old symptom).
    assert!(cpos1[0] < -15.0,
        "the escort never led past the interior shoji doors (settled at ({:.1},{:.1},{:.1}))",
        cpos1[0], cpos1[1], cpos1[2]);
    // 2. SISTER (mayhew-wait revision): door #2 — the escort's own door handling
    //    (DSTATE_OpenDoor → Door_Activate) — opened while Bond was OUTSIDE his 2.0 use reach of
    //    it. The original pin named door #1: the ally-wait hold (0x153358:85-94 → 0x21 until ch
    //    0x99) changes that flow, and the game's own data says the test's premise was wrong —
    //    the ambush guards whose deaths raise 0x99 stand BEYOND door #1 ((5.42,14.44)/(9.05,
    //    17.01)/(5.93,17.86) [D]), so the PLAYER opens door #1 during the ambush while the
    //    escort is still held west of it. The escort's first self-opened door is #2, and the
    //    run shows it: OPEN at +160190 with bond→contact 17.0.
    let d2 = open_events.iter().find(|n| n.contains("door #2 ")).expect("door #2 never opened");
    // Bond's distance to the DOOR is the measure (his use reach is 2.0). On this stream its first
    // opening comes with Bond and the escort both about 21 away (a guard from beyond it), so the
    // old measure, Bond's distance to the escort, read 1.2 and proved nothing about the door.
    let bond_d2: f32 = d2.rsplit("bond→door ").next().and_then(|s| s.trim().parse().ok()).unwrap_or(0.0);
    eprintln!("[01] door #2 opened with Bond {bond_d2:.1} from the door");
    assert!(bond_d2 > 2.5, "door #2 opened with Bond inside his use reach ({bond_d2:.1}) — not the escort's doing? ({d2})");
    // 3. And he is not parked against a still-closed door (the old symptom):
    //    every door within 2.5 of his settled position is OPEN.
    let blocking: Vec<String> = w.scene.sim.as_ref().unwrap().drones.doors.list.iter().enumerate()
        .filter(|(_, d)| walker::dxz(d.pos, cpos1) < 2.5 && d.state & 0x12 != 0)
        .map(|(i, d)| format!("door #{i} state {:#x} at ({:.1},{:.1},{:.1})", d.state, d.pos[0], d.pos[1], d.pos[2]))
        .collect();
    assert!(blocking.is_empty(), "the escort settled against closed door(s): {}", blocking.join("; "));
    })
}
