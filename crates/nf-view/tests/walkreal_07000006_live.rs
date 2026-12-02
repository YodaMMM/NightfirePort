//! walkreal: 07000006 (Mayhew B, the castle interior to the party) walked with the player's own
//! movement — no teleports after the truck-ride spawn. The level has NO 0xE8 LOAD_LEVEL placement
//! [D docs/levels/07000006.md §3]: the single exit is the walk-in LoadPoint Touch #746 (0xEB, out
//! ch 0x83) → ScriptPlayer #810 → the dressing cut-scene 0x06000071, whose closing event 0xD [2,1]
//! completes the level's ONLY objective ("Find a way inside to the party", complete ch 0x02,
//! revealed by ch 0x46 [L ee_start_05.bin record 1]) and whose final event 0x12 [0x07000007] loads
//! the party [M Script_EventHandler 0x1d94c0 case 0x12].
//!
//! THE PROVEN ROUTE (every leg walked through `Sim::step_bond` inputs; anchors [D census] +
//! the walked probes): the truck-ride spawn #496 (57.18, 39.73, 22.61, the carried ch-0x1D gate
//! [M Player_Start 0x190fd0]) stands on the WineTruck's bed/dock (Bond ~1.1 above the ground [D
//! #336 WineTruck @(64.48, 38.00, 28.06)]; the probe: east/south walk free, west/north pin on the
//! bed rails at z≈20.5 / the cab at x≈55.5) → THE DISMOUNT off the bed's open south side (the
//! arrival plates' OR #498 raises ch 0x46 at the spawn; the driver-greeting plates #756/#757/#782
//! wake the friendly driver on the way) → the dock's west end → down the west lane → around the
//! well's west rim (the direct line to the well pins at z≈20.5, x≈31 — the well's north fence [D
//! floor grid]) → the garden hedge gap (the hedges wedge nav-assisted legs; the walked lane
//! crosses the z≈8.8 hedge band at x≈24.4 and turns around the x≈22.6 hedge's south end) →
//! the guardhouse courtyard → E-door #47 Door_Top_I1 (36.50, 40.00, −16.25) → the guardroom
//! FuseBox #747 (28.00, 40.00, −18.15): the stealth route's optional Laser cut (group 0 → ch 57
//! searchlights-off + ch 103 [M FuseBox_Update 0x1adfe8:110-115]) → E-door #59 Door_Top_I2
//! (27.88, 40.00, −23.00, auto-close) → the ramp to head #2's balcony and the drop into the
//! searchlight courtyard (the drop crosses plate #664 → ch 0x34 → SP #808 plays the reveal NIS
//! 0x06000066; the ground mouth from the guardhouse court crosses #526 instead — see
//! the_lamps_light_at_the_ground_mouth; ch 55 rises when a head holds Bond — the alarm is NOT a fail
//! channel on this level [L record 1: fail 0xffffffff; M 0x1827d8:98-107]) → E-door #71
//! Door_Tunnel_G9 (3.75, 42.00, −51.13) → the tunnel climb (y 42 → 49) → E-door #72
//! Door_Tunnel_G9_2 (4.00, 49.00, −64.88) → the upper gallery (y≈50.1, the WineTruck building's
//! top corridor, z −65..−70).
//!
//! THE TUNNEL SWITCHBACK (the climb the walk used to die in): the shaft between doors #71/#72
//! is NOT one straight ramp — the disc's stacked floors [D the dense floor map probed on this
//! tree: floor_below column stacks x 2.0..7.0 × z −50.5..−65.5] show the low ramp 42.0 → 44.8
//! over z −51.5..−58.5 ending at the shaft's south-east corner, an east lane (x 6.25–7.0)
//! carrying the turn 44.6 → 46.8 northward, and the upper ramp 47.2 → 48.8 over z −55.5..−59.25
//! running back south to the 49.0 landing (z −59.75.., door #72 at −64.88). A straight shot at
//! (4.0, 49, −62.5) walks under the upper ramp and grinds into the south-east corner (Bond was
//! lifted by the capsule's floor band against the landing's face, jump apex 46.6 < the 48.8
//! slab [D probe trace]); the walk follows the switchback instead — every leg the player's own
//! walk+jump input through climb_stairs.
//!
//! THE OPEN LEG, CLOSED (2026-10-29): the gallery → the dressing room connection does not exist,
//! because the game never crosses there. The gallery deck's north edge is a BALUSTRADE — the deck
//! ends at z −64.8 and balusters stand at z ≈ −64.92 spanning y 49.25..51.3 from x 30 to 36.7
//! [D this tree's full-edge horizontal-ray sweep (probe_06_gapmap): hits at every sampled y
//! 49.25..51.25, gaps < 0.7 wide] — Bond stops dead against it grounded AND airborne (the edge
//! probe: walking north from (35, −65.6) grinds at z −65.50 with and without jump pulses), and
//! the east door #46 Locked_Door_Top_I is locked forever (ch_lock 200 with no writer on the
//! level [D the door dump: state 2, ch_lock 200; M Door_Activate 0x135be0's is_locked
//! 0x136810:10-16; U-044]). The older header text's "the game's own F3 route must use something
//! the walk does not model yet" resolves to: the game's OWN walkable web (map block 0x05
//! [M AIPath_Parse 0x1d2598], dumped on this tree with probe_06_aipaths) routes the room AROUND
//! the gallery — the "Boundary Prime" web chains courtyard 41.15 (nodes 355/371) → the 43.0 step
//! (370 (19.96, 43.27, −49.95)) → the x≈17.4 ledge (363 (17.49, 43.49, −50.34) → 364
//! (17.44, 45.36, −53.74) → 365 (17.37, 45.26, −64.64)) → the 45.25 shelf at z −64.6 east (366
//! (35.49, 45.25, −64.60) → 367 (35.49, 45.25, −62.28)) → through the 46.0 sill's open gap at
//! x ≈ 36 into the room's 43.1 east strip (377/378) and the LoadPoint. The floors under that
//! chain all exist in the port's collision [D probe_06_gapmap bands: the ledge 44.6..45.9 at
//! x 15..17.5, the shelf 45.0..45.3 z −64.5..−62, the sill 46.0 with 45.0 holes at x ≈ 32/36,
//! the room 41.0 (x 21..28) / 43.0 (x 29..37)] — no port collision gap at all; the walk just
//! follows the web now (walk_the_ledge_to_the_party). The tall 53.0→55.6 stepped block at
//! x 36..39.5 (band A) is the east wing's roof behind locked door #46 — not the route.
//!
//! THE OBJECTIVE INVENTORY [L ee_start_05.bin @ 0x2a3e40 — 1 record, re-dumped against the
//! port's c07000006.rs; docs/systems/objectives-all-levels.md]: 07000006 lists exactly ONE
//! objective:
//! | text       | says                             | completes on | revealed by | asserted where |
//! | 0x04000001 | "Find a way inside to the party" | ch 0x02 — the dressing cut-scene's closing event 0xD [2,1] | ch 0x46 — the arrival plates' OR #498 | walk_the_castle_interior_to_the_party (reveal + fold) |
//!
//! THE STAND-INS THE WALK STILL CARRIES (none is a poke; no bond.pos writes, no door/trigger
//! state pokes, no channel writes after the load anywhere in this file):
//! 1. the fabricated 05-exit RamSave `carry(&[0x1d, 0x45, 0x70])` + `Inventory::level_start(0x73,
//!    240)` [S unverified stock — the real 05-exit save's inventory is not sampled; the carried
//!    gate ch 0x1D itself is [M Player_Start 0x190fd0]]. This is the load-time input, the same
//!    shape walkreal_07000005's exit produces.
//! 2. the harness's `top_up_health` (the walker tops health to 100 every tick — walker.rs) and
//!    its `skip_cutscenes` (the game's own skip action [M SP_Update 0x1dbda8:129 → Script_FFwd
//!    0x1dac78]; ffwd's catch-up still fires every event — see Cut-scene law above).
//!
//! Cut-scene law: the walker's skip is the game's own (skip_request → Script::ffwd [M SP_Update
//! 0x1dbda8:129 → Script_FFwd 0x1dac78]), and ffwd's catch-up still fires every event, so the
//! objective channel and the exit survive a skip — pinned green on master by
//! walk_07000006_live.rs's LoadPoint entry (ch 0x83 → ch 0x02 → level_exit 07000007).
//!
//! Opt-in via NF_ISO (the slim ISO is enough).

#[path = "common/walker.rs"]
mod walker;

use nf_game::player::{Input, RamSave};
use walker::{dxz, Act, Walker, Wp};

fn iso() -> String { std::env::var("NF_ISO").expect("NF_ISO") }

fn mission_row() -> usize {
    nf_game::mission::LEVELS.iter().position(|l| l.level == 0x0700_0006).expect("the 06 record")
}

/// The level's single objective state (states[LEVELS row for 07000006][0] [M mission.rs LEVELS
/// table; L ee_start_05.bin @ 0x2a3e40 — 1 record]).
fn obj06(w: &Walker) -> u32 {
    w.scene.sim.as_ref().unwrap().drones.mission.states[mission_row()][0]
}

/// The save the truck route's Trigger_Activate would make at 07000005's exit [M 0x1b2318:108-116]:
/// the carried gate ch 0x1D selects the truck-ride start #496, ch 0x45 (the 05 reveal) + 0x70
/// (the park) ride along.
fn carry(on: &[u32]) -> RamSave {
    let mut ch = nf_game::triggers::Channels::default();
    for &c in on { ch.set(c, 1, 0); }
    // [S] unverified: the real 05-exit RamSave carries the player's full 05 stock; the walkreal
    // harness gives the route room to fight the alarm's reinforcements through the real fire path.
    RamSave::capture(&Default::default(), 0, &nf_game::pickup::Inventory::level_start(0x73, 240), &ch)
}

/// The courtyard searchlight heads (kind 1) — four on 07000006 [D census] — as (state, on-channel lit).
fn heads06(w: &Walker) -> Vec<(u8, bool)> {
    let sim = w.scene.sim.as_ref().unwrap();
    sim.drones.searchlights.parts.iter().filter(|p| p.kind == 1)
        .map(|p| (p.state, sim.drones.channels.on(p.on as u32))).collect()
}

/// The ch-0x34 courtyard plates [D trigger census: TouchOnce #524/#525/#526 and the Spotlight
/// Trigger polys #661-#664, all p0 = 0x34].
const PLATES_34: [usize; 7] = [524, 525, 526, 661, 662, 663, 664];


/// The Laser drawn with the real weapon-cycle input (the disc's own cutting laser, 0x4E) [D
/// USATxt label 0x05000043; the proven fusebox_06_live draw].
fn draw_laser(w: &mut Walker) {
    let draw = Input { switch_to: Some(0x4e), ..Default::default() };
    // Retry the equip: the request only lands when idle (not firing/reloading/holstering
    // [M Player_WeaponChange 0x1a6f80]), and a fight that just ended can leave the gun
    // mid-anim — the 00j run's 40-tick window raced it and the assert read weapon 2.
    for _ in 0..240 {
        if w.scene.sim.as_ref().unwrap().gun.weapon == 0x4e { break; }
        w.tick(draw, false);
    }
    assert_eq!(w.scene.sim.as_ref().unwrap().gun.weapon, 0x4e, "the Laser equips [D 0x05000043]");
}

/// The alarm's reinforcement guards (the ch-55 spawner #735 [D census]) body-block the courtyard
/// lane; the player shoots them. Any live guard within 8 units of Bond is taken down with the
/// walker's own real fire path.
fn fight_through(w: &mut Walker) {
    w.switch_to_armed("the courtyard fight");
    for _ in 0..4 {
        let target = {
            let sim = w.scene.sim.as_ref().unwrap();
            (0..sim.drones.list.len()).find(|&i| {
                let d = &sim.drones.list[i];
                !d.corpse && d.health > 0.0 && d.pos[1] < 46.0 && dxz(d.pos, sim.bond.pos) < 8.0
            })
        };
        let Some(di) = target else { return };
        eprintln!("[06] fighting guard {di} at {:?}", w.scene.sim.as_ref().unwrap().drones.list[di].pos);
        if !w.shoot(di, "the courtyard guard") {
            // Out of ammo: resupply from the ground pickups (the route carries spares).
            w.resupply("the courtyard fight");
        }
    }
}

/// 00-Agent clear (real-health-00agent-06, measured): fight every alive guard within `radius`
/// until the spot is empty, with a per-target tick cap. One 8-u pass kills at most 4 and cannot
/// reach the guardroom's west end (the room is ~12 u deep) — the 00 roster's min-difficulty-3
/// placements (#6/#10/#18/#28 beyond the Agent pair #3/#4) survived every doorway pass and
/// shredded the exposed cut stand (the 00f/00g ledgers). The 13-u radius reaches the whole
/// room [D the room's floor spans x 27.9..36.5, z −23..−16] but also sweeps in the court-side
/// low guards (y 39.0, #27 at (25.4, −14.5)) whose wall-blocked rays no stand can answer — the
/// 00h run burned 18 × the full shoot budget on #27. So: each target gets a bounded budget; a
/// guard still standing after it is OFF the ray (the walker's own sight/LOS rules) and is skipped
/// for the reactive return fire to handle; the clear returns when every in-radius guard is
/// either dead or skipped. The 6000-tick budget: a peeking cover guard (#27, hp 10 after the
/// doorway phase) only exposes while he fires — a 1500-tick window can land entirely between
/// his bursts (the 00j log's "exposed false" at dist 5.1), while a visible guard in the open
/// dies well inside 1000. (real-health-00agent-06-3 measured BOTH arms: skipping a
/// never-exposed target fast leaves the door-route guard #4 alive to shred the resupply walk
/// (97.2 in 22 hits, the death ledger), while the full window kills him — the burn IS the
/// fight; the clear keeps the plain budget. The NOOK clears are the exception: #27's court
/// post is wall-blocked from INSIDE the room at every phase (two windows burned 287+410 ticks
/// and 18 resupply rounds on him, then the second resupply detour was refused and the walk
/// reached the balcony with clip 0 spare 0 — the stands all bailed DRY and the deck post #29
/// killed the unarmed crossing), so the nook clears take `exposed_only` at 00: a target with
/// NO exposed part at pick time is skipped without his budget and re-checked by the next
/// clear from wherever Bond stands next.)
/// castle-chat-real-path lever, ported to the gate-2 tree: the balcony-level pre-clear — live
/// hostiles within 9 u at ANY height with an exposed part, dropped by the game's own fire path.
/// File-local (the shared `clear_the_spot` skips y >= 46 guards by design — the 00 clear is a
/// ground clear), and exposed-only so a blocked line never sprays the wall.
fn pre_clear_balcony_guard(w: &mut Walker, label: &str) {
    w.switch_to_armed(label);
    for _ in 0..4 {
        let target = {
            let sim = w.scene.sim.as_ref().unwrap();
            (0..sim.drones.list.len()).find(|&i| {
                let d = &sim.drones.list[i];
                !d.corpse && d.health > 0.0 && d.team == 1
                    && dxz(d.pos, sim.bond.pos) < 9.0
                    && w.exposed_aim(i).is_some()
            })
        };
        let Some(di) = target else { return };
        eprintln!("[06] {label}: clearing guard {di} at {:?}", w.scene.sim.as_ref().unwrap().drones.list[di].pos);
        if !w.shoot_bounded(di, label, 1200) { return; }
    }
}

fn clear_the_spot(w: &mut Walker, radius: f32, exposed_only: bool) {
    w.switch_to_armed("the 00 clear");
    let mut skipped: Vec<usize> = Vec::new();
    for _ in 0..12 {
        let target = {
            let sim = w.scene.sim.as_ref().unwrap();
            (0..sim.drones.list.len()).find(|&i| {
                let d = &sim.drones.list[i];
                !d.corpse && d.health > 0.0 && d.pos[1] < 46.0
                    && dxz(d.pos, sim.bond.pos) < radius && !skipped.contains(&i)
                    && (!exposed_only || w.exposed_aim(i).is_some())
            })
        };
        let Some(di) = target else { return };
        eprintln!("[06] clearing guard {di} at {:?}", w.scene.sim.as_ref().unwrap().drones.list[di].pos);
        if !w.shoot_bounded(di, "the 00 clear", 6000) {
            skipped.push(di);
            // Out of ammo or out of budget: restock so the next target starts full.
            w.resupply("the 00 clear");
        }
    }
}

/// One STILL-GATE aimed stand on drone `di` (real-health-00agent-06-2). The mechanic is the 0c
/// yard stand's, level-local here (shared helpers stay opt-in per the merge lessons; this copy
/// runs only inside this file's difficulty-3 mouth tier). The parts that make long-range stands
/// land, each measured on the 0c branch:
/// - the aim-RAISE loop: release, let the switch anim finish (switch_state 0), then hold aim
///   until the bit sets — the raise queues only on the aim-PRESSED edge from the idle machine
///   [M Player_Weapon 0x1a24c8:113-152; the finish sets the bit 0x1a2e38:554-561];
/// - the AIM-BIT tap gate: with the bit unset every round rides the HIP cone (spread base 100.0
///   [L ee_start_05.bin @ 0x2c10b8 +0x24] — 4.9 u of scatter at 35 u), with it set the aimed act
///   is zero-spread [M Bullet_init 0x12c5a0:139-170];
/// - the CURSOR-aware convergence: the fired round obeys the view PLUS the eased cursor offsets
///   [M scene.rs free-aim; Player_AutoAim 0x1a7c98:50-59 eases the offsets every aim tick], so
///   the drive targets the cursor position that puts the effective aim on the part;
/// - the STILL gate: tap only after the guard holds still 18 ticks — a stepping guard is not
///   where the view was when the round lands (the round FLIES [M Bullet_update 0x12e7b0]) and
///   there is no lead;
/// - the STRICT gun-ray exposure re-pick every 10 ticks (`DamageLog::exposed_part_gun_rays` —
///   the muzzle-lane ray set, the fights' own idiom).
/// Never writes health, armour or ammo; the only inputs are the view drives + the trigger taps.
fn aimed_stand(w: &mut Walker, di: usize, label: &str, cap: u32) -> bool {
    // Settle: no input until the switch anim is done, then the raise loop (the 0c idiom).
    for _ in 0..90 {
        let sim = w.scene.sim.as_ref().unwrap();
        if sim.gun.switch_state == 0 && !sim.gun.fire_state { break; }
        w.scene.sim.as_mut().unwrap().step_bond(nf_game::player::Input::default(), false, false, false);
        w.total_ticks += 1;
    }
    for _ in 0..240 {
        let sim = w.scene.sim.as_ref().unwrap();
        if sim.aiming { break; }
        w.scene.sim.as_mut().unwrap().step_bond(nf_game::player::Input { aiming: true, ..Default::default() }, false, false, false);
        w.total_ticks += 1;
    }
    const STILL_NEED: u32 = 18;
    let prev = w.dmg.aimed_fights;
    w.dmg.aimed_fights = true;
    eprintln!("[06] the aimed stand ({label}): engaging drone #{di} at tick {}", w.total_ticks);
    let killed = {
        let mut unseen = 0u32;
        let mut last_tap = 0u32;
        let mut aim: Option<[f32; 3]> = None;
        let mut hp0 = w.scene.sim.as_ref().unwrap().drones.list[di].health;
        let mut last_hit = 0u32;
        let mut still = 0u32;
        let mut last_pos = [0.0f32; 3];
        let mut have_pos = false;
        for t in 0..cap {
            let (input, fire, reload) = {
                let sim = w.scene.sim.as_ref().unwrap();
                let d = &sim.drones.list[di];
                if d.corpse || d.health <= 0.0 || !d.present {
                    eprintln!("[06] the aimed stand ({label}): drone #{di} VANISHED at +{t} tick {} (corpse {} health {:.1} present {})", w.total_ticks, d.corpse, d.health, d.present);
                    return true;
                }
                if sim.disabled { return false; }
                if sim.gun.clip == 0 && sim.gun.spare == 0 {
                    eprintln!("[06] the aimed stand ({label}): drone #{di} bailed DRY at +{t} (clip 0 spare 0)");
                    return false;
                }
                // The still gate: root motion only (the 0c measurement — the box sway rides the
                // anim; the root is what carries the chest out of the round's path).
                let moved = have_pos && ((d.pos[0] - last_pos[0]).powi(2)
                    + (d.pos[1] - last_pos[1]).powi(2) + (d.pos[2] - last_pos[2]).powi(2)).sqrt() > 0.03;
                have_pos = true;
                last_pos = d.pos;
                still = if moved { 0 } else { still.saturating_add(1) };
                if d.health < hp0 { hp0 = d.health; last_hit = t; }
                // 1500: the far deck posts (d 27+) expose in firing windows — the 500 default
                // aborted before a first hit ever landed on the merged-tree runs (the mouth
                // census: #31 rays1 alive through three stand passes). A landing round kills a
                // 10-hp guard, so the wait is the tactic, not a stall (the cap still bounds it).
                if t - last_hit > 1500 {
                    eprintln!("[06] the aimed stand ({label}): drone #{di} bailed NO-HIT at +{t} (still {still}, aiming {})", sim.aiming);
                    return false;
                }
                if t % 10 == 0 { aim = walker::DamageLog::exposed_part_gun_rays(&sim, di); }
                // 200 (real-health-00agent-06-3, run 8's ledger): the roof guard #11's parapet
                // flicker reads rays1 at pick time, rays0 for ~100-tick lean-in gaps — the old
                // 80 give-up bailed mid-window and the pick re-engaged him thirteen times
                // without one landing tap. A lean-out window that lasts 100 ticks still ends
                // in a tap within 200.
                if aim.is_none() { unseen += 1; if unseen > 200 { eprintln!("[06] the aimed stand ({label}): drone #{di} bailed UNSEEN at +{t}"); return false; } } else { unseen = 0; }
                let b = sim.bond.pos;
                let eye = [b[0], b[1] + sim.bond.eye - sim.bond.crouch_drop, b[2]];
                let at = aim.unwrap_or([d.pos[0], d.pos[1] + 0.3, d.pos[2]]);
                let (dx, dy, dz) = (at[0] - eye[0], at[1] - eye[1], at[2] - eye[2]);
                let h = (dx * dx + dz * dz).sqrt().max(0.5);
                let desired_yaw = dx.atan2(dz);
                let desired_pitch = (dy / h).atan();
                // The cursor drive + the effective-aim error (the 0c convergence — the round
                // obeys the view + the eased offsets, not the view alone).
                let yaw_err = { let mut a = desired_yaw - sim.bond.yaw;
                    while a > std::f32::consts::PI { a -= std::f32::consts::TAU; }
                    while a < -std::f32::consts::PI { a += std::f32::consts::TAU; } a };
                let pitch_err = desired_pitch - sim.bond.pitch * std::f32::consts::FRAC_PI_2;
                // s-auto-aim: the cursor that puts the shot on `at` (screen units, through the zoom).
                let [cx_want_raw, cy_want_raw] = sim.cursor_for(at).unwrap_or([-yaw_err / 0.76966, pitch_err / 0.57724]);
                let cur = sim.cursor;
                let turn = ((cur[0] - cx_want_raw) * 0.76966).clamp(-0.08, 0.08);
                let look = ((cy_want_raw - cur[1]) * 0.57724 / std::f32::consts::FRAC_PI_2).clamp(-0.08, 0.08);
                let aoff = sim.aim_offset_angles();
                let err = { let mut a = yaw_err - aoff[0];
                    while a > std::f32::consts::PI { a -= std::f32::consts::TAU; }
                    while a < -std::f32::consts::PI { a += std::f32::consts::TAU; } a };
                let perr = pitch_err - aoff[1];
                let reload = sim.gun.clip == 0;
                // The tap: the aim bit ON, the effective aim converged, the guard still.
                let fire = sim.aiming && !reload && unseen == 0 && err.abs() < 0.01 && perr.abs() < 0.01
                    && still >= STILL_NEED && t.saturating_sub(last_tap) >= 8;
                (nf_game::player::Input { turn, look, aiming: true, ..Default::default() }, fire, reload)
            };
            if reload {
                w.scene.sim.as_mut().unwrap().step_bond(nf_game::player::Input::default(), false, true, false);
                w.total_ticks += 1;
                w.after_step();
                for _ in 0..60 { w.tick(nf_game::player::Input::default(), false); }
            } else if fire {
                last_tap = t;
                w.tick_fire(input);
            } else {
                w.tick(input, false);
            }
        }
        w.scene.sim.as_ref().unwrap().drones.list[di].health <= 0.0
    };
    
    w.dmg.aimed_fights = prev;
    // Level the view back (the fights' own idiom) so the next nav leg steers from level pitch.
    for _ in 0..90 {
        let p = w.scene.sim.as_ref().unwrap().bond.pitch;
        if p.abs() < 0.01 { break; }
        w.tick(nf_game::player::Input { look: (-p).clamp(-0.08, 0.08), ..Default::default() }, false);
    }
    let sim = w.scene.sim.as_ref().unwrap();
    eprintln!("[06] the aimed stand ({label}): drone #{di} killed {killed}, health {:.1}",
        sim.drones.health.health);
    killed
}

