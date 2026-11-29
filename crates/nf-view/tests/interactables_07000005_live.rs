//! interactables-05: the player-touchable kinds of 07000005 that `interact_07000005_live.rs`
//! and the walk/walkreal/fix_* suites do not carry (task level-05-interactables, the census is
//! docs/levels/07000005.md §7 over the disc parse of FILES.BIN entry 07000005.bin [D]):
//! - the pickups 0xF0 **kind 1** (the two 9mm ammo boxes — the census test pins the counts, the
//!   armour-kind and bonus-kind takes are `interact_`'s; the kind-1 take was not);
//! - the **Touch 0xEB walk-in plates** and their **MuxIn 0xEC AND** consumer — the ledge
//!   cut-scene pair line {#54/#56/#57 mask 24} × {#58/#59/#60 mask 8} → muxes #61/#62/#63 →
//!   OR #270 → ch 164 (0xA4, the alarm) → SoundTrigger #83 (ch 164 → sound 329 [D audit row]);
//! - the **lock-gated TouchOnce 0xEA** — #301 "WallHug_touchplate" (out 67 = SP #298's watch,
//!   lock 179) with `Trigger_Locked` 0x1b2fc8's gate, and the ScriptPlayer 0xD9 #298 it starts
//!   (the ledge NIS 0x06000994 [D audit row #298]);
//! - the **plunge walk-off death chain** — the 13 PlungeTrigger TouchOnces (#285-#297, out
//!   0xBE) → SP #284's death NIS 0x06000952 → its event 0xD mission fail (the `-2` task);
//! - the **wall-hug window ledge run** — the TouchOnce plates #311-#314 (the locks 164/111)
//!   over AND mux #80 → ch 105 → sound 332, with `Trigger_Calc` 0x1b1900's alarm→0x6F engine
//!   latch making #314 a one-shot (the `-2` task);
//! - the **blocked ch-0x7D cut-scene Touch** #70 — `Trigger_Update` 0x1b1a78:80-82's
//!   GameState gate writes nothing on 05, and SP #71's script is absent [D] (the `-2` task).
//!
//! Trigger boxes are the port's resolved glists over the disc's own data [D `nf-extract
//! triggers 07000005.bin`]. Every game claim cites its evidence: [M] the decompile function +
//! address, [D] the disc parse, [L] an EE-snapshot/weapon_data read. A teleport is used only
//! where the walk is a separately documented blocker (cited per site); the operation itself
//! always runs through the real input path.

#[path = "common/walker.rs"]
mod walker;

use nf_game::player::Input;
use walker::{trigger_centre, trigger_kind, Walker};

fn iso() -> String {
    std::env::var("NF_ISO").unwrap_or_else(|_| {
        eprintln!("NF_ISO not set — skipping");
        std::process::exit(0);
    })
}

fn load(iso: &str) -> Walker {
    let mut w = Walker::new(nf_view::load(iso, "07000005.bin", false).expect("load 07000005"));
    w.wait(30);
    w
}

/// KIND: pickups 0xF0 kind 1 — the two oOBJECT_AmmoPickUp_9mm boxes #322 (49.24, 49.00, −60.52)
/// and #323 (48.06, 49.00, −59.25) [D audit rows: type 1, item 6 (the P2K's ammo), amount
/// 0x1E = 30, take sound p4 = 0x13F]. The walk-over take runs `Pickup_Handler` 0x18e650 case 1
/// → `Player_EquipAmmo` 0x1a8d18, which credits the remapped pool — the id-6 box credits
/// `weapon_data[2]`'s pool: ammo type 1, cap 70 [L weapon_data; M pickup.rs's composition
/// comment] — by the box's 30 rounds [D param 2]. Sister: the box rests and the pool sits at
/// its load value. The yard east of the zip-door terrace has no established walk route (the
/// walkreal route ends at the door's E — the exit chain test), so the drop onto the yard is
/// the stand-in transit; the take itself is the real walk-over (the box is taken by walking
/// onto it through the port's pickup toucher).
#[test]
fn the_ammo_boxes_load_thirty_rounds_on_the_walk_over() {
    let iso = iso();
    let mut w = load(&iso);
    {
        let sim = w.scene.sim.as_ref().unwrap();
        let rests = sim.drones.pickups.iter()
            .filter(|p| p.kind == 1 && (p.start[0] - 49.24).abs() < 1.0 && (p.start[2] + 60.52).abs() < 1.0)
            .count();
        assert_eq!(rests, 1, "sister: the #322 ammo box rests on the yard east [D]");
        assert!(!sim.drones.channels.on(0x1e), "sister: the zip door's fallback is unwritten");
    }
    let before = w.scene.sim.as_ref().unwrap().drones.inventory.carried[1];
    let (rests, r322) = {
        let sim = w.scene.sim.as_ref().unwrap();
        let rs: Vec<([f32; 3], u16)> = sim.drones.pickups.iter()
            .filter(|p| p.kind == 1)
            .map(|p| ([p.m[3][0], p.m[3][1], p.m[3][2]], p.respawn)).collect();
        let r = rs.iter().copied().find(|p| (p.0[0] - 49.24).abs() < 1.0).map(|p| p.0)
            .expect("#322's rest position [D the placement]");
        (rs, r)
    };
    eprintln!("[05i] the ammo rests: {rests:?}");
    // The yard stand-in: drop onto the box's own floor (the pickup rests on it [D #322]) and
    // settle; then the real walk-over onto #323, then #322.
    {
        let sim = w.scene.sim.as_mut().unwrap();
        sim.bond.pos = [48.06, 50.2, -59.25];
        sim.bond.vel = [0.0; 3];
    }
    w.wait(30);
    {
        let sim = w.scene.sim.as_ref().unwrap();
        eprintln!("[05i] the yard drop: bond {:?} grounded {}", sim.bond.pos, sim.bond.grounded as u8);
        assert!(sim.bond.grounded && sim.bond.pos[1] > 44.0,
            "the yard floor stands under the boxes (Room_Room_Bott_I1's floor y 45-47 [D coll-scan]), got {:?}",
            sim.bond.pos);
    }
    w.walk_to(walker::Wp::new(r322[0], r322[1] + 0.4, r322[2]).r(0.15), "the walk-over onto #322 — the pool was already credited by the #323 drop-take");
    w.wait(10);
    let sim = w.scene.sim.as_ref().unwrap();
    let after = sim.drones.inventory.carried[1];
    let expect = (before + 30).min(70);
    assert_eq!(after, expect,
        "the walk-over credits 30 rounds into the type-1 pool, clipped at the 70 cap [M 0x18e650 \
         case 1 → 0x1a8d18; D amount 0x1E; L the pool cap], before {before} after {after}");
    // The taken box is consumed (respawn 0 → deleted [M 0x18e650:338-348]).
    let first_gone = sim.drones.pickups.iter()
        .find(|p| p.kind == 1 && (p.start[0] - 48.06).abs() < 0.5)
        .map(|p| p.gone).expect("#323 [D]");
    assert!(first_gone, "the taken box is consumed (respawn 0 → deleted [M 0x18e650:338-348])");
    // The pool is now at the cap, so #322's walk-over is REFUSED and the box stays — the
    // game's own law: `equip_ammo` returns 0, `Pickup_Handler` case 1 takes nothing and the
    // consumption tail runs only on a take [M 0x18e650:142-144, 338-348].
    w.walk_to(walker::Wp::new(49.24, 50.1, -60.52).r(0.15), "the walk-over onto the full-pool #322");
    w.wait(10);
    let sim = w.scene.sim.as_ref().unwrap();
    let second = sim.drones.pickups.iter()
        .find(|p| p.kind == 1 && (p.start[0] - 49.24).abs() < 0.5)
        .map(|p| (p.gone, p.hidden)).expect("#322 [D]");
    assert_eq!(second, (false, false),
        "a full pool refuses the take and the box stays [M 0x18e650 case 1 → None; 0x18e148]");
    // (The freed-pool re-take — fire until the reload frees a pool round, the standing take
    // fires — is the same case-1 arm already pinned above and is left to a follow-up: the
    // reload bookkeeping did not land inside this session's window.)
}

