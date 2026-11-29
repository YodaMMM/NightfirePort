//! audit-mp-players: the local match's human pain rules (`Player_HandlePain` 0x1902c8's match
//! arm) and the respawn reset (`MP_ReSpawn` 0x185368). Offline `load_mp_carry` matches on arena
//! 07000023, ticked through `step_bond` (the app's offline tick). Pins:
//! - a fall (type 6) in a match takes its damage whole: the match arm has no difficulty factor
//!   [M 0x1902c8:28-53], while the menu confirm leaves the difficulty word at 1 [M 0x20ec00:150]
//!   (the SP Easy static 0.75 the port applied); Professional Mode (+0x1BC) triples it [M :80-82];
//! - a bot's round on an armoured human spends the armour first [M 0x1902c8:100-108];
//! - the respawn zeroes the armour [M 0x185368:68-69].
//! NF_ISO-gated (the arena loads from the disc).

use nf_game::mp::MpSettings;
use nf_game::player::Input;
use nf_view::scene::Scene;

fn iso() -> Option<String> {
    std::env::var("NF_ISO").ok()
}

fn settings(bots: u32) -> MpSettings {
    let mut s = MpSettings::deathmatch(0x0700_0023);
    s.human_count = 1;
    s.player_count = 1;
    s.total_players = 1;
    s.bot_count = bots;
    s.seed = 0x0bed_0bad;
    s.frag_limit = 120;
    s.time_limit = 10 * 60;
    s
}

fn load(s: MpSettings) -> Option<Scene> {
    let path = iso()?;
    let arena = format!("{:08x}.bin", s.level_code);
    Some(nf_view::load_mp_carry(&path, &arena, false, None, s).expect("arena loads"))
}

/// The landing pain through the real health block after one match tick (the tick arms the
/// match rules): 20 damage, type 6.
fn fall_loss(scene: &mut Scene) -> f32 {
    let sim = scene.sim.as_mut().unwrap();
    sim.step_bond(Input::default(), false, false, false);
    assert_eq!(sim.drones.difficulty, 1, "the match runs at the menu confirm's difficulty word 1 [M 0x20ec00:150]");
    sim.drones.health.health = 100.0;
    sim.drones.health.armour = 0.0;
    let (h, r) = (&mut sim.drones.health, &mut sim.drones.rng);
    h.pain_generic(r, 20.0, sim.drones.difficulty, sim.level, 6);
    100.0 - sim.drones.health.health
}

#[test]
fn match_fall_has_no_difficulty_factor() {
    let Some(mut scene) = load(settings(0)) else { eprintln!("skip: NF_ISO not set"); return };
    assert_eq!(fall_loss(&mut scene), 20.0, "the match arm takes the fall whole (the SP Easy static gave 15)");
}

#[test]
fn match_fall_triples_in_professional_mode() {
    let mut s = settings(0);
    s.capture_reward = 1; // Professional Mode, MPSettings+0x1BC
    let Some(mut scene) = load(s) else { eprintln!("skip: NF_ISO not set"); return };
    assert_eq!(fall_loss(&mut scene), 60.0, "Professional Mode × 3 on a location −1 pain [M 0x1902c8:80-82]");
}

/// The bots' rounds on the standing human: the first hit lands in the armour, the health stays.
#[test]
fn bot_rounds_spend_the_armour_first() {
    let Some(mut scene) = load(settings(3)) else { eprintln!("skip: NF_ISO not set"); return };
    {
        let sim = scene.sim.as_mut().unwrap();
        sim.drones.health.health = 1000.0; // the run must not end in a death
        sim.drones.health.armour = 50.0;
    }
    let mut hit = None;
    for t in 0..3600u32 {
        let sim = scene.sim.as_mut().unwrap();
        let (h0, a0) = (sim.drones.health.health, sim.drones.health.armour);
        sim.step_bond(Input::default(), false, false, false);
        let (h1, a1) = (sim.drones.health.health, sim.drones.health.armour);
        if h1 != h0 || a1 != a0 {
            hit = Some((t, h0, a0, h1, a1));
            break;
        }
    }
    let (t, h0, a0, h1, a1) = hit.expect("a bot hits the standing human within 60 s");
    eprintln!("first hit at tick {t}: health {h0} -> {h1}, armour {a0} -> {a1}");
    assert!(a1 < a0, "the armour pays for the hit [M 0x1902c8:100-104]");
    assert_eq!(h1, h0, "a hit the armour covers leaves the health alone [M :105-108]");
}

/// A death with the armour still up (a fall/kill floor: types 1..7 bypass the armour) respawns
/// with none [M 0x185368:68-69].
#[test]
fn respawn_zeroes_the_armour() {
    let Some(mut scene) = load(settings(0)) else { eprintln!("skip: NF_ISO not set"); return };
    {
        let sim = scene.sim.as_mut().unwrap();
        sim.step_bond(Input::default(), false, false, false);
        sim.drones.health.armour = 30.0;
        let (h, r) = (&mut sim.drones.health, &mut sim.drones.rng);
        h.pain_generic(r, 500.0, 1, 0x0700_0023, 6); // a deadly fall: the armour stays
        assert_eq!(sim.drones.health.health, 0.0);
        assert_eq!(sim.drones.health.armour, 30.0, "type 6 bypasses the armour [M 0x1902c8:84-99]");
    }
    let mut respawned = false;
    for t in 0..400u32 {
        scene.sim.as_mut().unwrap().step_bond(Input::default(), false, false, false);
        let sim = scene.sim.as_ref().unwrap();
        if t > 40 && !sim.drones.death.active && sim.drones.health.health >= 100.0 {
            respawned = true;
            break;
        }
    }
    assert!(respawned, "the death sequence ran and the respawn came");
    assert_eq!(scene.sim.as_ref().unwrap().drones.health.armour, 0.0, "MP_ReSpawn: BL+0x8B0 = 0");
}
