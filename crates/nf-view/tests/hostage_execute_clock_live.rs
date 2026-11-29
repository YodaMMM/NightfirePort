//! The hostage killer's execution clock on 07000002 (level-audit-hostages-1129).
//!
//! The game's chain [M]:
//! - `DroneVision_HaveOpponentSight` 0x175ef0:82-90: the first prop-0x3c sighting of a mode-4
//!   drone (`+0xC5 == 4`, the HostageKiller placement mode) self-sends msg 10 with delay
//!   `FRAME_RATE_INT << 3` (8 s) and no state filter (`SendMsgSelf(10, 0, delay, 0)`,
//!   0x175a38 → RouteMsgDCV 0x171df8:58-66).
//! - The killer is in Attack by then (HostageKiller case 3 → combat on the sighting); Attack has
//!   no case 10, so `NDrone2_DSTATE_Global` 0x15b830:50-57 takes it: AI-active, mode 4, health
//!   > 0 → HostageKillerAttack 9.
//! - HostageKillerAttack ENTER 0x15c940:22-29: the hostage alive → the 1 s clock (msg 10, delay
//!   FRAME_RATE_INT) and the aim anim 9; its case 3 is `SeenAndAttacking` only (music) — the
//!   state holds with Bond in sight. Case 10 → the execution anim 0x58 (done-msg 5); case 5 →
//!   msg 0xb to the hostage (→ HostageDie 0xb → HostageDead 0xf, whose prop 0x53 raises fail
//!   reason 9 = the civilians' channel 0x60 [M 0x172628:14-17; ally.rs]) and Attack.
//! - The pairing holds the killer at his post: `+0x4F8 |= 0x10` [M 0x15c728:24-25].
//! Live: the clock and the execution are confirmed on a fresh-boot PCSX2 run [L
//! audits/live-1129-hostage/near.txt: sighted at f20, state 9 at f500 (+480), the geisha 0x0b at
//! f560 and 0x0f with ch 0x60 = 1 at f660].
//! On the old code the first-sight msg 10 was never sent and state 9's UPDATE left for Attack on
//! sight, so a spotted killer never executed his hostage and never held his post.

#[path = "common/walker.rs"]
mod walker;

use nf_game::drone::state;
use walker::Walker;

fn iso() -> String { std::env::var("NF_ISO").expect("NF_ISO") }

/// The 0x17 killer (#5, death ch 0x88) and geisha 1 (#23, rescue ch 0x49) [D placements].
fn pair(w: &Walker) -> (usize, usize) {
    let sim = w.scene.sim.as_ref().unwrap();
    let ki = sim.drones.list.iter().position(|d| d.mode == 4 && (d.pos[0] + 45.6).abs() < 0.5 && (d.pos[2] - 10.9).abs() < 0.5).expect("the 0x17 killer [D]");
    let hi = sim.drones.list.iter().position(|d| d.mode == 5 && d.second_channel == 0x49).expect("geisha 1 [D]");
    (ki, hi)
}

fn enable(w: &mut Walker) -> (usize, usize) {
    w.wait(120);
    let (ki, hi) = pair(w);
    let sim = w.scene.sim.as_mut().unwrap();
    sim.drones.channels.set(0x17, 1, sim.drones.frame);
    w.wait(60);
    (ki, hi)
}

#[test]
fn a_spotted_killer_executes_his_hostage_on_the_8_plus_1_second_clock() {
    let mut w = Walker::new(nf_view::load(&iso(), "07000002.bin", false).expect("load 07000002"));
    let (ki, hi) = enable(&mut w);
    {
        let sim = w.scene.sim.as_ref().unwrap();
        assert_eq!(sim.drones.list[ki].hostage_target, Some(hi), "paired [M 0x144030]");
        assert!(!sim.drones.list[ki].ever_seen_3c, "not sighted yet");
    }
    // Bond stands in the killer's view (the shared walker keeps him alive; no shot is fired).
    let kpos = w.scene.sim.as_ref().unwrap().drones.list[ki].pos;
    w.scene.sim.as_mut().unwrap().bond.pos = [kpos[0] + 3.0, kpos[1], kpos[2]];
    let (mut seen_at, mut attack9_at, mut die_at) = (None, None, None);
    for _ in 0..1200u32 {
        w.tick(Default::default(), false);
        let sim = w.scene.sim.as_ref().unwrap();
        let f = sim.drones.frame;
        let k = &sim.drones.list[ki];
        if seen_at.is_none() && k.ever_seen_3c { seen_at = Some(f); }
        if attack9_at.is_none() { attack9_at = k.log.iter().find(|(_, s)| *s == state::HOSTAGE_KILLER_ATTACK).map(|(t, _)| *t); }
        let h = sim.drones.list[hi].state;
        if die_at.is_none() && (h == state::HOSTAGE_DIE || h == state::HOSTAGE_DEAD) { die_at = Some(f); }
        if die_at.is_some() && h == state::HOSTAGE_DEAD { break; }
    }
    let sim = w.scene.sim.as_ref().unwrap();
    let seen = seen_at.expect("the killer sights Bond three units away");
    let k9 = attack9_at.unwrap_or_else(|| panic!("msg 10 at sight + 8 s routes Global → HostageKillerAttack 9 [M 0x175ef0:88-90, 0x15b830:50-57]; killer state {:#x}, log {:?}",
        sim.drones.list[ki].state, sim.drones.list[ki].log.iter().rev().take(12).collect::<Vec<_>>()));
    // The self-message is routed at the head of the tick it falls due; the sighting itself lands in
    // the vision pass, so the entry is 480 ticks after the sighting's frame, give or take the one
    // tick the queue drain adds.
    assert!((480..=482).contains(&(k9 - seen)), "state 9 enters 8 s after the first sighting [M FRAME_RATE_INT << 3], got {} ticks", k9 - seen);
    eprintln!("[clock] sighted {seen}, state 9 at {k9} (+{}), hostage down {:?}", k9 - seen, die_at);
    let die = die_at.unwrap_or_else(|| panic!("state 9's 1 s clock → anim 0x58 → msg 0xb kills the hostage [M 0x15c940]; hostage state {:#x}, killer state {:#x}",
        sim.drones.list[hi].state, sim.drones.list[ki].state));
    // The hostage's death message comes from the execution anim's own event 0xE [M 0x13b750:78-85],
    // not its done-msg: the game's geisha is in HostageDie 0x0b 50-70 ticks after the killer enters
    // state 9, while he is still in 9 [L audits/live-1129-hostage/near.txt: 9 in (490,500], 0x0b in
    // (550,560], the killer back in 0x67 only in (650,660]].
    assert!((60..=80).contains(&(die - k9)), "HostageDie follows state 9 by the 1 s aim + the anim's event-0xE frame + the 10-tick delay [M 0x15c940:28, 0x13b750:78-85; L near.txt], got {} ticks", die - k9);
    let left9 = sim.drones.list[ki].log.iter().find(|(t, s)| *t > k9 && *s != state::HOSTAGE_KILLER_ATTACK).map(|(t, _)| *t);
    assert!(left9.is_some_and(|t| t > die), "the killer is still in state 9 when she dies and leaves it on the anim's done-msg 5 [M 0x15c940 case 5; L near.txt], left at {left9:?}, she died at {die}");
    assert!(sim.drones.channels.on(0x60), "the executed geisha (prop 0x53) fails the mission: fail reason 9 → ch 0x60 [M 0x172628:14-17]");
    assert!(!sim.drones.channels.on(0x49), "and she was never rescued");
}