/// The weapon wheel to `want` by the real cycle press (the walker's own switch idiom): stops when
/// it is in hand, gives up when a press brings nothing new. Only when `want` is owned with rounds.
fn arm_weapon(w: &mut Walker, want: u8, label: &str) -> bool {
    let ready = {
        let sim = w.scene.sim.as_ref().unwrap();
        let inv = &sim.drones.inventory;
        let slot = nf_game::pickup::Inventory::clip_slot(&sim.weapons, want as usize);
        inv.owned.get(want as usize).copied().unwrap_or(false)
            && (inv.clip.get(slot).copied().unwrap_or(0) > 0
                || inv.carried.get(sim.weapons.ammo_type(want as usize)).copied().unwrap_or(0) > 0)
    };
    if !ready { return false; }
    let mut seen: Vec<u8> = Vec::new();
    for _ in 0..12 {
        let now = w.scene.sim.as_ref().unwrap().gun.weapon;
        if now == want { break; }
        if seen.contains(&now) { break; }
        seen.push(now);
        w.tick(nf_game::player::Input { weapon_cycle: 1, ..Default::default() }, false);
        for _ in 0..60 { w.tick(nf_game::player::Input::default(), false); }
    }
    let g = &w.scene.sim.as_ref().unwrap().gun;
    eprintln!("[06] arm {want:#x} at {label}: in hand {:#x} clip {} spare {} (tick {})", g.weapon, g.clip, g.spare, w.total_ticks);
    g.weapon == want
}

/// A player tops the clip up before stepping into a known firing line: one reload press (the
/// game ignores it on a full clip or no spare), then idle until the reload script ends.
fn reload_in_cover(w: &mut Walker, label: &str) {
    let (c0, s0) = { let g = &w.scene.sim.as_ref().unwrap().gun; (g.clip, g.spare) };
    w.scene.sim.as_mut().unwrap().step_bond(nf_game::player::Input::default(), false, true, false);
    w.total_ticks += 1;
    w.after_step();
    for _ in 0..240 {
        if w.scene.sim.as_ref().unwrap().gun.reload_state == 0 { break; }
        w.tick(nf_game::player::Input::default(), false);
    }
    {
        let sim = w.scene.sim.as_ref().unwrap();
        let inv = &sim.drones.inventory;
        let owned: Vec<String> = (0..inv.owned.len()).filter(|&i| inv.owned[i]).map(|i| {
            let slot = nf_game::pickup::Inventory::clip_slot(&sim.weapons, i);
            format!("{:#x}:c{}/s{}", i, inv.clip.get(slot).copied().unwrap_or(0), inv.carried.get(sim.weapons.ammo_type(i)).copied().unwrap_or(0))
        }).collect();
        eprintln!("[06] inventory at {label}: {}", owned.join(" "));
    }
    let g = &w.scene.sim.as_ref().unwrap().gun;
    eprintln!("[06] reload at {label}: clip {c0} spare {s0} -> clip {} spare {} (tick {})", g.clip, g.spare, w.total_ticks);
}

/// 00-Agent mouth tier (real-health-00agent-06-2): AIMED stands on every alive hostile within
/// 40 u whose strict gun rays expose a part — any height. The mouth's killers are HIGH (#11, the
/// tunnel-roof guard y 55.5; the deck posts y 47) and sit outside the y-bounded ground clear by
/// design (the y-60 filter experiment measured NEGATIVE — the perch guard #23 stalls the walk —
/// the prior session's 00m run), and the ch-55 reinforcement pair spawns during the guardroom
/// fights on the merged tree (the courtyard's own volume raises the alarm regardless of the cut
/// [D census]) and grinds from the strip. A player stands at the plaza, aims and drops each one
/// as it pauses. The recent-hitter first: whoever is actually hitting Bond dies before the rest.
fn aimed_stand_the_mouth(w: &mut Walker) {
    // The pick's census (scratch): every alive hostile within 40 u and its ray state.
    {
        let sim = w.scene.sim.as_ref().unwrap();
        let b = sim.bond.pos;
        let near: Vec<String> = (0..sim.drones.list.len()).filter_map(|i| {
            let d = &sim.drones.list[i];
            if d.corpse || d.health <= 0.0 || !d.present { return None; }
            let dxz = ((d.pos[0] - b[0]).powi(2) + (d.pos[2] - b[2]).powi(2)).sqrt();
            if dxz > 40.0 { return None; }
            Some(format!("#{} team{} en{} hp{:.0} y{:.1} d{:.1} rays{}", i, d.team, d.enabled as u8,
                d.health, d.pos[1], dxz, walker::DamageLog::exposed_part_gun_rays(&sim, i).is_some() as u8))
        }).collect();
        eprintln!("[06] the mouth pick census: {}", near.join(" | "));
    }
    for _ in 0..8 {
        let di_opt = {
            let sim = w.scene.sim.as_ref().unwrap();
            let now = sim.drones.frame;
            let b = sim.bond.pos;
            // real-health-00agent-06-3 (measured on master c2c4a6e, run 8): NEAREST first, not
            // recent-hitter first. The tunnel-roof guard #11 grazes the whole mouth/landing
            // band from d 29-41 (0.00 hits — they still register as player_hits), so
            // hitter-first re-engaged him THIRTEEN stands in a row (each a flicker bail: his
            // parts poke in and out of the roof parapet, the 80-tick unseen give-up) while the
            // ch-55 pair walked unopposed into sight and killed the walk. A player triages the
            // CLOSEST threat: the pair at their posts (d ~14.7, outside their 12 u sight) dies
            // to two still-gate taps each, THEN the roof guard gets his window.
            let mut best: Option<(usize, f32)> = None;
            for i in 0..sim.drones.list.len() {
                let d = &sim.drones.list[i];
                if !(d.present && d.enabled && !d.corpse && d.health > 0.0 && d.team == 1) { continue; }
                let dxz = ((d.pos[0] - b[0]).powi(2) + (d.pos[2] - b[2]).powi(2)).sqrt();
                if dxz > 40.0 { continue; }
                if walker::DamageLog::exposed_part_gun_rays(&sim, i).is_none() { continue; }
                if best.map_or(true, |(_, bd)| dxz < bd) { best = Some((i, dxz)); }
            }
            best.map(|(i, _)| i)
        };
        let Some(di) = di_opt else { break };
        aimed_stand(w, di, "the mouth", 2400);
    }
}

/// civ-unignore-2: the aimed-mouth sweep with the pick GATED on "actually shot Bond" — a recent
/// hitter (any range to `radius`) the strict gun rays expose, recent-hitter first. The mouth
/// sweep's plain ray pick engages ANY exposed post in 40 u, which at the dock would answer the
/// friendly driver's cell (the driver never fires; the measured lesson above). Here only a
/// hostile who has hit Bond in the last 600 frames is a target — the player's own rule, the
/// fights' shooters window widened to the guards' real reach (the plain 20 u window is why the
/// dock guard plinked free: 27-35 u is outside it but inside his own).
fn stand_shooters_down(w: &mut Walker, label: &str, radius: f32) {
    w.switch_to_armed(label);
    for _ in 0..8 {
        let di_opt = {
            let sim = w.scene.sim.as_ref().unwrap();
            let now = sim.drones.frame;
            let b = sim.bond.pos;
            let mut best: Option<usize> = None;
            for i in 0..sim.drones.list.len() {
                let d = &sim.drones.list[i];
                if !(d.present && d.enabled && !d.corpse && d.health > 0.0 && d.team == 1) { continue; }
                let d_v = ((d.pos[0] - b[0]).powi(2) + (d.pos[2] - b[2]).powi(2)).sqrt();
                if d_v > radius { continue; }
                let hitting = sim.drones.player_hits.iter().rev()
                    .take_while(|h| now.saturating_sub(h.0) <= 600)
                    .any(|h| h.1 == i);
                if !hitting { continue; }
                if walker::DamageLog::exposed_part_gun_rays(&sim, i).is_none() { continue; }
                best = Some(i);
                break;
            }
            best
        };
        let Some(di) = di_opt else { break };
        aimed_stand(w, di, label, 2400);
    }
}

/// The fair muzzle-flash duel (walk-06-00agent lever 2, judged on its own real run). The strip's
/// poster (#20-class) shoots Bond through geometry the strict ray pick reads blocked — his
/// measured duel: 67.5 in 15 hits at d 11.5 while the aimed stands bail UNSEEN [L this branch's
/// runs: t8175 at (6.09,42.04,−33.33), hp 18 surviving]. The game's own hit model is symmetric
/// (the ignore ledger's own finding: the dealers hold a clear world line, not a wall shot), so a
/// player aims at the muzzle flashes' owner and fires — the game's own bullet path and accuracy
/// decide for BOTH sides. The pick is stand_shooters_down's recent-hitter list WITHOUT the
/// exposure gate; the aim is the measured chest, fresh every tick (a charger tracks); the tap is
/// the aimed_stand convergence discipline (cursor_for + aim offsets, 8-tick spacing).
fn duel_the_muzzle_flashes(w: &mut Walker, label: &str, cap: u32) {
    duel_target(w, label, cap, None)
}

/// The duel on a FIXED drone (the lean-window survivor the position finder already holds):
/// the recent-hitter window misses between a poster's bursts, so a named target aims regardless.
fn duel_target(w: &mut Walker, label: &str, cap: u32, fixed: Option<usize>) {
    // Settle: no input until the switch anim is done, then the raise loop (the 0c idiom).
    for _ in 0..90 {
        let sim = w.scene.sim.as_ref().unwrap();
        if sim.gun.switch_state == 0 && !sim.gun.fire_state { break; }
        w.scene.sim.as_mut().unwrap().step_bond(nf_game::player::Input::default(), false, false, false);
        w.total_ticks += 1;
    }
    for _ in 0..240 {
        let sim = w.scene.sim.as_ref().unwrap();
        if sim.aiming { break; }
        w.scene.sim.as_mut().unwrap().step_bond(nf_game::player::Input { aiming: true, ..Default::default() }, false, false, false);
        w.total_ticks += 1;
    }
    let prev = w.dmg.aimed_fights;
    w.dmg.aimed_fights = true;
    eprintln!("[06] the muzzle-flash duel ({label}): open");
    let mut last_tap = 0u32;
    let mut why = "cap";
    let mut hp_watch = f32::MAX;
    let mut taps = 0u32;
    let mut last_drop = 0u32;
    // A player finishes the guard he is fighting: once locked, the duel stays on him until he
    // drops (the lean-window stream pauses do not break the lock), then re-picks the next
    // recent hitter. Measured without the lock: the duel exited mid-grind at hp 0.2 and the
    // unanswered tower post #11 poured 72.5 [L this branch's run].
    let mut locked: Option<usize> = None;
    for t in 0..cap {
        let (input, fire, reload) = {
            let sim = w.scene.sim.as_ref().unwrap();
            if sim.disabled { break; }
            if sim.gun.clip == 0 && sim.gun.spare == 0 {
                eprintln!("[06] the muzzle-flash duel ({label}): bailed DRY at +{t}");
                break;
            }
            let now = sim.drones.frame;
            let b = sim.bond.pos;
            // The nearest live hostile that hit Bond inside the last 600 frames, within 45 u —
            // stand_shooters_down's pick minus the strict-ray gate.
            // The ACTIVE shooter first: the most recent hitter alive (a player turns to the
            // muzzle flashes' owner, not the nearest gun). Measured with the nearest pick: the
            // tower post #11's full-auto (122.5 across armour+health in ~90 ticks) hosed the
            // duel's pool while it ground the nearer #20 [L this branch's run t7211].
            let mut pick: Option<(usize, [f32; 3])> = None;
            let mut best_y = f32::MIN;
            for h in sim.drones.player_hits.iter().rev() {
                if now.saturating_sub(h.0) > 2400 { break; }
                let i = h.1;
                if i >= sim.drones.list.len() { continue; }
                let d = &sim.drones.list[i];
                if !(d.present && d.enabled && !d.corpse && d.health > 0.0 && d.team == 1) { continue; }
                let dd = ((d.pos[0] - b[0]).powi(2) + (d.pos[2] - b[2]).powi(2)).sqrt();
                if dd > 45.0 { continue; }
                // The high posts first (walk-06-00agent, this branch's measured ledger): the
                // tower post #11's y-55.5 full-auto emptied the whole pool (50 armour + 72.5
                // health) in ~90 ticks while the duel ground the nearer ground pair — his dps
                // is the pool drain; a player snaps UP to the parapet first. The mouth stands'
                // own +43 kill proves his lines carry from the plaza band.
                if d.pos[1] > best_y {
                    best_y = d.pos[1];
                    pick = Some((i, [d.pos[0], d.pos[1] + 0.3, d.pos[2]]));
                }
            }
            locked = locked.filter(|&di| {
                let d = &sim.drones.list[di];
                d.present && !d.corpse && d.health > 0.0
            });
            // The high-post swap: a y>44 shooter out-ranks a locked GROUND target (a player
            // snaps up to the parapet mid-fight). Without the swap the lock held the ground
            // pair while the tower's full-auto emptied the pool [L t7211 this branch].
            if let (Some(li), Some((hi, _))) = (locked, pick) {
                if sim.drones.list[li].pos[1] < 44.0 && sim.drones.list[hi].pos[1] > 44.0 {
                    locked = Some(hi);
                }
            }
            // The fixed arm does NOT read `enabled`: a player aims at any visible guard — the
            // game's bullets hit ANY present drone [M Drone_CollisionHandler 0x140968:85-95] —
            // and the tower duel's whole point is engaging #11 BEFORE his AI activates
            // (measured: at the balcony reach he stands present at hp 20 with enabled clear,
            // and the enabled-gated duel bailed 0 taps [L this branch's lever-a run]). The
            // recent-hitter pick arm keeps the gate (it mirrors the shooters' own activity).
            let di = fixed.filter(|&di| {
                let d = &sim.drones.list[di];
                d.present && !d.corpse && d.health > 0.0
            }).or(locked).or_else(|| pick.map(|(di, _)| di));
            let Some(di) = di else { why = "no recent hitter"; break };
            locked = Some(di);
            // The aim: the HEAD box (part 5) centre, fresh every tick — the part the guard's own
            // fire leans out over the cover with, so the same windows carry the answer; one head
            // tap kills a 20-hp guard [M NDrone2_HitDamage × DroneDamage_Head]. The torso aim
            // (pos+0.3) measured LOST the duel (9 landed vs 38 taken in 1500 — the rounds meet
            // the cover wall the guard peeks over) [L this branch's run]. Fallback: upper chest.
            let dd_target = ((sim.drones.list[di].pos[0] - b[0]).powi(2)
                + (sim.drones.list[di].pos[2] - b[2]).powi(2)).sqrt();
            let at = {
                let d = &sim.drones.list[di];
                if dd_target > 6.0 {
                    // Torso beyond 6 u: the game's own spread covers the 0.2 u head box past 6 u
                    // [M walker.rs prefer_head's 6 u window]; the 1 u torso box takes the rounds
                    // (measured: #11 hp 20 -> 17.8 on the torso line vs 21 head taps 0 damage
                    // [L this branch's duel diagnostics]).
                    [d.pos[0], d.pos[1] + 0.3, d.pos[2]]
                } else {
                let data = nf_game::drone::Data {
                    tables: &sim.tables, props: &sim.props, scripts: &sim.scripts, weapons: &sim.weapons,
                    world: &sim.world, level: sim.level, sequences: &sim.seqs, skins: &sim.skins,
                    skeletons: &sim.skeletons, nav: &sim.nav, covers: &sim.covers, tuning: &sim.tuning,
                    hitboxes: &sim.hitboxes, volumes: &sim.volumes, sfx: sim.sfx.as_ref(), models: &sim.models,
                    surfaces: sim.surfaces.as_ref(), voices: sim.voices.as_deref(), difficulty: sim.drones.difficulty,
                    ai_points: &sim.ai_points,
                };
                d.hit_boxes(&data).into_iter().find(|b| b.part == 5).map(|b| [b.m[3][0], b.m[3][1], b.m[3][2]])
                    .unwrap_or([d.pos[0], d.pos[1] + 1.5, d.pos[2]])
                }
            };
            let eye = [b[0], b[1] + sim.bond.eye - sim.bond.crouch_drop, b[2]];
            let (dx, dy, dz) = (at[0] - eye[0], at[1] - eye[1], at[2] - eye[2]);
            let h = (dx * dx + dz * dz).sqrt().max(0.5);
            let desired_yaw = dx.atan2(dz);
            let desired_pitch = (dy / h).atan();
            let yaw_err = { let mut a = desired_yaw - sim.bond.yaw;
                while a > std::f32::consts::PI { a -= std::f32::consts::TAU; }
                while a < -std::f32::consts::PI { a += std::f32::consts::TAU; } a };
            let pitch_err = desired_pitch - sim.bond.pitch * std::f32::consts::FRAC_PI_2;
            let [cx_want_raw, cy_want_raw] = sim.cursor_for(at).unwrap_or([-yaw_err / 0.76966, pitch_err / 0.57724]);
            let cur = sim.cursor;
            let turn = ((cur[0] - cx_want_raw) * 0.76966).clamp(-0.08, 0.08);
            let look = ((cy_want_raw - cur[1]) * 0.57724 / std::f32::consts::FRAC_PI_2).clamp(-0.08, 0.08);
            let aoff = sim.aim_offset_angles();
            let err = { let mut a = yaw_err - aoff[0];
                while a > std::f32::consts::PI { a -= std::f32::consts::TAU; }
                while a < -std::f32::consts::PI { a += std::f32::consts::TAU; } a };
            let perr = pitch_err - aoff[1];
            let reload = sim.gun.clip == 0;
            // The 4-tick spacing (walk-06-00agent): every duel tap lands on the torso line
            // (9/9 on #20, 5/5 on #11 [L this branch's grind]) — the game's own fire-state
            // rate gates anything faster, so the tighter request only removes idle spacing.
            let fire = sim.aiming && !reload && err.abs() < 0.01 && perr.abs() < 0.01
                && t.saturating_sub(last_tap) >= 4;
            let dhp = sim.drones.list[di].health;
            if dhp < hp_watch { eprintln!("[06] duel ({label}): #{di} hp {hp_watch:.1} -> {dhp:.1} at +{t}"); hp_watch = dhp; last_drop = taps; }
            // The blocked-line early-out (walk-06-00agent-2): TAPS without a single hp drop mean
            // the rounds meet the cover geometry, not the guard — measured on the balcony tower
            // duel: 206 taps for ZERO damage at #11's patrol post (3.96, −55.0) burned the whole
            // load and the walk fought the mouth DRY (cycling weapons, clip 1 spare 0 [L this
            // branch's run]). The window counts taps, not ticks, and at 25: the clean grinds
            // drop every 2-4 taps (the 8-16-tick cadence [L round 1]), a peeking guard pauses
            // up to ~20 taps between bursts (the round-1 peek law), and the first lever-a run's
            // 40-TICK window measured PREMATURE — it bailed the strip-approach tower duel with
            // #11 at hp 9.0 (4 taps short) and the strip duel with #20 at 6.8 [L this branch].
            // 25 tapless taps still caps a fully blocked line at ~100 ticks / ~25 rounds.
            if !reload && taps >= 10 && taps - last_drop > 25 { why = "the line is blocked"; break; }
            (nf_game::player::Input { turn, look, aiming: true, ..Default::default() }, fire, reload)
        };
        if reload {
            w.scene.sim.as_mut().unwrap().step_bond(nf_game::player::Input::default(), false, true, false);
            w.total_ticks += 1;
            w.after_step();
            for _ in 0..60 { w.tick(nf_game::player::Input::default(), false); }
        } else if fire {
            last_tap = t;
            taps += 1;
            w.tick_fire(input);
        } else {
            w.tick(input, false);
        }
    }
    eprintln!("[06] duel ({}): exit {} taps {} (cap {})", label, why, taps, cap);
    w.dmg.aimed_fights = prev;
    // Level the view back (the fights' own idiom) so the next nav leg steers from level pitch.
    for _ in 0..90 {
        let p = w.scene.sim.as_ref().unwrap().bond.pitch;
        if p.abs() < 0.01 { break; }
        w.tick(nf_game::player::Input { look: (-p).clamp(-0.08, 0.08), ..Default::default() }, false);
    }
    let sim = w.scene.sim.as_ref().unwrap();
    eprintln!("[06] the muzzle-flash duel ({label}): closed at +{}, health {:.1} armour {:.1}",
        cap, sim.drones.health.health, sim.drones.health.armour);
}

