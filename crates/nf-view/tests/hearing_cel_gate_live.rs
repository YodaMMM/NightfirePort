//! `DroneFunc_HandleSoundAlerts` 0x148a30: the loudest heard sound must sit inside a room cel
//! (`build_FindCel(loudest+0x10, glb_world)` non-null [M :63-64]) before the guard stores the
//! sound position and gets msg 0x14. The alertness share is added before the cel test, so it
//! stays [M :58-62]. Opt-in: NF_ISO.

use nf_game::player::Input;

fn iso() -> Option<String> { std::env::var("NF_ISO").ok() }

/// Loads 07000005, settles it, and returns the scene plus a hearing guard's index.
fn load() -> Option<(nf_view::scene::Scene, usize)> {
    let iso = iso()?;
    let mut scene = nf_view::load(&iso, "07000005.bin", false).expect("load 07000005");
    for _ in 0..240 { scene.sim.as_mut().unwrap().step_bond(Input::default(), false, false, false); }
    let sim = scene.sim.as_ref().unwrap();
    assert!(sim.world.has_scope(), "the level has its cel graph");
    let i = sim.drones.list.iter().position(|g| g.present && !g.corpse && !g.deaf && g.heard_frame == 0 && sim.world.find_cel(g.pos).is_some())
        .expect("a guard in a cel");
    Some((scene, i))
}

/// Pushes one weighted sound at `at` and steps a tick; returns (heard pos stored, the guard's loudness).
fn hear(scene: &mut nf_view::scene::Scene, i: usize, at: [f32; 3]) -> (bool, f32) {
    let sim = scene.sim.as_mut().unwrap();
    sim.drones.sounds.push(nf_game::drone::Sound { id: 0x16, pos: at, inner: 30.0, outer: 45.0, weight: 100.0 });
    sim.step_bond(Input::default(), false, false, false);
    let g = &scene.sim.as_ref().unwrap().drones.list[i];
    (g.sound_pos == at, g.loudness)
}

/// A guard of the loaded scene and a point within 25 u of it that no room cel holds.
fn cel_free_point(scene: &nf_view::scene::Scene) -> Option<(usize, [f32; 3])> {
    let sim = scene.sim.as_ref().unwrap();
    for (i, g) in sim.drones.list.iter().enumerate() {
        if !g.present || g.corpse || g.deaf || g.heard_frame != 0 || sim.world.find_cel(g.pos).is_none() { continue; }
        for r in [5.0f32, 10.0, 15.0, 20.0, 25.0] {
            for dir in [[1.0, 0.0, 0.0], [-1.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, 0.0, -1.0], [0.0, 1.0, 0.0], [0.0, -1.0, 0.0]] {
                let p = [g.pos[0] + dir[0] * r, g.pos[1] + dir[1] * r, g.pos[2] + dir[2] * r];
                if sim.world.find_cel(p).is_none() { return Some((i, p)); }
            }
        }
    }
    None
}

#[test]
fn a_sound_outside_every_cel_is_heard_but_not_investigated() {
    let Some((mut scene, _)) = load() else { eprintln!("NF_ISO not set; skipping"); return };
    let (i, out) = cel_free_point(&scene).expect("a cel-free point within 25 u of a guard");
    let (stored, loud) = hear(&mut scene, i, out);
    assert!(!stored, "the cel test fails: no investigate, sound_pos not stored [M 0x148a30:64] (guard {i}, {out:?})");
    assert_eq!(loud, 100.0, "the sound is heard and its share added before the cel test [M 0x148a30:58-62]");

    // Sister: the same sound beside the same guard (inside its cel) is investigated.
    let Some((mut scene2, _)) = load() else { return };
    let gp = scene2.sim.as_ref().unwrap().drones.list[i].pos;
    let at = [gp[0], gp[1] + 0.5, gp[2]];
    assert!(scene2.sim.as_ref().unwrap().world.find_cel(at).is_some());
    let (stored2, _) = hear(&mut scene2, i, at);
    assert!(stored2, "inside a cel the sound is investigated [M 0x148a30:65-80]");
}