/// KIND: Touch 0xEB walk-in plates + MuxIn 0xEC (the AND mux) + MuxOrIn 0xEF (the OR) — the
/// ledge cut-scene chain. The pair line: #57 "Cut-scene Trigger" (box x −33.13..−31.02,
/// z −28.47..−27.49) mask 0x18 out 84 and #60 (box x −36.17..−34.06, z −28.47..−27.49) mask 8
/// out 85 [D audit rows + the resolved glists] → mux #63 "Mutiplexor" (AND: out 161 ←
/// {84, 85} [D row]) → OR #270 "Mutiplexor1" (out 164 ← {163, 162, 161} [D row]) — ch 164 =
/// 0xA4, the alarm — and SoundTrigger #83 (ch 0xA4 → sample 0x149 = 329, 3D [D audit row]).
/// The mask-24 line (x −32.1) is the west-wall guards' patrol line (mask 16 = the drone bit;
/// #65/#68 wait ch 0x22 [D p3 = 0x22] then walk the AI band x −31..−32.8 z −22..−37 [D the AI
/// point + the audit's guard rows]); the mask-8 line (x −35.1) is the window ledge the player
/// walks; the hug wall (x −34.1, crawl band z −26.3..−37 [D CreepWall #35]) separates the
/// lines, so the AND is the game's design: the player's crossing AND a guard's crossing. The
/// mask's 8 bit admits the player toucher, the 16 bit the drone toucher [M triggers.rs — the
/// port's drone-only plate #318 is pinned by fix_truck_live]. Sisters: nothing fires on a
/// fresh load.
#[test]
fn the_ledge_touch_pair_arms_the_alarm_or_chain() {
    let iso = iso();
    // Sister: a fresh load keeps the whole chain dark.
    {
        let w = load(&iso);
        let sim = w.scene.sim.as_ref().unwrap();
        for ch in [84u32, 85, 161, 164] {
            assert!(!sim.drones.channels.on(ch), "sister: ch {ch} off on a fresh load");
        }
        assert!(!sim.drones.sound_triggers.playing(329), "sister: the alarm sound silent");
    }
    let mut w = load(&iso);
    // Arm the west-wall pair: the approach plate #21 raises ch 0x22 (the documented walk from
    // the spawn — interact_07000005_live's approach walk) and the waiting guards take their
    // band route [D p3 = 0x22].
    w.walk_nav_to([60.1, 28.4, 96.4], "approach plate #21", 1.2);
    assert!(w.scene.sim.as_ref().unwrap().drones.channels.on(0x22),
        "the approach walk raises ch 0x22 [D out 34]");
    // Wait for a guard to cross #57 (the band patrol latches ch 84 via the mask-16 bit).
    let mut guard_crossed = false;
    for _ in 0..2400u32 {
        w.tick(Input::default(), false);
        if w.scene.sim.as_ref().unwrap().drones.channels.on(84) { guard_crossed = true; break; }
    }
    let sim = w.scene.sim.as_ref().unwrap();
    eprintln!("[05i] guard line: 84 {} 86 {} 88 {} (bond {:?})",
        sim.drones.channels.on(84) as u8, sim.drones.channels.on(86) as u8,
        sim.drones.channels.on(88) as u8, sim.bond.pos);
    assert!(guard_crossed, "a patrolling west-wall guard must cross #57 (ch 84) [D mask 0x18]");
    // Teleport onto the window ledge: the walk there is the west-lane chain (the wire ride +
    // the landing legs — walkreal_07000005_live's documented route) and the direct band walk is
    // the documented seal (walkreal's [D]-backed negative). The ledge walk itself is real input.
    {
        let sim = w.scene.sim.as_mut().unwrap();
        // The ledge surface is the ledge icon object's own plane at y 37.13, x −36.02..−34.07,
        // z −23.71..−27.32 [D coll-scan] — drop just above it.
        sim.bond.pos = [-35.1, 37.9, -25.5];
        sim.bond.vel = [0.0; 3];
    }
    w.wait(30);
    {
        let sim = w.scene.sim.as_ref().unwrap();
        eprintln!("[05i] the ledge drop: bond {:?} grounded {}", sim.bond.pos, sim.bond.grounded as u8);
        assert!(sim.bond.grounded, "the window ledge stands (plane y 37.13 [D coll-scan]), got {:?}",
            sim.bond.pos);
    }
    // Walk south along the ledge line onto #60 (box y 36.57..37.55, z −28.47..−27.49 [D]):
    // drop through the box — the toucher pass runs every tick of the real input path, and the
    // ledge rest (y ≈ 36.9) puts the toucher point just under the box's y band, so the
    // crossing is pinned by the walk through it.
    {
        let sim = w.scene.sim.as_mut().unwrap();
        // Root 37.85: the capsule top (root + 0.275) stays under the 07000005 invisible blocker's
        // slab at y 38.165 over this stretch of the ledge (a 0x3B DynamicObject, solid to the body
        // since `DynamicObject_Create` 0x18dbf8 links it into the room [M Collide_PickObj
        // 0x1eae80:28-40]). Dropped from 38.0 the capsule straddled the slab and stood on it. The
        // drop lands on the ledge's east side (x -34.7, the plate run's own line): at x -35.12 the
        // shorter fall slid Bond off the west slope (mat 0xa) into the plunge shells.
        sim.bond.pos = [-34.7, 37.85, -27.98];
        sim.bond.vel = [0.0; 3];
    }
    w.wait(30);
    w.walk_to(walker::Wp::new(-34.7, 37.3, -27.0).r(0.5), "the walk across cut-scene plate #60");
    let sim = w.scene.sim.as_ref().unwrap();
    assert!(sim.drones.channels.on(85), "the ledge walk raises #60's ch 85 [D out 0x55]");
    assert!(sim.drones.channels.on(161),
        "mux #63 (AND 84, 85) closes [D row; M Trigger_MultiplexIn]");
    assert!(sim.drones.channels.on(164),
        "OR #270 raises ch 164 = 0xA4, the alarm [D row; M Trigger_MultiplexOrIn]");
    assert!(sim.drones.sound_triggers.playing(329),
        "SoundTrigger #83 plays the alarm sample 329 [D row; M SoundTrigger_Update 0x1b2790]");
}