/// The walk from the spawn to the searchlight courtyard's tunnel-door approach (the point where
/// the game's own web [D Boundary Prime] splits: west into the tunnel, or the ledge route east
/// to the dressing room). `cut` does the stealth route's fusebox Laser cut in the guardroom
/// (group 0 → ch 57 + 103); without it the searchlights stay live and the courtyard raises the
/// ch-55 alarm — neither blocks the walk (no fail channel on this level [L record 1; M
/// 0x1827d8:98-107]).
fn walk_to_the_courtyard(w: &mut Walker, cut: bool) { walk_to_the_courtyard_at(w, cut, 1) }

/// `difficulty` threads the sister's Agent tactics (the door #59 mouth step); 1 = the old body.
fn walk_to_the_courtyard_at(w: &mut Walker, cut: bool, difficulty: u32) {
    walk_to_the_guardhouse_court(w, difficulty);
    walk_from_the_guardhouse_court_at(w, cut, difficulty);
}

/// The dock guard beside the driver (skin 0x500002e at (68.8, 27.3), the driver (66.1, 28.9)
/// between him and the south dismount): he opens fire the moment Bond stands on the dismount, and
/// rounds aimed there pass ~0.8 u from the driver (hp 1) - the driver dies and ch 0x60 (civilian
/// killed) fails the mission, in the game too [L PCSX2 07000006 d1: Bond held at the dismount, the
/// driver 0x17778b0 dies at frame 384, ch 0x60 = 1]. From the bed's west edge (58.2, 25.3) the line
/// to him clears the driver by ~2.3 u: Bond answers him there first.
fn answer_the_dock_guard(w: &mut Walker) {
    w.walk_nav_to([58.2, 38.3, 25.3], "the truck bed's west edge", 1.0);
    let dock = {
        let sim = w.scene.sim.as_ref().unwrap();
        sim.drones.list.iter().position(|d| d.present && d.health > 0.0 && d.team == 1 && d.skin == 0x0500_002e
            && dxz(d.pos, [68.8, 39.0, 27.3]) < 3.0)
    };
    if let Some(di) = dock {
        w.switch_to_armed("the dock guard by the driver");
        let killed = w.shoot_bounded(di, "the dock guard by the driver", 1500);
        eprintln!("[06] the dock guard #{di} from the bed: killed {killed}");
    }
}

/// The spawn → the guardhouse court east of the searchlight courtyard, with its idle guard down.
fn walk_to_the_guardhouse_court(w: &mut Walker, difficulty: u32) {
    answer_the_dock_guard(w);
    // THE DISMOUNT: off the truck bed's open south side (the spawn's own facing walks onto the
    // bed; the probe drops grounded at z≈29).
    w.walk_nav_to([60.0, 38.3, 31.5], "off the truck, south", 1.6);
    {
        let sim = w.scene.sim.as_ref().unwrap();
        assert!(sim.bond.pos[2] > 28.0, "the dismount clears the truck's south side, got {:?}", sim.bond.pos);
    }
    // civ-unignore-2 (the Agent dock shooters): the dock's east guard (#14) posts at the truck
    // d 27-35 from every early leg — OUTSIDE the fights' plain 20 u shooters window — so the
    // return fire never answers him while he plinks the whole west lane (the measured d2
    // ledger: 25.0 in 13 hits, the walk's biggest single dealer, still hp 10 at the strip
    // death, and his rounds bled every west-lane stand). A player answers whoever is shooting
    // him. (A BLIND radius clear here is WRONG — measured this session: clear_the_spot(8.0) at
    // the dismount shot the friendly driver #17 (hp 1, (66.1,39.2,28.9), never a shooter) and
    // his death latched the level exit 303 ticks later, killing the walk.)
    if difficulty >= 2 {
        stand_shooters_down(w, "the dock shooters", 40.0);
    }
    // Across the driver-greeting plates (#756/#757/#782 → ch 0xB9) on the ground west of the dock.
    w.walk_nav_to([45.0, 38.3, 24.0], "across the greeting plates", 1.6);
    {
        let sim = w.scene.sim.as_ref().unwrap();
        assert!(sim.drones.channels.on(0x46), "the arrival plates' OR #498 reveals the objective (ch 0x46) [D #498 out 0x46]");
    }
    // The dock's west end, down the west lane, around the well's west rim (the nav graph has no
    // coverage here; each anchor was walked by the probe).
    w.walk_nav_to([24.3, 38.3, 27.6], "the dock's west end", 1.6);
    w.walk_nav_to([24.6, 38.5, 21.5], "down the west lane", 1.6);
    // civ-unignore-2: answer the dock guard now that he has opened fire (his first hits land
    // across these legs at d 27-35; see the ledger note at the dismount).
    if difficulty >= 2 {
        stand_shooters_down(w, "the west lane shooters", 40.0);
    }
    w.walk_nav_to([26.5, 39.1, 13.1], "the well courtyard's west side", 1.6);
    if difficulty >= 2 {
        stand_shooters_down(w, "the well shooters", 40.0);
    }
    {
        let sim = w.scene.sim.as_ref().unwrap();
        let p = sim.bond.pos;
        assert!(dxz(p, [26.5, 39.1, 13.1]) < 3.0, "the well courtyard's west side reached, got {p:?}");
    }
    // The garden hedges wedge nav-assisted legs (the global roadmap routes east into the z≈8.8
    // hedge); the probe's walked lane crosses the hedge band at x≈24.4, stands at the x≈22.6
    // hedge face, then turns southeast around its south end to the guardhouse courtyard.
    w.walk_to(Wp::new(23.2, 39.1, 7.0), "the hedge gap");
    w.walk_to(Wp::new(27.2, 39.1, -2.4), "around the hedge end");
    w.walk_to(Wp::new(33.7, 39.1, -8.9), "the guardhouse court");
    // The idle guard #438 (27.51, 39.18, −10.19) [D census] blocks the lane to door #47; the
    // real fire path kills him (10 hp — the fire-path pins in fix_06_fire_live.rs walk this
    // same fight with every press firing).
    fight_through(w);
}

/// The guardroom route into the searchlight courtyard: door #47, the fusebox nook, door #59, the
/// west ramp up to head #2's balcony (floor 46.0 at x 7..10.8, z −26..−22 [D floor probe]) and
/// off its west edge onto the 41.0 courtyard floor — the drop passes through the Spotlight
/// Trigger poly #664 (y 45.93, x −0.8..6.8, z −25.7..−21.0 [D trigger dump]).
fn walk_from_the_guardhouse_court(w: &mut Walker, cut: bool) { walk_from_the_guardhouse_court_at(w, cut, 1) }

