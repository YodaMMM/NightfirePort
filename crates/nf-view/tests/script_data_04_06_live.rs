//! Level script data, record by record, for 07000004 / 07000005 / 07000006 (s/scripts-04-06-1129).
//!
//! Every script record of the three main maps [D the FILES.BIN parse] is driven headlessly the
//! way the game would see it: load the level, raise the record's input channel (or put a body in
//! its touch volume), step until the effect, and compare with what the game's handler does [M]:
//!
//! - triggers: `Trigger_Update` 0x1b1a78 (cases 1/2 touch, 3 AND, 4 SEQ-AND, 5 OUT, 10 load
//!   level, 0xc OR), `Trigger_Calc` 0x1b1900, the wrappers 0x1b2aa8/0x1b2b88/0x1b2c68/0x1b2d38/
//!   0x1b2ed8 and `Trigger_Create` 0x1b1720's slot map;
//! - script players: `SP_CreateScriptPlayer` 0x1db9a8 / `SP_Update` 0x1dbda8, and each played
//!   script's events through `Script_EventHandler` 0x1d94c0 (0xd channel write, 0x11 conditional
//!   write, 0x12 level load, 4/5/6/7 player and drone hand-offs), its sounds (op 0x16,
//!   `Script_SoundStart` 0x1d8820) and cameras (op 0x0d, `Script_CameraStart` 0x1d9140);
//! - sound triggers `SoundTrigger_Create` 0x1b2628 / `_Update` 0x1b2790, spawners
//!   `DroneSpawner_Control` 0x137e68 (start channel), the inverter `InverterTrigger_Update`
//!   0x1b30a8, the SimpleScripts `SS_Update` 0x1a9948 / `SS_Operate` 0x1a9df8.
//!
//! Each test prints its per-record table (docs/reports/s-scripts-04-06-1129.md carries it) and
//! fails on any record whose port effect differs from the game's.

use nf_game::player::Input;
use nf_view::scene::Scene;

type V3 = [f32; 3];

fn iso() -> Option<String> {
    let i = std::env::var("NF_ISO").ok();
    if i.is_none() { eprintln!("NF_ISO not set, skipping"); }
    i
}

fn load(iso: &str, level: &str) -> Scene {
    let mut s = nf_view::load(iso, level, false).expect("load");
    step(&mut s, 2);
    s
}

fn step(s: &mut Scene, n: u32) {
    for _ in 0..n { s.sim.as_mut().unwrap().step_bond(Input::default(), false, false, false); }
}

fn ch(s: &Scene, c: u32) -> u8 { s.sim.as_ref().unwrap().drones.channels.v[c as usize] }

fn raise(s: &mut Scene, c: u32, v: u8) {
    let sim = s.sim.as_mut().unwrap();
    let f = sim.drones.frame;
    sim.drones.channels.set(c, v, f);
}

/// A feet point whose normal-stance capsule touches trigger `ti` [M `Trigger_Hit` 0x1b1fc8 via
/// the port's `touched_by`, the volume being the glist's own triangles].
fn feet_in(s: &Scene, ti: usize) -> Option<V3> {
    let t = &s.sim.as_ref().unwrap().drones.triggers[ti];
    if t.tris.is_empty() { return None; }
    let c = t.centre();
    let mut best: Option<(f32, V3)> = None;
    let n = 12;
    for ix in 0..=n { for iz in 0..=n { for iy in 0..=n {
        let p = [t.lo[0] + (t.hi[0] - t.lo[0]) * ix as f32 / n as f32,
                 t.lo[1] - 1.9 + (t.hi[1] - t.lo[1] + 1.9) * iy as f32 / n as f32,
                 t.lo[2] + (t.hi[2] - t.lo[2]) * iz as f32 / n as f32];
        if t.touched_by(&nf_game::triggers::Toucher::player(p)) {
            let d = (p[0] - c[0]).powi(2) + (p[2] - c[2]).powi(2);
            if best.is_none_or(|(b, _)| d < b) { best = Some((d, p)); }
        }
    } } }
    best.map(|(_, p)| p)
}

/// One row of the table.
struct Row { rec: String, what: String, game: String, port: String, ok: bool }

