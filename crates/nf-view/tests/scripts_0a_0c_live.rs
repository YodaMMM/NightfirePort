//! scripts-0a-0c: the level script data of 0700000a / 0700000b / 0700000c, record by record,
//! through the real load path (`nf_view::load`) [D the level archives + their loadable packs].
//!
//! The dump (ignored) lists every script player the load mounted, every kind-7 script's timed
//! records (events, sounds, texts, cameras, sub-scripts, typed entities), and then drives each
//! player alone from a fresh load: its trigger raised the way `SP_Hit` 0x1dc470 reads it (bit 1 =
//! the p6 channel on, bit 4 = `SP_Activate`), its gate channel opened, stepped until the script
//! ends, and the observed channel writes compared with the script's own event-0xD / 0x11 records
//! [M Script_EventHandler 0x1d94c0 cases 0xd / 0x11].
use nf_formats::nis::{Cmd, Nis};

fn iso() -> Option<String> { std::env::var("NF_ISO").ok() }

const LEVELS: [&str; 3] = ["0700000a.bin", "0700000b.bin", "0700000c.bin"];

fn load(archive: &str) -> nf_view::scene::Scene {
    nf_view::load(iso().expect("NF_ISO").as_str(), archive, false).expect("load")
}

/// Every timed record of a script: (stream, tick, command).
fn timed(nis: &Nis) -> Vec<(usize, u32, Cmd)> {
    let mut out = Vec::new();
    for (si, s) in nis.streams.iter().enumerate() {
        let mut t = 0u32;
        for c in s.decode() {
            if let Cmd::Wait(w) = c { t = w as u32; continue; }
            if matches!(c, Cmd::Marker(_)) { continue; }
            out.push((si, t, c));
        }
    }
    out
}

fn idle(sim: &mut nf_view::scene::Sim) {
    sim.drones.health.health = 100.0;
    sim.step_bond(nf_game::player::Input::default(), false, false, false);
}