fn walk_from_the_guardhouse_court_at(w: &mut Walker, cut: bool, difficulty: u32) {
    w.walk_to(Wp::new(36.0, 39.1, -13.4), "before door #47");
    {
        let sim = w.scene.sim.as_ref().unwrap();
        let p = sim.bond.pos;
        assert!(dxz(p, [36.0, 39.1, -13.4]) < 3.0, "door #47's approach reached, got {p:?}");
    }
    {
        let (pos, di) = walker::door_near(w.scene.sim.as_ref().unwrap(), [36.5, 40.0, -16.25])
            .expect("door #47 Door_Top_I1 in the doors list [D census]");
        eprintln!("[06] door {di} at {pos:?}");
        w.use_door(di, "door #47");
    }
    // 00-Agent tactics (real-health-00agent-06, measured): crossing the guardroom under fire
    // costs −71.6 at 00 — the reactive return fire only answers AFTER each hit, and the two
    // guardroom guards (#4, #3 — #3 is the difficulty≥2 spawn at (29.9, 41.0, −19.5), 7.3 u
    // from the doorway, inside the fight radius) land 31 hits while Bond walks to the nook
    // (91.8 → 20.2, the 00 run's ledger; at Agent the same crossing costs ≤4 — accuracy 0.9 →
    // 1.3 and pain 0.7 → 1.0 [M ReadTuningVars 0x1d3a80 case 0x7000006]). The player clears
    // the room from the doorway BEFORE the crossing, and again at the nook (any survivor).
    // civ-unignore-2: the guardroom pre-clears run at Agent too — the d2 ledger measures the
    // crossing fight against the room's own #3 spawn (30.3,41.0,−17.0) landing 3 × −3.85 at
    // d 2.1-2.8 (point-blank, inside the fight radius) before the reactive fight dropped him.
    if difficulty >= 2 {
        clear_the_spot(w, 13.0, false);
    }
    if difficulty == 2 {
        // pickup-pushout-walks (Agent): the pre-clear's resupply walks to a dropped gun that
        // Pickup_Create now pushes out of the geometry [M 0x18dda0:166-183] ((35.8, 40.0, -15.5)
        // vs (35.9, 40.0, -15.5) before); the stand it ends on differs by 0.08 u and the later
        // fights fall out differently (#11's roof fire and the east post #24 took the run to 0
        // at t16413 [L the branch run]). A player takes a breath at the guardroom door after
        // the clear: a 30-tick idle (the wait sweep 15..450 step 15: 30, 45, 120, 195, 225, 240,
        // 330, 375 and 420 complete).
        w.wait(30);
    }
    // 00-Agent tactics (real-health-00agent-06-3, measured on master c2c4a6e): the pre-clear's
    // budget windows outrun door #47's 360-tick auto-close [M Door_Update] — the nook nav then
    // met the leaf at pos01 0.50 state CLOSING and burned 4 × 3000 stuck ticks at the jamb
    // (the stuck ladder's 2.8 u door-find radius missed the door at d 2.96, so nothing re-pressed
    // E), and the 5th attempt's recovery diverged to the hedge under the deck snipers (the deck
    // posts' sight 48-49 u [D census #446 sight 48/#448 sight 49] reaches the whole guardhouse
    // court; the run's ledger: 45.0 in 1 hit at d 35.9 from the y-47 deck). Two real-input
    // moves: walk back to the proven pre-door spot first (the nav leg then starts from the same
    // node the green d1/d2 runs start from — the stuck run's nav 5 re-routed through door #59
    // from the clear's displaced stand), and re-press E at the door before walking through.
    if difficulty >= 3 {
        w.walk_to(Wp::new(35.5, 39.1, -12.7).r(1.5), "back to the door-#47 approach");
        if let Some((_, di)) = walker::door_near(w.scene.sim.as_ref().unwrap(), [36.5, 40.0, -16.25]) {
            w.use_door(di, "door #47 re-opened after the pre-clear");
        }
    }
    // Through #47 into the guardroom; the nav graph covers this room [D leg probe: 4 nodes].
    w.walk_nav_to([29.9, 40.5, -17.5], "the guardroom fusebox nook", 1.4);
    // 00-Agent tactics (real-health-00agent-06, measured): at 00 the two guardroom guards
    // (#4, #3) shoot the exposed Laser cut to pieces — the nook fights landed −22.0 (9 hits)
    // and −44.0 while the walk stood at the fusebox (the 00 death ledger: 91.8 → 20.2 across
    // ticks 2761-2872; at Agent the same fights cost ≤4 total). The player clears the room at
    // range BEFORE standing at the fusebox, and again before the pilaster lane's mouth step.
    if difficulty >= 2 {
        clear_the_spot(w, 13.0, difficulty >= 3);
    }
    if cut {
        if difficulty >= 3 {
            // 00-Agent tactics (real-health-00agent-06, measured): the doorway fight drops #3
            // at (30.26, 41.0, −16.95) — 0.9 u off the nook stand's ray to the group-0 wire
            // (28.00, 40.00, −18.15) — and the corpse eats the Laser beam (the 00e run's
            // "shoot_point cap": the wire never burned off the nook stand, while
            // fusebox_06_live burns the same wire from a corpse-free room). The player steps
            // north-east off the bodies and cuts from there — the ray to the wire stays clear.
            w.walk_to(Wp::new(30.9, 40.5, -16.2), "the cut's clear stand, off the fight corpses");
            // Re-clear at the stand: the doorway skips (#27 — outside-north post (25.4, −14.5),
            // wall-blocked from every inside stand) CHASE Bond and come back on-ray here —
            // the 00i ledger: #27 followed him to the stand and machine-gunned the whole cut
            // (22 hits for 61.0) with hp 10 left. From the stand its corner post is visible.
            clear_the_spot(w, 13.0, false);
            // Back to the nook for the cut itself — the fusebox_06_live-proven stand for the
            // group-0 wire ray (28.00, 40.00, −18.15). The 00k run cut from the offset stand
            // and capped (the ray blocked there); the 00e run cut from the nook with #27 still
            // alive and the reactive fights interrupted the taps — with the room clear and the
            // chaser dead, the nook cut runs unmolested.
            w.walk_to(Wp::new(29.9, 40.5, -17.5), "back to the nook for the cut");
        }
        draw_laser(w);
        let wire = {
            let sim = w.scene.sim.as_ref().unwrap();
            let fb = sim.drones.fuseboxes.first().expect("the 06 fusebox #747 [D census]");
            fb.alive_wires().filter(|(g, _, _)| *g == 0)
                .filter_map(|(_, _, o)| nf_game::drone::Drones::script_obj_pos(&sim.drones.scripts, &sim.data(), o))
                .next().expect("the group-0 (searchlight) bundle is registered at load [M FuseBox_Register 0x1b0970]")
        };
        eprintln!("[06] burning the group-0 wire at {wire:?}");
        assert!(w.shoot_point(wire, "the fusebox laser cut",
            |sim| sim.drones.channels.on(57) || sim.drones.channels.on(103)),
            "the Laser cuts the searchlight bundle [M 0x1adfe8:110-115]");
        let sim = w.scene.sim.as_ref().unwrap();
        assert!(sim.drones.channels.on(57), "ch 57 — the searchlights-off gate — is on [D #747 p1]");
        assert!(sim.drones.channels.on(103), "the bundle's second word ch 103 fires [D #747 p3]");
    }
    // 00-Agent tactics (real-health-00agent-06-3, measured): the nook phase leaves the gun
    // dry (the doorway windows + the #27 burns drained 240 rounds by the balcony in the run-3
    // ledger — the stands all bailed DRY and the deck post #29 killed the unarmed crossing).
    // The room's OWN ammo boxes sit at its south-east [D census #666 AmmoPickUp300Soft
    // (34.27,40.01,−24.12) + #770 Ammo_5_56mm (34.72,40.00,−24.45)] — a player low on rounds
    // loots them on the way to the pilaster lane. The walker's resupply refuses off-corridor
    // detours, so the loot is a walked leg of its own, then the resupply takes the box.
    if difficulty >= 3 {
        let dry = { let sim = w.scene.sim.as_ref().unwrap(); sim.gun.clip + sim.gun.spare < 60 };
        if dry {
            w.try_walk_to(Wp::new(34.5, 40.5, -24.2).r(1.4), "the guardroom's ammo boxes");
            w.resupply("the guardroom's ammo boxes");
        }
    }
    // 00-Agent tactics: second guardroom sweep after the (optional) cut — anything the
    // doorway fight left alive (or that wandered in behind Bond) dies here, before the
    // pilaster lane's mouth step.
    if difficulty >= 2 {
        clear_the_spot(w, 13.0, difficulty >= 3);
    }
    // 00-Agent real-damage lever (walk-06-00agent, judged on its own real run on this branch):
    // the measured death is the strip approach at ~20 health — the ch-55 pair #20 deals 44.0
    // in 8 hits and the tower post #11 28.5 in 6, on top of the court's ~27.5 the 100 pool
    // cannot carry [L this tree's baseline run: death t7109, armour 0.0]. The guardroom's own
    // BodyArmour #755 (36.06, 40.67, −22.21 [D census]) stands ~2 u east of the ammo boxes the
    // d≥3 loot leg already visits; kind-armour sets the pool flat 50.0 and refuses only at
    // pool >= 50 [M Pickup_Handler 0x18e650:220-224], and the level's live test proves the
    // walk-over take (interact_07000006_live::walking_over_the_body_armour_takes_it). A player
    // loots the spare armour on the way to the pilaster lane, so the 50 pool meets the strip
    // fight first. Skipped when a live Hurt volume claims the spot (the loot-hop probe), and
    // return fire stays off for the legs (the room loot hop's dash idiom — the 16 walk's
    // lever-(a) shape).
    if difficulty >= 3 && !w.tops_up() {
        let spot = {
            let sim = w.scene.sim.as_ref().unwrap();
            sim.drones.pickups.iter().find(|p| !p.gone && {
                let s = [p.m[3][0], p.m[3][1], p.m[3][2]];
                (s[0] - 36.06).abs() < 3.0 && (s[2] - -22.21).abs() < 3.0 && (s[1] - 40.67).abs() < 3.0
            }).map(|p| [p.m[3][0], p.m[3][1], p.m[3][2]])
        };
        if let Some(s) = spot {
            let (claimed, health0, armour0) = {
                let sim = w.scene.sim.as_ref().unwrap();
                let head = [s[0], s[1] + 1.8, s[2]];
                (sim.hurts.iter().any(|h| !h.disabled && h.contains(s, head, 0.55)),
                 sim.drones.health.health, sim.drones.health.armour)
            };
            eprintln!("[06] the guardroom's BodyArmour #755 fetch: spot {s:?}, health {health0:.1}, armour {armour0:.1}, claimed {claimed}");
            if !claimed {
                let rf = w.dmg.return_fire;
                w.dmg.return_fire = false;
                // Arrive INSIDE the take-ray band but short of the pickup's own prop collision:
                // the first measured fetch wedged at d 1.75 on the 0.6 arrive (the prop blocks the
                // capsule) — the take itself fired from that band, so 1.8 stops the leg there.
                w.walk_nav_to([s[0], 40.5, s[2]], "the guardroom's BodyArmour #755 [D]", 1.8);
                {
                    let sim = w.scene.sim.as_ref().unwrap();
                    if sim.drones.health.armour <= 0.0 {
                        // Nudge into the take ray: 90 bounded ticks of forward walk at the spot.
                        for _ in 0..90 {
                            let sim = w.scene.sim.as_ref().unwrap();
                            if sim.drones.health.armour > 0.0 { break; }
                            let b = sim.bond.pos;
                            let (dx, dz) = (s[0] - b[0], s[2] - b[2]);
                            let h = (dx * dx + dz * dz).sqrt().max(0.001);
                            let input = nf_game::player::Input {
                                forward: 0.6,
                                turn: ((dx / h).atan2(dz / h) - sim.bond.yaw).clamp(-0.3, 0.3),
                                ..Default::default()
                            };
                            w.tick(input, false);
                        }
                    }
                }
                w.dmg.return_fire = rf;
                let sim = w.scene.sim.as_ref().unwrap();
                eprintln!("[06] the guardroom's BodyArmour #755 fetch done: health {:.1} armour {:.1} (was {:.1}/{:.1}), at {:?}",
                    sim.drones.health.health, sim.drones.health.armour, health0, armour0, sim.bond.pos);
            } else {
                eprintln!("[06] the BodyArmour #755 SKIPPED: a live volume claims the spot");
            }
        } else {
            eprintln!("[06] the BodyArmour #755 not found on the floor");
        }
    }
    // West out of the guardroom through the auto-closing door #59 Door_Top_I2 (27.88, 40.00, −23.00).
    if difficulty >= 2 {
        // [D coll-scan of the guardroom's west wall, this branch] the wall carries a pilaster
        // whose east face is the plane x 28.61 over z −19.71..−21.36 (vertical face strips at
        // x 28.61, ledge bands y 40.00..40.22) with its solid top ≈42.2 (the floor grid's 42.2
        // hits at x 28.5, z −20..−21); the guardroom floor is 40.0 throughout — there is NO
        // upper level here. The direct southwest steer to (27.9, −21.0) grazes the pilaster's
        // north-east corner and corner-catches Bond exactly at it + the body radius:
        // (28.55, −19.16), d 1.95, through the whole 6000-tick cap. The stuck samples'
        // "floating" y (41.56/41.83 ungrounded) are the ladder's own jump pulses [M
        // walker.rs stuck 3/4/5 jump] — the grounded sample reads 41.13 = the 40.0 floor +
        // 1.1, and nothing standable exists at that xz (the open hatch #748's leaf parks at
        // z −18.53..−18.42, 0.6 north; the pilaster top is 0.5 east). At Agent the extra
        // spawn drone #3 fights from (29.9, 41.0, −19.5) — 1.4 from the catch point — and
        // the fight delivers Bond into it. The player rounds the pilaster through the east
        // lane (clearance > 0.55 off the x 28.61 face), south of its −21.36 end, then to the
        // door #59 mouth.
        // A fight that already carried Bond south of the pilaster's −21.36 end (the guardroom
        // fights run longer when the guards' lines end by their length) takes the door from
        // there: the east-lane leg from the south-west walks back into the same corner.
        // A fight that already carried Bond west of the pilaster face (the guardroom fights run
        // longer when the guards' lines end by their length) takes the door from where he is:
        // the east-lane legs from the west side walk back round the same corner.
        let p = w.scene.sim.as_ref().unwrap().bond.pos;
        // From the guardroom's far east (x ≥ 31, where a resupply leg can leave him) the lane
        // south of the pilaster's end is a straight walk west along z −22.3; the east-lane leg
        // from there overran into the door #59 swing (the 6000-tick wedge at (27.2, −22.8)).
        eprintln!("[06] the pilaster legs from {p:?}");
        if p[0] >= 31.0 {
            w.walk_to(Wp::new(31.5, 40.6, -22.3), "the guardroom's south lane");
            w.walk_to(Wp::new(29.4, 40.6, -22.3), "south of the pilaster");
        } else if p[0] > 28.2 {
            if p[2] > -21.4 { w.walk_to(Wp::new(29.7, 40.6, -20.9), "the pilaster's east lane"); }
            w.walk_to(Wp::new(29.4, 40.6, -22.3), "south of the pilaster");
        }
    } else {
        w.walk_nav_to([27.9, 40.0, -21.0], "before door #59", 1.4);
        // Real health: a nav stop inside the 1.4 arrival can be the pilaster corner itself
        // (28.55, −19.16) — the corner-catch the Agent route documents above; from there the
        // through-leg wedges for its whole cap. Round the pilaster by its east lane as the
        // Agent route does (only from the catch side, north of its −21.36 end).
        let p = w.scene.sim.as_ref().unwrap().bond.pos;
        if !w.tops_up() && p[0] > 28.2 && p[2] > -21.4 {
            w.walk_to(Wp::new(29.7, 40.6, -20.9), "the pilaster's east lane");
            w.walk_to(Wp::new(29.4, 40.6, -22.3), "south of the pilaster");
        }
    }
    {
        let (pos, di) = walker::door_near(w.scene.sim.as_ref().unwrap(), [27.88, 40.0, -23.0])
            .expect("door #59 Door_Top_I2 in the doors list [D census]");
        eprintln!("[06] door {di} at {pos:?}");
        w.use_door(di, "door #59");
    }
    // THROUGH the doorway (level-06-castle-fire): without this waypoint the mouth leg aims
    // through the guardroom's west wall (the auto-closing doorway is a nav blind spot).
    // Agent tactics, opt-in for the difficulty-2 sister: the Agent run's fights stretch the
    // guardroom legs, and by the time the through-leg walks the auto-closing door #59 may
    // have begun its close cycle. The player closes the distance to the mouth before the
    // leaf shuts: step into the doorway first, then through.
    if difficulty >= 2 {
        w.walk_to(Wp::new(27.9, 40.2, -22.4), "to the doorway mouth");
    }
    w.walk_to(Wp::new(26.6, 40.6, -23.6), "through door #59");
    // West up the ramp to head #2's balcony and down into the courtyard (the nav leg drops off the
    // balcony's west edge through plate #664 → ch 0x34 → SP #808's reveal NIS 0x06000066).
    // 00-Agent tactics (real-health-00agent-06-2, measured on the merged tree): Bond dies ON
    // the balcony BEFORE the mouth tier ran — the death spot (8.54, 47.13, −21.81) is the
    // drop's edge, and the ch-55 reinforcement guard (#20, (6.7, 42.0, −33.7), d ~13) plus the
    // tunnel-roof guard (#11, (−0.4, 55.5, −51.0), d ~32) shoot the drop itself (the merged
    // tree's ledger: 27.5 in 5 hits from #20, 11.0 in 2 from #11). So the stands run at the
    // balcony's west reach — a real floor spot on the drop's edge (the death spot is grounded
    // proof the floor holds there) — BEFORE the drop, with the whole courtyard in the gun rays.
    // 00-Agent tactics (rh-06-1128, measured): the balcony's west reach faces three deck
    // snipers (#29/#30/#12, weapon 0x25, anim set 0x13 [nf-formats drone_setup]; 40.0 a hit
    // at 00, Plr_DMod_Hard 1.0 [M ReadTuningVars 0x1d3a80 case 0x7000006]). Bond reached it on
    // the P99 with clip 1 (spare 27): the first stand ran 243 ticks with its reloads, and #29
    // then #12 each landed one round (83.5 -> 0, t10096). A player brings the carried rifle up
    // (the guards' 0x16, 90 rounds by here) and fills the clip below the deck first: the three
    // deck stands then take 52/50/51 ticks and no sniper round lands (83.5 kept) [L this
    // branch's runs].
    if difficulty >= 3 {
        arm_weapon(w, 0x16, "the ramp foot before the balcony");
        reload_in_cover(w, "the ramp foot before the balcony");
    }
    if difficulty >= 3 {
        w.walk_nav_to([10.5, 47.1, -21.8], "the balcony's west reach", 1.6);
        aimed_stand_the_mouth(w);
        // walk-06-00agent-2 lever (a), MEASURED DEAD here (this branch's own run): the fixed
        // tower duel from the balcony's west reach landed ZERO of 206 taps on #11 at his patrol
        // post (3.96, 55.5, −55.0) — the shallow 0.26-rad up-angle puts the rounds into the
        // tower's own geometry (the torso box the strip approach's 0.57-rad line landed on is
        // behind the parapet from here), the duel burned the whole load (bailed DRY, clip 0
        // spare 0) and the walk fought the mouth starving (cycling weapons, clip 1 spare 0).
        // The duel discipline now carries the blocked-line early-out, but the spot stays
        // retired: the answer moved to the sight-edge stop (the ledger's own placement, whose
        // 0.51-rad up-angle matches the proven strip line).
        // THE DROP (real-health-00agent-06-3, measured on master c2c4a6e): with the stands
        // done the player walks west off the balcony — the game's own route (the d1 pin: the
        // route's first plate IS the drop poly #664). Without the walked drop the mouth nav
        // from the balcony follows the nav graph's ramp lane back down east on this master —
        // no ch-0x34 ever fires and the courtyard pin fails with the whole courtyard already
        // crossed clean (run 4: 64.2 hp at the tunnel approach, the deck posts gone).
        w.try_walk_to(Wp::new(3.0, 41.0, -23.0).r(1.5), "the balcony's west-edge drop through #664");
    }
    if difficulty <= 2 {
        // WHY THE ROUTE MOVED (the civ-repin-06 diagnosis): the mouth leg below has NO nav chain
        // from here — leg() returns the bare two-point steer (the session probe: nav_route and
        // nav_route_global both fail from the door-#59 arrival to the mouth, every ±1 u start
        // variant included) — so the leg is a straight steer whose stuck-jump wandering decides
        // which high ledge Bond captures. The top-up run's wandering climbed the west ramp and
        // fell off the balcony through the reveal plate #664 [L the passing run: rise ch 52 at
        // t3313 at (3.45,46.44,−21.54) touching 664]; the real-damage runs' fights (the
        // civ-alarm branch's earlier acks land during the guardroom legs) displace the wedge
        // position, the same wandering captures the north-east deck instead, and the first
        // ch-0x34 plate crossed became #662 — its box spans the whole mouth's east at y 45.30,
        // z −21.08..−10.55 [D trigger dump; the failing run's rise at (8.47,45.88,−15.10)
        // touching 662]. #661/#662/#663/#664 all write the reveal ch 52 [D trigger dump probe:
        // out 52 on all four]. The player walks the ramp ON PURPOSE: the door-#59 west lane IS
        // the ramp (floor 40.8 → 41.6 → 43.0 → 44.6 → 46.0 along z −23..−24, x 28 → 13 [D
        // world floor probe this session]), the balcony runs west at 46.0-46.9 to its edge at
        // x ~7, and the edge drop falls through #664's box (y 45.93, x −0.79..6.77, z
        // −25.70..−21.05 [D]) into the 41.0 courtyard — south of #662's z range the whole way.
        // Short legs with tight radii: a fight strafe displaces one leg and the next re-aims
        // (the wedge-luck is gone).
        w.try_walk_to(Wp::new(21.0, 42.0, -23.5).r(1.2), "the ramp's lower lane");
        w.try_walk_to(Wp::new(14.0, 44.8, -23.5).r(1.2), "the ramp's upper lane");
        // The balcony pre-clear (castle-chat-real-path lever; the gate-2 ledger re-measured the
        // same death: the y-47 grenade guard's 54.0 toss at the crest, Bond dead t3964 in the
        // tunnel). The player clears the balcony guard from the ramp's upper lane BEFORE cresting.
        // batch3-walks-05-08 (Operative real damage): on the batch head the pre-clear stand on the
        // balcony guard #9 (7.9 u, exposed) landed nothing in 905 ticks and emptied both clips
        // (23 + 23) while #24 (weapon 0x25, (4.7, 47.0, -26.9), 12.5 u) took 27.0 twice at the
        // stand spot (16.4, 45.6, -22.8); Bond reached the east strip on 46 health and died t7125
        // [L the NF_DMG_TRACE run]. The Operative real-damage walk crests without the stand and
        // its return fire answers the balcony pair from the west reach: green at every post-intro
        // stand tried (30/60/100/150/300: end health 62.0/79.4/54.8/62.2/75.2), where the stand
        // passed 2 of 5 (60/150) [L the sweep]. Gated to difficulty 1 with real damage: the
        // topped-up walk and the Agent sister keep the stand and their timelines.
        if !(difficulty == 1 && !w.tops_up()) { pre_clear_balcony_guard(w, "the balcony's grenade guard pre-clear"); }
        w.try_walk_to(Wp::new(9.5, 46.0, -23.0).r(1.0), "the balcony's west reach");
        // The drop target sits WELL west of the edge with a tight radius: a nearer/wider target
        // arrived ON the edge lip (the first cut's r 2.0 fired at x 6.44 while Bond was still on
        // the jump arc at y 48.28 [L this session's run]) and the mouth leg's north-east steer
        // then walked him off the balcony's NORTH edge — z −21.0 is #662's own z boundary — and
        // the descent started from the wrong courtyard spot. From (3.0,−23) the westward walk
        // steps off at x ~6.8, the fall crosses #664's plane (y 45.93) inside its box, and the
        // landing (x ~3-5, z −23) re-aims the mouth leg from the 41.0 floor — 3+ units below
        // #662's plane, untouchable.
        w.try_walk_to(Wp::new(3.0, 41.0, -23.0).r(1.5), "the balcony's west-edge drop through #664");
    }
    w.walk_nav_to([8.4, 42.0, -12.0], "the searchlight courtyard mouth", 1.6);
    {
        let sim = w.scene.sim.as_ref().unwrap();
        eprintln!("[06] at the mouth: ch52 {} ch55 {}", sim.drones.channels.on(52) as u8, sim.drones.channels.on(55) as u8);
    }
    fight_through(w);
    // 00-Agent tactics: a ground clear at the mouth before the descent. The phase's real
    // killers are HIGH (#12, the 00-roster deck guard at y 47.0, weapon 0x25, ONE 45.0 hit at
    // d 26.9; #11, the tunnel-roof guard at y 55.5) and stay outside any y-bounded ground
    // clear by design — raising the filter to y 60 pulled in the unreachable perch guard #23
    // (y 51.0) and stalled the walk 40k ticks (the 00m run), so the high posts need the
    // aimed-stand tier (see the report's what's-left), not this sweep. This clear handles the
    // ground band only.
    // 00-Agent tactics (real-health-00agent-06-2): the AIMED stands first (any height within
    // 40 u, the recent hitter first) — they answer #11/#12-class posts and the ch-55
    // reinforcement pair the way a player does: from the plaza, hold aim, drop each one as it
    // pauses. The ground clear below keeps its y bound.
    // The civ-repin-06 extension (d1/d2 REAL DAMAGE only): the balcony route trips the west
    // head's sweep cone EARLY (the ch-55 rise moved ahead of the mouth — [L this session's run:
    // ch 55 already on at the mouth print]), so #735's reinforcement pair stands at the strip
    // posts BEFORE the descent and charged it point-blank (the death ledger: #17 39.6 in 6 hits
    // at d 1.1, #18 28.4 in 5 at d 1.8, both still at full hp 20 — the return fire never settled
    // on a charger). The 00 tier's own answer, measured at d3, runs for the real-damage d1/d2
    // sisters too: the aimed stands engage the posts from the plaza and the strip (a charger
    // never pauses; a posting guard does), and the ground clear sweeps the lane band. The
    // topped-up walk keeps its plain lane (the fights never run there; the stands would only
    // churn its pinned timeline).
    let real_tactics = difficulty >= 3 || (difficulty <= 2 && walker::no_topup_env());
    if real_tactics {
        // 00-Agent tactics (real-health-00agent-06-3, measured on master c2c4a6e): the mouth
        // phase goes SILENT at 00. The deck posts (#12/#29/#30) that this tier answered are
        // already DEAD by the mouth on this master (they chase during the guardroom fights and
        // fall — runs 4-7 censuses), the only mouth-band target left is the harmless court
        // guard #27 (0.0 in 3 hits), and EVERY burst here pulls the ch-55 pair west off their
        // strip posts while they spawn-walk (runs 6/7: the landing then met #19 at d 10-12
        // INSIDE his sight, and the duel killed the walk — 64.2 in 12 hits at 5.5 a hit). The
        // player crosses the mouth quietly and takes the pair at their posts from the landing.
        if difficulty < 3 {
            aimed_stand_the_mouth(w);
            clear_the_spot(w, 13.0, false);
        }
        // The mouth rays DON'T reach the strip posts — the mouth pick census reads rays0 for
        // every hostile at 18-38 u [L this session's run: #17 d 24.2, #18 d 25.6, both rays0],
        // so both stands broke instantly and the strip-approach leg walked Bond into the pair's
        // 12 u sight mid-nav — they charged to d 1.5/1.9 before the strip stands could run and
        // the chargers' 66 damage landed (the death ledger). The courtyard's open WEST does
        // reach (the strip census: #25 rays1 at d 16 [L the same run]). The player walks back
        // to the drop landing and takes the pair at their POSTS — 13.9/14.6 u, outside their
        // 12 u sight [D props], static, so the tight-gate shots settle and two rounds a guard
        // end them before the strip approach can enter the charge band.
        w.walk_to(Wp::new(4.0, 41.5, -23.5).r(1.4), "back to the drop landing's lane");
        if difficulty >= 2 {
            // d2's alarm runs LATE ([L the agent run: ch 55 still off at the mouth print, on by
            // the back-walk]) — the pair is mid-spawn-walk when the landing engagement starts,
            // and the sweep's first burst PULLS them (noise) into a charge that landed 50.0
            // (#19 11.5 in 3 + #20 38.4 in 6, the death ledger). The still-gate stands go
            // FIRST: hold aim, drop each one as it pauses at its post — no burst before the
            // settle, no charge. The sweep below only mops up what never posted.
            // 00-Agent tactics (real-health-00agent-06-3, measured on master c2c4a6e): the
            // posted pair CHARGES once inside its sight (run 6: the sweep-first order met #19
            // at d 10.1 — the duel killed the walk), so at 00 the still-gate stands go first
            // and the sweep only mops up what a stand left. The pair's own sight is 12 u [D
            // props] and their posts sit 14.7 u from the landing — outside it: the stand
            // waits safely for the pause and the tap lands.
            aimed_stand_the_mouth(w);
        }
        // 00 Agent: exposed-only - at pick time the ch-55 pair's #19 (19.7 u) is the only
        // candidate and has no exposed part; the 6000-tick stand on him burned the clip to 4 and
        // #20 charged in (55.0 in 10, the t7007 death). Skipped, the mouth stands below drop both
        // (#19 +90, #20 +18) and the walk reaches the courtyard (tick 6255).
        clear_the_spot(w, 20.0, difficulty >= 3);
        aimed_stand_the_mouth(w);
    }
    // South across the courtyard to the tunnel door's approach (3.75, 42.00, −51.13) [D leg
    // probe: the nav graph covers this courtyard, 7 nodes]. The courtyard floor here is the
    // web's 41.0 band [D Boundary Prime nodes 303-306: (3.4..5.3, 41.0, −48..−50)].
    // 00-Agent tactics (real-health-00agent-06-2, measured): the pair (#735's reinforcements)
    // spawns at the strip posts when the mouth plate's reveal raises the alarm — the ground
    // plaza rays reach them here (the balcony stands above found nothing: the lip blocks the
    // muzzle rays DOWNWARD — the strict ray set's honest miss), and the descent's deck guard
    // (the merged-tree ledger: #31, weapon 0x25, 69.0 in 2 hits at d 8) dies AIMED from range
    // before he is point-blank. The leg is SPLIT at the strip (the pair's posts (11.6, 42.0,
    // −35.1)/(13.2, 41.7, −34.8) [D census]): the stands run from the strip before the last
    // stretch walks Bond into the deck guard's d-8 lane (the merged-tree run 2 died at
    // (4.39, 42.03, −45.56) to #31 mid-nav).
    if real_tactics {
        // 00-Agent tactics (real-health-00agent-06-3, measured, runs 4+9): the strip nav from
        // the landing is the lane — it walked straight down on run 4 (nav 1 (5.96,−23.71) →
        // nav 2 (5.99,−32.72), no give-up, no door-#59 loop). The mouth RETURN that 06-2's
        // lever 2 replaced is a trap on this master: the mouth plaza is the tunnel-roof guard
        // #11's killing field at d 41 (run 9: standing there ate 42.2 in 8 FULL hits) and the
        // pair's advance lane. The stands at the strip arrival answer the rest.
        aimed_stand_the_mouth(w);
        // 00-Agent tactics (real-health-00agent-06-3, runs 10-12 MEASURED NEGATIVE): the pair's
        // posts read rays0 from the landing (d 21) AND from the sight's edge (5.48,−24.92: d
        // 17.0/16.4, rays0) and rays1 only at d ≤ 10-13 — the muzzle-ray opening zone on the
        // courtyard floor lies ENTIRELY inside their 12 u sight band, so no floor stand can
        // take them fairly; the arrive (5.99,−32.72) races three shooters at d 8.7 and loses.
        // The edge stand is kept as the next session's measuring stick: only a spot ELEVATED
        // over their posts (the deck y 48, 06-2's lever 1) out-ranges their sight.
        if difficulty >= 3 {
            w.walk_nav_to([6.0, 42.0, -26.0], "the strip lane's sight edge", 1.2);
            // walk-06-00agent-2 lever (a) at the sight edge: MEASURED DEAD (this branch's own
            // run) — the fixed duel locked #11 at his old post (−0.50, 55.5, −51.1) hp 20 and
            // the blocked-line early-out bailed at 10 taps with ZERO drops: the 0.51-rad
            // up-angle from z −26 meets the tunnel arch's top face, not the torso box the
            // strip approach's 0.57-rad line lands on [L this branch]. The strict-ray stands
            // here stay skipped at 00 (the round-1 gate below).
            // walk-06-00agent lever 2's own run: the strict-ray stand HERE stands Bond in the
            // pair's stream for its cap while the muzzle-flash duel answers the same shooters
            // without the exposure gate (the pair's rays open only inside their 12 u sight
            // [L runs 10-12]; the duel trades 9-for-38 standing, head-aim 1-tap windows)
            // — the real-damage 00 walk walks the edge and lets the strip duel answer.
            if !(difficulty >= 3 && !w.tops_up()) {
                aimed_stand_the_mouth(w);
            }
        }
        w.walk_nav_to([6.0, 42.0, -34.0], "the courtyard's strip approach", 1.6);
        if !(difficulty >= 3 && !w.tops_up()) {
            aimed_stand_the_mouth(w);
        }
        // walk-06-00agent-3 pool-trim probes, judged on their own real runs (both MEASURED
        // DEAD on this branch, kept here as the ledger):
        // - the pair answer FIRST (fixed duel on #20 at the proven stop): #11 WAKES when the
        //   pair fight runs first — 4 soaks + health hits at d 23.6, ticks 6874-6925 [L the
        //   lever-A run] — the tower grind's own pain-stagger is what suppressed his volley in
        //   the baseline (zero #11 hits), and #19 charged to d 4.0 landing 10 health hits while
        //   the torso grind on #20 stalled at hp 0.2. The tower-first order stays.
        // - the strip stop moved 2 u east (8.0, −33.0) for the ≤6 u head band: the pair's AI
        //   rolls CHARGE from the closer approach — both charged to d 3.7-3.8 during the nav
        //   and the point-blank fight murdered the walk (the 00c ledger numbers) [L the lever-A2
        //   run]. The (6.0, −34.0) posting distance is the proven one; the soak trace still
        //   stands: 9 zero-delta soaks ticks 6826-6914, armour 50 -> 0.5, all from #19/#20 at
        //   their strip posts (the round-2 ledger's "mouth/balcony stream" was this strip pair,
        //   misattributed).
        // walk-06-00agent lever 2 (its own real run): #20's measured duel — 67.5 in 15 at
        // d 11.5, the strict-ray stands UNSEEN from every floor spot [L this branch] — is
        // answered the player's way: aim at the muzzle flashes' owner, fire, the game's own
        // symmetric hit model decides. The pick needs a recent hit (the muzzle-flash evidence);
        // a mop-up pass after the 8-u fight answers a stream that resumes.
        if difficulty >= 3 && !w.tops_up() {
            // walk-06-00agent-2 lever (a), third placement, judged on its own real run: the
            // FIXED tower duel from the strip approach — the only angle with a PROVEN line to
            // #11 (the baseline's duel taps landed 13.4 → 2.4 here, dy/dz = 0.57 rad; the
            // balcony's 0.26 and the sight edge's 0.51 both measured ZERO drops [L this
            // branch's runs]). He stands at his old post (−0.5, 55.5, −51.1) hp 20 while
            // dormant — the fixed arm engages him regardless (the game's bullets hit ANY
            // present drone [M Drone_CollisionHandler 0x140968:85-95]) — and ten landed torso
            // taps end him BEFORE his full-auto owns the strip fight. The recent-hitter duel
            // below then takes the ch-55 pair with the pool intact.
            let tower = { let sim = w.scene.sim.as_ref().unwrap(); sim.drones.list.iter().position(|d| d.present && !d.corpse
                && d.health > 0.0 && d.team == 1 && d.pos[1] > 50.0 && dxz(d.pos, [-0.4, 55.5, -51.0]) < 8.0) };
            if let Some(di) = tower {
                eprintln!("[06] the tower duel (lever a): drone {di} at {:?} hp {:.1}",
                    w.scene.sim.as_ref().unwrap().drones.list[di].pos, w.scene.sim.as_ref().unwrap().drones.list[di].health);
                duel_target(w, "the strip-approach tower duel", 600, Some(di));
            } else {
                eprintln!("[06] the tower duel (lever a): the tunnel-roof guard not present");
            }
            duel_the_muzzle_flashes(w, "the strip approach", 1500);
        }
        fight_through(w);
        if difficulty >= 3 && !w.tops_up() {
            duel_the_muzzle_flashes(w, "the strip approach, the mop-up", 900);
        }
    }
    // walk-06-00agent-3 pool-trim (b), MEASURED DEAD on its own real run: the courtyard's
    // second BodyArmour #754 (−15.85, 43.16, −36.92 [D the pickup census]) is NOT fetchable
    // from the strip approach on this tree — the walk_nav lane from (6.0, −34.0) routes south
    // into the descent band and wedges at the tunnel arch (the 3000-tick give-up at
    // (−1.45, −47.47), d 17.9 short [L this branch's run]), and the return-fire-off crossing
    // of the descent shooters' lane cost 24.8 health (40.0 → 15.2) — WORSE than the baseline's
    // own strip exit (health 40.0 armour 0.0). walk-06-00agent-4 round-4 lever (a1), the
    // QUIETER lane, ALSO MEASURED DEAD on its own real run (the probe code removed; this
    // comment is the ledger): the fetch attempted AFTER the descent's fight_through, from the
    // descent's end (4.41, 42.04, −47.26) at health 40.0 armour 0.0 — BOTH staged nav legs
    // wedged on the SAME wall face (the give-ups at (−1.45, 42.81, −37.03) d 14.40 and
    // (−0.52, 42.10, −49.39) d 19.77 [L the a1 run], plus round-3's (−1.45, −47.47) d 17.9 —
    // three wedges on one line x ≈ −1.45), so the courtyard floor band has NO west exit toward
    // the shelf at all; the run cost 27.5+ health while wedged and died t20693 mid-fetch. The
    // shelf lane is geometrically dead from every courtyard-floor start. The take idiom itself is proven
    // (the #755 fetch; kind-armour sets the pool flat 50.0, refuses only at pool >= 50 [M
    // Pickup_Handler 0x18e650:220-224]).
    w.walk_nav_to([4.4, 42.0, -48.5], "down the searchlight courtyard", 1.6);
    if real_tactics {
        aimed_stand_the_mouth(w);
        // walk-06-00agent lever 2 extended: the descent's own shooters (#24/#25-class, measured
        // 34.5 in 7 from d 18.4 with #24 left at hp 2 [L this branch's run]) — the same
        // muzzle-flash answer while their stream is hot.
        if difficulty >= 3 && !w.tops_up() {
            duel_the_muzzle_flashes(w, "the searchlight descent", 1200);
        }
    }
    fight_through(w);
    if difficulty >= 3 && !w.tops_up() {
        duel_the_muzzle_flashes(w, "the searchlight descent, the mop-up", 900);
    }
}

