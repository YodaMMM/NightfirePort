//! script-records-0d-12: the per-record pass over the level script data of 0700000d, 07000011 and
//! 07000012 (docs/reports/s-scripts-0d-12-1129.md has the table). Each test loads the level through
//! the real load path, raises a record's input the way its writer does, and steps until the game's
//! effect. Evidence: [D] the placement params (nf-extract placements-all / triggers / nis dumps),
//! [M] the decompile addresses named per assert.
//!
//! SP state words [M SP_CreateScriptPlayer 0x1db9a8:72-86, SP_LoadScript 0x1dbc08:41-55, SP_Update
//! 0x1dbda8]: mode A 1 → state 7 (load on the first update → play, state 2); mode A 8 → loaded at
//! create, looping, state 6; any other non-zero mode → loaded, run once, stopped, state 1; mode 0
//! with a mask → state 0. The trigger bits: 1 = `switch_channels[p6]` on, 2 = a hit, 4 = SP_Activate.
use nf_game::player::Input;

fn iso() -> Option<String> { std::env::var("NF_ISO").ok() }

fn load(archive: &str) -> nf_view::scene::Scene {
    nf_view::load(iso().expect("NF_ISO").as_str(), archive, false).expect("load")
}

fn sim(s: &mut nf_view::scene::Scene) -> &mut nf_view::scene::Sim { s.sim.as_mut().unwrap() }

fn step(s: &mut nf_view::scene::Scene, n: u32) {
    for _ in 0..n { sim(s).step_bond(Input::default(), false, false, false); }
}

fn sp(s: &mut nf_view::scene::Scene, placement: usize) -> &mut nf_game::nis::Player {
    sim(s).drones.scripts.players.iter_mut().find(|p| p.placement == placement).unwrap_or_else(|| panic!("SP #{placement} [D]"))
}

fn delay(s: &mut nf_view::scene::Scene, placement: usize) -> Option<i32> {
    let p = sp(s, placement);
    p.info[p.cur].as_ref().map(|x| x.delay)
}

fn clock(s: &mut nf_view::scene::Scene, placement: usize) -> Option<f32> {
    let p = sp(s, placement);
    p.info[p.cur].as_ref().map(|x| x.clock)
}

/// Raise a channel the way a script event 0xD or an SP out write does.
fn raise(s: &mut nf_view::scene::Scene, c: u32) {
    sim(s).drones.channels.set_script(c, 1, 0);
}