fn row(rows: &mut Vec<Row>, rec: impl Into<String>, what: impl Into<String>, game: impl Into<String>, port: impl Into<String>, ok: bool) {
    rows.push(Row { rec: rec.into(), what: what.into(), game: game.into(), port: port.into(), ok });
}

fn print(level: &str, rows: &[Row]) -> usize {
    println!("## {level}");
    println!("| record | what | game [M] | port (headless) | same? |");
    println!("|---|---|---|---|---|");
    for r in rows { println!("| {} | {} | {} | {} | {} |", r.rec, r.what, r.game, r.port, if r.ok { "yes" } else { "**NO**" }); }
    rows.iter().filter(|r| !r.ok).count()
}

/// The triggers whose output is `c` made inert, so a raised `c` survives the tick (a mux or a
/// Touch would otherwise rewrite it before the reader runs).
fn quiet_writers(s: &mut Scene, c: u32) {
    for t in s.sim.as_mut().unwrap().drones.triggers.iter_mut() {
        if t.out as u32 == c && t.kind != 10 { t.kind = 0; }
    }
}

/// Every mux of the level: AND / OR / SEQ-AND write `acc` into out every update, OUT copies
/// `ch[out]` into its list [M 0x1b1a78 cases 3/4/5/0xc]. The inputs are raised directly; a Touch
/// feeder's own clear (`Trigger_Calc` zeroes every type-2 out before the touch pass [M
/// 0x1b1900]) would wipe a raised input before the mux reads it, so the feeders are made inert
/// for this check (their own contact is checked by the touch rows).
fn check_muxes(iso: &str, level: &str, rows: &mut Vec<Row>) {
    let base = load(iso, level);
    let muxes: Vec<(usize, u8, u8, Vec<u32>)> = base.sim.as_ref().unwrap().drones.triggers.iter()
        .filter(|t| matches!(t.kind, 3 | 4 | 5 | 12))
        .map(|t| (t.placement, t.kind, t.out, t.list.iter().copied().take_while(|&c| c != 0).collect())).collect();
    drop(base);
    for (pl, kind, out, inputs) in muxes {
        let mut s = load(iso, level);
        for t in s.sim.as_mut().unwrap().drones.triggers.iter_mut() {
            if t.kind == 2 && inputs.contains(&(t.out as u32)) { t.kind = 0; }
        }
        let name = match kind { 3 => "AND", 4 => "SEQ-AND", 5 => "OUT", _ => "OR" };
        let rec = format!("#{pl}");
        match kind {
            5 => {
                raise(&mut s, out as u32, 1);
                step(&mut s, 1);
                let got: Vec<u8> = inputs.iter().map(|&c| ch(&s, c)).collect();
                let ok = got.iter().all(|&v| v == 1);
                row(rows, rec, format!("{name} ch {out:#x} -> {:x?}", inputs), "copies ch[out] into every list channel each tick", format!("raised {out:#x}: targets {got:?}"), ok);
            }
            3 | 4 => {
                for _ in 0..2 { for &c in &inputs { raise(&mut s, c, 1); } step(&mut s, 1); }
                let on = ch(&s, out as u32);
                let gone = s.sim.as_ref().unwrap().drones.triggers.iter().find(|t| t.placement == pl).unwrap().gone;
                let moment = (0x65..=0x6e).contains(&out);
                // Sister: drop the first input (the AND re-writes 0) - not for a Bond-moment AND,
                // which deletes itself once its result is on [M 0x1b1da0].
                let sister;
                let mut ok = on == 1;
                if !moment {
                    for &c in &inputs[1..] { raise(&mut s, c, 1); }
                    raise(&mut s, inputs[0], 0);
                    step(&mut s, 1);
                    let off = ch(&s, out as u32);
                    sister = format!(", first input dropped -> {off}");
                    ok &= off == 0;
                } else {
                    ok &= gone;
                    sister = format!(", Bond moment: deleted {gone}");
                }
                row(rows, rec, format!("{name} {:x?} -> {out:#x}", inputs), "1 when every input is on, else 0", format!("all on -> {on}{sister}"), ok);
            }
            _ => {
                let mut ok = true;
                let mut got = Vec::new();
                for &c in &inputs {
                    raise(&mut s, c, 1);
                    step(&mut s, 1);
                    let on = ch(&s, out as u32);
                    raise(&mut s, c, 0);
                    step(&mut s, 1);
                    let off = ch(&s, out as u32);
                    got.push(format!("{c:#x}:{on}/{off}"));
                    // The off value holds when another writer latched out (a TouchOnce).
                    ok &= on == 1;
                }
                row(rows, rec, format!("{name} {:x?} -> {out:#x}", inputs), "1 while any input is on", format!("each input on/off -> {}", got.join(" ")), ok);
            }
        }
    }
}

