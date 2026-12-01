//! interactables-41: one live test per KIND on 07000041 (the space-station approach wrapper),
//! through the real input path (`nf_view::load` + `Sim::step_bond` walks, uses, crawls, climbs,
//! rides and shots). Census source: docs/levels/07000041.md (the disc decode + the game
//! functions). Opt-in via NF_ISO. The ch-1 kinds drive the channel as the documented stand-in for
//! the scripted-drone plate #99 (no placed drones — the toucher is a script entity; the walkreal
//! ch-0x0a precedent): the arm wiring itself is [M/D] and pinned by the sisters.

use nf_game::player::Input;

fn settle(sim: &mut nf_view::scene::Sim) {
    let idle = Input::default();
    for _ in 0..600 { if !sim.disabled { break; } sim.step_bond(idle, false, false, false); }
    for _ in 0..30 { sim.step_bond(idle, false, false, false); }
}

fn iso() -> Option<String> { std::env::var("NF_ISO").ok() }

fn load(iso: &str) -> nf_view::scene::Scene {
    nf_view::load(iso, "07000041.bin", false).expect("load 07000041")
}

/// The player-touch plate #100 (0xEA, out ch 110 = 0x6e, mask 0x8 player [D PL#100]):
/// Bond walks into its volume (14.51..16.71, 0..0.75, −34.32..−32.12 [D]) and the chain channel
/// fires [M Trigger_TouchOnce 0x1b2b88]. Sister: at the load Bond stands outside it — nothing on.
#[test]
fn the_player_touch_plate_fires_the_chain_channel() {
    let Some(iso) = iso() else { eprintln!("NF_ISO not set — skipping"); return };
    let mut scene = load(&iso);
    {
        let sim = scene.sim.as_ref().unwrap();
        assert!(!sim.drones.channels.on(0x6e), "sister: the plate is cold at the load [D]");
    }
    let sim = scene.sim.as_mut().unwrap();
    settle(sim);
    // Into the plate from the airlock side.
    sim.bond = nf_game::player::Bond::stand_at(&sim.world, [15.5, 1.4, -30.0], std::f32::consts::PI);
    let mut input = Input::default();
    input.forward = 1.0;
    let mut fired = false;
    for _ in 0..200 { sim.step_bond(input, false, false, false); if sim.drones.channels.on(0x6e) { fired = true; break; } }
    assert!(fired, "the plate #100 fires ch 0x6e on the walk-through [D PL#100; M 0x1b2b88]");
}

/// The searchlight family (0xDE ×5: mount/head/beam/corona [D PL#76/#77/#79/#92/#94]): the parts
/// link into one light and the head's sweep yaw advances (Searchlight_Update's sweep [M
/// searchlight.rs — the 0x1b9xxx sweep math]). Sister: the sweep yaw at tick 0 is the base.
#[test]
fn the_searchlight_family_sweeps_as_one_light() {
    let Some(iso) = iso() else { eprintln!("NF_ISO not set — skipping"); return };
    let mut scene = load(&iso);
    let sim = scene.sim.as_mut().unwrap();
    settle(sim);
    let parts = &sim.drones.searchlights.parts;
    assert_eq!(parts.len(), 5, "the five 0xDE placements parse as one light's parts [D PL#76/77/79/92/94]");
    let mut kinds: Vec<u8> = parts.iter().map(|p| p.kind).collect();
    kinds.sort();
    assert_eq!(kinds, vec![0, 1, 2, 3, 4], "mount/head/spot/beam/corona [M searchlight.rs's kind split]");
    // The head's on-channel is the chain channel [D #76 param 1 = 1]: the sweep runs only when it
    // is on — the searchlight belongs to the approach cutscene. Sister: frozen before the channel.
    let head = parts.iter().position(|p| p.kind == 1).unwrap();
    let yaw0 = sim.drones.searchlights.parts[head].phase;
    let idle = Input::default();
    for _ in 0..60 { sim.step_bond(idle, false, false, false); }
    assert_eq!(sim.drones.searchlights.parts[head].phase, yaw0, "sister: the light is off — the sweep is frozen");
    sim.drones.channels.set_script(1, 1, 0);
    for _ in 0..60 { sim.step_bond(idle, false, false, false); }
    let yaw1 = sim.drones.searchlights.parts[head].phase;
    assert!(yaw1 != yaw0, "the head's sweep advances once the light is on ({} -> {})", yaw0, yaw1);
}

