//! The alarm rebroadcast and scripted guards. While `switch_channels[0x96]` is on,
//! `Drone_InitComms` 0x139520:255-260 sends msg 0x1e every 30 frames through
//! `Drone_Message(0, 0x1e, 0, 0)` → `Drone_SM_BroadcastMsg` 0x175aa8 (receiver 0, no delay) →
//! `Drone_SM_RouteMsg` 0x172128, whose receiver-0 walk skips every drone in state WaitSwitch 1,
//! PlayScript 3, HostageDead 0xf, Dead 0x47 or Fade 0x48 [M 0x172128:107-142]. A guard playing
//! his start script keeps playing it when the alarm sounds; the next rebroadcast after the script
//! ends takes him.
//!
//! 07000003: two guards (start script 0x060005e6) are in PlayScript about two seconds into the
//! level [D placements; the port's own state at tick 120]. The test raises ch 0x96 there (the
//! level's own writer is script 0x06000563 [D]) and checks the alarm tick. Opt-in via `NF_ISO`.
//! State ids are raw so the file compiles against the old code, which threw both guards out of
//! their scripts on the first alarm frame.

#[test]
fn the_alarm_broadcast_skips_guards_playing_a_script() {
    let Ok(iso) = std::env::var("NF_ISO") else { eprintln!("NF_ISO not set, skipping"); return };
    let mut scene = nf_view::load(&iso, "07000003.bin", false).expect("load 07000003");
    let sim = scene.sim.as_mut().unwrap();
    for _ in 0..120 { sim.step_bond(Default::default(), false, false, false); }
    let scripted: Vec<usize> = sim.drones.list.iter().enumerate()
        .filter(|(_, d)| d.present && d.enabled && d.state == 3).map(|(i, _)| i).collect();
    assert!(!scripted.is_empty(), "07000003 has guards in PlayScript at tick 120");
    let f = sim.drones.frame;
    sim.drones.channels.set(0x96, 1, f);
    sim.step_bond(Default::default(), false, false, false);
    let alarm_frame = sim.drones.last_alarm.expect("the alarm broadcast ran");
    assert_eq!(alarm_frame, sim.drones.frame, "the first broadcast is on the raise tick");
    for &i in &scripted {
        let d = &sim.drones.list[i];
        assert_eq!(d.state, 3, "guard {i} keeps his script through the broadcast [M 0x172128:107-142]; state {:#x}", d.state);
    }
    // Once the scripts end the 30-frame rebroadcast reaches them: within 20 s every one of
    // them has left PlayScript (the sister check: the alarm is not simply dropped).
    for _ in 0..1200 {
        sim.step_bond(Default::default(), false, false, false);
        if scripted.iter().all(|&i| sim.drones.list[i].state != 3) { break; }
    }
    for &i in &scripted {
        assert_ne!(sim.drones.list[i].state, 3, "guard {i} leaves his script within 20 s");
    }
}