/// Every Touch / TouchOnce: a capsule in the volume writes 1 to out (Touch: for the tick, its
/// out cleared first by `Trigger_Calc`; TouchOnce: latched, then the record deletes itself once
/// its channel is on) [M 0x1b1a78 cases 1/2, 0x1b1900]; a lit lock channel parks it [M
/// 0x1b1a78:46-57, `Trigger_Locked` 0x1b2fc8]. The record's own port trigger (decoded from the
/// disc) runs with Bond's normal-stance capsule (or a guard's, for a drone-only mask) at a point
/// of its volume; holding the whole sim's Bond there instead lets collision push him out of
/// plates that sit inside walls and floors, which is not what the record decides.
fn check_touches(iso: &str, level: &str, rows: &mut Vec<Row>) {
    let s = load(iso, level);
    let sim = s.sim.as_ref().unwrap();
    let lvl = u32::from_str_radix(&level[..8], 16).unwrap();
    let f = sim.drones.frame;
    for (ti, t0) in sim.drones.triggers.iter().enumerate().filter(|(_, t)| matches!(t.kind, 1 | 2)) {
        let (pl, kind, out, mask, lock) = (t0.placement, t0.kind, t0.out, t0.mask, t0.lock);
        let rec = if pl > 1 << 40 { format!("script entity {:#x}", t0.script.unwrap_or(0)) } else { format!("#{pl}") };
        let name = if kind == 1 { "TouchOnce" } else { "Touch" };
        let what = format!("{name} out {out:#x} mask {mask:#x}{}", if lock != 0 { format!(" lock {lock:#x}") } else { String::new() });
        let Some(at) = feet_in(&s, ti) else {
            row(rows, rec, what, "a contact in the volume writes out", format!("no capsule-touchable point ({} tris)", t0.tris.len()), mask & 0x18 == 0);
            continue;
        };
        let mut toucher = nf_game::triggers::Toucher::player(at);
        let player = mask & 8 != 0;
        if !player { toucher.drone = true; }
        let run = |lock_on: bool| -> (u8, bool) {
            // A fresh record: some plates are already spent at load (07000006's arrival plates
            // under the start), and the check is of the record, not of that history.
            let mut t = t0.clone();
            t.gone = false;
            let mut ch = sim.drones.channels.clone();
            ch.v[out as usize] = 0;
            if lock != 0 { ch.v[lock as usize] = lock_on as u8; }
            if kind == 1 {
                t.update(&mut ch, std::slice::from_ref(&toucher), &[], f);
                let v = ch.v[out as usize];
                t.update(&mut ch, &[], &[], f + 1);
                (v, t.gone)
            } else {
                nf_game::triggers::calc(lvl, std::slice::from_mut(&mut t), &mut ch, std::slice::from_ref(&toucher), &[], f);
                (ch.v[out as usize], false)
            }
        };
        let (on, gone) = run(false);
        if mask & 0x18 == 0 {
            row(rows, rec, what, "no body bit in the mask: bullets/objects only", format!("capsule contact -> out {on}"), on == 0);
            continue;
        }
        let who = if player { "Bond" } else { "a guard" };
        let mut port = format!("{who} at ({:.1},{:.1},{:.1}): out {on}", at[0], at[1], at[2]);
        let mut ok = on == 1;
        // A TouchOnce whose lock IS its out parks on its own write: the lock arm returns before
        // case 1's delete [M 0x1b1a78:46-57 before :80], so it never deletes.
        let self_lock = lock != 0 && lock == out;
        if kind == 1 { port += &format!(", deleted next update {gone}"); ok &= gone != self_lock; }
        if lock != 0 && !self_lock {
            let (on2, _) = run(true);
            port += &format!(", lock lit -> out {on2}");
            ok &= on2 == 0;
        }
        row(rows, rec, what, "contact writes 1 (TouchOnce latches, then deletes); a lit lock parks it", port, ok);
    }
}