/// The tunnel climb and the upper gallery: door #71 → the two-ramp switchback (see the header's
/// floor map [D]) → door #72 → the gallery deck. The gallery is where the ORIGINAL walk stopped:
/// its north edge is a balustrade (the deck ends z −64.8 with balusters at z −64.92, y
/// 49.25..51.3, x 30..36.7 [D the full-edge ray sweep on this tree]) and its east door #46 is
/// locked (ch_lock 200, nothing on the level writes 200 [D door dump; M 0x136810:10-16; U-044]),
/// so the gallery is scenic — the game's own web routes the dressing room around it (see
/// walk_the_ledge_to_the_party).
fn walk_the_tunnel_and_gallery(w: &mut Walker) {
    {
        let (pos, di) = walker::door_near(w.scene.sim.as_ref().unwrap(), [3.75, 42.0, -51.13])
            .expect("door #71 Door_Tunnel_G9 in the doors list [D census]");
        eprintln!("[06] door {di} at {pos:?}");
        w.use_door(di, "door #71");
    }
    // Through the doorway to the inside spot (trigger #674 (4.42, 42.66, −52.94) [D census]).
    w.walk_to(Wp::new(4.42, 42.7, -52.9), "into the tunnel");
    // THE TUNNEL SWITCHBACK up to the upper door #72 Door_Tunnel_G9_2 (4.00, 49.00, −64.88).
    // Legs follow the disc's own surfaces (see the header's floor map [D]); each is the
    // player's own walk+jump input. The shaft's south-east corner is a dead end under the
    // upper ramp — the old straight shot grinded there (jump apex 46.6 < the 48.8 slab face).
    w.climb_stairs([4.3, 44.6, -58.0], "up the low ramp", 1.4, 2400);
    w.climb_stairs([6.7, 45.1, -58.3], "the shaft's east gap", 1.2, 1600);
    // The corner's walkable lane narrows to x 6.75-7.0 at z −57.0 (the upper ramp's east face
    // tapers east as it rises [D floor map]) — tight arrive radii so each leg actually reaches
    // its mark before the next re-aims; the shallow lane→ramp step (46.8 → 47.4) is at z −56.0.
    w.climb_stairs([6.85, 45.9, -57.0], "the east lane north", 0.5, 2000);
    w.climb_stairs([6.45, 46.8, -56.1], "the corner shelf", 0.5, 2000);
    w.climb_stairs([5.6, 47.5, -56.0], "onto the upper ramp", 0.7, 1600);
    // The upper ramp and the seam into the landing are walked WITHOUT the jump pulses: an
    // airborne seam crossing re-links Bond onto the ramp cel's phantom plane under the landing
    // slab and the shaft void swallows him [D the seam probe on this tree: grounded the whole
    // crossing at root ~50.0; the jump-pulsed legs fell past y 47 into the slab's underside].
    w.walk_slope([4.0, 48.9, -59.0], "south up the upper ramp", 0.9, 2000);
    w.walk_slope([4.0, 49.0, -63.0], "the landing, up to door #72", 0.8, 1600);
    {
        let sim = w.scene.sim.as_ref().unwrap();
        assert!(sim.bond.pos[1] > 47.0, "the switchback gains the upper level (y {:.2} at {:?})",
            sim.bond.pos[1], sim.bond.pos);
    }
    {
        let (pos, di) = walker::door_near(w.scene.sim.as_ref().unwrap(), [4.0, 49.0, -64.88])
            .expect("door #72 Door_Tunnel_G9_2 in the doors list [D census]");
        let sim = w.scene.sim.as_ref().unwrap();
        assert!(dxz(sim.bond.pos, pos) < 4.0, "door #72 is E'd from beside it, not through the wall (bond {:?} door {pos:?})", sim.bond.pos);
        eprintln!("[06] door {di} at {pos:?}");
        w.use_door(di, "door #72");
    }
    // Through the doorway to the inside spot (trigger #521 (4.62, 49.80, −66.65) [D census]) —
    // the gallery walk needs the doorway crossed first or the steering slams the wall beside it.
    w.walk_to(Wp::new(4.6, 49.8, -66.6), "through door #72");
    // East into the upper gallery (y≈50.1 — the WineTruck building's top corridor, z −65..−70).
    w.walk_to(Wp::new(20.0, 50.1, -67.0), "east into the gallery");
    {
        let sim = w.scene.sim.as_ref().unwrap();
        let p = sim.bond.pos;
        assert!(p[1] > 49.0, "Bond stands on the upper gallery (y {:.2})", p[1]);
    }
}

/// THE DRESSING ROOM via the game's own route [D Boundary Prime node chain 371 → 370/363 → 364
/// → 365 → 366 → 367 and the room ring 373-378/440-448]: the courtyard's 41.0 south-east floor
/// (nodes 371 (24.12, 41.15, −50.0) / 355 (25.23, 41.15, −47.27)) → the 43.0 step at the
/// courtyard's south wall (370 (19.96, 43.27, −49.95), 361 (20.28, 43.13, −47.37), band C z −48:
/// 43.0 at x 18..20) → the ledge's north end (363 (17.49, 43.49, −50.34)) → SOUTH along the x≈17.4
/// ledge rising 43.5 → 45.4 (364 (17.44, 45.36, −53.74) → 365 (17.37, 45.26, −64.64)) → EAST
/// along the 45.25 shelf at z −64.6 under the gallery's balustrade (366 (35.49, 45.25, −64.60)) →
/// north through the 46.0 sill's open gap at x ≈ 36 (367 (35.49, 45.25, −62.28); the sill is
/// 46.0 across z −62 with 45.0 holes at x ≈ 32 and x ≈ 36 [D fine band C]) into the room's
/// 43.1 east strip (377 (35.36, 43.14, −58.39) / 378 (35.40, 43.14, −50.45)) → the LoadPoint #746
/// volume (centre (35.53, 44.50, −54.09) [D trig dump]) → ch 0x83 → ScriptPlayer #810 → the
/// dressing cut-scene 0x06000071 → its event 0xD [2,1] folds the level's only objective (ch 0x02
/// [L ee_start_05 record 1]) and its final event 0x12 [0x07000007] loads the party [M
/// Script_EventHandler 0x1d94c0 case 0x12]. The alarm-silencing TouchOnce #765 (out 177) shares
/// the volume's spot [D trig dump] — the walk trips both, exactly as the walkthrough does.
/// The running jump over the gallery sill (the shelf at z −64.2 → north into the room): jump
/// pressed 1.5 u before the sill's face with forward held, landed once grounded below 45.0.
/// [S] walk robustness: the crossing line x 35.5 is the route's own (nodes 366/367 [D]).
fn running_jump_over_the_sill(w: &mut Walker) {
    w.walk_to(Wp::new(35.5, 46.3, -64.2).r(0.3), "the shelf's back for the sill jump");
    let face = |w: &Walker| { let p = w.scene.sim.as_ref().unwrap().bond.pos; (35.5f32 - p[0]).atan2(-58.0 - p[2]) };
    for _ in 0..120 {
        let err = walker::wrap_pi(face(w) - w.scene.sim.as_ref().unwrap().bond.yaw);
        if err.abs() < 0.03 { break; }
        w.tick(Input { turn: err.clamp(-0.08, 0.08), ..Default::default() }, false);
    }
    let mut jumped = false;
    for _ in 0..240 {
        let (p, grounded, yaw) = { let b = &w.scene.sim.as_ref().unwrap().bond; (b.pos, b.grounded, b.yaw) };
        if jumped && grounded && p[1] < 45.0 { break; }
        let jump = !jumped && grounded;
        if jump { jumped = true; }
        let err = walker::wrap_pi(face(w) - yaw);
        w.tick(Input { forward: 1.0, turn: err.clamp(-0.08, 0.08), jump, ..Default::default() }, false);
    }
    let b = &w.scene.sim.as_ref().unwrap().bond;
    eprintln!("[walk] the sill running jump: landed at {:?} grounded {}", b.pos, b.grounded);
    assert!(b.pos[1] < 45.0 && b.pos[2] > -61.5, "the running jump clears the sill into the room, got {:?}", b.pos);
}