#[test]
fn the_paired_killer_holds_his_post_until_the_execution() {
    let mut w = Walker::new(nf_view::load(&iso(), "07000002.bin", false).expect("load 07000002"));
    let (ki, _hi) = enable(&mut w);
    let sim = w.scene.sim.as_ref().unwrap();
    assert!(sim.drones.list[ki].stationary, "the pairing sets +0x4F8 & 0x10, the hold bit [M 0x15c728:24-25]");
}

/// Sister: killing the killer inside the 8 s window saves the hostage — the clock's Global arm
/// needs health > 0 [M 0x15b830:52].
#[test]
fn killing_the_killer_inside_the_window_saves_the_hostage() {
    let mut w = Walker::new(nf_view::load(&iso(), "07000002.bin", false).expect("load 07000002"));
    let (ki, hi) = enable(&mut w);
    let kpos = w.scene.sim.as_ref().unwrap().drones.list[ki].pos;
    w.scene.sim.as_mut().unwrap().bond.pos = [kpos[0] + 3.0, kpos[1], kpos[2]];
    w.wait(30);
    w.shoot(ki, "the 0x17 killer");
    for _ in 0..900u32 { w.tick(Default::default(), false); }
    let sim = w.scene.sim.as_ref().unwrap();
    assert!(sim.drones.list[ki].log.iter().all(|(_, s)| *s != state::HOSTAGE_KILLER_ATTACK), "a dead killer never reaches state 9");
    assert!(sim.drones.channels.on(0x49), "geisha 1 is rescued [M 0x1441c0]");
    assert!(!matches!(sim.drones.list[hi].state, state::HOSTAGE_DIE | state::HOSTAGE_DEAD), "and alive");
}

/// 07000003's servants ride the same chain: killer #2 (ch 0x25, death 0x86) and servant #0 (rescue
/// ch 0x50) [D placements]. Spotted and left alive, the killer executes the servant; the rescue
/// channel 0x50 (an input of obj1's AND #436) never rises.
#[test]
fn a_spotted_07000003_killer_executes_his_servant() {
    let mut w = Walker::new(nf_view::load(&iso(), "07000003.bin", false).expect("load 07000003"));
    w.wait(120);
    let (ki, hi) = {
        let sim = w.scene.sim.as_ref().unwrap();
        let ki = sim.drones.list.iter().position(|d| d.mode == 4 && d.switch_channel == 0x25).expect("the 0x25 killer [D]");
        let hi = sim.drones.list.iter().position(|d| d.mode == 5 && d.second_channel == 0x50).expect("servant 0x50 [D]");
        (ki, hi)
    };
    let sim = w.scene.sim.as_mut().unwrap();
    sim.drones.channels.set(0x25, 1, sim.drones.frame);
    w.wait(60);
    assert_eq!(w.scene.sim.as_ref().unwrap().drones.list[ki].hostage_target, Some(hi), "paired [M 0x144030]");
    let kpos = w.scene.sim.as_ref().unwrap().drones.list[ki].pos;
    w.scene.sim.as_mut().unwrap().bond.pos = [kpos[0] + 3.0, kpos[1], kpos[2]];
    let mut dead = false;
    for _ in 0..1200u32 {
        w.tick(Default::default(), false);
        if w.scene.sim.as_ref().unwrap().drones.list[hi].state == state::HOSTAGE_DEAD { dead = true; break; }
    }
    let sim = w.scene.sim.as_ref().unwrap();
    assert!(dead, "the spotted killer executes the servant [M 0x175ef0:88-90 → 0x15b830 → 0x15c940]; servant {:#x}, killer {:#x}",
        sim.drones.list[hi].state, sim.drones.list[ki].state);
    assert!(sim.drones.list[ki].log.iter().any(|(_, s)| *s == state::HOSTAGE_KILLER_ATTACK), "through state 9");
    assert!(!sim.drones.channels.on(0x50), "the servant is never rescued");
}
