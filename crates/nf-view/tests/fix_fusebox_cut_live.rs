//! fix-fusebox-cut: the fusebox wires are cut by HITS (the Laser's beam bullets), not by pressing E.
//!
//! On 07000008 the guard-room fusebox has to be burned with the laser
//! gadget; the port opened it with two E presses (the fix-objects2 stand-in).
//!
//! The game's cut [M]: `FuseBox_Update` 0x1adfe8:88 filters each wire's hit list with
//! `Collide_FilterBullets(list, 0xfffd)` (0x1ece30) — class-5 hitters whose `weapon_definition+0x10`
//! category word ANDs non-zero are DROPPED; a wire with a surviving hit dies. Disc words [L
//! weapon_data dump]: every gun is 0x0008 (gunfire never cuts), the **Laser** (0x4E/0x4F, the disc's
//! own name) is 0x0002 and cuts. `Player_Activate` 0x1a5170 has NO class-0x3C arm — E never reaches
//! a fusebox. The wires are the box script's event-0xF registrations (`FuseBox_Register` 0x1b0970
//! through `Script_EventHandler` 0x1d94c0:172-175) — the port's decode: 07000008's 0x060008AD
//! stream 2 → group 0 [L NF_SCRIPTLOG].

use nf_game::player::Input;

fn iso() -> String { std::env::var("NF_ISO").expect("NF_ISO") }