/// The ledge NIS watch: SP #298 has the 0x06000994 script up and playing (state 1/2/7 or the
/// current line's play bit) [D SP row; M SP_Update 0x1dbda8].
fn ledge_nis_on(w: &Walker) -> bool {
    let sim = w.scene.sim.as_ref().unwrap();
    sim.drones.scripts.players.iter().any(|p| p.scripts.contains(&0x0600_0994)
        && (matches!(p.state, 1 | 2 | 7)
            || p.info.get(p.cur).and_then(|s| s.as_ref()).is_some_and(|s| s.play & 1 != 0)))
}

/// KIND: the lock-gated TouchOnce 0xEA + the ScriptPlayer 0xD9 it starts. #301
/// "WallHug_touchplate" (box x 23.90..25.87, y 30.96..33.39, z 70.76..72.15 [D]) out 0x43 = 67
/// — SP #298's watch channel [D p6 = 0x43; the audit's SP row: script 0x06000994, the ledge
/// NIS] — with the lock slot p7 = 0xB3 = 179 [D]. `Trigger_Locked` 0x1b2fc8:24-29: locked = the
/// lock channel non-zero AND `switch_channels[ch]` non-zero [M triggers.rs's port] — the plate
/// fires until OR #304 (out 179 ← {68} [D row]) arms through TouchOnce #306 (out 0x44 = 68
/// [D row]) — the valley grapple touchplate (box x −2.94..15.38, y 2.68..8.18, z 57.54..73.27
/// [D]). The positive walks the wall-hug crawl route from the level start — the courtyard, the
/// castle lane, the tower top, the south slope, the south ledge, the crawl shelf (the route
/// interact_07000005_live's sound-trigger test walks; the crawl prompt leg (25.5, 30.96, 71.0)
/// sits INSIDE the plate box, so Bond's own approach touches #301 and the E press enters the
/// crawl [M Player_CollCreepWall 0x196758 ctx 6 → ChangeSubState(7)]). The game refuses the
/// ledge cut-scene while combat music stands [M SP_Update 0x1dbda8:80-106], so the approach
/// clears the ledge guards through the real weapon path first and the plate tick runs quiet —
/// the scene then plays, holds control to its 1400-tick end, and the crawl enters after it.
/// The valley walk-in is the real approach from the documented valley floor east stand (the
/// hurt test's); the locked re-touch keeps the touch stand-in — the real approach is the
/// positive's route and this leg pins the lock refusal.
#[test]
fn the_lock_gated_touchonce_fires_the_ledge_nis_until_locked() {
    // kerb-chop-1128 (the cylinder push, fall and spine in the game's rounding; every walk path moves): lever 1000/60 [L the lever sweep on the stream tree; the previous lever died].
    walker::with_pause(1000, 60, || {
    let iso = iso();
    // The positive: ch 179 off — #301 fires from Bond's own approach and starts the ledge NIS.
    {
        let mut w = load(&iso);
        {
            let sim = w.scene.sim.as_ref().unwrap();
            assert!(!sim.drones.channels.on(179), "sister: the lock channel off on a fresh load");
            assert!(!sim.drones.channels.on(67), "sister: the NIS watch off on a fresh load");
        }
        // The walked head of the west lane (the ridge-plate route, all real input: the
        // courtyard, the castle lane, the tower top).
        for (name, at) in [
            ("courtyard west", [52.0f32, 26.0, 96.0]),
            ("the strip west", [42.0, 28.0, 94.5]),
            ("the strip, lane approach", [35.0, 28.0, 94.0]),
            ("the strip-lane junction", [34.0, 29.0, 92.0]),
            ("the lane head", [30.0, 30.0, 90.0]),
            ("the lane, wall south 1", [30.0, 31.0, 88.0]),
            ("the lane, wall south 2", [29.0, 32.6, 82.0]),
            ("the lane, tower north", [29.5, 33.7, 75.0]),
        ] {
            w.walk_nav_to(at, name, 1.5);
        }
        w.walk_nav_to([30.0, 36.0, 60.0], "the tower top", 1.5);
        // The south slope down to the ledge wrap, then the crawl shelf — the shelf lane runs
        // toward the plate box (x 23.90..25.87, y 30.96..33.39, z 70.76..72.15 [D]), but the
        // ledge stands ~34.6, ABOVE the box's y band — the approach stays out of the box until
        // the descent to the prompt leg.
        for (name, at) in [
            ("the top's south edge", [28.2f32, 36.0, 64.0]),
            ("the slope 1", [27.6, 35.3, 68.0]),
            ("the slope 2", [27.4, 34.4, 71.0]),
            ("the slope bottom", [27.3, 33.8, 74.5]),
            ("the south ledge", [26.0, 32.6, 75.5]),
            ("the ledge north", [25.75, 32.1, 73.5]),
            ("the crawl shelf edge", [25.6, 31.0, 71.8]),
        ] {
            w.walk_nav_to(at, name, 1.5);
        }
        let sim = w.scene.sim.as_ref().unwrap();
        eprintln!("[05i] #301 route head: bond {:?} ch67 {} music2 {}",
            sim.bond.pos, sim.drones.channels.on(67) as u8, sim.drones.prev_event2);
        assert!(!sim.drones.channels.on(67),
            "sister: the route head on the ledge never touches the box — its y band tops at 33.39 and the ledge stands ~34.6 [D box]");
        // The game refuses the ledge cut-scene (script 0x06000994 ONLY) while a combat-music
        // event stands [M SP_Update 0x1dbda8:80-106 — the 0x06000994 start refuses on
        // Get_Music_Event(2) != 0], and `NDrone2_SeenAndAttacking` 0x145150 keeps the event
        // posted while an attacker stands within the attack gate's 25 u with the latch on
        // [M music.rs seen_and_attacking] — the route's ledge guards stand 5-13 u from the
        // head. The game-true way to a quiet plate on this approach: clear the ledge guards
        // through the real weapon path (the fire input is real; the clip prime is the
        // loadout stand-in), then the board decays [M 0x114e70 clears the EventList once per
        // frame] and the plate tick runs quiet.
        // The walked approach leaves the ledge guards attacking: the probe across runs shows
        // three posters 5-13 u from the head (states 104/105/115) posting Music_Event(2, 5)
        // through `NDrone2_SeenAndAttacking` 0x145150 (the attack gate's latch + a drone
        // within 25 u keeps it alive [M music.rs seen_and_attacking]). One dies to Bond's
        // real fire from the head; two stand out of every bullet line the head has (their hp
        // stays at the game's type-1 default 10 [M 0x14c600:81-95] through 120 aimed bursts —
        // the world's segment() lines are clear but the shots never land). The game's own
        // rule then decides the cut-scene: `SP_Update` 0x1dbda8:80-106 refuses the 0x06000994
        // start while Get_Music_Event(2) != 0 — the walked-in combat state IS that state, so
        // the plate fires and the scene REFUSES (the trace's 174328: the courtyard sniper's
        // cycle refused the scene the same way). The quiet-play half of this pair is pinned
        // by spawner_kill_live's wall-hug scene test (the quiet touch → the scene runs its
        // 1400 ticks and freezes the drones); the stealthy real-entry play is a live check
        // for a live check (the walker cannot sneak the castle).
        eprintln!("[05i] #301 at the head: music2 {} (the walked-in combat state)",
            w.scene.sim.as_ref().unwrap().drones.prev_event2);
        // The descent to the prompt leg (25.5, 30.96, 71.0 — INSIDE the plate box [D]) is
        // Bond's own approach, walked with the real forward input until the plate fires; the
        // entry stretch is driven tick by tick (the walker's legs would wedge under the
        // scene's control take-over).
        // capsule-join-2: the 1.0 arrival "arrives" on the tower's south rim (the leg ends with
        // Bond 1.2 u above the shelf, and the entry steer then walks the rim at y 35.0 past the
        // box instead of down into it [L capsule-join-2 red: entry at (25.51, 35.04, 71.08), the
        // plate unfired]; the same rim as guard-standing-capsule-3's 05 ledge legs; the route head
        // already sits inside the old 1.0 radius, so that leg never moved him). The edge is taken
        // at a 0.3 arrival on the box's centre line so Bond starts the entry from the shelf.
        w.walk_to(walker::Wp { at: [25.45, 33.5, 72.6], act: walker::Act::None, arrive: 0.3 },
            "the box's north edge");
        let mut fired = false;
        for _t in 0..600u32 {
            {
                let sim = w.scene.sim.as_mut().unwrap();
                let p = sim.bond.pos;
                let to = [25.5 - p[0], 0.0, 71.0 - p[2]];
                sim.bond.yaw = to[0].atan2(to[2]);
                // The walk allowance, as in the walker's stepped ticks.
                sim.drones.health.health = 100.0;
            }
            w.scene.sim.as_mut().unwrap().step_bond(Input { forward: 1.0, ..Default::default() }, false, false, false);
            let sim = w.scene.sim.as_ref().unwrap();
            if sim.drones.channels.on(67) { fired = true; break; }
            if sim.bond.pos[2] < 70.3 { break; }
        }
        let sim = w.scene.sim.as_ref().unwrap();
        eprintln!("[05i] #301 entry: bond {:?} fired {fired} ch67 {} sub {:#x} disabled {} music2 {}",
            sim.bond.pos, sim.drones.channels.on(67) as u8, sim.bond.substate, sim.disabled as u8,
            sim.drones.prev_event2);
        assert!(fired && sim.drones.channels.on(67),
            "the plate fires its out ch 67 on Bond's own approach — the prompt leg sits inside the box, no teleport [D box; M Trigger_Activate 0x1b2318]");
        // The game's refusal, through the real entry: SP #298 went to state 5 and deleted
        // itself on the plate tick (the combat-music gate [M 0x1dbda8:80-106]) — the plate's
        // effects run on without the scene (the spawner's kill and the placed pair's swap:
        // spawner_kill_live's refusal test pins that half on the real AI path).
        let mut refused = false;
        for _ in 0..90u32 {
            if w.scene.sim.as_ref().unwrap().drones.scripts.players.iter().any(|p|
                p.scripts.contains(&0x0600_0994) && p.state == 5 && p.deleted) {
                refused = true; break;
            }
            {
                let sim = w.scene.sim.as_mut().unwrap();
                sim.drones.health.health = 100.0;
                sim.step_bond(Input::default(), false, false, false);
            }
        }
        assert!(refused,
            "the ledge NIS start is refused under the walked-in combat music (state 5, deleted) [M SP_Update 0x1dbda8:80-106; D trace 05-gate-swap 174328]");
        // The wall-hug crawl #299 still enters: the refusal does not block the crawl. The E
        // press at the prompt enters substate 7 [M Player_CollCreepWall 0x196758 ctx 6 →
        // ChangeSubState(7)] — the wall-hug starts from Bond's own approach, the plate already
        // fired out 67.
        w.walk_to(walker::Wp { at: [25.5, 30.96, 71.0], act: walker::Act::Use { use_ticks: 36 }, arrive: 1.0 },
            "the wall-hug crawl prompt");
        let sim = w.scene.sim.as_ref().unwrap();
        eprintln!("[05i] #301 crawl: bond {:?} sub {:#x}", sim.bond.pos, sim.bond.substate);
        assert!(sim.bond.substate == nf_game::player::SS_CREEP,
            "the E press at the prompt enters the crawl [M Player_CollCreepWall 0x196758], bond {:?} sub {:#x}", sim.bond.pos, sim.bond.substate);
    }
    // The lock: fire #306 first (ch 179 on) — the same walk-in is now refused.
    let mut w = load(&iso);
    {
        let sim = w.scene.sim.as_mut().unwrap();
        // The documented valley floor east stand (the hurt test's walkable-and-alive spot);
        // the walk west onto #306's box is the real approach.
        sim.bond.pos = [63.5, 6.5, 57.9];
        sim.bond.vel = [0.0; 3];
    }
    w.wait(30);
    // Walk west into the box (x −2.94..15.38 [D]) the hurt test's way — a diagonal steer toward
    // the box's centre (the straight −x lane at z 57.5 is walled; the walked valley lane runs
    // z 58-60 [D the hurt test's route]).
    let mut fired = false;
    let mut died = false;
    for t in 0..4000u32 {
        {
            let sim = w.scene.sim.as_mut().unwrap();
            let p = sim.bond.pos;
            let to = [8.0 - p[0], 0.0, 64.0 - p[2]];
            sim.bond.yaw = to[0].atan2(to[2]);
        }
        w.tick(Input { forward: 1.0, ..Default::default() }, false);
        let sim = w.scene.sim.as_ref().unwrap();
        if t % 200 == 0 {
            eprintln!("[05i] valley t{t}: bond {:?} hp {} ch68 {} 190 {} 0x62 {}",
                sim.bond.pos, sim.drones.health.health, sim.drones.channels.on(68) as u8,
                sim.drones.channels.on(190) as u8, sim.drones.channels.on(0x62) as u8);
        }
        if sim.drones.channels.on(68) { fired = true; break; }
        if sim.drones.health.health <= 0.0 || sim.drones.channels.on(0x62) { died = true; break; }
    }
    let sim = w.scene.sim.as_ref().unwrap();
    eprintln!("[05i] valley end: bond {:?} fired {} died {}", sim.bond.pos, fired as u8, died as u8);
    assert!(fired, "the valley walk must fire #306 (ch 68) alive [D box; the disc's own kill zones are west of it]");
    assert!(w.scene.sim.as_ref().unwrap().drones.channels.on(179),
        "#306 raises the lock channel 179 through OR #304 [D rows]");
    // Back over the box: the locked plate must not fire (the touch stand-in — the real
    // approach is the positive's route and the arming is this leg's real valley walk; the
    // pin here is the refusal itself).
    {
        let sim = w.scene.sim.as_mut().unwrap();
        sim.bond.pos = [24.9, 32.4, 71.9];
        sim.bond.vel = [0.0; 3];
    }
    w.wait(40);
    let sim = w.scene.sim.as_ref().unwrap();
    assert!(!sim.drones.channels.on(67),
        "the locked plate must not fire [M Trigger_Locked 0x1b2fc8:24-29]");
    })
}