/// 0700000d's three ScriptPlayers [D map 49]:
/// - #377 (0x0600068F, the loadable-pack camera script in 0780000d.bin; modes [1, 0], p4 = 1,
///   mask 0): state 7 → played from the first update (state 2), the stay byte deletes it at the end.
/// - #492 crane rotate (0x06000A08, mode 0x40, p4 = 1, mask 1, ch 0x0A): primed to state 1; ch 0x0A
///   (the use plate #450's out) plays it (state 2) and the stay byte ends it in state 5.
/// - #115 shipping crane (0x060009EF, modes [8, 1], mask 1, ch 0x2B): primed looping in state 6 and
///   held at t0 by stream 3's event 3 (p0 = 0 → delay −1 [M 0x1d94c0:98-103]); ch 0x2B (the use
///   plate #460 and the handle SS #112) clears the delay through the state-6 arm [M 0x1dbda8 case 6].
#[test]
fn d0_script_players_follow_their_channels() {
    let Some(_) = iso() else { eprintln!("NF_ISO not set; skipping"); return };
    let mut s = load("0700000d.bin");
    step(&mut s, 2);
    assert_eq!(sp(&mut s, 377).state, 2, "#377 mode 1 → state 7 → played on the first update [M 0x1dbda8 case 7]");
    assert_eq!(sp(&mut s, 492).state, 1, "#492 mode 0x40 → primed, state 1 [M 0x1dbc08:50-55]");
    assert_eq!(sp(&mut s, 115).state, 6, "#115 mode 8 → looping, state 6 [M 0x1dbc08:46-49]");
    assert_eq!(delay(&mut s, 115), Some(-1), "#115 held at t0 by its event 3 (p0 = 0) [D 060009EF s3; M 0x1d94c0:98-103]");
    let c0 = clock(&mut s, 115).unwrap();
    step(&mut s, 30);
    assert_eq!(clock(&mut s, 115).unwrap(), c0, "sister: the held crane does not advance");
    raise(&mut s, 0x2b);
    step(&mut s, 30);
    assert_eq!(delay(&mut s, 115), Some(0), "ch 0x2B → the state-6 arm clears the delay [M 0x1dbda8 case 6]");
    assert!(clock(&mut s, 115).unwrap() > c0 + 20.0, "the crane script runs once ch 0x2B is on");
    assert!(!sim(&mut s).drones.channels.on(0x0a), "sister: ch 0x0A is off before the plate");
    raise(&mut s, 0x0a);
    step(&mut s, 2);
    assert_eq!(sp(&mut s, 492).state, 2, "ch 0x0A → #492 state 1 → 2 [M 0x1dbda8 case 1]");
    // #377 is 800 ticks [D 0600068F length]; #492 is 750 [D 06000A08 length]. Both carry p4 = 1.
    let mut ended = (false, false);
    for _ in 0..1000 {
        step(&mut s, 1);
        if sp(&mut s, 377).deleted { ended.0 = true; }
        if sp(&mut s, 492).deleted { ended.1 = true; }
        if ended.0 && ended.1 { break; }
    }
    assert!(ended.0, "#377 ends and deletes (p4 = 1 → state 5) [M 0x1dbda8 case 2]");
    assert!(ended.1, "#492 ends and deletes (p4 = 1 → state 5)");
    assert!(sim(&mut s).drones.npc_enabled, "#377's event 7 flag re-enables the drones at Script_Free [M 0x1da880:41]");
}

/// 0700000d's AND #434 [D: inputs 0x1E, 0x1F, 0x28 → out 0x64]: 0x28 is the Touch #433's out
/// (cleared by the zero pass every tick [M 0x1b1900:31-35]), so Bond stands in #433 while 0x1E and
/// 0x1F are up. Sister: without #433 the AND stays off [M 0x1b1a78 case 3].
#[test]
fn d0_and_434_needs_all_three_inputs() {
    let Some(_) = iso() else { eprintln!("NF_ISO not set; skipping"); return };
    let mut s = load("0700000d.bin");
    step(&mut s, 2);
    raise(&mut s, 0x1e);
    raise(&mut s, 0x1f);
    step(&mut s, 5);
    assert!(!sim(&mut s).drones.channels.on(0x64), "sister: two of three inputs leave 0x64 off");
    let t = sim(&mut s).drones.triggers.iter().find(|t| t.placement == 433).expect("Touch #433 [D]").clone();
    let c = [(t.lo[0] + t.hi[0]) * 0.5, (t.lo[1] + t.hi[1]) * 0.5, (t.lo[2] + t.hi[2]) * 0.5];
    let mut seen = false;
    let mut c28 = false;
    // The plate's triangles are its own planes, not the box: sweep a grid over the box at the
    // floor (the spawners #236/#263 stand at y −0.015 inside it [D]).
    for k in 0..120u32 {
        let (gx, gz) = ((k % 10) as f32 / 9.0, (k / 10) as f32 / 11.0);
        let at = [t.lo[0] + gx * (t.hi[0] - t.lo[0]), 1.05, t.lo[2] + gz * (t.hi[2] - t.lo[2])];
        { let sm = sim(&mut s); sm.bond.pos = at; sm.bond.vel = [0.0; 3]; }
        step(&mut s, 1);
        c28 |= sim(&mut s).drones.channels.on(0x28);
        if sim(&mut s).drones.channels.on(0x64) { seen = true; break; }
    }
    eprintln!("0d #433 box {:?}..{:?} ch28 seen {c28} bond {:?}", t.lo, t.hi, sim(&mut s).bond.pos);
    assert!(seen, "Bond inside #433 (out 0x28) with 0x1E/0x1F on → AND #434 writes 0x64 [M 0x1b1a78 case 3]");
}

