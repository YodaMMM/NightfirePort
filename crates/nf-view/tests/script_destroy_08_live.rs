//! The cable car's destroyable panels: the ride script 0x0600004C (07000008's level bin) turns the
//! dark car's left doors, right doors, front and back into DESTROY objects at its t1261 (op-7
//! Entity streams 3/4/21/22, obj_type 0xE1, params [death ch 0xA7/0xA8/0xA5/0xA6, 0, type 3,
//! health 10, mask 0x20, blast 0x32]) and at t1410 adds eight GlassBreakers (streams 29-36,
//! glist 0x02000867, params [0, kill ch 0xA5..0xA8 in pairs, type 1, health 10000, mask 0x20,
//! blast 0xB4]) [D the level bin script]. `Script_CreateEntity` 0x1d8968's 0xE1 arm calls
//! `Destroy_Create` 0x12c318 with the op-7 param tag [M 0x1d8a90-0x1d8ab0]. Mask ~0x20 drops
//! every round whose category word has a bit outside 0x20 (handheld gunfire's 0x0008)
//! [M Collide_FilterBullets 0x1ece30:26-33] and lets a blast through (`Explode_Propagate`
//! 0x17c518 case 0x21 smashes when `mask & 0x20 == 0`): a rocket or grenade blast on a panel
//! smashes it, the smash writes its death channel [M `Destroy_Smash` 0x12bb60:40] and blasts
//! (type 3, script 0x6000052 [M :58-76]); `Destroy_Update` 0x12c4f8:30-35 then smashes the
//! two breakers watching that channel (type 1, script 0x6000027, radius 1.8, damage 10), whose
//! blasts break the windows round them (`Break_Kill` 0x12b970:60 deletes each pane object).
//!
//! Driven through the real ride (gondola_windows_live's boarding). (a) the channel raise: the
//! breakers' input channel 0xA5 on, the two 0xA5 breakers smash, the six others stand, windows
//! break and their objects leave; (b) an explosion at the front panel (the queue a rocket or
//! grenade blast rides): the panel smashes, ch 0xA5 is written, its breakers follow. Sister: no
//! raise, no blast, all twelve stand. (a) and (b) fail on the old code (no 0xE1 arm: the panels
//! and breakers were inert scenery; a blast-killed script pane kept its object).
//!
//! Opt-in via NF_ISO.

#[path = "common/walker.rs"]
mod walker;

use nf_game::player::Input;
use walker::Walker;

fn iso() -> String { std::env::var("NF_ISO").expect("NF_ISO") }

/// The ride boarding (gondola_windows_live's): the chain latches set cold, Bond on the floor
/// plate #236 (ch 4), the briefcase ch 0x4A, mux #235 fires ch 1 and SP #295 starts [D].
fn board_the_ride(w: &mut Walker) {
    {
        let sim = w.scene.sim.as_mut().unwrap();
        for ch in [0x45u32, 0x70, 0x02, 0x48] { sim.drones.channels.set(ch, 1, sim.drones.frame); }
    }
    w.wait_enabled(3000, "the station start");
    {
        let sim = w.scene.sim.as_mut().unwrap();
        sim.bond.pos = [112.0, 28.6, -127.4];
        for _ in 0..90 { sim.step_bond(Input::default(), false, false, false); }
        let f = sim.drones.frame;
        sim.drones.channels.set(0x4a, 1, f);
    }
    for _ in 0..900 {
        if w.scene.sim.as_ref().unwrap().drones.channels.on(1) { return; }
        w.tick(Input::default(), false);
    }
    panic!("mux #235 (0x4a AND 4) never fired ch 1");
}

fn ride_clock(w: &Walker) -> Option<f32> {
    let sim = w.scene.sim.as_ref().unwrap();
    sim.drones.scripts.players.iter().find(|p| p.placement == 295)
        .and_then(|p| p.info[p.cur].as_ref()).map(|s| s.clock)
}

/// Ride until the ride script's clock passes `t` (or the player is gone: it deletes at its end).
fn ride_to(w: &mut Walker, t: f32) {
    for _ in 0..2000 {
        match ride_clock(w) { Some(c) if c < t => w.tick(Input::default(), false), _ => return }
    }
}