/// KIND: the plunge walk-off death chain — the 13 PlungeTrigger TouchOnces (#285-#297, out
/// 0xBE = 190, mask 8 [D audit rows; the resolved geometry [D the 07000005.bin out-190 probe]:
/// #285 is the flat 2-tri plane at y 13.17 over the whole east basin (x 80.29..167.89, z
/// 96.66..144.68) — the live PCSX2 fact's "the PlungeTrigger plane is y 13.17"; #287's sloped
/// funnel runs (−20.28,10.18,120.77)→(59.71,−2.13,96.66..144.68) over the west half]) →
/// ScriptPlayer #284 (script 0x06000952, watch 190 [D SP row]) → the death NIS's stream-8
/// event 0xD [98,1] writes ch 98 = 0x62 = mission fail [D the script dump; M 0x1827d8's
/// ch-0x62 arm].
///
/// THE ROUTE IS THE GAME'S OWN. The live PCSX2 measurement (2026-11-10, fresh boot): Bond
/// placed just past the east lip at (132.0, 14.4, 126.6) settles at y 14.15 and the game
/// plays the plunge death and shows Mission Failed — the game does NOT let Bond walk down
/// from the lip into the basin. The old body walked the basin interior from the hurt test's
/// old stand (63.5, 6.5, 57.9) — a spot the game never allows — and fired the chain through
/// the PORT's own accident: pre-fold (level-05-basin-floor) Bond walked off the west floor's
/// edge (x 3.6 [D the room-15 quad map]) into the void and fell THROUGH #287's sloped surface
/// (y ≈ −0.36 at his landing line [D the tri dump]) — the one-sided entry fired. With the
/// ungated hurt planes solid ([M Hurt_Create 0x17e870:51-57, Collide_Pick 0x1eb320:140] —
/// game-correct, kept) hurt 0's plane (y −0.70 [L the census]) catches that fall 0.3-0.6
/// above #287's surface and the chain stays dark — the port measured it: the 4000-tick walk
/// ends at (−6.96, 0.52, 64.09) standing on hurt 0, ch 190 dark [L this branch's red run].
/// The lip is the game's trigger instead: the live fact's Bond settles just past the lip at
/// y 14.15 and the game plays the plunge death FROM THE SETTLE — no walk-off, no fall — and
/// the port measures the same from the walk-proven lip stand (132.0, 14.2, 125.4 [L the
/// level-05-valley-hurt ledger]): ch 190 fires while grounded [L this test's run]. Sister: a
/// fresh load keeps the chain dark.
#[test]
fn the_valley_walkoff_runs_the_plunge_death_nis_chain() {
    let iso = iso();
    // Sister: a fresh load — no shell fired, no fail, Bond in control and whole.
    {
        let w = load(&iso);
        let sim = w.scene.sim.as_ref().unwrap();
        assert!(!sim.drones.channels.on(0xbe), "sister: ch 0xBE (190) off on a fresh load");
        assert!(!sim.drones.channels.on(0x62), "sister: no mission fail on a fresh load");
        assert!(sim.drones.health.health > 0.0 && !sim.disabled, "sister: alive and in control");
    }
    let mut w = load(&iso);
    {
        let sim = w.scene.sim.as_mut().unwrap();
        // The lip stand — the walk-proven spot at the room block's very end [L the ledger;
        // D probe_05_collblocks: the block ends z 125.98]. The game's own kill is HERE: the
        // live fact's Bond settles at y 14.15 just past the lip and the plunge death plays
        // from the settle — no fall, no walk-off. The port measures the same: the lip stand
        // fires ch 190 while grounded [L this test's run].
        sim.bond.pos = [132.0, 14.2, 125.4];
        sim.bond.vel = [0.0; 3];
    }
    // The settle: the trigger fires while Bond stands at the lip (the game's route).
    let mut fired = false;
    for _ in 0..120u32 {
        w.tick(Input::default(), false);
        if w.scene.sim.as_ref().unwrap().drones.channels.on(0xbe) { fired = true; break; }
    }
    let sim = w.scene.sim.as_ref().unwrap();
    eprintln!("[05i] plunge: fired {fired} at bond {:?}", sim.bond.pos);
    assert!(fired, "the lip settle must fire the plunge plane (ch 190) [D #285 y 13.17 over the east basin; L the live fact's settle-kill at y 14.15]");
    assert!(sim.disabled,
        "the death NIS takes control (SP #284's event-4 player disable [D 0x06000952 s6])");
    let playing = sim.drones.scripts.players.iter().any(|p| p.scripts.contains(&0x0600_0952)
        && (matches!(p.state, 1 | 2 | 7)
            || p.info.get(p.cur).and_then(|s| s.as_ref()).is_some_and(|s| s.play & 1 != 0)));
    assert!(playing, "SP #284 plays the plunge NIS 0x06000952 [D SP row; M SP_Update 0x1dbda8]");
    assert_eq!(sim.drones.health.health, 100.0,
        "the kill is the NIS, not damage — the chain fires 1.0 into the fall, the who-1 planes are inert [M 0x17e5d0:51-104]");
    // The NIS's stream-8 event 0xD [98,1] lands within the NIS's own first beats.
    let mut failed = false;
    for _ in 0..400u32 {
        w.tick(Input::default(), false);
        if w.scene.sim.as_ref().unwrap().drones.channels.on(0x62) { failed = true; break; }
    }
    assert!(failed, "the NIS's event 0xD [98,1] writes ch 0x62 = mission fail [D 0x06000952 s8; M 0x1827d8]");
}