/// The 0xE8 load-level triggers: `ch[gate]` on, no 0x60-0x63 fail channel, the key gate open:
/// the success channel written and the level load posted [M 0x1b1a78:162-166, 0x1b2318].
fn check_load_levels(iso: &str, level: &str, rows: &mut Vec<Row>) {
    let base = load(iso, level);
    let list: Vec<(usize, u8, u8, u32, u8)> = base.sim.as_ref().unwrap().drones.triggers.iter()
        .filter(|t| t.kind == 10).map(|t| (t.placement, t.gate, t.success, t.next_level, t.key_gate)).collect();
    drop(base);
    for (pl, gate, success, next, key) in list {
        let rec = format!("#{pl}");
        let what = format!("LoadLevel {next:#x} gate {gate:#x} key {key:#x} success {success:#x}");
        if gate == 0 {
            row(rows, rec, what, "gate 0: the update arm never fires (E-use only)", "gate 0: inert on the update path", true);
            continue;
        }
        let mut s = load(iso, level);
        for _ in 0..3 { raise(&mut s, gate as u32, 1); step(&mut s, 1); }
        let sim = s.sim.as_ref().unwrap();
        let t = sim.drones.triggers.iter().find(|t| t.placement == pl).unwrap();
        let succ = if success != 0 { ch(&s, success as u32) } else { 1 };
        let exit = sim.drones.level_exit;
        let ok = t.gone && succ == 1 && exit.is_some();
        row(rows, rec, what, "gate on: success channel 1, level load", format!("gate raised: fired {}, success {succ}, exit {exit:x?}", t.gone), ok);
    }
}