#[test]
#[ignore = "assertion-free dump; run with --ignored --nocapture"]
fn dump_scripts_0a_0c() {
    let Some(_) = iso() else { eprintln!("NF_ISO not set"); return };
    for archive in LEVELS {
        let mut scene = load(archive);
        let sim = scene.sim.as_mut().unwrap();
        idle(sim);
        let lib = sim.drones.scripts.lib.clone();
        println!("\n######## {archive}: {} scripts in the lib, {} players", lib.len(), sim.drones.scripts.players.len());
        let mut hashes: Vec<u32> = lib.keys().copied().collect();
        hashes.sort();
        for h in &hashes {
            let n = &lib[h];
            println!("== script {h:08x}: len {} loop {} streams {} camera {}", n.length, n.loop_start, n.streams.len(), n.camera);
            for (si, t, c) in timed(n) {
                match &c {
                    Cmd::Entity { hash, parent, obj_type, params, .. } =>
                        println!("   s{si} t{t}: Entity {hash:08x} type {obj_type:#04x} parent {parent:?} params {params:x?}"),
                    Cmd::Event { .. } | Cmd::Sound { .. } | Cmd::Text { .. } | Cmd::Camera { .. } | Cmd::CameraEnd | Cmd::SubScript { .. }
                    | Cmd::Fade(_) | Cmd::Anim { .. } | Cmd::Light { .. } | Cmd::Sprite { .. } | Cmd::Unread(_) | Cmd::Skip { .. } | Cmd::Other(_) =>
                        println!("   s{si} t{t}: {c:?}"),
                    _ => {}
                }
            }
        }
        let players = sim.drones.scripts.players.clone();
        for (i, p) in players.iter().enumerate() {
            println!("SP[{i}] placement #{} scripts {:08x}/{:08x} modes {:?} stay {} mask {:#x} out {:#x} gate {:#x} state {} hp {}",
                p.placement, p.scripts[0], p.scripts[1], p.modes, p.stay, p.mask, p.out, p.gate, p.state, p.hit_points);
        }
        // Drive each player alone.
        for (i, p) in players.iter().enumerate().filter(|_| std::env::var("NF_PROBE_NO_SP").is_err()) {
            let mut scene = load(archive);
            let sim = scene.sim.as_mut().unwrap();
            idle(sim);
            let before = sim.drones.channels.v.clone();
            let len = p.scripts.iter().filter_map(|h| lib.get(h)).map(|n| n.length as u32).max().unwrap_or(0);
            let mut seen: Vec<(u32, u32, u8)> = Vec::new();
            let mut maxclock = [0f32; 2];
            let mut states = vec![sim.drones.scripts.players[i].state];
            let mut prev = sim.drones.channels.v.clone();
            for t in 0..(len + 120).min(4000) {
                {
                    let q = &mut sim.drones.scripts.players[i];
                    let (out, mask, gate) = (q.out as u32, q.mask, q.gate as u32);
                    if gate != 0 { sim.drones.channels.set_script(gate, 1, t); }
                    if mask & 1 != 0 && out != 0 && t < 2 { sim.drones.channels.set_script(out, 1, t); }
                    if mask & 4 != 0 && t == 0 { sim.drones.scripts.players[i].activated = true; }
                }
                idle(sim);
                let q = &sim.drones.scripts.players[i];
                if states.last() != Some(&q.state) { states.push(q.state); }
                for k in 0..2 { if let Some(s) = &q.info[k] { maxclock[k] = maxclock[k].max(s.clock); } }
                let now = &sim.drones.channels.v;
                for (c, (&a, &b)) in prev.iter().zip(now.iter()).enumerate() {
                    if a != b { seen.push((t, c as u32, b)); }
                }
                prev = now.clone();
            }
            let expect: Vec<String> = p.scripts.iter().filter_map(|h| lib.get(h)).flat_map(|n| {
                timed(n).into_iter().filter_map(move |(si, t, c)| match c {
                    Cmd::Event { kind: 0x0d, params } => Some(format!("{:08x} s{si} t{t} 0xD ch {:#x}={}", n.hashcode, params.first().copied().unwrap_or(0), params.get(1).copied().unwrap_or(0))),
                    Cmd::Event { kind: 0x11, params } => Some(format!("{:08x} s{si} t{t} 0x11 {params:x?}", n.hashcode)),
                    Cmd::Event { kind: 0x12, params } => Some(format!("{:08x} s{si} t{t} 0x12 {params:x?}", n.hashcode)),
                    _ => None,
                })
            }).collect();
            let changed: Vec<String> = before.iter().zip(sim.drones.channels.v.iter()).enumerate().filter(|(_, (a, b))| a != b).map(|(c, (a, b))| format!("{c:#x}:{a}->{b}")).collect();
            println!("DRIVE {archive} SP[{i}] #{} len {len} states {states:?} maxclock {maxclock:?} expect {expect:?}", p.placement);
            println!("      writes {:x?}", seen.iter().take(40).collect::<Vec<_>>());
            println!("      net {changed:?} level_exit {:?}", sim.drones.level_exit);
        }
        // The triggers and muxes: each from a fresh load, its inputs raised (muxes / load level) or
        // Bond stood in its volume (touch kinds), then its out channel read.
        let (ntrig, nss) = {
            let s = load(archive);
            let sim = s.sim.as_ref().unwrap();
            (sim.drones.triggers.len(), sim.drones.sss.list.len())
        };
        for ti in 0..ntrig {
            let mut scene = load(archive);
            let sim = scene.sim.as_mut().unwrap();
            idle(sim);
            let t = sim.drones.triggers[ti].clone();
            let c = t.centre();
            let mut fired_at = None;
            let before = sim.drones.channels.v.clone();
            for k in 0..8u32 {
                match t.kind {
                    3 | 4 | 0xc => for &x in t.list.iter().take_while(|&&x| x != 0) { sim.drones.channels.set_script(x, 1, k); },
                    5 => sim.drones.channels.set_script(t.out as u32, 1, k),
                    10 => { if t.gate != 0 { sim.drones.channels.set_script(t.gate as u32, 1, k); } if t.key_gate != 0 { sim.drones.channels.set_script(t.key_gate as u32, 1, k); } }
                    _ => sim.place_bond([c[0], t.lo[1], c[2]], 0.0),
                }
                idle(sim);
                let on = match t.kind { 5 => t.list.iter().filter(|&&x| x != 0).all(|&x| sim.drones.channels.on(x)), 10 => sim.drones.level_exit.is_some() || sim.drones.triggers.get(ti).is_some_and(|q| q.gone), _ => sim.drones.channels.on(t.out as u32) };
                if on { fired_at = Some(k); break; }
            }
            let changed: Vec<String> = before.iter().zip(sim.drones.channels.v.iter()).enumerate().filter(|(_, (a, b))| a != b).map(|(c, (a, b))| format!("{c:#x}:{a}->{b}")).collect();
            println!("TRIG {archive} [{ti}] #{} kind {} out {:#x} mask {:#x} list {:x?} lock {:#x} script {:?} centre ({:.1},{:.1},{:.1}) fired {fired_at:?} net {changed:?}",
                t.placement, t.kind, t.out, t.mask, t.list, t.lock, t.script, c[0], c[1], c[2]);
        }
        for si in 0..nss {
            let mut scene = load(archive);
            let sim = scene.sim.as_mut().unwrap();
            idle(sim);
            let s = sim.drones.sss.list[si].clone();
            let m0 = s.matrix;
            let mut trace = Vec::new();
            for k in 0..(s.rate + 40) {
                if s.channel != 0 { sim.drones.channels.set_script(s.channel as u32, 1, k); }
                if k == 0 && s.mask & 4 != 0 { let fr = 0; let (a, b) = (&mut sim.drones.sss.list[si], &mut sim.drones.channels); a.activate(b, fr); }
                idle(sim);
                let q = &sim.drones.sss.list[si];
                if trace.last().map(|x: &(u16, u32)| x.0) != Some(q.state) { trace.push((q.state, k)); }
            }
            let q = &sim.drones.sss.list[si];
            let moved = (0..3).any(|k| (q.matrix[3][k] - m0[3][k]).abs() > 1e-3) || (0..3).any(|r| (0..3).any(|k| (q.matrix[r][k] - m0[r][k]).abs() > 1e-3));
            println!("SS {archive} [{si}] #{} ch {:#x} state0 {} mask {:#x} wrap {} rate {} keys {} sound {:#x} states {trace:?} t {:.2} moved {moved}",
                s.placement, s.channel, s.state, s.mask, s.wrap_flag, s.rate, s.keys.len(), s.sound, q.t);
        }
    }
}

