//! scripts-4a-14: the per-record script data pin for 0700004a / 07000013 / 07000014. Every script
//! record on the main map [D] must reach the port with the fields the game's creators read:
//!   - 0xD9 ScriptPlayer: `SP_CreateScriptPlayer` 0x1db9a8 reads placement +0x2c/+0x30 (scripts),
//!     +0x34/+0x38 (modes), +0x3c (stay), +0x40 (trigger mask), +0x44 (out channel), +0x50 (gate)
//!     = params 0, 1, 2, 3, 4, 5, 6, 9 [M]; the script itself must be loadable (the pack archives
//!     07800013/07900013/0780004a/0790004a/07800014/07900014/07A00014 hold the cut-scenes [D]).
//!   - 0xF9 SoundTrigger: `SoundTrigger_Create` 0x1b2628 skips id 0 / 0xffff / on-channel 0, else
//!     on = p0, one-shot = p1, id = p2, 2-D = p3, off = p4, global = p5, keep = p7 [M].
//!   - 0x41 Inverter: `InverterTrigger_Create` 0x1b3040: in = p0, out = p1 [M].
//!   - 0xEA-0xEF / 0xE8 triggers: one port trigger per placement (`parsemap_create_dynamic_objects`
//!     0x1d04f0 cases 0xe8, 0xea-0xef [M]).
//! Plus the isolated mixer semantics of `Trigger_Update` 0x1b1a78 cases 3/0xc on each level's own
//! AND/OR records (prefix scan to the first 0 slot [M]). Opt-in: NF_ISO.
use nf_formats::level::Level;
use nf_game::triggers::{kind, Channels};

fn iso() -> Option<String> { std::env::var("NF_ISO").ok() }

fn read_archive(iso: &str, archive: &str) -> Vec<u8> {
    let img = nf_formats::iso9660::IsoImage::open(iso).expect("open iso");
    let (entries, bin) = nf_formats::disc::files_bin_entries(&img).expect("FILES.BIN");
    let fe = entries.iter().find(|e| e.name.eq_ignore_ascii_case(archive)).expect("archive");
    img.read_bytes(bin.lba as u64 * 2048 + fe.offset as u64, fe.size as u64).expect("read")
}

