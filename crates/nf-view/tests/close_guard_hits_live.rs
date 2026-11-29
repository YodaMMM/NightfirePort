//! Close-range rounds at guards on 07000014, through the real fire path (`Sim::step_bond`'s
//! trigger, the gun's round, the drones' posed hit boxes).
//!
//! The player's round picks a guard with `Collide_PickObj` 0x1eae80 (0x201) and `Collide_Jointy`
//! 0x1ec180, which ray-tests every posed collision box `AnimGetCollData` returns (the 0x60-byte
//! bone matrices, `Intersect_RayBox` per box [M 0x1ec180:97-150]). The boxes follow the pose, so a
//! guard in AIM_CROUCH_FIRE 0x70 carries them low (the port's boxes span pos -0.95..-0.06 there);
//! a line aimed at a standing guard's chest height passes over him. The world stop is the
//! cel-scoped flight pick [M Collide_Pick 0x1eb320:125].
//! Run with: `NF_ISO=… cargo test -p nf-view --test close_guard_hits_live -- --nocapture`

fn iso() -> String { std::env::var("NF_ISO").expect("NF_ISO") }

fn loaded() -> nf_view::scene::Scene {
    let mut scene = nf_view::load(&iso(), "07000014.bin", false).expect("load 07000014");
    for _ in 0..600 {
        if !scene.sim.as_ref().unwrap().disabled { break; }
        scene.sim.as_mut().unwrap().step_bond(nf_game::player::Input::default(), false, false, false);
    }
    for _ in 0..120 { scene.sim.as_mut().unwrap().step_bond(nf_game::player::Input::default(), false, false, false); }
    scene
}

/// Bond 2.5 u in front of the nearest live guard, the view held on that guard's torso box (part
/// 4), firing single rounds. Returns (rounds that landed anywhere, rounds on the guard).
fn fire_at_nearest(near: [f32; 3], rounds: u32) -> (u32, u32) {
    let mut scene = loaded();
    let gi = {
        let sim = scene.sim.as_ref().unwrap();
        sim.drones.list.iter().enumerate()
            .filter(|(_, d)| d.enabled && d.present && !d.corpse && d.health > 0.0)
            .min_by(|a, b| {
                let da = (a.1.pos[0] - near[0]).powi(2) + (a.1.pos[2] - near[2]).powi(2);
                let db = (b.1.pos[0] - near[0]).powi(2) + (b.1.pos[2] - near[2]).powi(2);
                da.total_cmp(&db)
            }).map(|(i, _)| i).expect("a live guard")
    };
    let (gpos, gyaw) = { let d = &scene.sim.as_ref().unwrap().drones.list[gi]; (d.pos, d.yaw) };
    let bpos = [gpos[0] + 2.5 * gyaw.sin(), gpos[1], gpos[2] + 2.5 * gyaw.cos()];
    let (mut landed, mut hits) = (0u32, 0u32);
    for t in 0..2000u32 {
        if landed >= rounds { break; }
        let sim = scene.sim.as_mut().unwrap();
        sim.drones.health.health = 100.0;
        // Kept alive so every round counts.
        sim.drones.list[gi].health = 1000.0;
        sim.bond.pos = bpos;
        sim.bond.vel = [0.0; 3];
        let aim = {
            let d = sim.data();
            sim.drones.list[gi].hit_boxes(&d).iter().find(|b| b.part == 4).map(|b| [b.m[3][0], b.m[3][1], b.m[3][2]])
        }.expect("the torso box");
        let eye_y = sim.bond.pos[1] + sim.bond.eye - sim.bond.crouch_drop;
        let (dx, dy, dz) = (aim[0] - bpos[0], aim[1] - eye_y, aim[2] - bpos[2]);
        sim.bond.yaw = dx.atan2(dz);
        sim.bond.pitch = (dy / (dx * dx + dz * dz).sqrt().max(0.3)).atan() / std::f32::consts::FRAC_PI_2;
        let reload = sim.gun.clip == 0 && t % 30 == 0;
        let trigger = t >= 60 && t % 20 < 2 && sim.gun.clip > 0;
        sim.step_bond(nf_game::player::Input::default(), trigger, reload, false);
        for i in &scene.sim.as_ref().unwrap().drones.player_impacts {
            landed += 1;
            if matches!(i, nf_game::drone::PlayerImpact::Drone { drone, .. } if *drone == gi) { hits += 1; }
        }
    }
    eprintln!("[close] guard {gi}: {hits}/{landed} rounds on him");
    (landed, hits)
}

#[test]
fn rounds_at_a_standing_guard_2_5_u_away_all_land_on_him() {
    let (landed, hits) = fire_at_nearest([32.6, 1.45, 32.8], 8);
    assert!(landed >= 8, "the rounds flew ({landed})");
    assert_eq!(hits, landed, "every torso-aimed round at 2.5 u lands on the guard");
}

/// The machine-room clear's line (Bond's eye at the clear spot to a guard's chest at
/// (34.49, 1.30, 30.21), the COMBAT_NO_SIGHT 0x5c guard the walk fired at): the static map stops
/// it at the half wall's z 30.40 face (t 0.743), so those rounds land on the wall.
#[test]
fn the_machine_room_half_wall_stops_the_clear_line() {
    let scene = loaded();
    let sim = scene.sim.as_ref().unwrap();
    let from = [31.98f32, 2.11, 30.95];
    let to = [34.49f32, 1.30, 30.21];
    let t = sim.world.segment_flight_scoped(sim.world.find_cel(from), from, to, true).expect("the wall stops the line");
    assert!((t - 0.743).abs() < 0.01, "stop at t {t}");
}