/// The 0a `laser` emitter Touch plates carry out channel 0 [D #608/#609/#611/#612/#622/#623,
/// #655-#662: mask 8]. `Trigger_Update` case 2 writes only a NON-zero out (`if (out != 0)` [M
/// 0x1b1a78:83]) and `Trigger_Calc` clears only a non-zero out [M 0x1b1900], so switch_channels[0]
/// stays 0 in the game — and `SoundTrigger_Update` reads its OFF channel unguarded [M 0x1b2790:15:
/// `if (switch_channels[off] == 0)`], so a lit ch 0 kills every OFF-0 sound trigger (the alarm
/// siren and the zone sounds) the tick Bond walks into an emitter.
#[test]
fn out0_laser_plates_leave_ch0_and_the_sound_triggers_alone_0a() {
    let Some(_) = iso() else { eprintln!("NF_ISO not set — skipping"); return };
    let mut scene = load("0700000a.bin");
    let sim = scene.sim.as_mut().unwrap();
    idle(sim);
    let n0 = sim.drones.sound_triggers.list.len();
    assert!(n0 > 0, "0a places sound triggers [D 0xf9 #734/#737/#740/#751/#756/#781]");
    let t = sim.drones.triggers.iter().find(|t| t.placement == 655).cloned().expect("the #655 emitter plate");
    assert_eq!((t.kind, t.out), (nf_game::triggers::kind::TOUCH, 0), "#655 is an out-0 Touch [D]");
    let c = t.centre();
    let mut ch0 = false;
    for _ in 0..6 {
        sim.place_bond([c[0], t.lo[1], c[2]], 0.0);
        idle(sim);
        ch0 |= sim.drones.channels.on(0);
    }
    eprintln!("ch0 {ch0} sound triggers {} -> {}", n0, sim.drones.sound_triggers.list.len());
    assert!(!ch0, "an out-0 Touch never lights switch_channels[0] [M 0x1b1a78:83, 0x1b1900]");
    assert_eq!(sim.drones.sound_triggers.list.len(), n0, "no sound trigger dies to a lit ch 0 [M 0x1b2790:15]");
}

/// Census: the out-0 Touch / TouchOnce plates per level (`triggers::build` over `Level::parse`)
/// and the sound triggers whose OFF channel is 0 — the pairs the ch-0 write used to couple [D].
#[test]
#[ignore = "assertion-free census dump; run with --ignored --nocapture"]
fn out0_plate_census() {
    let Some(iso) = iso() else { eprintln!("NF_ISO not set"); return };
    let img = nf_formats::iso9660::IsoImage::open(&iso).expect("iso");
    let (entries, bin) = nf_formats::disc::files_bin_entries(&img).expect("FILES.BIN");
    for &lv in nf_view::dev::LEVELS {
        let name = format!("{lv:08x}.bin");
        let Some(fe) = entries.iter().find(|e| e.name.eq_ignore_ascii_case(&name)) else { continue };
        let data = img.read_bytes(bin.lba as u64 * 2048 + fe.offset as u64, fe.size as u64).expect("read");
        let Ok(level) = nf_formats::level::Level::parse(&data) else { continue };
        let plates: Vec<usize> = nf_game::triggers::build(&level).iter()
            .filter(|t| matches!(t.kind, nf_game::triggers::kind::TOUCH | nf_game::triggers::kind::TOUCH_ONCE) && t.out == 0 && t.mask & 0x18 != 0)
            .map(|t| t.placement).collect();
        let Some(m) = level.main_map() else { continue };
        let off0 = nf_game::sound::SoundTriggers::create(&level.maps[m].placements, 1).list.iter().filter(|s| s.off == 0).count();
        if !plates.is_empty() { println!("{name}: out-0 touch plates {} {plates:?}; OFF-0 sound triggers {off0}", plates.len()); }
    }
}
