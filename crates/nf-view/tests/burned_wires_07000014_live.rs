//! burned-wires: a cut fusebox wire shows its burned model on 07000014.
//!
//! The game [M]: `FuseBox_Update` 0x1adfe8:92-96 calls `Control_NextLOD(wire)` (0x1349b0:
//! `obj+0xD8 = glist+0x40` when that word is set) on a wire whose filtered hit list is not empty,
//! frees its sub-objects only when the swap happened, and clears the slot. The object is never
//! deleted. `glist+0x40` is written only by `parsemap_block_LOD` 0x1d1f10 (block 0x27). On 14 the
//! box script 0x06000A1B's wires are GreenWire1 0x02000AA1 (stream 1, group 0) → GreenWireBurned1
//! 0x02000AA0 and BlueWire1 0x02000AA4 (stream 5, group 1) → BlueWireBurned1 0x02000AA3
//! [D block 0x27, the probe_fusebox_wire_lod example]. The port deleted the entity, so the cut wire
//! vanished.

use nf_game::player::Input;

fn iso() -> String { std::env::var("NF_ISO").expect("NF_ISO") }

const SCRIPT: u32 = 0x0600_0a1b;

fn burned_key(hash: u32) -> Option<u32> {
    match hash { 0x0200_0aa1 => Some(0x0200_0aa0), 0x0200_0aa4 => Some(0x0200_0aa3), _ => None }
}

/// Walk Bond to a firing spot for `wire`: drop him near the box (known-good terrain, the old
/// E-test offset), let him settle on the floor, then close horizontally until the head→wire
/// distance is inside the Laser's 4.0 range [L weapon_data 0x4E +0x1C]. Returns the settled
/// head→wire distance.
fn take_burning_stance(sim: &mut nf_view::scene::Sim, box_pos: [f32; 3], wire: [f32; 3]) -> f32 {
    // Candidate stands around the box (the old E-test offset first), each settled on the floor;
    // the closest head→wire distance inside the Laser's range wins.
    let candidates = [[0.6f32, -1.2, 0.0], [-0.6, -1.2, 0.0], [0.0, -1.2, 0.6], [0.0, -1.2, -0.6],
        [1.2, -2.2, 0.0], [-1.2, -2.2, 0.0], [0.0, -2.2, 1.2], [0.0, -2.2, -1.2],
        [0.6, -1.2, 0.6], [-0.6, -1.2, -0.6]];
    let mut best = f32::MAX;
    for c in candidates {
        // Pre-screen the floor with a downward world ray: never teleport over a void/kill volume.
        let spot = [box_pos[0] + c[0], box_pos[1] + c[1], box_pos[2] + c[2]];
        let floor = sim.world.segment(spot, [spot[0], spot[1] - 30.0, spot[2]]).map(|t| spot[1] - 30.0 * t);
        match floor {
            Some(f) if (f - (box_pos[1] - 2.4)).abs() < 3.0 => {}
            _ => { eprintln!("[stance] candidate {c:?} skipped (floor {floor:?} not at box height)"); continue; }
        }
        sim.bond.pos = spot;
        for _ in 0..60 { sim.step_bond(Input::default(), false, false, false); }
        // Slide horizontally toward the wire while the vertical gap allows it.
        for _ in 0..4 {
            let head = sim.bond.head();
            let d = [wire[0] - head[0], wire[1] - head[1], wire[2] - head[2]];
            let dist = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
            if dist <= 2.2 { break; }
            let h = (d[0] * d[0] + d[2] * d[2]).sqrt();
            if h < 0.3 { break; } // the gap is vertical — sliding can't close it
            let step = (dist - 2.0).min(h);
            sim.bond.pos = [sim.bond.pos[0] + d[0] / h * step, sim.bond.pos[1], sim.bond.pos[2] + d[2] / h * step];
            for _ in 0..10 { sim.step_bond(Input::default(), false, false, false); }
        }
        let head = sim.bond.head();
        let d = [wire[0] - head[0], wire[1] - head[1], wire[2] - head[2]];
        let dist = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
        eprintln!("[stance] candidate {:?} -> bond {:?} dist {dist:.2}", c, sim.bond.pos);
        if dist < best { best = dist; }
        if best <= 2.6 { break; }
    }
    best
}