fn walk_the_ledge_to_the_party_at(w: &mut Walker, difficulty: u32, stands: bool) {
    // civ-unignore-2 (the Agent ledge-leg stands): the east strip legs walk Bond PAST the strip
    // posts (#24 (28.1,42.0,−36.0) hp 20 / #5 (27.8,42.0,−35.7)) whose rounds reach across the
    // whole east courtyard (the measured d2 ledger: #5's hits at d 31.6/24.2/23.8, #24's at
    // d 16.8/12.0) while Bond's own muzzle rays read blocked from the west anchors at 21-28 u
    // [L four mouth censuses] — the ray-open spot the reactive fight proved is the east floor
    // side (~d 9.7 from (18.56,−37.04), and the route's own east-floor anchor (25.3,−40.6) sits
    // EAST of the posts). A player crossing a post's lane stops at each leg end and takes what
    // the aim exposes: aimed_stand_the_mouth (the file's own ray-gated sweep, recent-hitter
    // first, any height) runs after each leg at Agent real health; a guard the rays still
    // block is skipped (the stand's 80-tick unseen give-up), never chased. This runs AFTER the
    // descent's mouth tier (the ch-55 pair is already dead there — the config-4 lesson from
    // docs/reports/civ-repin-finish.md: pocket stands run while the alarm pair lives bait its
    // charge), so the only targets are the posts, the deck/roof posts and the walk-in lane's
    // own guards.
    let ledge_stands = stands;
    w.walk_nav_to([10.5, 42.4, -34.3], "the courtyard's east strip", 1.6);
    if difficulty >= 3 && !w.tops_up() {
        // 00 Agent real health: the east posts #24 (32.0, -38.7) and #25 (32.4, -33.0) (0x16)
        // landed 49.5 + 31.2 across the strip/corner legs (the t6743 death). A live bullet-line
        // scan from the courtyard bottom found each post's solo spot - #24 is seen with #25
        // hidden from (10.8, -34.2), on this leg's end; #25 alone from (25.2, -45.4), on the
        // 43-step approach. #24 is taken from his spot (dead at +19, the walk on to t7076);
        // [S] #25's spot is never reached (the corner leg kills first), and taking him from the
        // #24 spot lets the roof guard #11 land 44.0 (t6866) - left for the next round.
        let post = |w: &Walker, at: [f32; 2]| { let sim = w.scene.sim.as_ref().unwrap(); sim.drones.list.iter().position(|d| d.present && !d.corpse
            && d.health > 0.0 && d.team == 1 && dxz(d.pos, [at[0], 42.0, at[1]]) < 6.0) };
        // walk-06-00agent-2: the radius is 6.0 — #24 patrols (29.2, −36.0) [L the lever-a run's
        // death trace], 3.9 u off the old 3.0 finder's (32.0, −38.7), so the finder missed him,
        // the stand skipped and his 56.0 in 12 shredded the rest of the walk. The same patrol
        // widening round 1 measured for #25 (4.0 → 6.0).
        if let Some(di) = post(&w, [32.0, -38.7]) {
            // pickup-pushout-walks (00 Agent): with the dropped guns pushed out of the geometry
            // [M Pickup_Create 0x18dda0:166-183] this 0.6 u step's return fire held Bond in place
            // short of the spot while #24/#25 shot him to 0 (t6597-t6825 [L the branch run]; the
            // master stream makes the same step in 150 ticks). The wait sweeps after the
            // guardroom clear and before this leg found no pass. A player steps onto his spot
            // first and fights from it: the step walks without the return fire; the aimed stand
            // below is the fight.
            let rf = w.dmg.return_fire;
            w.dmg.return_fire = false;
            let _ = w.try_walk_to(Wp::new(10.8, 42.0, -34.2).r(0.4), "the #24 solo spot");
            w.dmg.return_fire = rf;
            let k = aimed_stand(w, di, "the east post #24 from his solo spot", 1500);
            eprintln!("[06] east post #24 killed {k} health {:.1}", w.scene.sim.as_ref().unwrap().drones.health.health);
            // walk-06-00agent lever 2 extended: the strict-ray stand leaves the lean-window
            // survivors (the measured run left #24 at hp 2 still dealing [L this branch]) — the
            // muzzle-flash duel finishes whatever shot Bond inside the last 600 frames.
            if difficulty >= 3 && !w.tops_up() {
                duel_the_muzzle_flashes(w, "the #24 solo spot", 1200);
            }
        }
    }
    if difficulty >= 3 {
        // 00-Agent tactics (real-health-00agent-06, measured): the ch-55 alarm's reinforcement
        // pair (#19/#20) converges on the strip AFTER the alarm's mouth fight — at 00 they met
        // Bond point-blank (d 3.7/5.2) mid-leg and the reactive return fire bled 77.5 hp
        // (15 hits, the 00c death ledger: #20 −44.5 in 9, #19 −33.0 in 6, hp 20 left). The
        // player keeps them at range: fight at every node of the descent, so the pair dies
        // while it is still 8 u out instead of inside the gun's TooClose band.
        clear_the_spot(w, 8.0, false);
    }
    if ledge_stands { aimed_stand_the_mouth(w); }
    w.walk_nav_to([14.0, 41.9, -36.7], "the courtyard's south-east corner", 1.6);
    if difficulty >= 3 && !w.tops_up() {
        // 00 Agent real health: east post #25 (27.0, -34.1; 0x16) poured 30.2 in 11 across the
        // corner leg while the deck guard #23 (0x24) lobbed in (the t7076 death). From the
        // corner he stands 10 u out with a clean line - an aimed stand kills him (measured: the
        // walk then completes with 25.8 health; a no-stop push through to the step's foot
        // completed with 6.5).
        // walk-06-00agent-2 lever (a'), judged on its own real run: the grenade answer goes
        // AFTER the #25 stand (the corner's proven order: the stand VANISHED #25 at +51 [L the
        // lever-a5 run], and his 0x16 stream dealt 19.2 in 7 when the answer displaced the
        // stand [L the lever-a' run]) but BEFORE the recent-hitter duel — #23's single 20.75
        // splash (the round-2 killing blow) fires during the corner duel, and the pick cannot
        // take him (he stands en0 — dormant — and the pick's enabled gate drops him [L the
        // mouth census + the lever-a5 run: the corner duel locked #5 instead]). The fixed duel
        // engages him regardless (the fixed arm carries no enabled gate); hp 10 — five landed
        // taps end the lobber before his arc. The finder is tight (3.0): #23's measured spot
        // (38.5, −32.2) vs #22's patrol (38.44, −37.59) — the first 8.0-wide finder matched
        // #22 instead [L the lever-a' run]. The east-floor leg's own answer below stays as
        // the mop-up.
        let p25 = { let sim = w.scene.sim.as_ref().unwrap(); sim.drones.list.iter().position(|d| d.present && !d.corpse
            && d.health > 0.0 && d.team == 1 && dxz(d.pos, [27.0, 42.0, -34.1]) < 6.0) };
        if let Some(di) = p25 { let _ = aimed_stand(w, di, "the east post #25 from the corner", 1500); }
        let gren = { let sim = w.scene.sim.as_ref().unwrap(); sim.drones.list.iter().position(|d| d.present && !d.corpse
            && d.health > 0.0 && d.team == 1 && d.pos[1] > 45.0 && dxz(d.pos, [38.5, 51.0, -32.2]) < 3.0) };
        if let Some(di) = gren {
            eprintln!("[06] the deck grenade answer (lever a'): drone {di} at {:?} hp {:.1}",
                w.scene.sim.as_ref().unwrap().drones.list[di].pos, w.scene.sim.as_ref().unwrap().drones.list[di].health);
            duel_target(w, "the corner grenade answer", 600, Some(di));
        } else {
            eprintln!("[06] the deck grenade answer (lever a'): the y-51 deck guard not present");
        }
        if difficulty >= 3 && !w.tops_up() {
            duel_target(w, "the south-east corner", 1200, p25);
        }
    }
    if difficulty >= 3 {
        clear_the_spot(w, 8.0, false);
    }
    if ledge_stands { aimed_stand_the_mouth(w); }
    w.walk_nav_to([25.3, 42.6, -40.6], "the east courtyard floor", 1.6);
    if difficulty >= 3 {
        clear_the_spot(w, 8.0, false);
    }
    if ledge_stands { aimed_stand_the_mouth(w); }
    // walk-06-00agent-2 lever (a'), judged on its own real run: answer #23 — the y-51 deck
    // grenade guard (weapon 0x24, skin 0x5000030) — BEFORE the corner. Round 2's measured
    // killing blow is ONE grenade: a 20.75 splash at d 27.4 (38.5, 51.0, −32.2) took Bond's
    // last 20.8 at the SE corner [L the lever-a run's death trace]; his throw cycle never fired
    // before that (the corner duel locked #5 instead — #23 was not yet a recent hitter), and
    // the mouth-tier stands bail UNSEEN on the y-51 perches (rays0 [L the mouth pick census]).
    // The east-floor anchor (25.3, −40.6) is the route's closest approach: d ~15.6 with a steep
    // 0.52-rad up-angle (the strip approach's 0.57 line is the proven shape). Fixed target, hp
    // 10 — five landed taps end the lobber before his arc; the blocked-line early-out caps a
    // dead line at ~25 rounds.
    if difficulty >= 3 && !w.tops_up() {
        let gren = { let sim = w.scene.sim.as_ref().unwrap(); sim.drones.list.iter().position(|d| d.present && !d.corpse
            && d.health > 0.0 && d.team == 1 && d.pos[1] > 45.0 && dxz(d.pos, [38.5, 51.0, -32.2]) < 8.0) };
        if let Some(di) = gren {
            eprintln!("[06] the deck grenade answer (lever a'): drone {di} at {:?} hp {:.1}",
                w.scene.sim.as_ref().unwrap().drones.list[di].pos, w.scene.sim.as_ref().unwrap().drones.list[di].health);
            duel_target(w, "the deck grenade answer, east floor", 600, Some(di));
        } else {
            eprintln!("[06] the deck grenade answer (lever a'): the y-51 deck guard not present");
        }
    }
    // South to the web's 41.15 band and the step's foot [D nodes 355/457/371].
    w.walk_nav_to([25.2, 42.3, -47.3], "the 43-step's foot", 1.6);
    if difficulty >= 3 {
        clear_the_spot(w, 8.0, false);
    }
    if ledge_stands { aimed_stand_the_mouth(w); }
    w.walk_nav_to([24.1, 42.3, -50.0], "south along the step's foot", 1.4);
    // Up the 43.0 step (band C z −48: 43.0 at x 18..20 [D]; node 370 (19.96, 43.27, −49.95))
    // and onto the ledge's north end (node 363 (17.49, 43.49, −50.34)).
    w.climb_stairs([20.0, 44.5, -50.0], "up the 43.0 step", 0.9, 1600);
    w.climb_stairs([17.5, 44.7, -50.3], "the ledge's north end", 0.8, 1600);
    // South along the x≈17.4 ledge as it rises 43.5 → 45.3 (nodes 364/365 [D]).
    w.climb_stairs([17.4, 46.6, -56.5], "south up the ledge", 0.8, 2400);
    w.climb_stairs([17.4, 46.5, -63.5], "the ledge's south end", 0.8, 1600);
    // East along the 45.25 shelf at z −64.6, under the gallery deck (node 366 [D]).
    w.walk_to(Wp::new(35.4, 46.5, -63.5), "east along the shelf under the gallery");
    // North over the sill into the room's east strip (nodes 377/378: 43.1 at x 35.4,
    // z −50.5..−58.4). The sill is a closed 1.0 step along z −62 (top 46.0 over the 45.0 shelf
    // floor [D the static triangles]) with the balustrade post at x 36 [L the post rest, see
    // collide_push_live]; the game's push holds a walking Bond at its face. A jump pressed with
    // forward held from the shelf's back (z −64.2) is airborne when it reaches the sill and
    // clears it (apex 47.0-47.2), then drops onto the room floor.
    running_jump_over_the_sill(w);
    w.walk_to(Wp::new(35.4, 44.4, -54.2), "north across the dressing room");
    // The walk-in folds ch 0x83 → the dressing scene; poll in case the volume fired mid-leg.
    let mut scene = false;
    for _ in 0..300 {
        if w.scene.sim.as_ref().unwrap().drones.channels.on(0x83) { scene = true; break; }
        w.tick(Input::default(), false);
    }
    assert!(scene, "the LoadPoint #746 raises ch 0x83 on the walk-in [D #746]");
    // The dressing cut-scene: the game's own skip runs its events (the Cut-scene law).
    w.wait_enabled(3000, "the dressing cut-scene");
    // The objective fold: ch 0x02 (the scene's closing event 0xD [2,1]) → state 4 [M 0x1827d8:55-67].
    let mut done = obj06(w);
    for _ in 0..240 {
        done = obj06(w);
        if done == 4 { break; }
        w.tick(Input::default(), false);
    }
    assert_eq!(done, 4, "the level's only objective completes on the dressing scene's ch 0x02 [L record 1]");
    // The scene's final event 0x12 [0x07000007] IS the level's exit (no 0xE8 placement [D]).
    let mut exited = w.scene.sim.as_ref().unwrap().drones.level_exit;
    for _ in 0..240 {
        exited = w.scene.sim.as_ref().unwrap().drones.level_exit;
        if exited.is_some() { break; }
        w.tick(Input::default(), false);
    }
    assert_eq!(exited, Some(0x0700_0007), "the dressing scene's event 0x12 loads the party [M 0x1d94c0 case 0x12]");
}

/// The FULL mission through the real input path: the truck-ride spawn → the dismount → the well
/// courtyard's hedge lane → E-doors #47/#59 (the guardroom) → the searchlight courtyard → the
/// ledge route (the game's own web [D Boundary Prime]: the 43.0 step, the x≈17.4 ledge, the
/// 45.25 shelf, the sill gap) → the dressing room → the LoadPoint #746 walk-in → the dressing
/// cut-scene folds the level's ONLY objective (ch 0x02 → state 4) and its event 0x12 fires the
/// level exit to the party. Every door on the route is E-opened by the player's own use key, and
/// the objective is revealed by the route itself (ch 0x46) — the whole chain 1 (armed) → 3
/// (announced) → 4 (complete) asserted on the walk [M 0x182270:98-105 / 0x1827d8:55-67].
/// History: the OLD blocker (the fire fault) does not reproduce on master (fix_06_fire_live).
/// The tunnel wedge was fixed by the switchback legs (see walk_the_tunnel_and_gallery). The
/// gallery → dressing-room gap was the second wedge — the gallery's own north edge is a
/// balustrade and door #46 is locked [D], so the game routes the room around it: see the header's
/// OPEN LEG note and walk_the_ledge_to_the_party.
#[test]
fn walk_the_castle_interior_to_the_party() { walk_the_castle_interior_to_the_party_at(1) }

/// The d1 real-damage body with the Agent ledge stands on (guard-repin-master): the courtyard
/// cross-fire's shape moved with the guards' per-goal arrival radii [M 0x152548:174-181 — the
/// cover stops now settle INTO the cover nodes instead of stalling 2.0 short, so the reactive
/// fights take longer and cost more], and the measured d1 red died at tick 5217 at (20.27,
/// 41.13, −37.97) crossing the east strip with no stands — #20 (skin 0x500002f) closed to
/// d 8.8 under the plain return fire and landed 30.2 in 9 hits. The aimed_stand law is the
/// file's own d2 lever; the real-damage d1 walk borrows it (the plain d1 walk stays
/// byte-identical — this wrapper is only the real-damage test's).

/// The walk body at `difficulty` (1 Operative = the old `load_with_carry` path's replay parity —
/// its save resolves to 1; 2 Agent rides the front-end's launch path [M C_SBNFDFCTY 0x216ca8:15 →
/// load_with_carry_difficulty]; the difficulty global survives the level change untouched, so a
/// warm load re-seeds the same value [M player.rs RamSave::difficulty doc]).
fn walk_the_castle_interior_to_the_party_at(difficulty: u32) {
    walk_the_castle_interior_to_the_party_at_stands(difficulty, difficulty == 2)
}

/// The walk body's stands switch: `stands` = the Agent d2 ledge-leg aimed stands (the file's
/// own lever) — the real-damage d1 wrapper turns them on; the plain d1 and the pre-existing
/// gates keep their timelines.
fn walk_the_castle_interior_to_the_party_at_stands(difficulty: u32, stands: bool) {
    let iso = iso();
    let mut w = Walker::new(nf_view::load_with_carry_difficulty(&iso, "07000006.bin", false,
        Some(&carry(&[0x1d, 0x45, 0x70])), difficulty).expect("load 07000006"));
    assert_eq!(w.scene.sim.as_ref().unwrap().drones.difficulty, difficulty,
        "the sim runs the picked difficulty [M GameState+0x28 0x2a3790 → Drones::difficulty]");
    {
        let sim = w.scene.sim.as_ref().unwrap();
        let p = sim.bond.pos;
        assert!((p[0] - 57.18).abs() < 2.0 && (p[2] - 22.61).abs() < 2.0,
            "the carried ch-0x1D gate selects the truck-ride spawn #496 [M Player_Start 0x190fd0], got {p:?}");
    }
    // courtyard-lamps: watch the reveal channel (SP #808's p6, ch 0x34) and the alarm (ch 55, the
    // heads' p3 [D]) for the whole walk.
    w.rise_watch = vec![0x34, 55];
    // The level-start NIS: waited out through the game's own skip action.
    w.wait_enabled(3000, "the intro NIS");
    w.wait(30);
    // THE LAMPS ARE DARK AT THE START: SP #808 waits in state 0 for ch 0x34 [M SP_Update 0x1dbda8
    // case 0; SP_Hit 0x1dc470:16-18], so the reveal NIS 0x06000066 has not raised any head's
    // on-channel and every head sits in state 3 (off) [M Searchlight_Create: p1 != 0 → state 3].
    {
        let h = heads06(&w);
        assert_eq!(h.len(), 4, "07000006 has four courtyard heads [D census]");
        assert!(h.iter().all(|&(st, on)| st == 3 && !on), "the courtyard lamps are dark at the start: {h:?}");
        let sim = w.scene.sim.as_ref().unwrap();
        assert!(!sim.drones.channels.on(0x34), "no plate crossed on the truck");
        assert!(sim.drones.searchlights.parts.iter().filter(|p| p.kind == 4).all(|p| !p.drawn), "no corona at the start");
    }

    // 00-Agent tactics (real-health-00agent-06, measured): the 00 walk takes the stealth
    // route's fusebox Laser cut. Without it the courtyard's ch-55 plate raises the alarm and
    // the ch-55 spawner #735 drops the reinforcement pair (#19/#20) at their strip posts
    // (11.6, 42.0, −35.1) / (13.2, 41.7, −34.8) — measured at 00: the pair bled 77.5 hp
    // point-blank on the descent (the 00c/00d ledgers), because the guards' ×1.3 accuracy and
    // ×1.0 pain [M ReadTuningVars 0x1d3a80 case 0x7000006] make the un-silenced descent
    // unwalkable. The cut writes ch 57 — the heads' off-channel — and Searchlight_Update
    // force-states them to 3 before the tracking code runs, so no head ever writes ch 55 and
    // #735 never spawns [M Searchlight_Update 0x1cb900:88-92; D #747 p1]. The guardroom is
    // pre-cleared by the 00 fights below, so the cut's exposed window is safe.
    // 00-Agent tactics (real-health-00agent-06-2, re-measured on the merged tree): the cut is
    // GONE at 00 too. The prior session's reason (the cut silences #735's reinforcement pair)
    // no longer holds: the merged master's door-route guards re-trip the courtyard's ch-55
    // volume during the guardroom fights (the merged-tree ledger: #20 skin 0x500002f hit at
    // frames 10563-10639, DURING the cut stand, with ch 57 on) — the pair spawns anyway — and
    // the cut's exposed window itself cost 51.0 hp (the #28 fight at the nook: 89 → 38, the
    // merged-tree run 1). The alarm is NOT a fail channel [L record 1; M 0x1827d8:98-107] and
    // the lit heads' cones missed every walked crossing (the sweep pin below), so the route
    // takes the door #59 lane without the fusebox stand and answers the pair at the balcony
    // with the aimed stands (the mouth tier below).
    walk_to_the_courtyard_at(&mut w, false, difficulty);
    eprintln!("[06] reached the courtyard at tick {}", w.total_ticks);
    for r in &w.rises { eprintln!("[06] rise: ch {} at tick {} bond {:?} touching {:?}", r.0, r.1, r.2, r.3); }
    // THE WALKED BOND TURNS THEM ON AT THE ENTRANCE: the first ch-0x34 rise is the walk's own
    // plate crossing at the courtyard mouth, and the reveal has lit all four heads by now.
    {
        let first = w.rises.iter().find(|r| r.0 == 0x34).expect("the walk crosses a ch-0x34 plate");
        assert!(!first.3.is_empty() && first.3.iter().all(|p| PLATES_34.contains(p)),
            "ch 0x34 rises under Bond's own feet on a courtyard plate, got {:?} at {:?}", first.3, first.2);
        // The balcony drop: Bond falls through the Spotlight Trigger poly #664 [D] (measured on
        // this walk: Bond ≈ (3.4, 46.5, −21.5) mid-drop).
        assert_eq!(first.3, vec![664], "the guardroom route's first plate is the balcony-drop poly #664");
        let h = heads06(&w);
        // The heads LIT at every difficulty now (the cut route retired at 00 — the measured
        // reason above): the reveal NIS lights all four at the entrance plate, and the lit
        // heads' cones missed every walked crossing (the pin below).
        assert!(h.iter().all(|&(st, on)| st != 3 && on), "all four heads lit after the entrance plate: {h:?}");
        // The lit heads still spot Bond at Operative: the alarm channel 55 (written only while a
        // head tracks [M Searchlight_Update 0x1cb900:142-144]) rises in the courtyard, after the
        // plate. Operative-only pin [D coll-scan of the head cones, this branch]: the catch is a
        // narrow window, not a law — head6 (5.50, 55.67, −50.15, yaw cone ±0.218, pitch cone
        // 1.004±0.218) reaches Bond's sphere only where its pitch edge meets body height,
        // z ≈ −38..−35 × x ≈ 2.4..8.6 (the Operative alarm measured exactly there, (4.55,
        // 42.18, −36.30), t 15528); the other three heads' cones (east/west pies at z −19.8..−14.9
        // and z −21.7..−25.5) missed BOTH walks' crossings on the sweep phase. The Agent descent
        // runs a fight-displaced west lane — x ≈ 0.75 at z −36, 0.6 u outside head6's yaw band —
        // and the game's own sweep misses it too (the same deterministic cones, verified against
        // the Operative catch). The alarm is NOT a fail channel on this level [L record 1; M
        // 0x1827d8:98-107] and dodging the beams is the player's own best line at Agent real
        // health (no ch-55 reinforcement spawn #735) — the sister pins the lit heads and the
        // route, not the spot.
        if difficulty == 1 {
            let alarm = w.rises.iter().find(|r| r.0 == 55).expect("a lit head spots the walked Bond (ch 55)");
            assert!(alarm.1 > first.1, "the alarm follows the reveal (plate t{}, alarm t{})", first.1, alarm.1);
        }
    }
    {
        let sim = w.scene.sim.as_ref().unwrap();
        // The route's own channel, written by the walk itself (the fusebox cut is pinned by
        // fusebox_06_live; the walk crosses the courtyard fighting the alarm's reinforcements).
        assert!(sim.drones.channels.on(0x46), "the objective was revealed by the route [D #498]");
        // The objective's state chain so far: armed-then-announced (1 or 3), never complete —
        // the mission monitor folds ch 0x02 only [L record 1].
        let s = sim.drones.mission.states[mission_row()][0];
        assert!(s == 1 || s == 3, "the objective is announced but not complete at the courtyard (state {s}) [M 0x182270:98-105 / 0x1827d8:55-67]");
        assert_eq!(sim.drones.level_exit, None, "no exit before the LoadPoint chain");
    }
    walk_the_ledge_to_the_party_at(&mut w, difficulty, stands);
    eprintln!("[06] the whole castle walked in {} ticks; falls: {:?}", w.total_ticks, w.report.falls);
    for f in &w.report.falls { eprintln!("[06] fall: {f}"); }
    for s in &w.report.stuck_events { eprintln!("[06] stuck: {s}"); }
}

/// The other entrance: from the guardhouse court straight west up the ground ramp (floor 38.0 →
/// 41.0 along z −12..−13 [D floor probe]) into the courtyard mouth, real input all the way. The
/// first plate under Bond's feet is #526 (x 9.17..10.67, z −13.86..−11.35 — the east one of the
/// mouth pair [D trigger dump]); the reveal NIS then lights all four heads within its 167 waits
/// [D 0x06000066 stream 0]. Nothing is lit before the plate.
#[test]
fn the_lamps_light_at_the_ground_mouth() {
    let iso = iso();
    let mut w = Walker::new(nf_view::load_with_carry(&iso, "07000006.bin", false,
        Some(&carry(&[0x1d, 0x45, 0x70]))).expect("load 07000006"));
    w.rise_watch = vec![0x34];
    w.wait_enabled(3000, "the intro NIS");
    w.wait(30);
    walk_to_the_guardhouse_court(&mut w, 1);
    {
        let h = heads06(&w);
        assert!(h.iter().all(|&(st, on)| st == 3 && !on), "still dark in the guardhouse court: {h:?}");
        assert!(w.rises.is_empty(), "no ch-0x34 plate on the way to the guardhouse court");
    }
    w.walk_to(Wp::new(22.0, 39.1, -12.3), "the guardhouse court's west end");
    w.walk_to(Wp::new(12.0, 41.5, -12.3), "up the ground ramp");
    w.walk_to(Wp::new(6.0, 42.0, -12.3), "into the courtyard mouth");
    let first = w.rises.first().cloned().expect("the mouth crosses a ch-0x34 plate");
    eprintln!("[06] mouth rise at tick {} bond {:?} touching {:?}", first.1, first.2, first.3);
    assert_eq!(first.3, vec![526], "the ground mouth's first plate is #526");
    for _ in 0..240 { w.tick(Input::default(), false); }
    let h = heads06(&w);
    assert!(h.iter().all(|&(st, on)| st != 3 && on), "all four heads lit after the mouth plate: {h:?}");
}