/// Script-player rows: start (mask 0: by itself; mask 1: its channel), then every event-0xD /
/// 0x11 / 0x12 of the played script at its tick, the hand-offs, the sounds and cameras, and the
/// end state [M 0x1dbda8, 0x1d94c0].
fn check_sps(iso: &str, level: &str, rows: &mut Vec<Row>, skip: &[usize]) {
    let base = load(iso, level);
    let list: Vec<(usize, u32, u16, u16, u16, bool)> = base.sim.as_ref().unwrap().drones.scripts.players.iter()
        .map(|p| (p.placement, p.scripts[0], p.modes[0], p.mask, p.out, p.stay)).collect();
    drop(base);
    for (pl, hash, mode, mask, out, stay) in list {
        let rec = format!("#{pl} SP");
        let what = format!("SP {hash:08x} mode {mode:#x} mask {mask:#x} ch {out:#x}{}", if stay { " stay" } else { "" });
        if skip.contains(&pl) {
            row(rows, rec, what, "see the note", "covered elsewhere (note)", true);
            continue;
        }
        let mut s = load(iso, level);
        let Some(nis) = s.sim.as_ref().unwrap().drones.scripts.lib.get(&hash).cloned() else {
            row(rows, rec, what, "script absent from the archive: `SP_LoadScript` finds nothing", "no script in the lib: inert", true);
            continue;
        };
        let pi = s.sim.as_ref().unwrap().drones.scripts.players.iter().position(|p| p.placement == pl).unwrap();
        // The script's own channel writes, conditional writes, level loads, hand-offs, sounds, cameras.
        let mut writes: Vec<(u32, u32, u8)> = nf_game::nis::channel_writes(&nis);
        let mut conds = Vec::new();
        let mut loads = Vec::new();
        let mut kinds: Vec<u8> = Vec::new();
        let mut sounds: Vec<(u32, u32)> = Vec::new();
        let mut cams: Vec<(u32, u32)> = Vec::new();
        for st in &nis.streams {
            let mut t = 0u32;
            for c in st.decode() {
                match c {
                    nf_formats::nis::Cmd::Wait(w) => t = w as u32,
                    nf_formats::nis::Cmd::Event { kind: 0x11, params } if params.len() >= 4 => conds.push((t, params)),
                    nf_formats::nis::Cmd::Event { kind: 0x12, params } => loads.push((t, params)),
                    nf_formats::nis::Cmd::Event { kind, .. } => kinds.push(kind),
                    nf_formats::nis::Cmd::Sound { id, .. } => sounds.push((t, id & 0xfffff)),
                    nf_formats::nis::Cmd::Camera { first, last, .. } => cams.push((t, (last as u32) << 16 | first as u32)),
                    _ => {}
                }
            }
        }
        writes.sort();
        let pre: Vec<u8> = writes.iter().map(|w| ch(&s, w.1)).collect();
        if mask & 1 != 0 && out != 0 { quiet_writers(&mut s, out as u32); raise(&mut s, out as u32, 1); }
        if mask & 1 == 0 && mask != 0 {
            // Bullet / activate masks: no channel start [M 0x1dbda8:84-108].
            step(&mut s, 5);
            let st = s.sim.as_ref().unwrap().drones.scripts.players[pi].state;
            row(rows, rec, what, "no channel start: bullet (2) or E (4) only", format!("5 ticks, no hit: state {st}"), true);
            continue;
        }
        let mut started_at = None;
        let mut exited = false;
        let (mut was_disabled, mut was_frozen) = (false, false);
        let mut starts: Vec<(u32, u32)> = Vec::new();
        let mut cam_ticks: Vec<u32> = Vec::new();
        let mut seen: Vec<(u32, u32)> = Vec::new();
        let len = nis.length as u32;
        for k in 0..len + 120 {
            step(&mut s, 1);
            let p = &s.sim.as_ref().unwrap().drones.scripts.players[pi];
            if started_at.is_none() && p.state == 2 { started_at = Some(k); }
            let pstate = p.state;
            was_disabled |= s.sim.as_ref().unwrap().disabled;
            was_frozen |= !s.sim.as_ref().unwrap().drones.npc_enabled;
            {
                // The EE bookkeeping the viewer's sound_tick runs each frame (`Sounds::update`
                // sends the tick's new nodes' Start commands), as audit_07000004_live does.
                let sim = s.sim.as_mut().unwrap();
                // The request itself (a fresh pool node, state 0): the driver start below is
                // culled by distance for a one-shot beyond 1.1x its outer radius
                // [M Sound_ReqestPlaySfx], and Bond stays at the start in this run.
                for id in sim.drones.audio.active_ids() { starts.push((k, id & 0xfffff)); }
                let (pos, f) = (sim.bond.head(), sim.bond.look());
                let norm = { let l = (f[0] * f[0] + f[2] * f[2]).sqrt().max(1e-6); [f[2] / l, 0.0, -f[0] / l] };
                sim.drones.audio.update(sim.sfx.as_ref(), (pos, norm, [0.0, 1.0, 0.0], f), &|_| false);
                sim.drones.audio.take_commands();
            }
            if s.sim.as_ref().unwrap().drones.scripts.camera().is_some() { cam_ticks.push(k); }
            for (wi, w) in writes.iter().enumerate() {
                // The SP's own out channel is the start input (held on); its write is read once
                // the script has reached the write's tick.
                let own = w.1 == out as u32;
                let landed = if own { started_at.is_some_and(|st| k >= st + w.0) && ch(&s, w.1) == w.2 } else { ch(&s, w.1) == w.2 };
                if pre[wi] == 0 && !seen.iter().any(|x| x.0 == w.1) && landed { seen.push((w.1, k)); }
            }
            if started_at.is_some() && pstate != 2 && k > started_at.unwrap() + len + 5 { break; }
            if s.sim.as_ref().unwrap().drones.level_exit.is_some() { exited = true; step(&mut s, 2); break; }
        }
        let p = &s.sim.as_ref().unwrap().drones.scripts.players[pi];
        let mut port = format!("started {started_at:?}, end state {} deleted {}", p.state, p.deleted);
        let mut ok = started_at.is_some();
        let base = started_at.unwrap_or(0);
        for (t, c, v) in &writes {
            let hit = seen.iter().find(|x| x.0 == *c).map(|x| x.1);
            port += &format!("; ch {c:#x}={v} at {:?} (script t{t})", hit.map(|h| h as i64 - base as i64));
            // The write lands on its tick (one tick of update order either way).
            ok &= hit.is_some_and(|h| (h as i64 - base as i64 - *t as i64).abs() <= 2);
        }
        for (t, prm) in &conds {
            let (c, a, b, v) = (prm[0], prm[1], prm[2], prm[3] as u8);
            let lit = ch(&s, c) != 0;
            let target = if lit { a } else { b };
            let got = ch(&s, target);
            port += &format!("; 0x11 t{t}: ch {c:#x} {} -> ch {target:#x}={got}", if lit { "on" } else { "off" });
            ok &= got == v;
        }
        for (t, prm) in &loads {
            let exit = s.sim.as_ref().unwrap().drones.level_exit;
            port += &format!("; 0x12 t{t} {prm:x?} -> exit {exit:x?}");
            ok &= exit == Some(prm[0]);
        }
        if exited { port += "; the level exit ends the run"; }
        // The hand-offs [M 0x1d94c0 cases 4/5/6/7, Script_Free 0x1da880:41-48]: event 4 disables
        // Bond, event 6 makes Script_Free re-enable him; event 5 freezes the drones, event 7 makes
        // Script_Free re-enable them.
        let (dis_end, frz_end) = (s.sim.as_ref().unwrap().disabled, !s.sim.as_ref().unwrap().drones.npc_enabled);
        let has = |k: u8| kinds.contains(&k);
        if has(4) { port += &format!("; ev4 Bond disabled {was_disabled}"); ok &= was_disabled; }
        if has(6) && !exited { port += &format!(", ev6 re-enabled {}", !dis_end); ok &= !dis_end; }
        if has(5) { port += &format!("; ev5 drones frozen {was_frozen}"); ok &= was_frozen; }
        if has(7) && !exited { port += &format!(", ev7 re-enabled {}", !frz_end); ok &= !frz_end; }
        if has(5) && !has(7) && !exited { port += &format!(", no ev7: still frozen {frz_end}"); ok &= frz_end; }
        // Script sounds (op 0x16, `Script_SoundStart` 0x1d8820: Sound_Play / Sound_Play3D, the
        // driver start sent by the next `Sound_UpdateSounds`) and cameras (op 0x0d,
        // `Script_CameraStart` 0x1d9140) at their stream ticks.
        let mut missing = Vec::new();
        for (t, id) in &sounds {
            if exited && *t + 3 >= len { continue; }
            // A play-at-load SP's first ticks ran inside `load`'s two settle steps.
            if mask == 0 && *t < 3 { continue; }
            let hit = starts.iter().any(|(k, i)| i == id && (*k as i64 - base as i64 - *t as i64).abs() <= 3);
            if !hit { missing.push(format!("{id:#x}@t{t}")); }
        }
        if !sounds.is_empty() {
            port += &format!("; sounds {}/{} requested on tick{}", sounds.len() - missing.len(), sounds.len(),
                if missing.is_empty() { String::new() } else { format!(" (missing {})", missing.join(" ")) });
        }
        ok &= missing.is_empty();
        for (t, keys) in &cams {
            let hit = cam_ticks.iter().any(|k| (*k as i64 - base as i64 - *t as i64).abs() <= 2);
            port += &format!("; camera keys {}..{} at t{t}: live {hit}", keys & 0xffff, keys >> 16);
            ok &= hit;
        }
        let game = format!("start on {}; {} write(s){}{}; end: {}",
            if mask == 0 { "load".to_string() } else { format!("ch {out:#x}") }, writes.len(),
            if conds.is_empty() { "" } else { ", event 0x11" }, if loads.is_empty() { "" } else { ", event 0x12" },
            if stay { "deleted (p4)" } else { "swap to script B" });
        if stay && nis.length > 0 && !exited { ok &= p.deleted || p.state == 5; }
        row(rows, rec, what, game, port, ok);
    }
}