/// The wire object's VISIBLE geometry: its local bounds (`Drones::wire_geo`, from the box script's
/// Entity streams' meshes) through the live entity matrix — the same world slab the bullet pass
/// tests the round against (`Collide_PickObj` 0x1eae80 → obj+0xD0 → `FuseBox_Update`
/// 0x1adfe8:88-123). None when no geometry resolves (the pass falls back to the translation
/// sphere — 07000008's boxes do, 07000014's don't: their cables sit 1.5 m above the translation).
fn wire_world_box(sim: &nf_view::scene::Sim, obj: usize) -> Option<([f32; 3], [f32; 3])> {
    match sim.drones.scripts.objects.list.get(obj)? {
        Some(nf_game::nis::Obj::Entity { hash, matrix, .. }) => {
            let (lo, hi) = sim.drones.wire_geo.get(hash)?;
            let (mut wlo, mut whi) = ([f32::MAX; 3], [f32::MIN; 3]);
            for cx in 0..2 { for cy in 0..2 { for cz in 0..2 {
                let p = [if cx == 0 { lo[0] } else { hi[0] }, if cy == 0 { lo[1] } else { hi[1] }, if cz == 0 { lo[2] } else { hi[2] }];
                let w = nf_formats::placement::transform(matrix, p);
                for c in 0..3 { wlo[c] = wlo[c].min(w[c]); whi[c] = whi[c].max(w[c]); }
            } } }
            Some((wlo, whi))
        }
        _ => None,
    }
}

/// Where a player aims to burn the wire: the VISIBLE cable's centre, else the translation.
fn wire_aim_point(sim: &nf_view::scene::Sim, obj: usize) -> [f32; 3] {
    if let Some((lo, hi)) = wire_world_box(sim, obj) {
        let mut c = [(lo[0] + hi[0]) * 0.5, (lo[1] + hi[1]) * 0.5, (lo[2] + hi[2]) * 0.5];
        // A sibling cable a hand away (07000014's two cables per box sit side by side [D #383/#385]):
        // the round stops on the FIRST wire it meets [M Collide_Update 0x1ea398:212-229], so aim at
        // the far half of this cable, away from the seam, as a player keeps the beam on its colour.
        let sibling = sim.drones.fuseboxes.iter().flat_map(|f| f.alive_wires()).filter(|&(_, _, o)| o != obj)
            .filter_map(|(_, _, o)| wire_world_box(sim, o))
            .map(|(l, h)| [(l[0] + h[0]) * 0.5, (l[1] + h[1]) * 0.5, (l[2] + h[2]) * 0.5])
            .filter(|s| (0..3).map(|k| (s[k] - c[k]).powi(2)).sum::<f32>() < 0.36)
            .min_by(|a, b| {
                let da: f32 = (0..3).map(|k| (a[k] - c[k]).powi(2)).sum();
                let db: f32 = (0..3).map(|k| (b[k] - c[k]).powi(2)).sum();
                da.total_cmp(&db)
            });
        if let Some(s) = sibling {
            for k in 0..3 {
                if (s[k] - c[k]).abs() > 1e-3 { c[k] -= (s[k] - c[k]).signum() * 0.25 * (hi[k] - lo[k]); }
            }
        }
        return c;
    }
    nf_game::drone::Drones::script_obj_pos(&sim.drones.scripts, &sim.data(), obj).unwrap_or([0.0; 3])
}

/// Draw the weapon and let the draw play out with the trigger up. The holster/draw is outside the
/// {0, 9, 0xB} view states: a press made during it is spent on the refused tick and a held trigger
/// never re-arms [M Player_WeaponFiring 0x1a5460:601-648] — a player fires once the weapon is up.
fn draw_weapon(scene: &mut nf_view::scene::Scene, draw: Input) {
    let want = draw.switch_to;
    for t in 0..120 {
        let sim = scene.sim.as_mut().unwrap();
        if t >= 40 && Some(sim.gun.weapon) == want && sim.gun.switch_state == 0 { break; }
        sim.step_bond(draw, false, false, false);
    }
    let sim = scene.sim.as_ref().unwrap();
    eprintln!("[draw] weapon {:#x} switch state {}", sim.gun.weapon, sim.gun.switch_state);
}