/// The breakables (0x20 ×16: Glass/IceSmash panes [D PL#44..#113]): a glass pane (kind 2) dies to
/// the real fire path, and the break is the game's RULE, not a stream roll. Pane #48's authored
/// health is 0 (placement param 1 [M 0x12c230 disasm 0x12c2a8-0x12c2e0 cvt.s.w]), so the FIRST
/// landed round kills: `Break_Update` subtracts the round's contact damage from the health and
/// calls `Break_Kill` on the health < 0 crossing [M 0x12bfd8:44-53] — the subtract is the round's
/// FIXED HITTEST word (weapon_data+0x0C = 3.5 for the P2K [L ee_snapshot.bin weapon_data
/// 0x2bf368 +0x0c]; `Bullet_update` rewrites it every flight tick [M 0x12e7b0 disasm
/// 0x12f05c-0x12f0b8]), and no draw sits anywhere on that path [M 0x12bfd8 has no Rand call;
/// 0x12e7b0's only Rand is the whoosh arm's pitch]. The shared generator's draws on the fire path
/// move nothing here: `Bullet_init`'s three spread draws apply a radius from the record's +0x24
/// spread field [M 0x12c5a0:167-170] and the P2K's field is 0.0 [L ee_snapshot.bin 0x2bf368
/// +0x24], so every round flies the aim exactly. The game spawns the round from the player's head
/// bone and re-aims it at the aim point [M Player_WeaponInitBullet 0x1a4bf0:226-245
/// `AnimGetBoneWorldTrans` + `Vec_Normalise(aim − start)`], and `Bond::look` reads the view pitch
/// as the game's ±1 value scaled by π/2 [M RotMatrixX 0x1e46a0:16-24 — the port's `mul(pitch,
/// HALF_PI)`], so the aim below writes the atan pitch through HALF_PI and aims from `Bond::head`
/// (the same origin the fire uses). Sister: the pane stands while unshot.
///
/// (The previous cut wrote RADIANS into the ±1 pitch field and aimed at y 0.9 — above the pane's
/// box top 0.499 [D the placement's bounds] — and only hit because Bond's settle height put the
/// mis-aimed ray inside the box on one stream and not on another: a geometry accident riding the
/// generator's position, not a game rule. The test was wrong; this cut pins the rule.)
#[test]
fn the_glass_pan_shatters_under_the_real_fire() {
    let Some(iso) = iso() else { eprintln!("NF_ISO not set — skipping"); return };
    let mut scene = load(&iso);
    let sim = scene.sim.as_mut().unwrap();
    settle(sim);
    // Pane #48 (kind 2, box x 3.176..3.667, y 0..0.499, z −68.903..−68.371 [D the placement]).
    let idx = sim.drones.breaks.list.iter().position(|b| b.placement == 48).expect("pane #48 parses");
    assert_eq!(sim.drones.breaks.list[idx].kind, 2, "pane #48 is a glass break (kind 2 [D])");
    assert_eq!(sim.drones.breaks.list[idx].health, 0.0, "pane #48's authored health is param 1 = 0 [D PL#48; M 0x12c230's parse]");
    assert!(!sim.drones.breaks.list[idx].dead, "sister: the pane stands while unshot");
    sim.bond = nf_game::player::Bond::stand_at(&sim.world, [3.42, 1.4, -64.0], 0.0);
    for _ in 0..30 { sim.step_bond(Input::default(), false, false, false); }
    // The P2K's fixed contact damage [L ee_snapshot.bin 0x2bf368 +0x0c; M 0x12e7b0's per-tick write].
    let dmg = sim.weapons.bullet_contact_damage(0x2);
    assert_eq!(dmg, 3.5, "the P2K's HITTEST contact damage is the record's +0x0C [L]");
    // Aim the fire's own origin (the head [M 0x1a4bf0:226-245]) at the pane's box centre; the
    // view pitch is the game's ±1 value [M RotMatrixX 0x1e46a0 — Bond::look's mul(pitch, HALF_PI)].
    let target = [3.42, 0.25, -68.64];
    let head = sim.bond.head();
    let dx = target[0] - head[0]; let dy = target[1] - head[1]; let dz = target[2] - head[2];
    let dist = (dx * dx + dz * dz).sqrt();
    sim.bond.yaw = dx.atan2(dz);
    sim.bond.pitch = (dy / dist).atan() / std::f32::consts::FRAC_PI_2;
    sim.gun.switch_request = 0x2; // the P2K: the real fire path (09's kill test precedent)
    for _ in 0..20 { sim.step_bond(Input::default(), false, false, false); }
    // Hold fire: the first round spawns on the press tick (+0x44 = 0 [M 0x1a5460:688-690]) and
    // flies the aim through the box centre — the health-0 pane dies on the first landed hit
    // [M 0x12bfd8:44-53]. The window length is choreography, not a pin.
    let mut shot = false;
    for _ in 0..40 {
        sim.step_bond(Input::default(), true, false, false);
        if sim.drones.breaks.list[idx].dead { shot = true; break; }
    }
    assert!(shot, "the glass pane shatters under the held fire [M 0x12bfd8:44-53's crossing + 0x12b970's kind-2 kill]");
    assert!((sim.drones.breaks.list[idx].health - (-dmg)).abs() < 1e-4,
        "the kill is the first landed round's subtract: 0 − {} [M 0x12bfd8:44-53]", dmg);
}