/// 0700000d's sound trigger #516 [D: on 0x67, one-shot, id 333] fires on the crane's Bond-moment
/// channel (the script TouchOnce entity of 0x060009EF stream 2, params [0x67, 8] [D]).
#[test]
fn d0_sound_trigger_516_plays_on_ch_67() {
    let Some(_) = iso() else { eprintln!("NF_ISO not set; skipping"); return };
    let mut s = load("0700000d.bin");
    step(&mut s, 2);
    assert!(!sim(&mut s).drones.sound_triggers.playing(333), "sister: idle before ch 0x67");
    raise(&mut s, 0x67);
    step(&mut s, 2);
    assert!(sim(&mut s).drones.sound_triggers.playing(333), "ch 0x67 → Sound_Play3D(333) [M 0x1b2790:29-36]");
}

/// 07000011's two ScriptPlayers [D map 43]:
/// - #263 Q-worm computer (0x060008C0, modes [8, 1], mask 1, ch 0x38): looping in state 6, held at t0
///   (stream 1 event 3, p0 = 0 [D]); ch 0x38 clears the delay.
/// - #313 the shaft fall (0x0600098A, mode 0, mask 1, ch 0x7C): state 0; the plunge plates #314-#318
///   (out 0x7C) start it [M 0x1dbda8 case 0] and its stream 6 writes ch 0x62 = 1 [D event 0xD].
#[test]
fn e11_script_players_follow_their_channels() {
    let Some(_) = iso() else { eprintln!("NF_ISO not set; skipping"); return };
    let mut s = load("07000011.bin");
    step(&mut s, 2);
    assert_eq!(sp(&mut s, 263).state, 6, "#263 mode 8 → state 6");
    assert_eq!(delay(&mut s, 263), Some(-1), "#263 held at t0 [D 060008C0 s1 event 3]");
    assert_eq!(sp(&mut s, 313).state, 0, "#313 mode 0, mask 1 → state 0");
    raise(&mut s, 0x38);
    step(&mut s, 5);
    assert_eq!(delay(&mut s, 263), Some(0), "ch 0x38 → #263's delay cleared [M 0x1dbda8 case 6]");
    assert!(!sim(&mut s).drones.channels.on(0x62), "sister: ch 0x62 off before the fall");
    raise(&mut s, 0x7c);
    let mut seen = false;
    for _ in 0..200 {
        step(&mut s, 1);
        if sim(&mut s).drones.channels.on(0x62) { seen = true; break; }
    }
    assert!(seen, "ch 0x7C → #313 plays 0x0600098A, stream 6 writes ch 0x62 [D; M 0x1d94c0 case 0xd]");
}

/// 07000011's SEQ-AND #256 [D: inputs 0x38, 0x39 → out 0x35]: 0x39 is the Touch #257's out.
/// 0x38 first, then Bond in #257 → the window test `time[0x38] − 4 <= time[0x39]` holds → 0x35
/// [M 0x1b1a78 case 4]. Sister: #257 alone (0x38 off) leaves 0x35 off.
#[test]
fn e11_seq_and_256_fires_in_order() {
    let Some(_) = iso() else { eprintln!("NF_ISO not set; skipping"); return };
    let mut s = load("07000011.bin");
    step(&mut s, 2);
    let t = sim(&mut s).drones.triggers.iter().find(|t| t.placement == 257).expect("Touch #257 [D]").clone();
    let c = [(t.lo[0] + t.hi[0]) * 0.5, (t.lo[2] + t.hi[2]) * 0.5];
    let mut stand = |s: &mut nf_view::scene::Scene, n: u32| -> bool {
        let mut hit = false;
        for _ in 0..n {
            { let sm = sim(s); sm.bond.pos = [c[0], t.lo[1] + 1.2, c[1]]; sm.bond.vel = [0.0; 3]; }
            step(s, 1);
            hit |= sim(s).drones.channels.on(0x35);
        }
        hit
    };
    assert!(!stand(&mut s, 20), "sister: #257 alone leaves 0x35 off");
    raise(&mut s, 0x38);
    assert!(stand(&mut s, 20), "0x38 then #257 → SEQ-AND #256 writes 0x35 [M 0x1b1a78 case 4]");
}