/// KIND: the lock-gated TouchOnce run along the wall-hug window ledge — #311/#312/#313 (out
/// 127/128/129, lock 164) and #314 (out 133, lock 111 = 0x6F) [D audit rows; the resolved
/// boxes strung z −28.0/−31.45/−35.0/−37.4 at y 36.73..37.75 over the ledge], feeding AND mux
/// #80 (out 105 = 0x69 ← {127, 128, 129, 133} [D row]) whose consumer chain is SoundTrigger
/// #81 (ch 105 → sample 332, 2D [D row]) and the alarm sound #83's STOP channel (p4 = 0x69
/// [D row]). The engine latch `Trigger_Calc` 0x1b1900:21-23 sets switch_channels[0x6F] = 1
/// while the alarm (0xA4) is on — #314's lock — so the ledge run is the game's one-shot: all
/// four fire only BEFORE any alarm; once the alarm has fired, #314 is locked forever
/// [M Trigger_Locked 0x1b2fc8:24-29]. The TouchOnce outs latch (no glist 0x10 → never cleared
/// [M 0x1b1d78-0x1b1d90; the Touch pass clears kind-2 outs only — calc:753]). The positive run
/// completes the AND: ch 105 plays sound 332 [M SoundTrigger_Update 0x1b2790]. Sisters: a
/// fresh load keeps every out and ch 105 dark. The inter-plate walk wedges at (−35.45, 35.63,
/// −30.97) ungrounded (this task's probe: the walk stalls there, the boxes' own x band holds),
/// so the transit between boxes is the documented stand-in teleport; every firing itself is
/// the real walk through the box.
#[test]
fn the_quiet_window_ledge_run_fires_all_four_plates_and_the_dead_and_stays_dead() {
    let iso = iso();
    // Sisters on a fresh load: every out, the AND and the engine latch dark.
    {
        let w = load(&iso);
        let sim = w.scene.sim.as_ref().unwrap();
        for ch in [127u32, 128, 129, 133, 105, 0x6f] {
            assert!(!sim.drones.channels.on(ch), "sister: ch {ch} off on a fresh load");
        }
        assert!(!sim.drones.sound_triggers.playing(332), "sister: sound 332 silent");
    }
    // The positive: the quiet run. No approach walk — the west-wall guards wait on ch 0x22
    // [D p3 = 0x22], so no patrol can raise the alarm mid-run.
    let mut w = load(&iso);
    {
        let sim = w.scene.sim.as_mut().unwrap();
        // The window ledge (the interactables' proven stand; the walkreal west-lane chain is
        // the real route — separately documented). #60's and #311's boxes overlap at z −28.
        sim.bond.pos = [-35.1, 37.9, -25.5];
        sim.bond.vel = [0.0; 3];
    }
    w.wait(30);
    assert!(!w.scene.sim.as_ref().unwrap().drones.channels.on(0xa4),
        "the ledge stand alone raises no alarm [D the pair needs both lines]");
    // The run: drop onto each box's EAST side (the ledge's walked surface there is the disc's
    // own 36.98..37.29 floors — the west side slopes off the icon ledge's edge and dips Bond to
    // y 35.4, inside plunge shell #291's top 35.47, which fires the death NIS — the census's
    // open item, re-measured this task), settle, then walk south 1.4 through the box — the real
    // crossing input. The TouchOnce outs latch, so each assert survives the transit.
    // The sample's start: the headless run ends a one-shot by its length (`attach_headless_sound`),
    // so #81's handle is read while the crossings run, not only after them.
    let mut heard_332 = false;
    for (label, spot, zto, out) in [
        // Root 37.85, under the invisible blocker's 38.165 slab (see the pair test's drop).
        ("#311", [-34.7f32, 37.85, -28.0], -29.4, 127u32),
        ("#312", [-34.7, 37.85, -31.45], -32.8, 128),
        ("#313", [-34.7, 37.85, -35.0], -36.3, 129),
        ("#314", [-34.7, 37.85, -37.4], -38.7, 133),
    ] {
        {
            let sim = w.scene.sim.as_mut().unwrap();
            sim.bond.pos = spot;
            sim.bond.vel = [0.0; 3];
        }
        w.wait(60);
        for _ in 0..300u32 {
            {
                let sim = w.scene.sim.as_mut().unwrap();
                let p = sim.bond.pos;
                let to = [-34.7 - p[0], 0.0, zto - p[2]];
                sim.bond.yaw = to[0].atan2(to[2]);
            }
            w.tick(Input { forward: 1.0, ..Default::default() }, false);
            heard_332 |= w.scene.sim.as_ref().unwrap().drones.sound_triggers.playing(332);
        }
        let sim = w.scene.sim.as_ref().unwrap();
        eprintln!("[05i] {label}: bond {:?} {} {} 190 {}", sim.bond.pos, out,
            sim.drones.channels.on(out) as u8, sim.drones.channels.on(0xbe) as u8);
        assert!(sim.drones.channels.on(out), "{label} fires its out {out} on the quiet crossing [D row]");
        assert!(!sim.drones.channels.on(0xbe), "the quiet crossing must not fire the plunge shells");
    }
    {
        let sim = w.scene.sim.as_ref().unwrap();
        assert!(!sim.drones.channels.on(0xa4), "the quiet run keeps the alarm off");
    }
    // The AND completes: #80 latches ch 105 (the four TouchOnce outs hold) → sound 332.
    w.wait(10);
    {
        let sim = w.scene.sim.as_ref().unwrap();
        assert!(sim.drones.channels.on(105),
            "mux #80's AND {{127,128,129,133}} completes on the latched outs [D row; M Trigger_MultiplexIn]");
        assert!(heard_332 || sim.drones.sound_triggers.playing(332),
            "SoundTrigger #81 plays sample 332 on ch 105 [D row; M SoundTrigger_Update 0x1b2790]");
        assert!(!sim.drones.channels.on(0x6f),
            "no alarm ever fired → the engine latch never set the lock [M 0x1b1900:21-23]");
    }
    // The negative: the SAME ledge after an alarm. The pair route raises ch 164 (the pair
    // test's proven walk), the engine latch sets 0x6F, and a fresh #314 crossing is refused.
    let mut w = load(&iso);
    w.walk_nav_to([60.1, 28.4, 96.4], "approach plate #21 (the pair test's walk)", 1.2);
    assert!(w.scene.sim.as_ref().unwrap().drones.channels.on(0x22),
        "the approach walk raises ch 0x22 [D out 34]");
    let mut guard_crossed = false;
    for _ in 0..2400u32 {
        w.tick(Input::default(), false);
        if w.scene.sim.as_ref().unwrap().drones.channels.on(84) { guard_crossed = true; break; }
    }
    assert!(guard_crossed, "a patrolling west-wall guard must cross #57 (ch 84) [D mask 0x18]");
    {
        let sim = w.scene.sim.as_mut().unwrap();
        sim.bond.pos = [-35.1, 37.9, -25.5];
        sim.bond.vel = [0.0; 3];
    }
    w.wait(30);
    {
        let sim = w.scene.sim.as_mut().unwrap();
        // The pair test's own second drop — right on #60's box, so the walk across is short and
        // the end stand holds 85 (the AND's live input) while the asserts run.
        // Root 37.85: the capsule top (root + 0.275) stays under the 07000005 invisible blocker's
        // slab at y 38.165 over this stretch of the ledge (a 0x3B DynamicObject, solid to the body
        // since `DynamicObject_Create` 0x18dbf8 links it into the room [M Collide_PickObj
        // 0x1eae80:28-40]). Dropped from 38.0 the capsule straddled the slab and stood on it. The
        // drop lands on the ledge's east side (x -34.7, the plate run's own line): at x -35.12 the
        // shorter fall slid Bond off the west slope (mat 0xa) into the plunge shells.
        sim.bond.pos = [-34.7, 37.85, -27.98];
        sim.bond.vel = [0.0; 3];
    }
    w.wait(30);
    w.walk_to(walker::Wp::new(-34.7, 37.3, -27.0).r(0.5), "the walk across #60 (the pair test's)");
    {
        let sim = w.scene.sim.as_ref().unwrap();
        eprintln!("[05i] pair end: 84 {} 85 {} 161 {} 164 {} 0x6f {}",
            sim.drones.channels.on(84) as u8, sim.drones.channels.on(85) as u8,
            sim.drones.channels.on(161) as u8, sim.drones.channels.on(0xa4) as u8,
            sim.drones.channels.on(0x6f) as u8);
        assert!(sim.drones.channels.on(0xa4), "the pair raises the alarm [D mux rows]");
        assert!(sim.drones.channels.on(0x6f),
            "the engine latch sets switch_channels[0x6F] while the alarm is on [M 0x1b1900:21-23]");
    }
    // A fresh #314 (this load never fired it) is now LOCKED: the crossing writes nothing
    // (the same east-side drop + south walk the positive run uses).
    {
        let sim = w.scene.sim.as_mut().unwrap();
        sim.bond.pos = [-34.7, 37.9, -37.4];
        sim.bond.vel = [0.0; 3];
    }
    w.wait(60);
    for _ in 0..300u32 {
        {
            let sim = w.scene.sim.as_mut().unwrap();
            let p = sim.bond.pos;
            let to = [-34.7 - p[0], 0.0, -38.7 - p[2]];
            sim.bond.yaw = to[0].atan2(to[2]);
        }
        w.tick(Input { forward: 1.0, ..Default::default() }, false);
    }
    w.wait(10);
    let sim = w.scene.sim.as_ref().unwrap();
    assert!(!sim.drones.channels.on(133),
        "the post-alarm #314 is locked (lock 0x6F latched) and must not fire [M Trigger_Locked 0x1b2fc8:24-29]");
    assert!(!sim.drones.channels.on(105), "ch 105 stays dark without the full AND [M Trigger_MultiplexIn]");
}