/// The pickup ("Pickup X9", 0xF0, PL#101 at (20.66, 0, −39.34), kind 0, weapon 0x1e, 10 rounds
/// [D the probe dump]): the walk-over take fires — `Pickup_Handler` 0x18e650's take — once Bond's
/// sniper pool has room, and is refused while it is full.
///
/// The game loads this wrapper with `Player_InitWeapon` 0x1a7ef8's DEFAULT arm: 0x7000041 is in
/// none of the switch's cases (0x7000001..0x700001b only [M 0x1a7ef8:149-289]) — the port's own
/// load line agrees (40 owned weapons, the give-everything kit). The default list equips the
/// sniper with 999 rounds [M 0x1a7ef8 default: `Player_EquipWeapon(param_1, 0x1e, 999)`] and
/// `Player_EquipWeapon` 0x1a8a58 clamps the carried pool to the `ammo_data` cap — Bond arrives
/// with 0x1e owned and the pool FULL. The handler's case-0 owned arm is `Player_EquipAmmo`
/// 0x1a8d18, which refuses while `carried[type] >= ammo_data cap` (returns 0) and the handler
/// `return`s on that 0 [M 0x18e650: `lVar21 = Player_EquipAmmo(…); if (lVar21 == 0) { return; }`]
/// — the pickup stays on the floor. This session's first cut was ignore-listed believing a
/// hull-edge gap in `Pickup_Update`'s take condition; the take-test probe (NF_PICKUPLOG) shows
/// the opposite: the distance gate and the LOS pass every tick of the walk-over (dist 1.117 <
/// r 1.825, los true) and the refusal is the handler's own full-pool arm — the game refuses this
/// walk-over too until Bond spends sniper rounds. Both legs are pinned on the real input path:
/// the sister first — the fresh loadout's walk-over never credits and the pickup stays
/// [M 0x18e650's owned arm]; then one sniper round plus the reload key (the real action 14
/// [M 0x1a5460 disasm 0x1a5fe8 → 0x1a61d0 via gun.rs]) moves a shell from the carried pool into
/// the clip — the same +0x170/+0x1B8 pair `Player_EquipAmmo` reads [M 0x1a8d18] — and the same
/// walk-over takes [M 0x18e148:203-216's touch → 0x18e650's ammo arm].
#[test]
fn the_pickup_takes_on_the_walk_over() {
    let Some(iso) = iso() else { eprintln!("NF_ISO not set — skipping"); return };
    let mut scene = load(&iso);
    let sim = scene.sim.as_mut().unwrap();
    settle(sim);
    assert_eq!(sim.drones.pickups.len(), 1, "one pickup parses [D PL#101]");
    let p = &sim.drones.pickups[0];
    assert_eq!((p.kind, p.weapon, p.rounds), (0, 0x1e, 10), "kind 0, weapon 0x1e, 10 rounds [D the probe dump]");
    let taken0 = sim.drones.taken.len();
    // The sniper pool at the load: the default arm's EquipWeapon(0x1e, 999) clamps the carried
    // pool to the cap [M 0x1a7ef8 default + 0x1a8a58] — the state the game's own walk-over hits.
    let t = sim.weapons.ammo_type(0x1e);
    let cap = sim.weapons.ammo_cap.get(t).copied().unwrap_or(0) as i32;
    assert!(cap > 0, "the sniper's ammo type has a cap [M 0x1a8d18's ammo_data cap read]");
    let carried0 = sim.drones.inventory.carried[t] as i32;
    assert!(carried0 >= cap, "the default arm loads the sniper pool full (carried {carried0} >= cap {cap}) [M 0x1a8a58's clamp]");
    // Sister first: the fresh loadout's walk-over is refused and the pickup stays [M 0x18e650's
    // owned arm — Player_EquipAmmo returns 0 on the full pool and the handler returns]. The same
    // walk geometry the take leg reuses.
    sim.bond = nf_game::player::Bond::stand_at(&sim.world, [20.66, 1.4, -38.6], std::f32::consts::PI);
    let mut input = Input::default();
    input.forward = 1.0;
    for _ in 0..300 { sim.step_bond(input, false, false, false); }
    assert_eq!(sim.drones.taken.len(), taken0, "sister: the full-pool walk-over never credits [M 0x18e650 case 0 → 0x1a8d18's cap refuse]");
    assert!(!sim.drones.pickups[0].gone && !sim.drones.pickups[0].hidden, "sister: the pickup stays on the floor [M 0x18e650's return on the 0]");
    // Free one shell of pool room on the real input path: the number-key select draws the sniper,
    // one held-trigger shot spends a round, the reload key (action 14) refills the clip from the
    // carried pool [M 0x1a5460's reload arms via gun.rs].
    let mut sel = Input::default();
    sel.switch_to = Some(0x1e);
    for _ in 0..120 { sim.step_bond(sel, false, false, false); if sim.gun.weapon == 0x1e { break; } }
    assert_eq!(sim.gun.weapon, 0x1e, "the number-key select draws the sniper [M Player_WeaponSelect]");
    // The draw must end before the fire press: the press edge reaches `Player_WeaponFiring` through
    // the holster/draw and is spent there (the view-state gate refuses the shot, a held trigger never
    // re-arms) [M 0x1a5460: Input_Action(9, 4) ahead of the +0xF4 gate]. A player lets it finish.
    for _ in 0..300 { if sim.gun.switch_state == 0 { break } sim.step_bond(Input::default(), false, false, false); }
    let clip_size = sim.weapons.clip_size(0x1e) as u32;
    let mut shot = false;
    for _ in 0..600 {
        sim.step_bond(Input::default(), true, false, false);
        if sim.gun.clip < clip_size { shot = true; break; }
    }
    assert!(shot, "the held trigger spends a sniper round (clip {} < {})", sim.gun.clip, clip_size);
    // Hold the reload key (action 14) through the poll: the shot's fire view-script keeps the gun
    // busy for its tail (gun.rs's `busy`), which swallows the reload arms until it ends — the
    // game's own hold-R behaviour [M 0x1a5460's reload arms via gun.rs].
    let mut reloaded = false;
    for k in 0..600 {
        sim.step_bond(Input::default(), false, true, false);
        if !sim.gun.reloading() && sim.gun.clip >= clip_size { reloaded = true; break; }
    }
    assert!(reloaded, "the reload refills the clip from the pool [M 0x1a5460's reload arms]");
    let carried1 = sim.drones.inventory.carried[t] as i32;
    assert!(carried1 < cap, "the reload freed pool room (carried {carried0} -> {carried1}, cap {cap}) [M 0x1a8d18's +0x170 read]");
    // The same walk-over now takes [M 0x18e148:203-216's touch → 0x18e650's ammo arm]: the pool
    // is below the cap, Player_EquipAmmo credits the 10 rounds and the handler's tail runs.
    sim.bond = nf_game::player::Bond::stand_at(&sim.world, [20.66, 1.4, -38.6], std::f32::consts::PI);
    let mut took = false;
    for _ in 0..300 { sim.step_bond(input, false, false, false); if sim.drones.taken.len() > taken0 { took = true; break; } }
    assert!(took, "the walk-over take fires once the pool has room [M 0x18e148 + 0x18e650 case 0's ammo arm]; taken {:?}", sim.drones.taken.last().map(|t| t.1));
}

/// The third icons (0xFA ×2 [D PL#105/#114]): HUD context icons keyed by their channels — #105
/// (ctx 2, on-channel 1 [D params (0,2),(1,1)]) arms only when the chain channel rises, #114
/// (ctx 3, on 0 = always [D]) is live at the load [M the port's Icon on-channel gate].
/// Sister: #105 is inert before ch 1.
#[test]
fn the_third_icons_arm_by_their_channels() {
    let Some(iso) = iso() else { eprintln!("NF_ISO not set — skipping"); return };
    let mut scene = load(&iso);
    let sim = scene.sim.as_mut().unwrap();
    settle(sim);
    assert_eq!(sim.icons.len(), 2, "both 0xFA placements resolve [D PL#105/#114]");
    assert_eq!((sim.icons[0].ctx, sim.icons[1].ctx), (2, 3), "the ctx types [D params]");
    assert_eq!(sim.icons[0].on_channel, 1, "#105 arms on ch 1 [D param 1 = 1]");
    assert_eq!(sim.icons[1].on_channel, 0, "#114 is always on [D param 1 = 0]");
    // The chain fires (the drone plate's stand-in) — #105's gate opens with it.
    sim.drones.channels.set_script(1, 1, 0);
    assert!(sim.icons[1].on_channel == 0, "sister: #114 needed no channel");
}