fn check(level: &str, want_sp: usize, want_snd: usize, want_inv: usize) {
    let Some(iso) = iso() else { eprintln!("NF_ISO not set"); return };
    let lv = Level::parse(&read_archive(&iso, &format!("{level}.bin"))).expect("parse");
    let pls = &lv.maps[lv.main_map().unwrap()].placements;
    let scene = nf_view::load(&iso, &format!("{level}.bin"), false).expect("load");
    let sim = scene.sim.as_ref().unwrap();
    let g = |p: &nf_formats::placement::Placement, k: u32| p.params.iter().find(|x| x.0 == k).map_or(0, |x| x.1);

    // Script players.
    let mut n_sp = 0;
    for (i, p) in pls.iter().enumerate().filter(|(_, p)| p.flags & 0xff == 0xd9) {
        n_sp += 1;
        let pl = sim.drones.scripts.players.iter().find(|x| x.placement == i)
            .unwrap_or_else(|| panic!("{level}: SP #{i} not created"));
        assert_eq!(pl.scripts, [g(p, 0), g(p, 1)], "{level} SP #{i} scripts");
        assert_eq!(pl.modes, [g(p, 2) as u16, g(p, 3) as u16], "{level} SP #{i} modes");
        assert_eq!(pl.stay, g(p, 4) as u8 != 0, "{level} SP #{i} stay");
        assert_eq!((pl.mask, pl.out, pl.gate), (g(p, 5) as u16, g(p, 6) as u16, g(p, 9) as u16), "{level} SP #{i} mask/out/gate");
        for h in pl.scripts.iter().filter(|&&h| h != 0) {
            assert!(sim.drones.scripts.lib.contains_key(h), "{level} SP #{i}: script {h:08x} not loadable");
        }
    }
    assert_eq!(n_sp, want_sp, "{level}: SP count [D]");

    // Sound triggers (the shipped records here all carry a live id and on-channel [D]).
    let disc: Vec<_> = pls.iter().filter(|p| p.flags & 0xff == 0xf9 && p.flags & 0xa000 == 0 && g(p, 6) == 0).collect();
    assert_eq!(disc.len(), want_snd, "{level}: ungated sound-trigger count [D]");
    for p in &disc {
        let s = sim.drones.sound_triggers.list.iter().find(|s| s.pos == p.translation)
            .unwrap_or_else(|| panic!("{level}: sound trigger at {:?} not created", p.translation));
        assert_eq!((s.on as u32, s.one_shot as u32, s.id as u32, s.is2d as u32, s.off as u32, s.global, s.keep_on as u32),
            (g(p, 0), g(p, 1), g(p, 2), g(p, 3), g(p, 4), g(p, 5) & 0xff != 0, g(p, 7) & 0xff), "{level} sound trigger at {:?}", p.translation);
    }

    // Inverters.
    let inv: Vec<(u16, u16)> = pls.iter().filter(|p| p.flags & 0xff == 0x41).map(|p| (g(p, 0) as u16, g(p, 1) as u16)).collect();
    assert_eq!(inv.len(), want_inv, "{level}: inverter count [D]");
    let port_inv: Vec<(u16, u16)> = sim.drones.worldobjs.inverters.iter().map(|v| (v.ch_in, v.ch_out)).collect();
    assert_eq!(port_inv, inv, "{level}: inverters (in, out) in placement order");

    // Triggers: one per record.
    for (i, p) in pls.iter().enumerate() {
        if p.flags & 0xa000 == 0 && matches!(p.flags & 0xff, 0xe8 | 0xea | 0xeb | 0xec | 0xed | 0xee | 0xef) {
            assert!(sim.drones.triggers.iter().any(|t| t.placement == i), "{level}: trigger #{i} kind {:#x} not created", p.flags & 0xff);
        }
    }

    // The level's own AND / OR records, isolated: all inputs on → 1; any one input off (AND) / only
    // one input on (OR) → 0 / 1. The other mixers stay quiet (fresh channel table, no touchers).
    let mut mixers = 0;
    for t in sim.drones.triggers.iter().filter(|t| matches!(t.kind, kind::AND | kind::OR)) {
        let ins: Vec<u32> = t.list.iter().copied().take_while(|&c| c != 0).collect();
        let eval = |on: &[u32]| {
            let mut ch = Channels::default();
            for &c in on { ch.set(c, 1, 5); }
            let mut tt = t.clone();
            tt.update(&mut ch, &[], &[], 10);
            ch.on(t.out as u32)
        };
        assert!(eval(&ins), "{level} #{} all inputs on", t.placement);
        for k in 0..ins.len() {
            let one: Vec<u32> = vec![ins[k]];
            let rest: Vec<u32> = ins.iter().enumerate().filter(|(j, _)| *j != k).map(|(_, &c)| c).collect();
            if t.kind == kind::OR { assert!(eval(&one), "{level} #{} OR input {:#x} alone", t.placement, ins[k]); }
            else { assert!(!eval(&rest), "{level} #{} AND missing {:#x}", t.placement, ins[k]); }
        }
        mixers += 1;
    }
    // Sister: the comparison can fail: the AND/OR rule flipped would refuse at least one record.
    if mixers > 0 {
        let t = sim.drones.triggers.iter().find(|t| t.kind == kind::AND || t.kind == kind::OR).unwrap();
        let mut ch = Channels::default();
        let mut tt = t.clone();
        tt.update(&mut ch, &[], &[], 10);
        assert!(!ch.on(t.out as u32), "{level} #{}: no input on must leave the out off", t.placement);
    }
}

#[test]
fn the_0700004a_script_records_reach_the_port() { check("0700004a", 4, 0, 0); }

#[test]
fn the_07000013_script_records_reach_the_port() { check("07000013", 2, 2, 0); }

#[test]
fn the_07000014_script_records_reach_the_port() { check("07000014", 15, 16, 4); }