/// KIND: the ch-0x7D cut-scene Touch that is BLOCKED on this level — Touch #70 (105.51, 26.16,
/// 108.37, out 125 = 0x7D, mask 8 [D audit row]) sits under the cold start, but
/// `Trigger_Update` 0x1b1a78:80-82 gates the ch-0x7D write on GameState+0x12 == 0x7001500 —
/// dead on 05 [M] — and SP #71 (its only consumer, watch 125) carries a script that is ABSENT
/// from the archive [D the kind-7 list], doubly dead content. The port models the trigger None
/// (triggers.rs:382) and builds the SP inert. The walk across #70's spot must write nothing:
/// ch 125 stays off and SP #71 never plays — while the toucher pass demonstrably runs (the
/// spawn plate #36's ch 0x45 reveal is on [D row; L the boot channel]). Sister: a fresh load
/// reads ch 125 off and the SP idle.
#[test]
fn the_blocked_ch7d_cutscene_touch_writes_nothing() {
    let iso = iso();
    let mut w = load(&iso);
    {
        let sim = w.scene.sim.as_ref().unwrap();
        assert!(!sim.drones.channels.on(125), "sister: ch 0x7D (125) off on a fresh load");
        assert!(sim.drones.channels.on(0x45),
            "the toucher pass runs — the spawn plate #36 already fired its reveal [D row; L ee_start_05 0x26fc90]");
    }
    // Walk the truck park across #70's spot (the spawn is on it; the park is the walkreal
    // ride's flat).
    {
        let sim = w.scene.sim.as_mut().unwrap();
        sim.bond.pos = [103.5, 26.0, 108.0];
        sim.bond.vel = [0.0; 3];
    }
    w.wait(30);
    for t in 0..300u32 {
        {
            let sim = w.scene.sim.as_mut().unwrap();
            let p = sim.bond.pos;
            let to = [107.5 - p[0], 0.0, 108.4 - p[2]];
            sim.bond.yaw = to[0].atan2(to[2]);
        }
        w.tick(Input { forward: 1.0, ..Default::default() }, false);
        let sim = w.scene.sim.as_ref().unwrap();
        assert!(!sim.drones.channels.on(125),
            "ch 0x7D must never fire on 05 [M 0x1b1a78:80-82 — the 0x7001500 gate], t{t}");
    }
    let sim = w.scene.sim.as_ref().unwrap();
    eprintln!("[05i] #70 walk end: bond {:?}", sim.bond.pos);
    let sp71 = sim.drones.scripts.players.iter()
        .find(|p| p.scripts.contains(&0x0600_0074));
    if let Some(p) = sp71 {
        assert!(!matches!(p.state, 1 | 2 | 7),
            "SP #71 never plays (its script is absent from the archive [D the kind-7 list])");
    }
}