/// 07000011's sound triggers at difficulty 1 [D map 43; M SoundTrigger_Create 0x1b2628:24-40]:
/// #279 (on 0x7E, id 632) and #286 (on 0x66, id 331) are created; #231/#237/#238 (p6 = 7, the
/// difficulty-3 lines) and #289 (p6 = 6, difficulty 2) are not.
#[test]
fn e11_sound_triggers_gate_by_difficulty_and_fire() {
    let Some(_) = iso() else { eprintln!("NF_ISO not set; skipping"); return };
    let mut s = load("07000011.bin");
    step(&mut s, 2);
    let ids: Vec<u16> = sim(&mut s).drones.sound_triggers.list.iter().map(|t| t.id).collect();
    assert!(ids.contains(&632) && ids.contains(&331), "#279/#286 created: {ids:?}");
    assert!(!ids.contains(&703), "the difficulty-gated 703 lines are not created at difficulty 1: {ids:?}");
    for (c, id) in [(0x7e, 632u16), (0x66, 331)] {
        let on = sim(&mut s).drones.channels.on(c);
        eprintln!("11: ch {c:#x} on at start {on}, bond {:?}", sim(&mut s).bond.pos);
        assert_eq!(sim(&mut s).drones.sound_triggers.playing(id), on, "sister: {id} plays only with its channel on");
        raise(&mut s, c);
        step(&mut s, 2);
        assert!(sim(&mut s).drones.sound_triggers.playing(id), "ch {c:#x} → {id} [M 0x1b2790]");
    }
}

/// 07000012's ScriptPlayers and mixers [D map 38]:
/// - #662 table fall (0x060005BB, mode 0x40, p4 = 1, mask 4): primed, state 1; SP_Activate's bit 4
///   plays it [M 0x1dc338:34-45 → 0x1dbda8 case 1].
/// - SEQ-AND #690 [D: inputs 0x34, 0x43 → 0x44]: 0x43 is the Touch #689/#695 out.
#[test]
fn f12_table_sp_and_seq_and_690() {
    let Some(_) = iso() else { eprintln!("NF_ISO not set; skipping"); return };
    let mut s = load("07000012.bin");
    step(&mut s, 2);
    assert_eq!(sp(&mut s, 662).state, 1, "#662 primed, state 1");
    step(&mut s, 10);
    assert_eq!(sp(&mut s, 662).state, 1, "sister: no activation, no play");
    sp(&mut s, 662).activated = true;
    step(&mut s, 2);
    assert_eq!(sp(&mut s, 662).state, 2, "SP_Activate (mask 4) → state 2 [M 0x1dbda8 case 1]");
    let t = sim(&mut s).drones.triggers.iter().find(|t| t.placement == 695).expect("Touch #695 [D]").clone();
    let c = [(t.lo[0] + t.hi[0]) * 0.5, (t.lo[2] + t.hi[2]) * 0.5];
    raise(&mut s, 0x34);
    let mut seen = false;
    for _ in 0..30 {
        { let sm = sim(&mut s); sm.bond.pos = [c[0], t.lo[1] + 1.2, c[1]]; sm.bond.vel = [0.0; 3]; }
        step(&mut s, 1);
        seen |= sim(&mut s).drones.channels.on(0x44);
    }
    assert!(seen, "0x34 then #695 (out 0x43) → SEQ-AND #690 writes 0x44 [M 0x1b1a78 case 4]");
}