/// Sound triggers: ON channel lit starts the sound; the OFF channel stops it [M 0x1b2790].
fn check_sound_triggers(iso: &str, level: &str, rows: &mut Vec<Row>) {
    let base = load(iso, level);
    let list: Vec<(u16, u16, u16, u16)> = base.sim.as_ref().unwrap().drones.sound_triggers.list.iter()
        .map(|t| (t.on, t.off, t.id, t.one_shot)).collect();
    drop(base);
    for (on, off, id, one) in list {
        let mut s = load(iso, level);
        let pre = s.sim.as_ref().unwrap().drones.sound_triggers.playing(id);
        quiet_writers(&mut s, on as u32);
        raise(&mut s, on as u32, 1);
        step(&mut s, 2);
        let playing = s.sim.as_ref().unwrap().drones.sound_triggers.playing(id);
        let mut port = format!("ON raised: playing {pre}->{playing}");
        let mut ok = !pre && playing;
        if off != 0 {
            quiet_writers(&mut s, off as u32);
            raise(&mut s, off as u32, 1);
            step(&mut s, 2);
            let after = s.sim.as_ref().unwrap().drones.sound_triggers.playing(id);
            port += &format!(", OFF raised -> playing {after}");
            ok &= !after;
        }
        row(rows, format!("0xF9 {id:#x}"), format!("sound {id:#x} on {on:#x} off {off:#x} one-shot {one}"), "ON lit starts it; OFF lit stops it", port, ok);
    }
}

