//! burned-wires probe: every fusebox placement (type 0x31 with a script hash in param 0,
//! `FuseBox_Create` 0x1b0448) on every level, its script's streams, each stream's Entity/Anim
//! command, the events 0xF that register the previous stream's object as a wire
//! (`FuseBox_Register` 0x1b0970), and the entity's block-0x27 LOD word (`celglist+0x40`, the
//! `Control_NextLOD` 0x1349b0 target that `FuseBox_Update` 0x1adfe8:93 swaps a cut wire to).
//! Prints only.
use nf_formats::iso9660::IsoImage;
use nf_formats::nis::Cmd;
use nf_formats::{disc, level::Level};

const LEVELS: &[&str] = &[
    "07000001", "07000002", "07000003", "07000004", "07000005", "07000006", "07000007", "07000008",
    "07000009", "0700000a", "0700000b", "0700000c", "0700000d", "07000011", "07000012", "0700004a",
    "07000013", "07000014", "07000015", "07000016", "0700001b",
];

fn main() {
    let iso = std::env::var("NF_ISO").expect("NF_ISO");
    let image = IsoImage::open(&iso).expect("iso");
    let (entries, bin) = disc::files_bin_entries(&image).expect("entries");
    for name in LEVELS {
        let file = format!("{name}.bin");
        let Some(fe) = entries.iter().find(|e| e.name.eq_ignore_ascii_case(&file)) else { continue };
        let data = image.read_bytes(bin.lba as u64 * 2048 + fe.offset as u64, fe.size as u64).expect("read");
        let lvl = Level::parse(&data).expect("parse");
        let Some(main) = lvl.main_map() else { continue };
        for (pi, p) in lvl.maps[main].placements.iter().enumerate() {
            if p.flags & 0xff != 0x31 { continue; }
            let param = |k: u32| p.params.iter().find(|(j, _)| *j == k).map_or(0, |&(_, v)| v);
            let script = param(0);
            if script < 0x0600_0000 { continue; }
            let at = if p.by_hash() { lvl.by_hash.get(&p.hashcode).copied() } else { Some((main, p.index as usize)) };
            let nm = at.and_then(|(m, o)| lvl.maps[m].objects.get(o)).map(|o| o.name.clone()).unwrap_or_default();
            println!("{name} fusebox #{pi} '{nm}' pos {:?} script {script:08x} ch {:x} {:x} {:x} {:x}",
                p.translation, param(1), param(2), param(3), param(4));
            for (qi, q) in lvl.maps[main].placements.iter().enumerate() {
                let d: f32 = (0..3).map(|k| (q.translation[k] - p.translation[k]).powi(2)).sum::<f32>().sqrt();
                if qi != pi && d < 2.0 {
                    let qs: Vec<String> = q.params.iter().map(|(k, v)| format!("{k}:{v:#x}")).collect();
                    let at = if q.by_hash() { lvl.by_hash.get(&q.hashcode).copied() } else { Some((main, q.index as usize)) };
                    let nm = at.and_then(|(m, o)| lvl.maps[m].objects.get(o)).map(|o| o.name.clone()).unwrap_or_default();
                    println!("  near: #{qi} kind {:#x} '{nm}' d {d:.2} pos {:?} [{}]", q.flags & 0xff, q.translation, qs.join(" "));
                }
            }
            let Some(nis) = lvl.nis.get(&script) else { println!("  script not in archive"); continue };
            for (si, st) in nis.streams.iter().enumerate() {
                for cmd in st.decode() {
                    match cmd {
                        Cmd::Entity { hash, obj_type, .. } => {
                            let desc = match lvl.by_hash.get(&hash) {
                                Some(&(m, o)) => {
                                    let ob = &lvl.maps[m].objects[o];
                                    let next = lvl.maps[m].lod_target(o).map(|t| {
                                        let n = &lvl.maps[m].objects[t];
                                        let b: usize = n.gfx.leaves.iter().map(|l| l.batches.len()).sum();
                                        format!("{:08x} '{}' (map {m} obj {t}, flags {:#x}, {b} batches, centre {:?} r {})", n.hashcode, n.name, n.flags, n.centre, n.radius)
                                    }).unwrap_or_else(|| format!("none (word {:?})", lvl.maps[m].lod.get(o)));
                                    let b: usize = ob.gfx.leaves.iter().map(|l| l.batches.len()).sum();
                                    let dup = lvl.maps.iter().flat_map(|mm| mm.objects.iter()).filter(|x| x.hashcode == hash).count();
                                    format!("'{}' map {m} obj {o} flags {:#x} {b} batches centre {:?} r {} (hash in {dup} objects) -> lod {next}", ob.name, ob.flags, ob.centre, ob.radius)
                                }
                                None => "unresolved".into(),
                            };
                            println!("  stream {si} Entity {hash:08x} type {obj_type:#x} {desc}");
                        }
                        Cmd::Anim { script, skin, .. } => println!("  stream {si} Anim skin {skin:08x} script {script:08x}"),
                        Cmd::Event { kind: 0xf, params } => println!("  stream {si} Event 0xF group {:?}", params.first()),
                        _ => {}
                    }
                }
            }
        }
    }
}