/// Hold fire and walk the crosshair onto the wire's VISIBLE geometry the way a player does: each
/// tick aims at `aim + delta`, reads the Laser round the tick spawned and shifts `delta` by that
/// round's miss against the wire's own bounds. `done` is the test's own success probe. Returns
/// whether `done` fired.
fn burn_wire(scene: &mut nf_view::scene::Scene, obj: usize, max_ticks: u32, mut done: impl FnMut(&nf_view::scene::Sim) -> bool) -> bool {
    let mut delta = [0.0f32; 3];
    for _ in 0..max_ticks {
        let round = {
            let sim = scene.sim.as_mut().unwrap();
            let aim = wire_aim_point(sim, obj);
            let target = [aim[0] + delta[0], aim[1] + delta[1], aim[2] + delta[2]];
            let head = sim.bond.head();
            let dir = [target[0] - head[0], target[1] - head[1], target[2] - head[2]];
            let l = (dir[0] * dir[0] + dir[1] * dir[1] + dir[2] * dir[2]).sqrt().max(1e-4);
            sim.bond.yaw = dir[0].atan2(dir[2]);
            sim.bond.pitch = (dir[1] / l).asin() / std::f32::consts::FRAC_PI_2;
            let n0 = sim.drones.player_bullets.len();
            sim.step_bond(Input::default(), true, false, false);
            let hit = done(sim);
            if hit { None } else {
                sim.drones.player_bullets.get(n0).filter(|b| b.weapon == 0x4e)
                    .map(|b| (b.pos, b.dir, b.speed))
            }
        };
        if round.is_none() && done(scene.sim.as_ref().unwrap()) { return true; }
        if let Some((pos, dir, speed)) = round {
            let sim = scene.sim.as_ref().unwrap();
            if let Some((lo, hi)) = wire_world_box(sim, obj) {
                let centre = [(lo[0] + hi[0]) * 0.5, (lo[1] + hi[1]) * 0.5, (lo[2] + hi[2]) * 0.5];
                let e = [pos[0] + dir[0] * speed, pos[1] + dir[1] * speed, pos[2] + dir[2] * speed];
                let ab = [e[0] - pos[0], e[1] - pos[1], e[2] - pos[2]];
                let ab2 = ab[0] * ab[0] + ab[1] * ab[1] + ab[2] * ab[2];
                let t = if ab2 > 1e-9 { (((centre[0] - pos[0]) * ab[0] + (centre[1] - pos[1]) * ab[1] + (centre[2] - pos[2]) * ab[2]) / ab2).clamp(0.0, 1.0) } else { 0.0 };
                let closest = [pos[0] + ab[0] * t, pos[1] + ab[1] * t, pos[2] + ab[2] * t];
                for c in 0..3 { delta[c] = (delta[c] + (centre[c] - closest[c])).clamp(-0.8, 0.8); }
            }
        }
    }
    done(scene.sim.as_ref().unwrap())
}


/// Load 14, let it settle, stand at the west box with group-0 channel 0x87 (#383 [D]), draw the
/// Laser and burn its group-0 wire. Returns (scene, box index, the wire objects registered before
/// the cut).
fn cut_west_box(clear_lod: bool) -> (nf_view::scene::Scene, usize, Vec<usize>) {
    let iso = iso();
    let mut scene = nf_view::load(&iso, "07000014.bin", false).expect("load 07000014");
    for _ in 0..120 { scene.sim.as_mut().unwrap().step_bond(Input::default(), false, false, false); }
    if clear_lod { scene.sim.as_mut().unwrap().drones.wire_lod.clear(); }
    let (fb, wires, obj, wire_pos) = {
        let sim = scene.sim.as_ref().unwrap();
        let f = sim.drones.fuseboxes.iter().position(|f| f.ch[0] == 0x87).expect("the west fusebox #383 (ch 0x87) [D]");
        let wires: Vec<usize> = sim.drones.fuseboxes[f].alive_wires().map(|(_, _, o)| o).collect();
        let obj = sim.drones.fuseboxes[f].alive_wires().find(|(g, _, _)| *g == 0).expect("a group-0 wire").2;
        (f, wires, obj, wire_aim_point(sim, obj))
    };
    {
        let sim = scene.sim.as_mut().unwrap();
        let bp = sim.drones.fuseboxes[fb].pos;
        let dist = take_burning_stance(sim, bp, wire_pos);
        assert!(dist < 3.6, "a stance inside the Laser's range exists (dist {dist})");
        sim.drones.health.health = 100.0;
    }
    draw_weapon(&mut scene, Input { switch_to: Some(0x4e), ..Default::default() });
    let cut = burn_wire(&mut scene, obj, 300, |sim| sim.drones.channels.on(0x87));
    assert!(cut, "the Laser cuts the group-0 wire: ch 0x87 rises [M 0x1adfe8:110-115]");
    let sim = scene.sim.as_ref().unwrap();
    eprintln!("[burn] bond pos {:?} head {:?} yaw {} pitch {} wire aim {:?}", sim.bond.pos, sim.bond.head(), sim.bond.yaw, sim.bond.pitch, wire_pos);
    (scene, fb, wires)
}