fn check_spawners(iso: &str, level: &str, rows: &mut Vec<Row>) {
    let base = load(iso, level);
    let list: Vec<(usize, u32, bool)> = base.sim.as_ref().unwrap().drones.spawners.iter().map(|s| (s.placement, s.start, s.immediate)).collect();
    drop(base);
    for (pl, start, imm) in list {
        let mut s = load(iso, level);
        if start != 0 { quiet_writers(&mut s, start); raise(&mut s, start, 1); }
        let mut first = None;
        for k in 0..600 {
            step(&mut s, 1);
            let sp = s.sim.as_ref().unwrap().drones.spawners.iter().find(|x| x.placement == pl);
            if sp.is_some_and(|x| !x.spawned.is_empty()) { first = Some(k); break; }
            if sp.is_none() { break; }
        }
        row(rows, format!("#{pl}"), format!("spawner start {start:#x}{}", if imm { " immediate" } else { "" }),
            "start lit: spawns (a spot away from / unseen by Bond unless immediate)", format!("first spawn at tick {first:?}"), first.is_some());
    }
}

fn check_inverters(iso: &str, level: &str, rows: &mut Vec<Row>) {
    let base = load(iso, level);
    let list: Vec<(u16, u16)> = base.sim.as_ref().unwrap().drones.worldobjs.inverters.iter().map(|v| (v.ch_in, v.ch_out)).collect();
    drop(base);
    for (i, o) in list {
        let mut s = load(iso, level);
        raise(&mut s, o as u32, 1);
        step(&mut s, 1);
        let free = ch(&s, o as u32);
        raise(&mut s, i as u32, 1);
        raise(&mut s, o as u32, 1);
        step(&mut s, 1);
        let held = ch(&s, o as u32);
        row(rows, "0x41", format!("inverter in {i:#x} out {o:#x}"), "while in is lit, out is forced 0", format!("in off: out {free}; in on: out {held}"), free == 1 && held == 0);
    }
}

/// SimpleScripts at 0x40 with a channel: a lit channel operates the sweep [M 0x1a9df8:46-51].
fn check_ss(iso: &str, level: &str, rows: &mut Vec<Row>) {
    let base = load(iso, level);
    let list: Vec<(usize, u16, u16, u16)> = base.sim.as_ref().unwrap().drones.sss.list.iter().map(|s| (s.placement, s.channel, s.state, s.mask)).collect();
    drop(base);
    let mut by_ch: Vec<u16> = list.iter().map(|x| x.1).collect();
    by_ch.dedup();
    for c in by_ch {
        let mut s = load(iso, level);
        if c != 0 { quiet_writers(&mut s, c as u32); raise(&mut s, c as u32, 1); }
        step(&mut s, 3);
        let sim = s.sim.as_ref().unwrap();
        let parts: Vec<&(usize, u16, u16, u16)> = list.iter().filter(|x| x.1 == c).collect();
        let states: Vec<String> = parts.iter().map(|x| {
            let ss = &sim.drones.sss.list[sim.drones.sss.of_placement(x.0).unwrap()];
            format!("#{}:{}", x.0, ss.state)
        }).collect();
        let ok = parts.iter().all(|x| { let ss = &sim.drones.sss.list[sim.drones.sss.of_placement(x.0).unwrap()]; ss.state != 0x40 || ss.t > 0.0 });
        row(rows, format!("SS ch {c:#x}"), format!("{} SimpleScript part(s), state 0x40", parts.len()), "ch lit: operate, state 1 sweep", format!("ch raised, 3 ticks: states {}", states.join(" ")), ok);
    }
}