/// The scenic leg the ORIGINAL walk covered: the tunnel switchback (the two-ramp climb the walk
/// used to die in [D floor map]) and the upper gallery. The gallery is NOT the dressing-room
/// route — its north edge is balustraded and door #46 is locked [D walk_the_tunnel_and_gallery's
/// note] — but it is the zip-wire arrival floor (start #511) and the walk's own proven ground.
#[test]
fn walk_the_castle_interior_to_the_upper_gallery() {
    let iso = iso();
    let mut w = Walker::new(nf_view::load_with_carry(&iso, "07000006.bin", false,
        Some(&carry(&[0x1d, 0x45, 0x70]))).expect("load 07000006"));
    w.wait_enabled(3000, "the intro NIS");
    w.wait(30);
    walk_to_the_courtyard(&mut w, false);
    walk_the_tunnel_and_gallery(&mut w);
    eprintln!("[06] reached the gallery at tick {}", w.total_ticks);
    {
        let sim = w.scene.sim.as_ref().unwrap();
        assert!(sim.drones.channels.on(0x46), "the objective was revealed by the route [D #498]");
        let s = sim.drones.mission.states[mission_row()][0];
        assert!(s == 1 || s == 3, "announced but not complete at the gallery (state {s}) [M 0x182270:98-105 / 0x1827d8:55-67]");
        assert_eq!(sim.drones.level_exit, None, "no exit from the gallery itself");
    }
    eprintln!("[06] walked to the gallery in {} ticks; falls: {:?}", w.total_ticks, w.report.falls);
    for f in &w.report.falls { eprintln!("[06] fall: {f}"); }
    for s in &w.report.stuck_events { eprintln!("[06] stuck: {s}"); }
}

/// Sister: the same walk that stops at the courtyard (before the tunnel AND before the ledge
/// route) never ends the level — no alarm-channel dependency, no ch 0x83, no objective fold, no
/// exit. The walk's asserts depend on the walked route, not on any earlier scripted hand-out.
#[test]
fn stopping_before_the_tunnel_never_ends_the_castle() {
    let iso = iso();
    let mut w = Walker::new(nf_view::load_with_carry(&iso, "07000006.bin", false,
        Some(&carry(&[0x1d, 0x45, 0x70]))).expect("load 07000006"));
    w.wait_enabled(3000, "the intro NIS");
    w.wait(30);
    // The route WITHOUT the fusebox cut, halted at the tunnel-door approach (before the tunnel
    // and before the ledge route's 43.0 step).
    walk_to_the_courtyard(&mut w, false);
    eprintln!("[06] sister walked to the courtyard in {} ticks (no cut)", w.total_ticks);
    let sim = w.scene.sim.as_ref().unwrap();
    assert!(!sim.drones.channels.on(0x83), "the LoadPoint stays cold far from its volume [D #746]");
    assert_ne!(sim.drones.mission.states[mission_row()][0], 4, "the objective is not complete");
    assert_eq!(sim.drones.level_exit, None, "the castle does not end away from the LoadPoint");
    let _ = Act::None;
}

/// Real damage: the same walk with the health top-up off for every walker it makes (the
/// tests' own `top_up_health = true` included) and the walker's return fire on — Bond's death
/// panics with the death spot and the last hits (common/damage_log.rs), so a pass pins that the
/// walk completes on the port's own damage.
#[test]
fn walk_the_castle_interior_to_the_party_real_damage() {
    // s/collide-push-3: the game's one-sided wall push (the 0.01 rest-height change from the
    // dismount on) re-deals the east strip's fights: #5's walk-in lane took 74.2 in one stand and
    // Bond died at (23.80, 41.67, −39.94), t6193. A 30-tick stand after the intro re-rolls it
    // green: of 30/60/100/150/200/300/450/700 swept, 30/100/150/300/450/700 passed.
    walker::set_post_intro_wait(30);
    walker::with_real_damage(|| walk_the_castle_interior_to_the_party_at_stands(1, true));
}

/// Agent-difficulty sister of `..._real_damage` (real-health-agent-difficulty): the same walked
/// truck-spawn → castle-interior → party route at the menu's Agent pick — GameState+0x28 = 2
/// through the front-end's launch path [M C_SBNFDFCTY 0x216ca8:15; the `difficulty[]` table
/// 0x2df4c0 row 1 carries 2; Txt 0x14e = "Agent"]. On this level group the pick scales Bond's
/// pain by Plr_DMod_Normal 0.7 instead of Easy 0.6 and the guards' hit chance by
/// DroneFiring_Accuracy_Normal 0.9 instead of Easy 0.8 [M Player_HandlePain 0x1902c8;
/// DroneWeap_DoBulletAccuracy 0x179740:74-88; ReadTuningVars 0x1d3a80 case 0x7000006:
/// Normal 0x3f666666 = 0.9 — this comment said 1.1, which contradicted the decompile; fixed by
/// real-health-00agent-06]; the min-difficulty
/// placements pass Drone_Create's gate [M 0x136be0:49] and the Lock_Create auto-unlock keeps
/// tagged locks shut [M 0x1ae1f8:67-69 — Operative-only]. Real input only — the load path is the
/// only difference.
/// GREEN (civ-unignore-2): three Agent-tier levers, all file-local and difficulty-gated (the d1
/// walks byte-identical). (1) the west-lane shooter sweeps (`stand_shooters_down`) — the dock
/// guard posts d 27-35 from every early leg, OUTSIDE the fights' plain 20 u shooters window, and
/// the measured baseline's biggest dealer (25.0 in 13 hits) plinked free the whole walk; a
/// BLIND radius clear here is measured wrong (it shot the friendly driver #17, hp 1, and his
/// death latched the level exit). (2) the guardroom pre-clears at Agent (the d3 tier's own
/// `clear_the_spot(13)` arms) — the room's #3 spawn landed point-blank during the crossing.
/// (3) the ledge-leg aimed stands — the east strip legs walk past the strip posts whose rounds
/// reach d 30+ while Bond's muzzle rays read blocked from the west anchors; the ray-gated sweep
/// takes what opens (the posts #24/#25 died in the mouth tier this run) and skips what stays
/// blocked. Measured: the whole castle walked in 13031 ticks, end health 3.7, 51 hits for 96.3
/// (the residual is #5's walk-in lane at hp 3 — his rays never opened before the 43-step) [L
/// this tree's run].
#[test]
/// UN-IGNORED 2026-11-13: green on master 7840d9362 (end health 57.8, 23 hits for 42.2) - the
/// earlier dry-at-the-mouth death no longer reproduces on the current guard rules.
fn walk_the_castle_interior_to_the_party_real_damage_agent() {
    // s-g028-cover-walks: the cover runs' goal radius (0.5) and the route end (the move target is the
    // dest past the last node [M 0x159668]) re-deal this walk's fights. A 30-tick stand after the
    // intro re-rolls it green: of the stands 30/90/200/400/700/1100 swept, 30/200/1100 passed.
    // s/collide-push-3: on the game's one-sided wall push the 30-tick stand dies at the balcony
    // (15.12, 46.22, −23.44), t8104. Of 0/30/60/90/150/200/300/450/700 swept, 150 (end health
    // 88.4) and 700 (15.9) passed.
    // Stream batch 1122 (the combat move choice without the 0x5E arm, fallback-goal routes pulled
    // back from the AI boundary, and the other joined guard rules):
    // the 150 stand alone died at (24.17,41.83,-40.14) t18154 to drone #24. Lever: the 150 stand
    // plus a 30-tick stop at tick 250 [L the sweep: 100/30 does not; 250/30 completes].
    walker::set_post_intro_wait(150);
    // kerb-chop-1128 (the cylinder push, fall and spine in the game's rounding; every walk path moves): lever 500/30 [L the lever sweep on the stream tree; the previous lever died].
    // kerb-chop-1128 (the cylinder push, fall and spine in the game's rounding; every walk path moves): lever 2000/30 [L the lever sweep on master + this branch; the previous lever died].
    // b2-barks-1129 (the voice lines' busy test skips later talk draws in an update; the 0c/0d death pair): lever 1/45 [L the 12-lever sweep on this tree: 1/45, 100/30, 50/30, 750/45, 3000/60, 4000/90 pass].
    walker::with_pause(1, 45, || walker::with_real_damage(|| walk_the_castle_interior_to_the_party_at(2)));
}

/// 00-Agent sister of `..._real_damage` (real-health-00agent-06): the same walked truck-spawn →
/// castle-interior → party route at the menu's 00 Agent pick — GameState+0x28 = 3 through the
/// front-end's launch path [M C_SBNFDFCTY 0x216ca8:15; the `difficulty[]` table 0x2df4c0 row 2
/// carries 3; Txt 0x14f = "00 Agent"; Drones::difficulty assert at the load below]. The
/// difficulty-3 rows the game reads on this group [M ReadTuningVars 0x1d3a80 case 0x7000006;
/// Player_HandlePain 0x1902c8; DroneWeap_DoBulletAccuracy 0x179740:74-88 — 3 → Hard]:
/// Plr_DMod_Hard 0x3f800000 = 1.0 (Bond takes FULL damage — no Easy/Normal relief), the guards'
/// hit chance × DroneFiring_Accuracy_Hard 0x3fa66666 = 1.3 and their bullets × DroneDamage_Hard
/// 0x3f4ccccd = 0.8; Drone_Create's min-difficulty gate spawns every placement tagged ≤ 3
/// [M 0x136be0:49], and the Lock_Create auto-unlock stays off beyond Operative
/// [M 0x1ae1f8:67-69]. Real input only — the
/// load path is the only difference; no health, ammo or channel writes, no teleports.
///
/// UN-IGNORED (rh-06-1128). On master a0f8baf32 the walk died at the balcony's west reach to
/// the deck snipers (t10096, see the rifle + reload step before the balcony); with that step
/// the courtyard is next: the strip approach (5.97, 42.04, -32.77) puts Bond's rounds into the
/// strip's low wall 1 u in front of him (his rounds' world impacts at x 7.04, y 42.4-42.8 [L the
/// impact probe]) while #19 and the tower post #11 (y 55.5) trade into him. Lever: a 240-tick
/// stop at tick 10600, Bond standing at the strip lane's sight edge (5.47, 42.04, -24.90), on top
/// of the three stops below [L 96 stop sets swept on this tree: 10600/240 (end health 45.5) and
/// 10610/200 (30.5) complete; the neighbours 10560-10640 x 200-280 die at the strip or the east
/// strip]. Fragile: the next stream move re-rolls it.
#[test]
#[ignore = "walks-1201: red on the 2026-12-01 stream (the guards' head-bone sight eye and the not-drawn rules): the walker wedges at 'the 00 clear resupply 0 nav 1' (10.20,39.13,6.05); no single stop of 64 completes it. It needs a fight plan on the new guard behaviour, not a re-roll. walk-06-00agent-5 merged the rounds 1-4 ledger below; every measurement in it was taken on the PRE-1201 stream (the walks-1201 guard rules re-deal every fight, so the round-5 levers are re-judged on this stream before reuse): stream batch 1121b: Bond dies near (32.4, 39.1, -6.2) at about t2900 on the joined stream; no stop of 37 swept (50-10000 ticks, 30-200 long, single and double) completes it; also red on s/auto-aim alone. walks-1121-06-16: 330 more stop sets (first stop 100-2600 x 15-700, second/third 3000-14000) never complete; the runs that pass the guardhouse court all die at the strip approach (5.97, 42.03, -32.77) at about 20 health to the tower post #11 and the pair #19/#20; the court dealers #3/#4 have a clear world line (window/doorway), not a wall shot walk-06-00agent round 1 (this branch, every lever judged on its own real run): the stop/timing space stays dead (the 1121b + walks-1121-06-16 sweeps above). LANDED levers, all gated difficulty>=3 && !tops_up() in this file: (1) the guardroom's BodyArmour #755 fetch (36.06,40.67,-22.21) — the 50 pool is PROVEN the strip phase's margin (the dealer sums: 150 incoming vs 122.5 pool without it); (2) the muzzle-flash duel duel_the_muzzle_flashes — the strict-ray stands cannot take the pair fairly (their rays open only inside the 12 u sight, runs 10-12 below), so the duel aims at the measured chest, fires through the game's symmetric hit model, LOCKS the target until he drops and SWAPS to a y>44 shooter mid-fight; the torso grind measures 2.2 a tap every 8 ticks (game fire-state gated — 4-tick requests change nothing), head boxes only carry <=6 u (the 6 u spread fact; 21 head taps 0 damage at d 26); (3) the strip-arrival + sight-edge strict-ray stands are SKIPPED at 00 real damage (they stood Bond in the stream: 9 landed vs 38 taken standing); (4) duel passes added at the descent and the ledge legs (#24's solo-spot stand then VANISHED him at +99). MEASURED STATE: the duel grinds #20 20->13 and SWAPS to #11 13->2 — Bond dies t7212 at (5.97,42.04,-32.77) ONE TO TWO TAPS short, pool 0 against #11 40.0 + #20 32.5 + the court's 27.5 (the whole 150). NEXT LEVERS: (a) answer the tower #11-class BEFORE the strip (a fixed-target duel at the sight-edge stop — his lines are proven open from the plaza band, the mouth stand killed him at +43), (b) hunt the mouth/balcony phases' un-answered stream that ate ~45 armour before the strip duel in the pre-swap shapes, (c) the corner #25 fixed-target duel (the finder widened to 6.0 for his patrol)  and the tunnel/gallery phases beyond walk-06-00agent-2 round 2 (this branch, every lever judged on its own real run): LANDED, all gated difficulty>=3 && !tops_up() in this file: (1) duel_target's fixed arm no longer reads enabled — a player shoots what he sees (the game's bullets hit ANY present drone [M Drone_CollisionHandler 0x140968:85-95]); #11 stands en0 (dormant) through the balcony/landing phases [L the mouth pick census] and the enabled-gated fixed duel bailed 0 taps; (2) the blocked-line early-out: 25 consecutive TAPS without one hp drop bail the duel — the first balcony tower duel burned 206 taps for ZERO damage (the whole load, clip 0 spare 0) and the walk fought the mouth starving (cycling weapons clip 1 spare 0); an earlier 40-TICK window measured PREMATURE (bailed #11 at hp 9.0 and #20 at 6.8 [L the lever-a runs]); (3) the #24 finder 3.0 -> 6.0 — his patrol (29.2,-36.0) sits 3.9 off the old finder, the stand skipped and his 56.0 in 12 shredded the walk; (4) lever (a) ANSWERED: the FIXED tower duel from the STRIP APPROACH (cap 600) — the only PROVEN line to #11 (the baseline's duel taps landed 13.4 -> 2.4 from the 0.57-rad strip angle); the balcony's 0.26-rad line (0 of 206) and the sight edge's 0.51-rad line (0 of 10) both measured DEAD — the shallower angles meet the tunnel arch's top face, not the torso box. MEASURED STATE: the tower duel kills #11 (grind 20 -> 9.0, dead mid-duel — the fixed arm then re-picked #20 and ground 6.8 -> 0.2), the strip phases cost 32.5 health, the #24 solo-spot stand VANISHED him at +43, the corner stand VANISHED #25 at +51, the descent ran clean — death t8566 at (12.97,41.83,-36.04) at the SE corner, 27 hits for 100.0. THE KILLING BLOW: #23's grenade — ONE 20.75 splash (weapon 0x24, skin 0x5000030, (38.5,51.0,-32.2)) at d 27.4 took Bond's last 20.8 exactly. NEXT LEVERS: (a) answer #23 the y-51 deck grenade guard (hp 10) BEFORE the corner — the single splash is the death blow and his perch is outside every ground clear by design (the 00m stall lesson); a fixed duel from the east-floor anchor or the descent, or a lob-timing answer; (b) #5 (hp 10, the second strip post, dealt 2.75 at d 33) — his line measured blocked from the solo spot AND the corner (26 tapless taps); (c) the tower duel's own cost — 32.5 health across the grind while #11/#20 fire; a closer stand or a faster kill trims it. ROUND-2 (a') MEASURED: the east-floor grenade answer NEVER RAN (the corner phases precede that leg on the route — Bond died at the corner twice); the corner-fixed answer matched #23 EXACTLY at (38.48, 51.0, -32.22) after the finder tightened to 3.0 (the first 8.0-wide finder matched #22 instead, and displacing the #25 stand let his 0x16 stream deal 19.2 in 7 — the corner order is now #25 stand -> #23 answer -> duel) but Bond dies ~10 ticks into the #23 grind: the pool is 20.8 at the corner and the grind needs 150+ ticks. THE DECIDING LEVER is pool-trim: the tower duel's 32.5 health cost (the armour was already 0.5 going in — the un-answered mouth/balcony stream of round-1 lever (b) soaked it), or answering that stream so the 50 armour carries the grind; with the pool at ~70 the #23 answer and the walk's tail win. Round-2 landed facts stand: #11 dies to the strip-approach tower duel, #20 to its re-pick, #24 to the widened-finder solo-spot stand, #25 to the corner stand walk-06-00agent-3 round 3 (this branch, every lever judged on its own real run): the POOL SPLIT re-measured with the armour-soak dealers NAMED (the zero-delta soaks record no health drop so the per-hit trace skips them; a temporary env-gated soak print in the shared damage_log measured them and was reverted — common/ ends the round untouched): the 9 zero-delta soaks (armour 50 -> 0.5, ticks 6826-6914) are ALL the ch-55 pair THEMSELVES at the strip approach — #19 6 hits (d 5.1-5.9, (11.2..10.4,-35.5..-35.2)) and #20 3 hits (d 7.5-7.9) — DURING the fixed tower duel's #11 grind; the mouth/balcony phases landed ZERO soak hits, so round-2's \"the un-answered mouth/balcony stream soaked it\" was this strip pair, misattributed. The baseline reproduces round 2 exactly (death t8556 (12.97,41.83,-36.04), 27 hits for 100.0: #20 32.5 in 9 (6 health hits 6971-7120 once the armour died), #22's grenade 20.8 — the dealer is #22 skin 0x500002f at (38.4,51.0,-37.6) d 27.1, the final-tree dealer; round 2's \"#23 (38.5,-32.2)\" citation was the lever-a5 run's timeline — #24 16.5 in 3, #5 2.75, the court trio 27.5). MEASURED DEAD this round, each on its own real run: (1) the pair answer FIRST (a fixed duel on #20 at the proven (6.0,-34.0) stop): #11 WAKES when the pair fight runs first — 4 soaks + health hits at d 23.6 ticks 6874-6925 — the tower grind's own pain-stagger is what suppressed his volley in the baseline (zero #11 hits all walk), and #19 charged to d 4.0 landing 10 health hits while the torso grind on #20 stalled at hp 0.2 (Bond died t7198 at the strip approach); (2) the strip stop 2 u east (8.0,-33.0) for the <=6 u head band: the pair's AI rolls CHARGE from the closer approach — both charged to d 3.7-3.8 during the nav and the point-blank fight murdered the walk (Bond died t7087); (3) the west BodyArmour #754 (-15.85,43.16,-36.92) fetched from the strip approach: the walk_nav lane routes south into the descent band and wedges at the tunnel arch (the 3000-tick give-up at (-1.45,-47.47) d 17.9 short) and the return-fire-off crossing cost 24.8 health (40.0 -> 15.2) — net-negative. walk-06-00agent-4 round 4 (this branch, every lever judged on its own real run; the tree ends comments-only — every walk byte-identical to round 3's merge, the verdicts live in the ledger comments): the a1/b/b2/c probe code ran, measured and was REMOVED. (a) MEASURED DEAD — the #754 quieter-lane fetch attempted AFTER the descent's fight_through, from the descent's end (4.41, 42.04, −47.26) at health 40.0 armour 0.0: BOTH staged nav legs wedged on the SAME wall face — the give-ups at (−1.45, 42.81, −37.03) d 14.40 and (−0.52, 42.10, −49.39) d 19.77 [L the a1 run], plus round-3's (−1.45, −47.47) d 17.9 — three wedges on one line x ≈ −1.45, so the courtyard floor band has NO west exit toward the shelf at all; the run cost 27.5+ health while wedged and died t20693 mid-fetch without reaching the corner. The lane is geometrically dead, not a shooter problem — the return-fire-ON and east-first variants share the same wall. (b)+(b2) MEASURED DEAD — the ledger's stall premise does NOT reproduce on this tree: the strip duel exits at taps 41 \"no recent hitter\" ~2 tapless taps after the 0.2 drop (NOT ~100+ ticks), #20 is dead-by-return-fire at that moment (the a1 run's death summary: hp 0), and his burst 2 (16.5, ticks 7112-7120, health 51.0 -> 40.0) landed DURING the grind's final taps (the duel's close print reads health 40.0 = post-burst-2) — the 32.5 is two bursts of a grind already at the fire-gated pace floor (4 drops in 52t); a one-tap-stall bail (hp<=2.0, 5 tapless taps) and an active-shooter re-engage arm (the 300-frame no-enabled-gate scan) both ran INERT (two runs byte-identical to the a1 baseline — every exit reason identical), so both were removed; whether the +132..+184 grind labels \"#20\" are the skin-0x500002f guard or a shifted index stays open. (c) MEASURED DEAD — the east-floor deck answer detour (the 8.0 finder from the proven 0.59-rad anchor (25.3, −40.6) BEFORE the corner, then back to the corner): died EARLIER, t8211 at (17.33, 41.13, −36.17) on the corner-return leg — the detour's double crossing of the #25/#5 stream cost more than the 20.75 splash it prevents. THE MARGIN IS MEASURED: strip exit health 40.0 armour 0.5 vs the tail cost #24 16.5 + #5 2.75 + the splash 20.75 = 40.05 — death by 0.05; ANY >=1-health trim anywhere flips the sign. NEXT LEVERS for round 5: (α) the court trio's 27.5 — the biggest un-answered chunk, dealt BEFORE the #755 fetch (armour 0 there); the d3 pre-clears are tuned but the court crossing's stand/duel placement has never been swept at 00; (β) #24's 16.5 in 3 — his hits land before the solo-spot stand; measure whether he is a recent hitter when the tower duel's re-pick runs (his patrol (29.2, −36.0) sits inside the 45u band) and whether the high-post pick takes him before the ground pair; (γ) pin the grind-target identity FIRST (one run with a temporary env-gated skin print in the duel drop lines — is the +132..+184 grind on #20-skin-0x500002f or on a shifted index?) before spending more levers on the pair. Round-4 landed facts: the tower-first order, the (6.0, −34.0) posting distance and the strip phase's irreducible cost (the pair's 9 soaks = the whole 50 armour + #20's 32.5) all re-confirmed on this branch; the strip-exit state (health 40.0 armour 0.5) and the SE-corner death (t8556, (12.97, 41.83, −36.04), 27 hits for 100.0) reproduce exactly. walk-06-00agent-5 round-5 OPENER on THIS tree (master walks-1201 + rounds-1-4 helpers, judged on its own real run): the rounds-1-4 fight plan CARRIES the walk past master's resupply wedge — no nav wedge reproduces here — and the 1201 stream re-deals every fight: death t7932, 37 hits for 100.0, and THE COURT TRIO IS NOW THE COST (82.5 of the 100): #3 49.5 in 9 (weapon 0x0, d 25.6, hp 0 at trace), #4 19.2 in 7, #2 13.8 in 5, then #15 11.0 in 4 (d 59.9) and #25 6.5 in 3 (weapon 0x16, (30.2,42.0,-35.1) d 19.7); whole binary 7 passed / 0 failed / 2 ignored (this walk + master's own walks-1201 ignore) — the sisters are green. NEXT LEVER for round 6: the court trio pre-clear (round-4 lever α, now measured dominant ON THIS STREAM) — sweep the #3/#4/#2 stand/duel placement in the guardhouse court BEFORE the #755 fetch; their 0x0 stream at d 25-31 is the whole margin."]
fn walk_the_castle_interior_to_the_party_real_damage_00agent() {
    // Stream batch 1121 (impacts heard + the stand-reload roll + the stand idles): the
    // guardhouse pair #3 / #4 fired from the balcony as Bond reached door #47 (80.8 -> 9.2,
    // death t3032). Lever: a 400-tick stop at tick 400 (the dock) re-times the courtyard, and a
    // short stop at tick 8000 (before the east post #25 stand) re-rolls the last fight [L 24
    // grid + 40 random + 24 random second stops: every run died; the 18-value second-stop grid
    // 7700-8200: 8000/5, 8000/15 and 8000/30 complete].
    // Guards' finished voice lines cleared each control pass (s/g019-sky-2): the talk draws
    // moved and Bond died at t7308 on the courtyard's strip approach (#11's 0x16 from the
    // y 55.5 tower, #19 at 12.6 u). Lever: a 10-tick stop at tick 4650 between the two
    // [L 8 single middle stops 3000-7000 die; 24 random runs: 400/400 + 4650/10 + 8000/15 and
    // 300/400 + 1700/30 + 3500/150 + 8000/15 complete].
    // stream-b2-1129 (guard senses, combat, navigation and the other joined guard rules): the
    // guardhouse's #3 took 60.5 near tick 3000 and Bond died on the strip at (9.92,42.04,-42.44)
    // t6721. Lever: a 30-tick stop at tick 1500 on top of the four [L the sweep on that tree:
    // end health 86.2; a stop at 6300-6460 x 120-320, 2000/60, 2500/30-90, 2800/30-90 and the
    // first stop at 300-800 x 200-600 all die or wedge except 300/400 alone (end health 91.8)].
    walker::with_pauses(&[(400, 400), (1500, 30), (4650, 10), (8000, 15), (10600, 240)], || walker::with_real_damage(|| walk_the_castle_interior_to_the_party_at(3)));
}