/// The cut wire stays, swapped to its burned LOD-next, and the draw index files it under the
/// burned glist's key, which has draw slots. Fails on the old tree: the entity was deleted.
#[test]
fn a_cut_wire_on_14_shows_its_burned_model() {
    let (scene, fb, wires) = cut_west_box(false);
    let sim = scene.sim.as_ref().unwrap();
    let alive: Vec<usize> = sim.drones.fuseboxes[fb].alive_wires().map(|(_, _, o)| o).collect();
    let dead: Vec<usize> = wires.iter().copied().filter(|o| !alive.contains(o)).collect();
    assert!(!dead.is_empty(), "at least one wire died");
    let index = sim.script_entity_index();
    for &o in &dead {
        let Some(Some(nf_game::nis::Obj::Entity { hash, matrix, src, .. })) = sim.drones.scripts.objects.list.get(o) else {
            panic!("the cut wire's object {o} is still there [M Control_NextLOD 0x1349b0 swaps, never deletes]");
        };
        assert_eq!(src.0, SCRIPT);
        let want = burned_key(*hash).unwrap_or_else(|| panic!("a 14 wire hash {hash:#x}"));
        assert_eq!(sim.drones.scripts.objects.next_lod.get(&o).copied(), Some(want),
            "the wire's glist moved to its block-0x27 LOD-next [D]");
        let drawn = index.get(&(*src, want)).is_some_and(|v| v.iter().any(|e| e.0 == *matrix));
        assert!(drawn, "the burned glist's index entry carries the wire's matrix");
        let still = index.get(&(*src, *hash)).is_some_and(|v| v.iter().any(|e| e.0 == *matrix));
        assert!(!still, "the intact wire's slot no longer draws it");
        assert!(scene.attachments.iter().any(|a| a.script.is_some_and(|(h, si, k, _)| h == SCRIPT && si == src.1 && k == want)),
            "the scene has a draw slot for the burned glist on that stream");
    }
}

/// Sister: a wire with no LOD-next keeps its glist and stays drawn as it was
/// (`Control_NextLOD` returns 0 and nothing changes [M 0x1349b0]). No disc wire lacks one, so the
/// table is cleared to take that arm.
#[test]
fn a_cut_wire_without_a_lod_next_stays_as_it_is() {
    let (scene, fb, wires) = cut_west_box(true);
    let sim = scene.sim.as_ref().unwrap();
    let alive: Vec<usize> = sim.drones.fuseboxes[fb].alive_wires().map(|(_, _, o)| o).collect();
    let index = sim.script_entity_index();
    for o in wires.into_iter().filter(|o| !alive.contains(o)) {
        let Some(Some(nf_game::nis::Obj::Entity { hash, matrix, src, .. })) = sim.drones.scripts.objects.list.get(o) else {
            panic!("the cut wire's object {o} is still there");
        };
        assert!(sim.drones.scripts.objects.next_lod.get(&o).is_none(), "no swap without a LOD-next");
        assert!(index.get(&(*src, *hash)).is_some_and(|v| v.iter().any(|e| e.0 == *matrix)), "the intact wire still draws");
    }
}