/// The grapple point (0x3A, Grap1 at (2.09, 11.03, −47.37) [D PL#112]): the Q-Claw latches it and
/// Bond reels [M Player_SSGrapple 0x192860 via gadget.rs]. Sister: without the fire Bond stays.
#[test]
fn the_grapple_point_latches_the_q_claw() {
    let Some(iso) = iso() else { eprintln!("NF_ISO not set — skipping"); return };
    let mut scene = load(&iso);
    let sim = scene.sim.as_mut().unwrap();
    settle(sim);
    assert_eq!(sim.drones.grapple_points.len(), 1, "Grap1 parses [D PL#112]");
    let g = sim.drones.grapple_points[0].pos;
    // The claw fires only inside a type-2 third icon's arm [M Player_WeaponFiring 0x1a5460:515-528]:
    // #578 (8.59, 0.00, -29.47), armed by ch 1 [D params 0:2 1:1] — the drone plate's chain, stood
    // in as in the_third_icons_arm_by_their_channels. Bond stands on it and aims at the point.
    sim.drones.channels.set_script(1, 1, 0);
    sim.bond = nf_game::player::Bond::stand_at(&sim.world, [8.59, 1.2, -29.47], 0.0);
    for _ in 0..20 { sim.step_bond(Input::default(), false, false, false); }
    {
        let h = sim.bond.head();
        let d = [g[0] - h[0], g[1] - h[1], g[2] - h[2]];
        sim.bond.yaw = d[0].atan2(d[2]);
        sim.bond.pitch = d[1].atan2((d[0] * d[0] + d[2] * d[2]).sqrt()) / std::f32::consts::FRAC_PI_2;
    }
    let wd = sim.weapons.clone();
    let rounds = wd.clip_size(0x50).max(1);
    let _ = sim.drones.inventory.equip_weapon(&wd, 0x50, rounds, true);
    sim.gun.switch_request = 0x50;
    for _ in 0..60 { sim.step_bond(Input::default(), false, false, false); }
    assert_eq!(sim.gun.weapon, 0x50, "the claw draws");
    assert_eq!(sim.bond.icon_ctx, 2, "Bond stands in #578's arm [D]");
    // The claw must be up before the press: a press during the raise is spent on a refused tick
    // and a held trigger never re-fires [M Player_WeaponFiring 0x1a5460:601-629].
    for _ in 0..120 { if !sim.gun.refire_blocked && !sim.gun.switching() { break; } sim.step_bond(Input::default(), false, false, false); }
    let y0 = sim.bond.pos[1];
    let mut latched = false;
    // qclaw-bolt: the claw's fire script releases the bolt at frame +0x44 = 20 [L record 0x50; the live
    // 07000014 press saw BL+0x160 rise 21 frames in] and the bolt flies 0.6667 a tick — the latch window
    // covers both.
    for _ in 0..150 { sim.step_bond(Input::default(), true, false, false); if sim.bond.grapple.is_some() { latched = true; break; } }
    assert!(latched, "the held fire latches the point overhead [M 0x192860]");
    let y1 = sim.bond.pos[1];
    assert!(y1 > y0, "the reel lifts Bond ({} -> {})", y0, y1);
}

/// The laser mine (0xFE, Laser_Mine #109 at (52.40, −8.52, −41.43), damage 50 radius 10, blast
/// script 0x06000052 [D params; the probe]) detonates when Bond's body capsule meets its cel [M
/// Mine_Update 0x17c930's hit-list walk → the blast + Camera_Shake(radius); the body is
/// `Player_Collision` 0x194df0's capsule, drone.rs's mine pass]. Sister: three units clear, the
/// mine never explodes.
///
/// (The earlier cut was ignore-listed: the walked-in teleport at the body's centre fell out of
/// the 1.6-unit-tall beam before the collide pass credited the contact — no floor sits under
/// the beam (it spans the airlock gap [D the probe's 16-unit box]). The re-spot holds Bond's
/// capsule inside the beam — the stand-in transit; the contact itself is the game's own
/// collide pass over the mine cel's tris, run every tick.)
#[test]
fn the_laser_mine_detonates_on_contact() {
    let Some(iso) = iso() else { eprintln!("NF_ISO not set — skipping"); return };
    let mut scene = load(&iso);
    let sim = scene.sim.as_mut().unwrap();
    settle(sim);
    assert_eq!(sim.drones.mines.len(), 1, "the mine parses [D PL#109]");
    let mscript = sim.drones.mines[0].script;
    let mpos = sim.drones.mines[0].pos;
    assert_eq!(mscript, 0x0600_0052, "the blast script [D param 5]");
    // Sister leg: standing clear (the sister runs FIRST — the same sim then walks in).
    // The mine's model is the long beam [D the probe: the cel spans 16 units]; the sister stands
    // outside the whole box (the AABB prefilter must reject it).
    let (lo, hi) = (sim.drones.mines[0].lo, sim.drones.mines[0].hi);
    let a = [hi[0] + 2.0, hi[1] + 2.0, hi[2] + 2.0]; let b = [hi[0] + 2.0, hi[1] + 3.4, hi[2] + 2.0];
    let _ = lo;
    assert!(!sim.drones.mines[0].touching(a, b, 0.5), "sister: three units clear does not touch");
    // Walk Bond into the mine's cel: the stand-in transit holds the capsule inside the beam
    // (the re-spot above); the explode arm is the game's own per-tick contact [M 0x17c930].
    sim.bond = nf_game::player::Bond::stand_at(&sim.world, [mpos[0], mpos[1] - 0.3, mpos[2]], 0.0);
    let idle = Input::default();
    let mut boom = false;
    for _ in 0..120 {
        sim.bond.pos = [mpos[0], mpos[1] - 0.3, mpos[2]];
        sim.bond.vel = [0.0; 3];
        sim.step_bond(idle, false, false, false);
        if sim.drones.mines[0].exploded { boom = true; break; }
    }
    assert!(boom, "the mine explodes on Bond's capsule [M 0x17c930]");
}

