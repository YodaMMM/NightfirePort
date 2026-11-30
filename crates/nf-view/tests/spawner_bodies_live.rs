//! Multi-wave spawners bring every guard in on the game's tick, however many earlier guards from
//! the same templates still lie on the floor. The game's `DroneSpawner_SpawnDrone` 0x137cb0 makes
//! a NEW object from the template record on every spawn [M 0x137cb0:58-81, `NDrone2_CreateObj`
//! 0x14d7c8], so nothing in it waits for a corpse to go. The port used to refuse a spawn while no
//! hidden draw body of the template's skin was free (three per skin), so with the earlier wave's
//! corpses still in Bond's view the next wave waited for them to fade (~800 ticks: the 600-tick
//! DEAD timer [M 0x163fe8:22] plus the 0.6-a-tick fade).
//!
//! Each case: the level at 00 Agent, the spawner's start channel raised, Bond held where he
//! stands looking at the floor (no template spot in view, so the spawner's own visibility abort
//! never fires), every guard of the group killed the tick he is up, and every corpse of the group
//! held as drawn (as when Bond watches the fight), so no corpse leaves before the next wave.
//! Opt-in: NF_ISO.

use nf_game::drone::state;

fn iso() -> String { std::env::var("NF_ISO").expect("NF_ISO") }

fn step(scene: &mut nf_view::scene::Scene, n: u32) {
    for _ in 0..n { scene.sim.as_mut().unwrap().step_bond(Default::default(), false, false, false); }
}

fn spawner(sim: &nf_view::scene::Sim, placement: usize) -> &nf_game::spawners::Spawner {
    sim.drones.spawners.iter().find(|s| s.placement == placement).expect("the spawner")
}

fn dist(a: [f32; 3], b: [f32; 3]) -> f32 { ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt() }

struct Run { spawns: usize, ticks: u32, max_gap: u32, corpses_held: usize, drawn: usize, bodiless: usize }

/// Runs one spawner until it has brought in `want` guards (or `budget` ticks pass).
fn run(level: &str, placement: usize, start: u8, want: usize, budget: u32) -> Run {
    let mut scene = nf_view::load_with_carry_difficulty(&iso(), level, false, None, 3).expect("load");
    step(&mut scene, 900); // the intro
    let (pos, yaw) = {
        let s = scene.sim.as_ref().unwrap();
        let sp = spawner(s, placement);
        let far = |p: [f32; 3]| sp.templates.iter().map(|&i| dist(s.drones.list[i].pos, p)).fold(f32::MAX, f32::min);
        // Bond's own spot when every template spot is past the spawner's distance screen,
        // else the nearest placed guard's spot that is.
        let pos = if far(s.bond.pos) >= sp.min_dist + 2.0 { s.bond.pos } else {
            s.drones.list.iter().filter(|d| d.present && far(d.pos) >= sp.min_dist + 2.0)
                .map(|d| d.pos).min_by(|a, b| dist(*a, s.bond.pos).total_cmp(&dist(*b, s.bond.pos))).expect("a far spot")
        };
        (pos, s.bond.yaw)
    };
    let mut seen: Vec<usize> = Vec::new();
    let mut seqs: Vec<u32> = Vec::new();
    let mut last = 0u32;
    let (mut max_gap, mut corpses_held, mut drawn, mut bodiless) = (0u32, 0usize, 0usize, 0usize);
    let mut t = 0u32;
    while t < budget && seqs.len() < want {
        {
            let sim = scene.sim.as_mut().unwrap();
            sim.bond.pos = pos; sim.bond.vel = [0.0; 3]; sim.bond.yaw = yaw; sim.bond.pitch = -1.0;
            sim.drones.health.health = 100.0;
            // The start channel fires: some are calc outputs recomputed every tick, so the test
            // takes the spawner's own consume step (+0x1E = 1, +0x0E = 0 [M 0x137e68:53-64]).
            // The templates' own WaitSwitch reads the channel too.
            sim.drones.set_channel(start);
            if let Some(sp) = sim.drones.spawners.iter_mut().find(|s| s.placement == placement) {
                if !sp.active && sp.start == start as u32 { sp.active = true; sp.start = 0; }
            }
            let sp = spawner(sim, placement).clone();
            // The group's corpses stay in Bond's view (obj+0xFC refreshed [M 0x134630]).
            let mut held = 0;
            for i in 0..sim.drones.list.len() {
                let d = &mut sim.drones.list[i];
                if d.present && (d.corpse || d.health <= 0.0) && (sp.templates.contains(&i) || sp.spawned.contains(&i) || seen.contains(&i)) { d.drawn_grace = 2; held += 1; }
            }
            corpses_held = corpses_held.max(held);
        }
        step(&mut scene, 1);
        t += 1;
        let sim = scene.sim.as_mut().unwrap();
        let sp = spawner(sim, placement).clone();
        for &i in &sp.spawned {
            let d = &sim.drones.list[i];
            if !(d.present && !d.corpse && d.health > 0.0) { continue; }
            // A new guard: count it and check it draws on its spawn tick, then drop him once he
            // has run his first own tick (a spawn's state ENTER runs then).
            if !seqs.contains(&d.spawn_seq) {
                seqs.push(d.spawn_seq);
                let chars = (0..sim.char_drone.len()).filter(|&c| sim.char_drone[c] == Some(i)).count();
                if chars > 0 { drawn += 1; } else { bodiless += 1; }
                seen.push(i);
                max_gap = max_gap.max(t - last);
                last = t;
            }
            if !d.started { continue; }
            let d = &mut sim.drones.list[i];
            d.health = 0.0;
            d.set_state(state::DEATH_ANIM);
        }
        if sp.gone { break; }
    }
    let r = Run { spawns: seqs.len(), ticks: t, max_gap, corpses_held, drawn, bodiless };
    eprintln!("{level} #{placement}: {} spawns in {} ticks, longest gap {}, corpses held {}, drawn {}, bodiless {}",
        r.spawns, r.ticks, r.max_gap, r.corpses_held, r.drawn, r.bodiless);
    r
}

/// The longest gap between two spawns stays far under a corpse's life (600 + the fade): the
/// spawner never waits on the bodies of the earlier waves.
fn check(level: &str, placement: usize, start: u8, want: usize) {
    let r = run(level, placement, start, want, 6000);
    assert_eq!(r.spawns, want, "{level} #{placement}: every wave came");
    assert!(r.max_gap < 30, "{level} #{placement}: a spawn waited {} ticks", r.max_gap);
    assert_eq!(r.bodiless, 0, "{level} #{placement}: every spawned guard has a body to draw");
}

// [D] the placements (docs/reports/s-spawners-1129.md table): templates at 00 Agent.
#[test] fn spawner_0d_261_three_waves_of_five() { check("0700000d.bin", 261, 0x05, 15); }
#[test] fn spawner_0d_553_three_waves_of_three() { check("0700000d.bin", 553, 0x58, 9); }
#[test] fn spawner_12_647_five_waves_of_two() { check("07000012.bin", 647, 0x08, 10); }
#[test] fn spawner_13_57_three_waves_of_two() { check("07000013.bin", 57, 0x29, 6); }
#[test] fn spawner_13_61_endless_waves_of_four() { check("07000013.bin", 61, 0x2a, 16); }
#[test] fn spawner_14_394_four_waves_of_two() { check("07000014.bin", 394, 0x8c, 8); }
#[test] fn spawner_14_446_three_waves_of_two() { check("07000014.bin", 446, 0x09, 6); }
#[test] fn spawner_14_477_endless_waves_of_two() { check("07000014.bin", 477, 0x29, 12); }