fn load(iso: &str, level: &str) -> nf_view::scene::Scene {
    nf_view::load(iso, level, false).expect("load")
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
        {
            // Root at least 1.1 above the floor under the stand: a placement whose spine crosses
            // the floor plane gets the zero push [M Intersect_CylGeom 0x109da0 `fVar30 == 0.0`;
            // L PCSX2 07000008 frame trace: DeltaP 0 every frame at the bolt-135 placement] and stays
            // sunk, where the old round-to-nearest push lifted it to the rest height.
            let at = spot;
            let floor = sim.world.segment([at[0], at[1] + 0.5, at[2]], [at[0], at[1] - 2.0, at[2]]).map(|t| at[1] + 0.5 - 2.5 * t);
            sim.bond.pos = match floor { Some(f) if at[1] - f < 1.1 => [at[0], f + 1.1, at[2]], _ => at };
        }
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

/// The laser burns the 07000008 GuardRoom fusebox's wire → ch 137 → the doorway bolt opens.
/// Fail-first on the pre-fix tree: no wire registration existed and E did the cut.
#[test]
fn the_laser_cuts_the_guardroom_fusebox_wire_to_ch137() {
    let iso = iso();
    let mut scene = load(&iso, "07000008.bin");
    for _ in 0..120 { scene.sim.as_mut().unwrap().step_bond(Input::default(), false, false, false); }
    let (fb, wire_obj, wire_pos) = {
        let sim = scene.sim.as_ref().unwrap();
        let f = sim.drones.fuseboxes.iter().position(|f| f.ch[0] == 0x89).expect("the GuardRoom fusebox (ch 137) exists [D #219]");
        let fb = &sim.drones.fuseboxes[f];
        eprintln!("[laser] fusebox #{} ch {:?} (param 2 = the hurt gate)", fb.placement, fb.ch);
        let mut wires = fb.alive_wires();
        let (g, k, obj) = wires.next().expect("the box's script registered a group-0 wire [L NF_SCRIPTLOG stream 2 → group 0]");
        assert_eq!((g, k), (0, 0), "07000008's box registers ONE wire in group 0");
        assert!(wires.next().is_none(), "no second wire on this box");
        let pos = nf_game::drone::Drones::script_obj_pos(&sim.drones.scripts, &sim.data(), obj)
            .expect("the wire's script object has a world position");
        eprintln!("[laser] wire obj {obj} at {pos:?}");
        (f, obj, pos)
    };
    // Take a firing stance inside the Laser's 4.0 range [L weapon_data 0x4E +0x1C], aim through
    // the wire, equip the Laser (0x4E) and hold fire.
    {
        let sim = scene.sim.as_mut().unwrap();
        let bp = sim.drones.fuseboxes[fb].pos;
        let dist = take_burning_stance(sim, bp, wire_pos);
        eprintln!("[laser] stance dist {dist:.2}");
        assert!(dist < 3.6, "the stance reaches the wire (Laser range 4.0)");
    }
    let draw = Input { switch_to: Some(0x4e), ..Default::default() };
    draw_weapon(&mut scene, draw);
    assert_eq!(scene.sim.as_ref().unwrap().gun.weapon, 0x4e, "the Laser is selected [D USATxt label 0x05000043]");
    let mut ch137 = false;
    for t in 0..200u32 {
        {   // re-aim every tick through the wire (the sim may nudge Bond).
            let sim = scene.sim.as_mut().unwrap();
            let head = sim.bond.head();
            let dir = [wire_pos[0] - head[0], wire_pos[1] - head[1], wire_pos[2] - head[2]];
            let l = (dir[0] * dir[0] + dir[1] * dir[1] + dir[2] * dir[2]).sqrt().max(1e-4);
            sim.bond.yaw = dir[0].atan2(dir[2]);
            sim.bond.pitch = (dir[1] / l).asin() / (std::f32::consts::FRAC_PI_2);
        }
        scene.sim.as_mut().unwrap().step_bond(Input::default(), true, false, false);
        if t % 40 == 0 { eprintln!("[laser] t={t} bond {:?} wire alive {}", scene.sim.as_ref().unwrap().bond.pos,
            scene.sim.as_ref().unwrap().drones.fuseboxes[fb].alive_wires().count()); }
        if scene.sim.as_ref().unwrap().drones.channels.on(137) { ch137 = true; break; }
    }
    let sim = scene.sim.as_ref().unwrap();
    eprintln!("[laser] ch137 {ch137} health {:.1}", sim.drones.health.health);
    assert!(ch137, "the laser burn cuts the wire and FuseBox_Update writes ch 137 [M 0x1adfe8:110-115]");
    assert!(sim.drones.fuseboxes[fb].alive_wires().next().is_none(), "the wire is gone from its group [M 0x1adfe8 slot = 0]");
    // The cut swaps the wire to its block-0x27 LOD-next, never deletes it [M Control_NextLOD
    // 0x1349b0 from 0x1adfe8:93]: GuardRoomDoor_PCB (map 51 #164) → GuardRoomDoor_PCB_Dest
    // (map 51 #168, hashcode −1, so the synthesized key) [D block 0x27].
    assert!(sim.drones.scripts.objects.list.get(wire_obj).is_some_and(|o| o.is_some()),
        "the cut wire's object stays [M 0x1349b0]");
    assert_eq!(sim.drones.scripts.objects.next_lod.get(&wire_obj).copied(), Some(0x8000_0000 | (51 << 16) | 168),
        "the wire shows GuardRoomDoor_PCB_Dest [D block 0x27]");
    // The doorway bolt SS opens on ch 137 [D #217 param 3] and the box never hurts here
    // (no group-1 wires were registered — the hurt needs a group-1 DEATH [M 0x1adfe8:98-101]).
    assert_eq!(sim.drones.health.health, 100.0, "no live-wire hurt: this box registered no group-1 wires");
    let bolt_t = sim.drones.sss.list.iter().find(|s| s.channel == 137).map(|s| s.t).unwrap_or(-1.0);
    assert!(bolt_t > 0.0, "the doorway bolt SS opens on ch 137 [D #217]");
}

/// Sister A: pressing E at the fusebox does NOTHING — `Player_Activate` 0x1a5170's dispatch has no
/// class-0x3C arm [M 0x1a5170:95-160]. The old two-E-presses stand-in is gone.
#[test]
fn e_presses_do_nothing_to_the_fusebox() {
    let iso = iso();
    let mut scene = load(&iso, "07000008.bin");
    for _ in 0..120 { scene.sim.as_mut().unwrap().step_bond(Input::default(), false, false, false); }
    let (fb, wire_obj, wire_pos) = {
        let sim = scene.sim.as_ref().unwrap();
        let f = sim.drones.fuseboxes.iter().position(|f| f.ch[0] == 0x89).expect("the GuardRoom fusebox");
        let obj = sim.drones.fuseboxes[f].alive_wires().next().expect("the wire is registered").2;
        let pos = nf_game::drone::Drones::script_obj_pos(&sim.drones.scripts, &sim.data(), obj).unwrap();
        (f, obj, pos)
    };
    {
        let sim = scene.sim.as_mut().unwrap();
        sim.bond.pos = [wire_pos[0] + 1.2, wire_pos[1] - 1.0, wire_pos[2]];
        sim.bond.yaw = (wire_pos[0] - sim.bond.pos[0]).atan2(wire_pos[2] - sim.bond.pos[2]);
        sim.bond.pitch = 0.0;
    }
    // The old stand-in's exact flow: the lid press, the 63-tick lid script, the cut press.
    for _ in 0..5 { scene.sim.as_mut().unwrap().step_bond(Input::default(), false, false, true); }
    for _ in 0..80 { scene.sim.as_mut().unwrap().step_bond(Input::default(), false, false, false); }
    for _ in 0..5 { scene.sim.as_mut().unwrap().step_bond(Input::default(), false, false, true); }
    for _ in 0..20 { scene.sim.as_mut().unwrap().step_bond(Input::default(), false, false, false); }
    let sim = scene.sim.as_ref().unwrap();
    assert!(!sim.drones.channels.on(137), "E never cuts a fusebox wire [M 0x1a5170:95-160 — no 0x3C arm]");
    assert!(sim.drones.fuseboxes[fb].alive_wires().next().is_some(), "the wire is untouched");
    assert!(sim.drones.scripts.objects.list.get(wire_obj).map_or(false, |o| o.is_some()), "the wire's entity is still there");
}

/// Sister B: ordinary gunfire does not cut the wire — the guns' category word 0x0008 [L
/// weapon_data 0x02/0x06] is DROPPED by `Collide_FilterBullets(list, 0xfffd)` [M 0x1ece30:24-31].
#[test]
fn gunfire_never_cuts_the_wire() {
    let iso = iso();
    let mut scene = load(&iso, "07000008.bin");
    for _ in 0..120 { scene.sim.as_mut().unwrap().step_bond(Input::default(), false, false, false); }
    let (fb, wire_pos) = {
        let sim = scene.sim.as_ref().unwrap();
        let f = sim.drones.fuseboxes.iter().position(|f| f.ch[0] == 0x89).expect("the GuardRoom fusebox");
        let obj = sim.drones.fuseboxes[f].alive_wires().next().expect("the wire is registered").2;
        let pos = nf_game::drone::Drones::script_obj_pos(&sim.drones.scripts, &sim.data(), obj).unwrap();
        (f, pos)
    };
    {
        let sim = scene.sim.as_mut().unwrap();
        sim.bond.pos = [wire_pos[0] + 1.8, wire_pos[1] - 1.0, wire_pos[2]];
    }
    let draw = Input { switch_to: Some(0x02), ..Default::default() };
    draw_weapon(&mut scene, draw);
    let w = scene.sim.as_ref().unwrap().gun.weapon;
    eprintln!("[gun] weapon {w:#x}");
    assert!((0x02..=0x11).contains(&w), "a gun is selected (its kind word is 0x0008 [L])");
    let mut ch137 = false;
    for t in 0..120u32 {
        {
            let sim = scene.sim.as_mut().unwrap();
            let head = sim.bond.head();
            let dir = [wire_pos[0] - head[0], wire_pos[1] - head[1], wire_pos[2] - head[2]];
            let l = (dir[0] * dir[0] + dir[1] * dir[1] + dir[2] * dir[2]).sqrt().max(1e-4);
            sim.bond.yaw = dir[0].atan2(dir[2]);
            sim.bond.pitch = (dir[1] / l).asin() / (std::f32::consts::FRAC_PI_2);
        }
        scene.sim.as_mut().unwrap().step_bond(Input::default(), true, false, false);
        if scene.sim.as_ref().unwrap().drones.channels.on(137) { ch137 = true; break; }
    }
    let sim = scene.sim.as_ref().unwrap();
    eprintln!("[gun] after 120 P2K ticks: ch137 {ch137} wire alive {}", sim.drones.fuseboxes[fb].alive_wires().count());
    assert!(!ch137 && sim.drones.fuseboxes[fb].alive_wires().next().is_some(),
        "gunfire never cuts a fusebox wire [L kind 0x0008 dropped by the 0xfffd filter]");
}

/// The 07000014 sabotage through the real cut: both generator-room boxes' wires (groups 0+1) burn
/// under the Laser → ch 0x87 + 0x88 → AND #391 raises 0x8C. Every box there carries param 2
/// non-zero [D placements 291/383/385/833/919], so the group-1 deaths never hurt [M 0x1adfe8:99-101].
#[test]
fn the_07000014_sabotage_cuts_through_the_real_laser() {
    let iso = iso();
    let mut scene = load(&iso, "07000014.bin");
    for _ in 0..120 { scene.sim.as_mut().unwrap().step_bond(Input::default(), false, false, false); }
    {
        let sim = scene.sim.as_ref().unwrap();
        eprintln!("[sab] laser owned: {}", sim.drones.inventory.owned.get(0x4e).copied().unwrap_or(false));
    }
    for want in [0x87u32, 0x88] {
        let (fb, wires) = {
            let sim = scene.sim.as_ref().unwrap();
            let f = sim.drones.fuseboxes.iter().position(|f| f.ch[0] as u32 == want)
                .unwrap_or_else(|| panic!("the fusebox with group-0 channel {want:#x} exists [D]"));
            let fb = &sim.drones.fuseboxes[f];
            eprintln!("[sab] box {} ch {:?} wires {:?}", fb.placement, fb.ch,
                fb.alive_wires().map(|(g, k, o)| (g, k, o)).collect::<Vec<_>>());
            // Group 0 only: group 1's channel smashes the 500-damage leaf beside the box
            // (destroy_blast_07000014_live).
            let list: Vec<(usize, usize, usize)> = fb.alive_wires().filter(|(g, _, _)| *g == 0).map(|(g, k, o)| (g, k, o)).collect();
            (f, list)
        };
        assert!(!wires.is_empty(), "box {fb}: the script registered wires (group 0 [L NF_SCRIPTLOG])");
        // Burn each wire: settle near the box, slide inside the Laser's range toward the VISIBLE
        // cable (the wire object's world bounds — on 07000014 the entity translation sits 1.5 m
        // below the cables [D OBJECT_GreenWire1/BlueWire1 local y 1.49..1.72]), aim through it,
        // hold fire with the player's own aim-walk onto the cable.
        for &(g, k, obj) in &wires {
            {
                let sim = scene.sim.as_mut().unwrap();
                let bp = sim.drones.fuseboxes[fb].pos;
                let aim = wire_aim_point(sim, obj);
                let dist = take_burning_stance(sim, bp, aim);
                eprintln!("[sab] wire obj {obj} visible at {aim:?} stance dist {dist:.2}");
                assert!(dist < 3.6, "the stance reaches box {fb}'s wire (Laser range 4.0)");
            }
            let draw = Input { switch_to: Some(0x4e), ..Default::default() };
            draw_weapon(&mut scene, draw);
            let dead = burn_wire(&mut scene, obj, 200, |sim| sim.drones.fuseboxes[fb].groups[g].slots[k].is_none());
            eprintln!("[sab] box {fb} wire g{g}k{k} dead {dead} ch {want:#x} {}", scene.sim.as_ref().unwrap().drones.channels.on(want as u32));
            assert!(dead, "the laser burns box {fb}'s group-{g} wire");
        }
        assert!(scene.sim.as_ref().unwrap().drones.channels.on(want), "cutting box {fb} writes ch {want:#x} [M 0x1adfe8]");
    }
    for _ in 0..10 { scene.sim.as_mut().unwrap().step_bond(Input::default(), false, false, false); }
    {
        let sim = scene.sim.as_ref().unwrap();
        for t in sim.drones.triggers.iter().filter(|t| t.out == 0x8c || t.list.contains(&0x87) || t.list.contains(&0x88)) {
            eprintln!("[sab] trigger kind {} out {:#x} list {:?} gone {}", t.kind, t.out, t.list, t.gone);
        }
        eprintln!("[sab] ch 0x87 {} 0x88 {} 0x8C {}", sim.drones.channels.on(0x87), sim.drones.channels.on(0x88), sim.drones.channels.on(0x8c));
    }
    let sim = scene.sim.as_ref().unwrap();
    assert!(sim.drones.channels.on(0x8c), "AND #391 [0x87, 0x88] raises 0x8C [D]");
    assert_eq!(sim.drones.fusebox_hurts, 0, "no live-wire hurt with +0x56 configured [M 0x1adfe8:99-101]");
}


/// One round, one wire: `Collide_Update` 0x1ea398 mirrors a round's distance-sorted contacts onto
/// the hit objects and stops at the first contact that does not pass; an object contact is
/// memset by `Collide_PickObj` 0x1eae80 (+0x50/+0x51 = 0), so it never passes [M 0x1ea398:212-229].
/// 07000014 box 1's two cables sit side by side [D #383]: a beam aimed at the green cable's middle
/// first crosses the plane on the seam, inside both cables' bounds. The green or the blue cable
/// takes it, never both — the blue one's death is the box's 500-damage wrong-wire blast (#388 on
/// ch 113 [D]). Fail-first: the old pass marked every wire the segment crossed; both died on the
/// one tick and the blast killed Bond.
#[test]
fn a_round_across_both_cables_cuts_only_one() {
    let iso = iso();
    let mut scene = load(&iso, "07000014.bin");
    for _ in 0..120 { scene.sim.as_mut().unwrap().step_bond(Input::default(), false, false, false); }
    let (fb, green) = {
        let sim = scene.sim.as_ref().unwrap();
        let f = sim.drones.fuseboxes.iter().position(|f| f.ch[0] == 0x87).expect("box #383 (ch 0x87) [D]");
        let g = sim.drones.fuseboxes[f].alive_wires().find(|w| w.0 == 0).expect("group-0 wire").2;
        (f, g)
    };
    let centre = {
        let (lo, hi) = wire_world_box(scene.sim.as_ref().unwrap(), green).expect("green cable bounds");
        [(lo[0] + hi[0]) * 0.5, (lo[1] + hi[1]) * 0.5, (lo[2] + hi[2]) * 0.5]
    };
    {
        let sim = scene.sim.as_mut().unwrap();
        let bp = sim.drones.fuseboxes[fb].pos;
        assert!(take_burning_stance(sim, bp, centre) < 3.6, "the stance reaches the box");
    }
    draw_weapon(&mut scene, Input { switch_to: Some(0x4e), ..Default::default() });
    let mut cut = None;
    for t in 0..60 {
        {
            let sim = scene.sim.as_mut().unwrap();
            let head = sim.bond.head();
            let dir = [centre[0] - head[0], centre[1] - head[1], centre[2] - head[2]];
            let l = (dir[0] * dir[0] + dir[1] * dir[1] + dir[2] * dir[2]).sqrt().max(1e-4);
            sim.bond.yaw = dir[0].atan2(dir[2]);
            sim.bond.pitch = (dir[1] / l).asin() / std::f32::consts::FRAC_PI_2;
        }
        scene.sim.as_mut().unwrap().step_bond(Input::default(), true, false, false);
        let alive = scene.sim.as_ref().unwrap().drones.fuseboxes[fb].alive_wires().count();
        if alive < 2 { cut = Some((t, alive)); break; }
    }
    let sim = scene.sim.as_ref().unwrap();
    eprintln!("[seam] cut {cut:?} health {}", sim.drones.health.health);
    let (_, alive) = cut.expect("the beam cuts a cable");
    assert_eq!(alive, 1, "one round cuts one cable");
}