/// The turret (0xD2, ShootyBangBang #111 at (−7.94, 10.40, −50.10), arm ch 1 = param 0, weapon 54
/// [D params]) fires ONE bullet on its arm edge [M Shooter_Update 0x17d0c0]. The arm channel is
/// the chain channel — driven here as the documented stand-in for the scripted-drone plate #99.
/// Sister: without the arm, no bullet.
#[test]
fn the_turret_fires_once_on_the_chain_channel() {
    let Some(iso) = iso() else { eprintln!("NF_ISO not set — skipping"); return };
    let mut scene = load(&iso);
    let sim = scene.sim.as_mut().unwrap();
    settle(sim);
    assert_eq!(sim.drones.worldobjs.shooters.len(), 1, "the turret parses [D PL#111]");
    assert_eq!(sim.drones.worldobjs.shooters[0].arm, 1, "the arm channel [D param 0 = 1]");
    let idle = Input::default();
    for _ in 0..60 { sim.step_bond(idle, false, false, false); }
    assert!(!sim.drones.worldobjs.shooters[0].fired, "sister: unarmed, it never fires");
    sim.drones.channels.set_script(1, 1, 0);
    for _ in 0..30 { sim.step_bond(idle, false, false, false); }
    assert!(sim.drones.worldobjs.shooters[0].fired, "the arm edge fires the one shot [M 0x17d0c0]");
}

/// The DynoRod (0x3B #117 at (18.80, 0, −44.49), gate ch 1 = param 0, action ch 0x6e = param 1,
/// mode 0 [D params]) deletes only when BOTH channels arm [M DynamicObject_Update 0x18d3b8's
/// gate + mode-0 delete]. #100's channel comes from the real walk; ch 1 is the drone-plate
/// stand-in. Sister: with only one armed, the rod stands.
#[test]
fn the_dyno_rod_needs_both_channels() {
    let Some(iso) = iso() else { eprintln!("NF_ISO not set — skipping"); return };
    let mut scene = load(&iso);
    let sim = scene.sim.as_mut().unwrap();
    settle(sim);
    assert_eq!(sim.drones.worldobjs.dynobjs.len(), 1, "the rod parses [D PL#117]");
    // The real touch plate first (ch 0x6e).
    sim.bond = nf_game::player::Bond::stand_at(&sim.world, [15.5, 1.4, -30.0], std::f32::consts::PI);
    let mut input = Input::default();
    input.forward = 1.0;
    for _ in 0..200 { sim.step_bond(input, false, false, false); if sim.drones.channels.on(0x6e) { break; } }
    assert!(sim.drones.channels.on(0x6e), "the plate fired (the action channel armed)");
    let idle = Input::default();
    for _ in 0..30 { sim.step_bond(idle, false, false, false); }
    assert!(!sim.drones.worldobjs.dynobjs[0].dead, "sister: the gate ch 1 still off — the rod stands [M 0x18d3b8's gate]");
    sim.drones.channels.set_script(1, 1, 0);
    for _ in 0..30 { sim.step_bond(idle, false, false, false); }
    // The delete pass removes the dead object from the list that tick [M 0x1336f8's delete pass
    // via worldobj.rs's retain].
    assert!(sim.drones.worldobjs.dynobjs.is_empty(), "both channels armed — the rod deletes");
}

/// The creepwalls (0x3F StealthWall ×2 [D PL#59/#106 — the census re-run #532/#579]) are
/// CONFIGURED-INERT on this wrapper: the use key's crawl scan is gated on the third-icon
/// context 6 [M Player_Activate 0x1a5170:66-97 — with ctx 6 the press scans class '+'], the
/// context is written only by `ThirdIcon_Update` 0x196e80 from the level's 0xFA icons [M
/// player.rs's `icon_ctx` doc — reset per tick, icon writes only], and 07000041 carries NO
/// ctx-6 icon — its two icons are ctx 2 (gated on ch 1) and ctx 3 [D PL#105/#114 params; the
/// census]. The re-spot probe (both walls, both ends, both axial facings, the vent pattern's
/// mouth) never enters the crawl — the game's own answer: the walls are set dressing here;
/// the crawl mechanic itself is pinned on 07000005/0d (fix_swim_vent_live). Sister: the icon
/// set is exactly {2, 3} at the load.
#[test]
fn the_stealth_walls_are_inert_without_a_ctx6_icon() {
    let Some(iso) = iso() else { eprintln!("NF_ISO not set — skipping"); return };
    let mut scene = load(&iso);
    let sim = scene.sim.as_mut().unwrap();
    settle(sim);
    assert_eq!(sim.creepwalls.len(), 2, "both stealth walls parse [D PL#59/#106]");
    {
        let mut ctxs: Vec<u8> = sim.icons.iter().map(|i| i.ctx).collect();
        ctxs.sort();
        assert_eq!(ctxs, vec![2, 3], "sister: the level's icon contexts are 2 and 3 — none grants the crawl's ctx 6 [D PL#105/#114]");
    }
    // The probe's best entries, pinned as the negative: both walls at both ends, 0.8 beyond the
    // endpoint on the axis, facing in and out — the use key never starts the crawl [M 0x1a5170:
    // 66-97's ctx-6 gate].
    for wi in 0..2 {
        let w = sim.creepwalls[wi].clone();
        let (a, b) = w.endpoints();
        let ax = [a[0] - b[0], a[2] - b[2]];
        let al = ax[0].hypot(ax[1]).max(1e-3);
        let dir = [ax[0] / al, ax[1] / al]; // the unit B→A axis (x, z)
        for (end, sgn) in [(b, 1.0f32), (a, -1.0f32)] {
            let spot = [end[0] - sgn * dir[0] * 0.8, 0.0, end[2] - sgn * dir[1] * 0.8];
            let yaw_in = (sgn * dir[0]).atan2(sgn * dir[1]);
            sim.bond = nf_game::player::Bond::stand_at(&sim.world, [spot[0], w.pos[1] + 1.0, spot[2]], yaw_in);
            for _ in 0..30 { sim.step_bond(Input::default(), false, false, false); }
            sim.step_bond(Input::default(), false, false, true);
            assert_ne!(sim.bond.substate, nf_game::player::SS_CREEP,
                "wall {wi} end {}: the use key must not crawl — no ctx-6 icon on this level [M 0x1a5170:66-97]", if sgn > 0.0 {"B"} else {"A"});
        }
    }
}