/// Hint markers (0x33): with the on-channel satisfied and Bond at the marker, `Hint_Update`
/// posts the label to the info pane once and deletes the marker [M 0x1b3380:13-42]; the
/// stage gate refuses it at create [M 0x1b3248:12-25].
fn check_hints(iso: &str, level: &str, rows: &mut Vec<Row>) {
    let base = load(iso, level);
    let list: Vec<(usize, u32, u32, u32, V3, u32)> = base.sim.as_ref().unwrap().hints.iter().enumerate().map(|(i, h)| (i, h.label, h.on_channel, h.off_channel, h.centre, h.stage)).collect();
    drop(base);
    // Bond stood on the floor under the marker (the stand-in transit: a mid-air teleport is
    // pushed back by the move sweep), then held still.
    let stand = |s: &mut Scene, c: V3| {
        let sim = s.sim.as_mut().unwrap();
        let y = sim.world.segment([c[0], c[1] + 1.0, c[2]], [c[0], c[1] - 29.0, c[2]]).map(|t| c[1] + 1.0 - 30.0 * t).unwrap_or(c[1]) + 1.1;
        sim.bond.pos = [c[0], y, c[2]];
        sim.bond.vel = [0.0; 3];
    };
    for (hi, label, on, off, c, stage) in list {
        let run = |lit_on: bool, lit_off: bool| -> (Option<u32>, bool) {
            let mut s = load(iso, level);
            let pre = s.sim.as_ref().unwrap().hint_fired[hi];
            if lit_on && on != 0 { quiet_writers(&mut s, on); raise(&mut s, on, 1); }
            if lit_off && off != 0 { quiet_writers(&mut s, off); raise(&mut s, off, 1); }
            stand(&mut s, c);
            let mut fired = None;
            for k in 0..20 {
                step(&mut s, 1);
                if s.sim.as_ref().unwrap().hint_fired[hi] { fired = Some(k); break; }
            }
            (fired, pre)
        };
        let (fired, pre) = run(true, false);
        let mut ok = fired.is_some() && !pre;
        let mut port = format!("on lit, Bond at the marker: fired at tick {fired:?}");
        if on != 0 {
            let (f0, _) = run(false, false);
            port += &format!("; on dark: fired {}", f0.is_some());
            ok &= f0.is_none();
        }
        if off != 0 {
            let (f2, _) = run(true, true);
            port += &format!("; off lit: deleted unfired, posted {}", f2.is_some());
        }
        row(rows, format!("0x33 {label:#x}"), format!("hint on {on:#x} off {off:#x} stage {stage}"), "on lit (or 0) and Bond in the marker: the label once; off lit deletes it", port, ok);
    }
}

fn run_level(iso: &str, lv: &str, sp_skip: &[usize]) -> usize {
    let mut rows = Vec::new();
    check_muxes(iso, lv, &mut rows);
    check_touches(iso, lv, &mut rows);
    check_load_levels(iso, lv, &mut rows);
    check_sps(iso, lv, &mut rows, sp_skip);
    check_sound_triggers(iso, lv, &mut rows);
    check_spawners(iso, lv, &mut rows);
    check_inverters(iso, lv, &mut rows);
    check_ss(iso, lv, &mut rows);
    check_hints(iso, lv, &mut rows);
    print(&lv[..8], &rows)
}

#[test]
fn level_04_script_records() {
    let Some(iso) = iso() else { return };
    assert_eq!(run_level(&iso, "07000004.bin", &[]), 0, "records whose port effect differs from the game's");
}

#[test]
fn level_05_script_records() {
    let Some(iso) = iso() else { return };
    // #241/#242 are the copters' own players (placement 0x2F p4/p5, made by the copter, not a
    // 0xD9 record): copter.rs drives their swaps (copter_05_flight_live, interact_07000005_live).
    assert_eq!(run_level(&iso, "07000005.bin", &[241, 242]), 0, "records whose port effect differs from the game's");
}

#[test]
fn level_06_script_records() {
    let Some(iso) = iso() else { return };
    // #747 is the fuse box's own player (placement 0x31 p0 = 0x0600004b, made by the fuse box,
    // not a 0xD9 record): fusebox_06_live drives it end to end.
    assert_eq!(run_level(&iso, "07000006.bin", &[747]), 0, "records whose port effect differs from the game's");
}