/// 07000012's sound triggers [D map 38]: #747 (on 0x65, id 333) and #750 (on 0x87, id 1150,
/// global) — both with OFF word 0.
#[test]
fn f12_sound_triggers_fire_on_their_channels() {
    let Some(_) = iso() else { eprintln!("NF_ISO not set; skipping"); return };
    let mut s = load("07000012.bin");
    step(&mut s, 2);
    for (c, id) in [(0x65, 333u16), (0x87, 1150)] {
        assert!(!sim(&mut s).drones.sound_triggers.playing(id), "sister: {id} idle");
        raise(&mut s, c);
        step(&mut s, 2);
        assert!(sim(&mut s).drones.sound_triggers.playing(id), "ch {c:#x} → {id} [M 0x1b2790]");
    }
}

/// No trigger writes channel 0 [M Trigger_Update disasm 0x1b1c0c `beqz t1` over the case-2 write;
/// Trigger_Calc 0x1b1900:31-35]. 0700000a's laser beams are out-0 Touch rows with the player mask
/// (#608 etc., params [0, 8] [D]); the port wrote ch 0 = 1 while Bond stood in one, and every idle
/// sound trigger with OFF word 0 then killed itself [M 0x1b2790:15 reads `switch_channels[off]`] —
/// all six of 0a's (the voice lines 1153-1155 among them [D #734/#737/#740]). Bond stands in the
/// first beam, then ch 0xAD (#734's on, the TouchOnce #733's out [D]) must still play line 1153.
#[test]
fn a0_standing_in_a_laser_beam_keeps_the_voice_lines() {
    let Some(_) = iso() else { eprintln!("NF_ISO not set; skipping"); return };
    let mut s = load("0700000a.bin");
    step(&mut s, 2);
    let beams: Vec<nf_game::triggers::Trigger> = sim(&mut s).drones.triggers.iter()
        .filter(|t| t.kind == nf_game::triggers::kind::TOUCH && t.out == 0 && !t.tris.is_empty() && t.mask == 8)
        .cloned().collect();
    assert!(!beams.is_empty(), "the out-0 player-mask laser Touch rows [D #608..]");
    let mut ch0 = false;
    let mut touched = 0;
    'beams: for beam in &beams {
        let c = [(beam.lo[0] + beam.hi[0]) * 0.5, (beam.lo[1] + beam.hi[1]) * 0.5, (beam.lo[2] + beam.hi[2]) * 0.5];
        for k in 0..8 {
            let a = k as f32 * std::f32::consts::FRAC_PI_4;
            let at = [c[0] + 0.3 * a.sin(), c[1] - 0.6, c[2] + 0.3 * a.cos()];
            for _ in 0..4 {
                { let sm = sim(&mut s); sm.bond.pos = at; sm.bond.vel = [0.0; 3]; }
                step(&mut s, 1);
                let sm = sim(&mut s);
                ch0 |= sm.drones.channels.on(0);
                let p = sm.bond.pos;
                let body = ([p[0], p[1] + 0.275, p[2]], [p[0], p[1] + 0.55 - nf_game::player::ROOT_HEIGHT, p[2]], 0.55);
                if nf_game::drone::human_touchers(p, body, false, false, false).iter().any(|t| beam.touched_by(t)) { touched += 1; }
            }
            if touched > 0 && ch0 { break 'beams; }
        }
    }
    eprintln!("out-0 beams {} touched ticks {touched} ch0 {ch0}", beams.len());
    assert!(touched > 0, "Bond reaches at least one out-0 beam (the toucher meets its glist)");
    assert!(!sim(&mut s).drones.sound_triggers.playing(1153), "sister: line 1153 idle before ch 0xAD");
    raise(&mut s, 0xad);
    step(&mut s, 2);
    assert!(sim(&mut s).drones.sound_triggers.playing(1153), "ch 0xAD → line 1153 still plays after the beam [M 0x1b2790]");
    assert!(!ch0, "an out-0 Touch writes no channel [M 0x1b1c0c]");
}