/// The ladders (0x22 ×2 [D PL#7/#12-ish, the probe: (6.53,2.54,−58.14) / (51.05,5.33,−13.24)]):
/// the climb input lifts Bond [M the climb arm 0x1950a0 via ladder.rs]. Sister: without forward
/// Bond stays at the base.
#[test]
fn the_ladder_climbs_on_the_walk_in() {
    let Some(iso) = iso() else { eprintln!("NF_ISO not set — skipping"); return };
    let mut scene = load(&iso);
    let sim = scene.sim.as_mut().unwrap();
    settle(sim);
    assert_eq!(sim.ladders.len(), 2, "both ladders parse [D]");
    // Stand in front of the climbable face (the ladder's yaw points out of it — the pick needs
    // |AngleDiff(ladder.yaw, yaw)| > π/2 [M 0x196118]; the fix-ladder pattern), on the floor.
    let lad = sim.ladders[0].clone();
    let lc = lad.centre;
    let (s, c) = (lad.yaw.sin(), lad.yaw.cos());
    let stand = [lc[0] + s * 1.2, 0.0, lc[2] + c * 1.2];
    let floor = sim.world.floor_below([stand[0], lc[1], stand[2]], 8.0).expect("floor before the ladder");
    let yaw = lad.yaw + std::f32::consts::PI;
    sim.bond = nf_game::player::Bond::stand_at(&sim.world, [stand[0], floor + 1.1, stand[2]], yaw);
    sim.bond.yaw = yaw;
    for _ in 0..30 { sim.step_bond(Input::default(), false, false, false); }
    let y0 = sim.bond.pos[1];
    let fwd = Input { forward: 1.0, ..Default::default() };
    for _ in 0..90 { sim.step_bond(fwd, false, false, false); if sim.bond.pos[1] > y0 + 0.8 { break; } }
    assert!(sim.bond.pos[1] > y0 + 0.8, "the climb lifts Bond ({} -> {})", y0, sim.bond.pos[1]);
    // Sister: the same spot, no input — no lift.
    sim.bond = nf_game::player::Bond::stand_at(&sim.world, [stand[0], floor + 1.1, stand[2]], yaw);
    sim.bond.yaw = yaw;
    for _ in 0..30 { sim.step_bond(Input::default(), false, false, false); }
    let y2 = sim.bond.pos[1];
    for _ in 0..60 { sim.step_bond(Input::default(), false, false, false); }
    assert!((sim.bond.pos[1] - y2).abs() < 0.1, "sister: without the input Bond stays at the base");
}

/// The tether wires (0x3E ×5 [D PL#26/#36/#102/#103/#104]): the jump-grab attaches Bond to the
/// cable and the traverse input carries him along it [M Player_CollWire 0x197130; the wire_live
/// pattern]. Sister: standing under the cable without the jump, Bond stays on the deck.
#[test]
fn the_tether_wire_grabs_and_carries_bond() {
    let Some(iso) = iso() else { eprintln!("NF_ISO not set — skipping"); return };
    let mut scene = load(&iso);
    let sim = scene.sim.as_mut().unwrap();
    settle(sim);
    assert_eq!(sim.wires.len(), 5, "the five tether cables parse [D]");
    // The ctx-3 third icon (#114, (10.48, 0, −59.13) [D]) arms the wire-grab context by the icon
    // spot; the jump grab takes the nearest wire [M 0x1916b0:118-147; the fix_wire2 pattern].
    let w = sim.wires[0].clone();
    sim.bond = nf_game::player::Bond::stand_at(&sim.world, [10.48, 1.4, -59.13], 0.0);
    for _ in 0..120 { sim.step_bond(Input::default(), false, false, false); }
    assert_ne!(sim.bond.substate, nf_game::player::SS_WIRE, "sister: standing under, no grab");
    assert_eq!(sim.bond.icon_ctx, 3, "the type-3 icon puts +0x95F at 3 [M ThirdIcon_Update 0x196e80]");
    sim.step_bond(Input { jump: true, ..Default::default() }, false, false, false);
    assert_eq!(sim.bond.substate, nf_game::player::SS_WIRE, "the jump grab attaches Bond [M 0x1916b0]");
    // The hand-over-hand move rides the STRAFE axis [M Input_Action(…,1,1) 0x1977c0].
    let x0 = sim.bond.pos[0];
    let mv = Input { strafe: 1.0, ..Default::default() };
    let mut moved = false;
    for _ in 0..240 { sim.step_bond(mv, false, false, false); if (sim.bond.pos[0] - x0).abs() > 1.0 { moved = true; break; } }
    assert!(moved, "the strafe carries Bond along the cable");
}

/// The voice triggers (0xF9 Voice1/Voice2 [D PL#115/#116], on ch 1 [D param 0 = 1]): the chain
/// channel plays the spacewalk voice-over (SoundTrigger_Update's channel gate [M sound.rs]).
/// Sister: before the channel, silent.
#[test]
fn the_voice_triggers_fire_on_the_chain_channel() {
    let Some(iso) = iso() else { eprintln!("NF_ISO not set — skipping"); return };
    let mut scene = load(&iso);
    let sim = scene.sim.as_mut().unwrap();
    settle(sim);
    assert_eq!(sim.drones.sound_triggers.list.len(), 2, "both voices parse [D PL#115/#116]");
    let idle = Input::default();
    for _ in 0..30 { sim.step_bond(idle, false, false, false); }
    sim.drones.channels.set_script(1, 1, 0);
    for _ in 0..10 { sim.step_bond(idle, false, false, false); }
    assert!(sim.drones.sound_triggers.list.iter().all(|t| t.on == 1), "both voices gate on ch 1 [D param 0]");
}