fn leaves(sim: &nf_view::scene::Sim) -> Vec<nf_game::props::Destroy> {
    sim.drones.props.destroy.iter().filter(|d| d.script_obj.is_some()).cloned().collect()
}

fn live_panes(sim: &nf_view::scene::Sim) -> usize {
    sim.drones.breaks.list.iter().filter(|b| b.script_obj.is_some() && !b.dead).count()
}

/// The panel and breaker decode [D params; M 0x12c318:25-55].
fn check_decode(sim: &nf_view::scene::Sim) {
    let l = leaves(sim);
    let mut panels: Vec<_> = l.iter().filter(|d| d.kind == 3).map(|d| d.channel).collect();
    panels.sort();
    assert_eq!(panels, vec![0xa5, 0xa6, 0xa7, 0xa8], "the four panels [D streams 3/4/21/22]");
    for d in l.iter().filter(|d| d.kind == 3) {
        assert_eq!((d.health, d.kill_channel, d.mask), (10.0, 0, !0x20u16), "[D [ch, 0, 3, 0xa, 0x20, 0x32]]");
        assert!((d.blast_radius - 0.5).abs() < 1e-6, "p5 0x32 x 0.01 [M 0x12c45c-0x12c470]");
    }
    let mut kills: Vec<_> = l.iter().filter(|d| d.kind == 1).map(|d| d.kill_channel).collect();
    kills.sort();
    assert_eq!(kills, vec![0xa5, 0xa5, 0xa6, 0xa6, 0xa7, 0xa7, 0xa8, 0xa8], "the eight breakers [D streams 29-36]");
    for d in l.iter().filter(|d| d.kind == 1) {
        assert_eq!((d.channel, d.health, d.mask), (0, 10000.0, !0x20u16), "[D [0, ch, 1, 0x2710, 0x20, 0xb4]]");
        assert!((d.blast_radius - 1.8).abs() < 1e-6, "p5 0xb4 x 0.01");
    }
}

#[test]
fn the_breakers_on_a_raised_panel_channel_smash_and_break_windows() {
    let mut w = Walker::new(nf_view::load(&iso(), "07000008.bin", false).expect("load 07000008"));
    board_the_ride(&mut w);
    ride_to(&mut w, 1415.0);
    w.tick(Input::default(), false);
    check_decode(w.scene.sim.as_ref().unwrap());
    let (panes0, kills0) = { let s = w.scene.sim.as_ref().unwrap(); (live_panes(s), s.drones.break_kills.len()) };
    // The breakers by object, with the kill channel each waits on (the smash clears the word).
    let watch: Vec<(usize, u16)> = leaves(w.scene.sim.as_ref().unwrap()).iter().filter(|d| d.kind == 1)
        .map(|d| (d.script_obj.unwrap(), d.kill_channel)).collect();
    {
        let sim = w.scene.sim.as_mut().unwrap();
        let f = sim.drones.frame;
        sim.drones.channels.set(0xa5, 1, f);
    }
    w.tick(Input::default(), false);
    {
        let sim = w.scene.sim.as_ref().unwrap();
        let l = leaves(sim);
        let mut first: Vec<u16> = l.iter().filter(|d| d.kind == 1 && d.latched)
            .filter_map(|d| watch.iter().find(|(o, _)| Some(*o) == d.script_obj).map(|&(_, c)| c)).collect();
        first.sort();
        assert_eq!(first, vec![0xa5, 0xa5], "the raise's tick: exactly the two breakers on ch 0xA5 smash [M Destroy_Update 0x12c4f8:30-35]");
        assert!(l.iter().filter(|d| d.kind == 1 && d.latched).all(|d| d.dead && d.kill_channel == 0), "the word clears, the class ends [M :32; 0x12bb60:33]");
    }
    for _ in 0..3 { w.tick(Input::default(), false); }
    let sim = w.scene.sim.as_ref().unwrap();
    let l = leaves(sim);
    let (panes1, kills1) = (live_panes(sim), sim.drones.break_kills.len());
    // Observed, not pinned: the breakers' blasts reach the panels and the other breakers, and
    // `Explode_Propagate` case 0x21 smashes every reached leaf (mask & 0x20 == 0, damage >= 1
    // [M 0x17c518:168-177]), so the chain takes the whole car.
    eprintln!("[panel] latched breakers {} panels {}; live panes {panes0} -> {panes1}, break kills {kills0} -> {kills1}",
        l.iter().filter(|d| d.kind == 1 && d.latched).count(), l.iter().filter(|d| d.kind == 3 && d.latched).count());
    assert!(kills1 > kills0 && panes1 < panes0, "the breakers' blasts broke windows (radius 1.8, damage 10 vs health 1)");
    // Every blast-killed script pane's object is gone (Break_Kill deletes it [M 0x12b970:60]).
    let gone = sim.drones.breaks.list.iter().filter(|b| b.dead).filter_map(|b| b.script_obj)
        .all(|o| sim.drones.scripts.objects.list.get(o).is_none_or(|x| x.is_none()));
    assert!(gone, "a blast-killed window leaves the draw and the world with its object");
}