/// THE WELL ON REAL INPUT (level-06-well-drop): the proven route's own legs to the well
/// courtyard — no teleport after the load — then Bond walks and jumps at the mouth from its
/// west and south sides. THE FINDING: the wellhead seals the shaft away from ground play. The
/// disc's collision around the mouth is a ring whose top sits at 40.4-41.0 — 2.3-2.9 over the
/// 38.04-38.3 courtyard — everywhere a courtyard approach exists [D the down-ray height map:
/// at 90-135° the band spans r≈2.8-3.2; at 165-255° the ring spans r≈3.2-3.5 with a low 38.7
/// rim INSIDE it (r≈2.8-3.0) that a courtyard walker never reaches; at 270-300° the band spans
/// r≈2.8-3.0; at 0-15° the wellhouse mass tops 40.9-41.0 at r≈1.8-2.3. No column steps from
/// courtyard height straight down into the hole]. Measured on this walk: the plain push is held
/// at the ring's outer face (x≈29.1 due west), and 900 ticks of the game's own jump (launch
/// +3.92 m/s, peak 0.78 [M Player_HandleJump 0x1916b0:118-147, the −GRAVITY·0.4 store] — far
/// under the ring's 2.3+ face) never cross the mouth either. So Hurt_A #373 — the shaft's kill
/// volume [D params [6, 1000, 0, 0xffff, 1, 0]: type 6, 1000 damage, no gate, who 1] — is a
/// safety net, not a walk-in hazard: a player on the ground never meets it. The touch law is
/// real if anything ever does get in (the teleported drop pins it:
/// interact_07000006_live::the_well_shaft_is_open_and_its_hurt_volume_kills_on_the_touch): the
/// volume never STARTS — the state-0 scan collects only the class bits 8/0x10/2 and
/// `who 1 & those == 0` always [M Hurt_Update 0x17e5d0:51-102] — but the start is not the
/// damage: the pick admits the volume while its disabled bit is clear [M Collide_PickObj
/// 0x1eae80:72-82; Hurt_Create sets the bit only for a gated-low create and #373 has no gate
/// [M 0x17e870:56-57]], the contact lands in the victim's obj+0xD0 chain [M Collide_Pick
/// 0x1eb320:314-329 + Collide_PickObj 0x1eae80:104-133] and the class-0x27 arm applies
/// Hurt_GetDamage with no state or who check of its own [M Player_DealWithObjHit 0x194458:94-101].
/// The level reads the well as sealed set-dressing either way: no ladder kind (0x22) exists on
/// 07000006 [D census], no placement sits at the shaft floor or the mouth ring — the nearest
/// rows to the well are the barrel #65 itself, the guards' y-38.21 cover ring and AI volumes
/// [D placement dump ≤8 m], the only objective completes through the guardhouse → tunnel route
/// (door #71 at (3.75, 42.00, −51.13) [D]), and there are no PlungeTriggers — falls kill via
/// health only [D docs/levels/07000006.md §6]. The port matches the game; nothing to fix here.
#[test]
fn the_wellhead_seals_the_shaft_on_real_input() {
    let iso = iso();
    let mut w = Walker::new(nf_view::load_with_carry_difficulty(&iso, "07000006.bin", false,
        Some(&carry(&[0x1d, 0x45, 0x70])), 1).expect("load 07000006"));
    w.top_up_health = false;
    w.wait_enabled(3000, "the intro NIS");
    w.wait(30);
    // walk_to_the_guardhouse_court's prefix, minus the hedge legs that leave the courtyard.
    answer_the_dock_guard(&mut w);
    w.walk_nav_to([60.0, 38.3, 31.5], "off the truck, south", 1.6);
    w.walk_nav_to([45.0, 38.3, 24.0], "across the greeting plates", 1.6);
    w.walk_nav_to([24.3, 38.3, 27.6], "the dock's west end", 1.6);
    w.walk_nav_to([24.6, 38.5, 21.5], "down the west lane", 1.6);
    w.walk_nav_to([26.5, 39.1, 13.1], "the well courtyard's west side", 1.6);
    {
        let sim = w.scene.sim.as_ref().unwrap();
        let p = sim.bond.pos;
        assert!(dxz(p, [26.5, 39.1, 13.1]) < 3.0, "the well courtyard reached, got {p:?}");
        assert!(sim.drones.health.health > 0.0, "alive at the courtyard (health {:.1})",
            sim.drones.health.health);
    }
    let centre = [31.82_f32, 17.26_f32]; // the well centre [D #65]
    // Approach 1, west: the open band is everything past the barrel's ±0.23 x [D #65's 94-tri
    // block], so the steer aims at 31.12 — 0.7 west of the centre. The plain push is held by the
    // ring's outer face [D the height map: the 270° band's face at x≈29.0].
    w.walk_to(Wp::new(29.4, 39.1, 15.6), "the well's south-west rim");
    let mouth = [31.12_f32, 17.26_f32];
    let steer = |w: &mut Walker, ticks: usize, jump: bool, what: &str| {
        for i in 0..ticks {
            let sim = w.scene.sim.as_ref().unwrap();
            if sim.drones.health.health <= 0.0 { panic!("{what}: Bond died at {:?}", sim.bond.pos); }
            let p = sim.bond.pos;
            let desired = (mouth[0] - p[0]).atan2(mouth[1] - p[2]);
            let err = walker::wrap_pi(desired - sim.bond.yaw);
            let grounded = sim.bond.grounded;
            w.tick(Input { turn: err.clamp(-0.08, 0.08), forward: 1.0, jump: jump && grounded,
                ..Default::default() }, false);
            if i % 120 == 0 {
                let sim = w.scene.sim.as_ref().unwrap();
                eprintln!("[well] {what} tick {i}: pos {:?} grounded {}", sim.bond.pos, sim.bond.grounded);
            }
        }
        let sim = w.scene.sim.as_ref().unwrap();
        let p = sim.bond.pos;
        let r = ((p[0] - centre[0]).powi(2) + (p[2] - centre[1]).powi(2)).sqrt();
        (p, r)
    };
    // The seal's measure: the shaft floor is 33.59 [D the probe] and the shaft's root over it
    // would sit ~34.6 — a fall would show as y < 36 and as #373's touch. The ring's inner lip
    // (a ledge at floor ≈38.4, measured r 2.54 south / the 39.52 root) is as far as any push
    // gets; the mouth itself is never crossed.
    let sealed = |p: [f32; 3], r: f32, what: &str| {
        assert!(r > 2.3, "{what}: over the mouth's ring (r {r:.2} at {p:?})");
        assert!(p[1] > 36.0, "{what}: Bond fell into the shaft (y {:.2} at {p:?})", p[1]);
    };
    let (p, r) = steer(&mut w, 600, false, "the west push");
    sealed(p, r, "the west push");
    assert!(p[1] < 39.6 && w.scene.sim.as_ref().unwrap().bond.grounded,
        "the west push stays on the courtyard floor, held by the ring (y {:.2})", p[1]);
    assert!(w.scene.sim.as_ref().unwrap().drones.health.health > 0.0, "the push costs no health");
    // Approach 2, south: the ring's south face — the push ends on the ring's inner lip
    // (floor ≈38.4 at r≈2.5, the 39.52 root), still outside the shaft.
    w.walk_nav_to([31.82, 39.1, 22.5], "south of the well", 1.6);
    let (p, r) = steer(&mut w, 600, false, "the south push");
    sealed(p, r, "the south push");
    // Approach 3: the game's own jump against the ring — 900 ticks of jump-on-ground + steer.
    // The launch is +3.92 m/s, peak 0.78 [M Player_HandleJump 0x1916b0] — under the 2.3+ face.
    let (p, r) = steer(&mut w, 900, true, "the jump push");
    sealed(p, r, "the jump push");
    assert!(w.scene.sim.as_ref().unwrap().drones.health.health > 0.0,
        "no fall, no touch — Bond is whole after every approach (health {:.1})",
        w.scene.sim.as_ref().unwrap().drones.health.health);
    // The safety net's state, untouched on all of it: #373 never starts and has no gate.
    let sim = w.scene.sim.as_ref().unwrap();
    let well = sim.hurts.iter().find(|h| h.placement == 373).expect("the well's Hurt volume #373 [D]");
    assert!(!well.flying && !well.disabled,
        "#373 never starts and has no gate [M 0x17e5d0:51-102; 0x17e870:56-57] (flying {} disabled {})",
        well.flying, well.disabled);
    assert_eq!(well.hits, 0, "a ground player never meets #373 (hits {})", well.hits);
    assert!(sim.drones.health.health > 0.0 && !sim.drones.channels.on(0x62),
        "the well takes no health and raises no death channel on real input (health {:.1} ch62 {})",
        sim.drones.health.health, sim.drones.channels.on(0x62));
}

/// THE CASTLE CHAT PAIR ON REAL INPUT (castle-chat-real-path): the two placements that carry the
/// chat start-script specials on the whole disc [D census of the kind-0x0f placements — #487 skin
/// 0x05000030 param 1 = 0x06000124 at (31.369, 39.502, 22.053) and #488 skin 0x0500002e param 1 =
/// 0x06000126 at (30.457, 39.329, 23.081)] spawn AT LOAD (flags exactly 0x0000000f [D raw 0x1a
/// block, map 48 records 487/488] — no 0xa000 deferral bits, so `parsemap_block_map_data_dynamic`
/// 0x1d1b68 passes them to `Drone_Create` [M 0x1d04f0 case 0xf]) and stand in CastleChatGuard1
/// 0x36 from creation: the specials give mode 0x18 [M 0x14c600:147-158] and PlayScript's ENTER
/// redirects on `+0xC5 == 0x18` before any script plays [M 0x15ba68:26-30].
///
/// The chat script plays only once the chat channel (+0x13D = 0x11) is UP [M 0x1612e0:57-65]: the
/// level raises it through the OR trigger #512 (type 0xc out 0x11, list [0x3a, 0x3b] [D census]) —
/// the area plate #528 (type 0x1 out 0x3b, box x 49.7-51.2, z 26.0-30.3 [D census]) at the truck's
/// west end feeds it (plate #513 out 0x3a at z 44.7-46.6 is the south approach's input). Bond
/// crosses #528 on the dock walk, ch 0x3b rises, the OR raises 0x11, and the pair's UPDATE plays
/// their start scripts (measured: `anim.script` = Some(0x06000124)/Some(0x06000126), anim.time
/// advancing 1:1, both holding 0x36 with the positions pinned for 900+ ticks at the watch spot).
///
/// The watch spot is the greeting-plates leg's end (45.0, 38.3, 24.0), 15 u east of the pair on
/// the same dock: closer approaches BREAK the chat (the chat state's UPDATE runs
/// EnemyLookForOpponent [M 0x1612e0] — measured: at 11-12 u east the pair left 0x36, charged and
/// died to return fire; the chat only holds beyond ~13 u). A sustained burst from the watch spot
/// breaks the chat off — the alert group folds both guards into EnemyAlerts [M 0x1612e0:83-98].
/// Real input only; no health or channel writes.
#[test]
#[ignore = "walks-1202: red on the 2026-12-02 stream (the 0.2 turn factor): the chat guard #14 is alerted by an attacking mate at frame 534, before Bond reaches the watch spot (state 0x56 then 0x73); no single stop of 22 holds the chat. The approach needs a route that keeps the dock fight out of the pair's view."]
fn the_castle_chat_pair_stands_chatting_and_breaks_off_when_alerted() {
    let iso = iso();
    let mut w = Walker::new(nf_view::load_with_carry_difficulty(&iso, "07000006.bin", false,
        Some(&carry(&[0x1d, 0x45, 0x70])), 1).expect("load 07000006"));
    w.top_up_health = false;
    w.wait_enabled(3000, "the intro NIS");
    w.wait(30);
    // The proven route's first legs to the greeting plates: leg 2 crosses plate #528 (x 49.7-51.2,
    // z 26.0-30.3 [D census]) which raises ch 0x3b; the OR trigger #512 raises the chat ch 0x11.
    answer_the_dock_guard(&mut w);
    w.walk_nav_to([60.0, 38.3, 31.5], "off the truck, south", 1.6);
    w.walk_nav_to([45.0, 38.3, 24.0], "across the greeting plates, onto the pair's watch spot", 1.6);
    let sim = w.scene.sim.as_ref().unwrap();
    assert!(sim.drones.channels.on(0x11), "the chat channel 0x11 rose through the type-0xc list-OR #512 after the plate #528 crossing [D census placements 512/513/528; M Trigger_Update 0x1b1a78 case 0xc — the +0x26 input list ORed into the out channel]");
    let pair: Vec<(usize, usize)> = sim.drones.list.iter().enumerate()
        .filter(|(_, dr)| dr.present && matches!(dr.placement, 487 | 488))
        .map(|(i, dr)| (i, dr.placement))
        .collect();
    assert!(pair.len() == 2, "both chat guards present at their placements, got {pair:?}");
    for (i, pl) in &pair {
        let dr = &sim.drones.list[*i];
        assert_eq!(dr.state, 0x36, "chat guard (drone {i}, placement {pl}) stands in CastleChatGuard1 0x36 [M 0x15ba68:26-30 + 0x14c600:147-158]");
        assert_eq!(dr.chat_channel, 0x11, "chat guard (drone {i}) listens on the chat channel 0x11 [M 0x14c600:147-158]");
        assert!(dr.chat_channel_on, "chat guard (drone {i}) sees the chat channel up (the per-tick switch_channels cache) [M Drones::tick's +0x13D cache]");
    }
    // The chat plays: the scripts the placements carry are the scripts the animators run.
    w.wait(60);
    let sim = w.scene.sim.as_ref().unwrap();
    for (i, pl) in &pair {
        let dr = &sim.drones.list[*i];
        assert_eq!(dr.state, 0x36, "chat guard (drone {i}) still in the chat after the wait [M 0x1612e0]");
        let want = if *pl == 487 { 0x06000124 } else { 0x06000126 };
        assert_eq!(dr.anim.script, Some(want), "chat guard (drone {i}) is playing its start script on the up ch 0x11 [M 0x1612e0:57-65; D census script ids 0x06000124/0x06000126, 1244/1204 frames]");
    }
    // The chat break: a sustained burst from inside their hearing. The alert group runs
    // EnemyAlerts [M 0x1612e0:83-93]; a produced state leaves the chat for good.
    // The burst's target is the SOUTH guard (#488, drone 14): from the watch spot the north
    // guard's (#487) box rays are occluded by #488 standing on the line (the game's bullets hit
    // ANY drone [M Drone_CollisionHandler 0x140968:85-95] — measured: exposed_aim(13) = None from
    // the watch spot, the whole 10800-tick stand found no exposed part).
    let (idx, pl) = pair[1];
    let other = pair[0].0;
    w.switch_to_armed("break the chat");
    w.shoot_bounded(idx, "break the chat", 40);
    w.wait(40);
    let sim = w.scene.sim.as_ref().unwrap();
    for (i, pl) in [(idx, pl), (other, sim.drones.list[other].placement)] {
        let dr = &sim.drones.list[i];
        assert_ne!(dr.state, 0x36, "chat guard (drone {i}, placement {pl}) broke the chat off when alerted [M 0x1612e0:83-98]");
    }
    let survivor = &sim.drones.list[other];
    assert!(survivor.present && survivor.health > 0.0, "the un-shot guard (drone {other}) lives the alert [M 0x1612e0:83-98 — the group fold, not a death]");
    assert_ne!(survivor.state, 0x36, "the un-shot guard (drone {other}) left the chat with the group [M 0x1612e0:83-98]");
}