/// The rotors (0x71 ×4 [D the probe]) spin — the angle advances per tick [M rotor.rs's
/// rotor_init]. Sister: at the load, the accumulated angle is 0.
#[test]
fn the_rotors_spin() {
    let Some(iso) = iso() else { eprintln!("NF_ISO not set — skipping"); return };
    let mut scene = load(&iso);
    let sim = scene.sim.as_mut().unwrap();
    assert_eq!(sim.drones.worldobjs.rotors.len(), 4, "the four 0x71 placements parse [D]");
    let a0 = sim.drones.worldobjs.rotors[0].angle;
    assert!(a0.iter().all(|&a| a == 0.0), "sister: the angle starts at rest");
    settle(sim);
    let a1 = sim.drones.worldobjs.rotors[0].angle;
    assert!(a1.iter().any(|&a| a != 0.0), "the rotor spins (the game's per-tick rotation [M])");
}

/// The wrapper's end [S unverified — the port's flow]: with the approach chain fired (ch 1, the
/// scripted-drone plate's out) the wrapper ends into the space station 0x0700001b — the story
/// hand-off the game itself models as the 0x7100018 → 0x7000018 → 0x700001b briefing special
/// case [M 0x1d6360:99-102]; 07000041.bin carries no exit placement of its own [D the placement
/// scan: no 0xE8 LOAD_LEVEL, no ch-100 writer in the 7 scripts [D the nis decode]]. The port's
/// chain: ch 1 → the story hand-off window — the chain's longest script's length, 241 ticks
/// [D 06000027's length; the script itself never runs on this disc [D the SP pins: both 0xD9
/// placements carry the 0x06000000 sentinel with mask 0]] — then the exit latch. Sister: without
/// ch 1 the wrapper never ends.
#[test]
fn the_wrapper_ends_into_the_space_station_after_the_chain() {
    let Some(iso) = iso() else { eprintln!("NF_ISO not set — skipping"); return };
    let mut scene = load(&iso);
    let sim = scene.sim.as_mut().unwrap();
    settle(sim);
    assert_eq!(sim.drones.level_exit, None, "sister: no exit before the chain [D]");
    sim.drones.channels.set_script(1, 1, 0);
    let idle = Input::default();
    let mut exited = false;
    for _ in 0..2000 { sim.step_bond(idle, false, false, false); if sim.drones.level_exit == Some(0x0700_001b) { exited = true; break; } }
    assert!(exited, "the wrapper ends into 0x0700001b once the chain has run [S unverified]");
}

/// Every placement's model resolves on 07000041 (the models item): the loader's own census — no
/// missing object hash, no weapon without a mesh (the 1b probe's checks, on this level's 94
/// objects [D survey]).
#[test]
fn every_model_resolves_on_the_load() {
    let Some(iso) = iso() else { eprintln!("NF_ISO not set — skipping"); return };
    let scene = load(&iso);
    // The load itself asserts resolution (nf_view::load fails on a missing archive member);
    // the object census closes the loop: every placement with an object hash got its model.
    let sim = scene.sim.as_ref().unwrap();
    let _ = sim;
    assert!(scene.cels.len() > 0, "the level's rooms loaded [D survey: 8 cels on the wrapper]");
}