#[test]
fn a_blast_on_the_front_panel_smashes_it_and_its_breakers_follow() {
    let mut w = Walker::new(nf_view::load(&iso(), "07000008.bin", false).expect("load 07000008"));
    board_the_ride(&mut w);
    ride_to(&mut w, 1415.0);
    w.tick(Input::default(), false);
    let watch: Vec<(usize, u16)> = leaves(w.scene.sim.as_ref().unwrap()).iter().filter(|d| d.kind == 1)
        .map(|d| (d.script_obj.unwrap(), d.kill_channel)).collect();
    let (c, r) = {
        let sim = w.scene.sim.as_ref().unwrap();
        let p = leaves(sim).into_iter().find(|d| d.channel == 0xa5).expect("the front panel");
        assert!(!p.latched && p.health == 10.0, "the panel stands at full health before the blast");
        eprintln!("[panel] front sphere {:?} r {} box {:?}..{:?}", p.sph_c, p.sphere, p.lo, p.hi);
        (p.sph_c, p.sphere)
    };
    // An explosion at the panel (the rocket / grenade queue: position, radius, damage 50).
    {
        let sim = w.scene.sim.as_mut().unwrap();
        sim.drones.pending_blasts.push((c, 2.0 + r, 50.0, usize::MAX, 0, 0x0600_0052, 2.0, 0));
    }
    for _ in 0..4 { w.tick(Input::default(), false); }
    let sim = w.scene.sim.as_ref().unwrap();
    assert!(sim.drones.channels.on(0xa5), "the panel's smash wrote its death channel 0xA5 [M 0x12bb60:40]");
    let l = leaves(sim);
    assert!(l.iter().find(|d| d.channel == 0xa5).is_some_and(|d| d.latched && d.dead), "the panel smashed");
    let a5: Vec<usize> = watch.iter().filter(|(_, c)| *c == 0xa5).map(|&(o, _)| o).collect();
    assert_eq!(a5.len(), 2);
    assert!(a5.iter().all(|o| l.iter().any(|d| d.script_obj == Some(*o) && d.latched)), "its two breakers followed on ch 0xA5");
}

#[test]
fn without_a_raise_or_a_blast_every_panel_and_breaker_stands() {
    let mut w = Walker::new(nf_view::load(&iso(), "07000008.bin", false).expect("load 07000008"));
    board_the_ride(&mut w);
    ride_to(&mut w, 1415.0);
    for _ in 0..5 { w.tick(Input::default(), false); }
    let sim = w.scene.sim.as_ref().unwrap();
    let l = leaves(sim);
    assert_eq!(l.len(), 12, "four panels and eight breakers [D]");
    assert!(l.iter().all(|d| !d.latched && !d.dead), "nothing smashed");
    for c in [0xa5u32, 0xa6, 0xa7, 0xa8] { assert!(!sim.drones.channels.on(c), "death ch {c:#x} stays off"); }
}