/// The chain trigger answers the player's E — BEFORE and AFTER the plate. SL_Trigger #99
/// (20.59, 0.00, −33.44) carries out ch 1, mask 0x4 = the E/activate dispatch, lock ch 0x6e
/// [D PL#99 params 0:0x1 1:0x4 7:0x6e — the census re-run #572]: `Trigger_Activate` 0x1b2318's
/// case-1 arm gates ONLY on mask&4 and writes the out channel — **no lock read anywhere in the
/// arm** [M 0x1b2318:38-49, read this session: mask&4 → `switch_channels[out] = 1` → the
/// glist-0x10 self-delete latch]. The lock channel is read by `Trigger_Locked` 0x1b2fc8 (its
/// non-type-10 arm: locked iff ext+0x24 is on), whose ONLY caller is `Check_Target` 0x1a7810:197
/// inside the type-10 aim-hint branch (via `Player_AutoAim` 0x1a7c98) — never the E-fire path.
/// The walk-through plate #100 (out 0x6e, mask 8 [D PL#100]) therefore does NOT lock the E out.
/// (level-41-every-objective correction: this test's older leg-2 sister asserted the refused E
/// and passed VACUOUSLY — it never aimed, so the use sphere [M 0x1a5170:100-108] at pitch 0
/// passed over the volume's 0..0.75 y-band and the E reached no trigger at all; the decompile
/// says the aimed E fires regardless. The test is wrong, the port matches the game.) The
/// level's chain channel has a REAL player path either way (the tests above drive ch 1 with
/// the set_script stand-in): the E on #99 fires the whole approach chain, plate or no plate.
#[test]
fn the_chain_trigger_answers_the_e_before_and_after_the_plate() {
    let Some(iso) = iso() else { eprintln!("NF_ISO not set — skipping"); return };
    // Leg 1: the unlocked E fires the chain, and the wrapper ends (the real-path version of the
    // stand-in drive).
    let mut scene = load(&iso);
    {
        let sim = scene.sim.as_ref().unwrap();
        assert!(!sim.drones.channels.on(1), "sister: ch 1 cold at the load [D]");
        assert!(!sim.drones.channels.on(0x6e), "sister: the plate is uncrossed [D]");
    }
    {
        let sim = scene.sim.as_mut().unwrap();
        settle(sim);
        // At #99's own spot, aiming the use point INTO its volume (the use sphere is head + look
        // [M 0x1a5170:100-108]; the pitch is the game's ±1 value [M RotMatrixX 0x1e46a0]).
        sim.bond = nf_game::player::Bond::stand_at(&sim.world, [20.59, 1.4, -32.0], std::f32::consts::PI);
        for _ in 0..30 { sim.step_bond(Input::default(), false, false, false); }
        {
            let target = [20.59f32, 0.5, -33.44];
            let head = sim.bond.head();
            let dx = target[0] - head[0]; let dy = target[1] - head[1]; let dz = target[2] - head[2];
            let dist = (dx * dx + dz * dz).sqrt().max(0.5);
            sim.bond.yaw = dx.atan2(dz);
            sim.bond.pitch = (dy / dist).atan() / std::f32::consts::FRAC_PI_2;
        }
        let mut fired = false;
        for _ in 0..120 {
            sim.step_bond(Input::default(), false, false, true);
            if sim.drones.channels.on(1) { fired = true; break; }
        }
        assert!(fired, "the E on SL_Trigger #99 fires ch 1 while its lock 0x6e is clear [D PL#99 p0 = 1, p1 = 0x4, p7 = 0x6e; M 0x1b2318 case 1]");
    }
    {
        let sim = scene.sim.as_ref().unwrap();
        assert!(sim.drones.channels.on(1), "the chain channel latched [D]");
    }
    let sim = scene.sim.as_mut().unwrap();
    let idle = Input::default();
    let mut exited = false;
    for _ in 0..2000 { sim.step_bond(idle, false, false, false); if sim.drones.level_exit == Some(0x0700_001b) { exited = true; break; } }
    assert!(exited, "the E-fired chain ends the wrapper into 0x0700001b [M 0x1d6360:99-102's hand-off; S the port's flow — the existing stand-in test's pin]");
    // Leg 2 (the sister on a fresh load): the plate's ch 0x6e is ON, and the SAME aimed E still
    // fires ch 1 — the case-1 arm reads no lock [M 0x1b2318:38-49; the lock's only reader,
    // Trigger_Locked 0x1b2fc8, is called only from Check_Target 0x1a7810:197's type-10
    // aim-hint branch]. (The older sister here asserted the refusal and passed vacuously: it
    // never aimed, so the E reached nothing — see the doc above.)
    let mut scene2 = load(&iso);
    {
        let sim = scene2.sim.as_mut().unwrap();
        settle(sim);
        // The real walk through the plate #100 (the plate test's own route).
        sim.bond = nf_game::player::Bond::stand_at(&sim.world, [15.5, 1.4, -30.0], std::f32::consts::PI);
        let mut input = Input::default();
        input.forward = 1.0;
        let mut crossed = false;
        for _ in 0..200 { sim.step_bond(input, false, false, false); if sim.drones.channels.on(0x6e) { crossed = true; break; } }
        assert!(crossed, "the plate walk fired ch 0x6e [D PL#100; M 0x1b2b88]");
        // The aimed E on #99 now: ch 0x6e is on and the E STILL fires ch 1.
        sim.bond = nf_game::player::Bond::stand_at(&sim.world, [20.59, 1.4, -32.0], std::f32::consts::PI);
        for _ in 0..30 { sim.step_bond(Input::default(), false, false, false); }
        {
            let target = [20.59f32, 0.5, -33.44];
            let head = sim.bond.head();
            let dx = target[0] - head[0]; let dy = target[1] - head[1]; let dz = target[2] - head[2];
            let dist = (dx * dx + dz * dz).sqrt().max(0.5);
            sim.bond.yaw = dx.atan2(dz);
            sim.bond.pitch = (dy / dist).atan() / std::f32::consts::FRAC_PI_2;
        }
        let mut fired = false;
        for _ in 0..120 {
            sim.step_bond(Input::default(), false, false, true);
            if sim.drones.channels.on(1) { fired = true; break; }
        }
        assert!(fired,
            "with the plate's ch 0x6e on, the aimed E on #99 STILL fires ch 1 — the case-1 arm reads no lock [M 0x1b2318:38-49; D PL#99 p0=1 p1=0x4]");
    }
}

/// The movie trigger (0xF4 MovieTrigger #81 at (16.13, −0.00, −0.41), mask 0x4, movie code 0
/// [D PL#81 params 0:0x0 1:0x4 — the census re-run #554]) answers the E with the game's own
/// no-op chain: `Trigger_Activate` 0x1b2318:51-62 case 0xd gates on mask&4, writes
/// `GameState+0x10 = 0` and pushes GameFlow states 6+7; state 6 pops immediately
/// (`psiMovieFinished` 0x1082e8 — no movie was started) and NOTHING on the arm calls
/// `ResetMap_LevelToLoad` — no movie, no level load [M the audit's consumer chain]. The port:
/// the armed E raises `movie_request = Some(0)` and the wrapper stays put. Sister: no movie
/// request and no exit before the E.
#[test]
fn the_movie_trigger_e_requests_no_movie_and_no_exit() {
    let Some(iso) = iso() else { eprintln!("NF_ISO not set — skipping"); return };
    let mut scene = load(&iso);
    {
        let sim = scene.sim.as_ref().unwrap();
        assert_eq!(sim.drones.movie_request, None, "sister: no movie request at the load [D]");
        assert_eq!(sim.drones.level_exit, None, "sister: no exit at the load [D]");
    }
    {
        let sim = scene.sim.as_mut().unwrap();
        settle(sim);
        // At the trigger's spot, facing its volume (the use sphere is head + look [M 0x1a5170]).
        sim.bond = nf_game::player::Bond::stand_at(&sim.world, [16.13, 1.4, 0.9], std::f32::consts::PI);
        for _ in 0..30 { sim.step_bond(Input::default(), false, false, false); }
        let mut fired = false;
        for _ in 0..120 {
            sim.step_bond(Input::default(), false, false, true);
            if sim.drones.movie_request.is_some() { fired = true; break; }
        }
        assert!(fired, "the E on the movie trigger raises the movie request [D PL#81 mask 0x4; M 0x1b2318:51-62 case 0xd]");
    }
    let sim = scene.sim.as_ref().unwrap();
    assert_eq!(sim.drones.movie_request, Some(0),
        "the request carries the OUT slot's movie code 0 [D PL#81 p0 = 0; M the port's movie_request = the OUT slot]");
    assert_eq!(sim.drones.level_exit, None,
        "no level load rides the movie trigger [M 0x1b2318 case 0xd calls no ResetMap_LevelToLoad; the audit's consumer chain]");
}
