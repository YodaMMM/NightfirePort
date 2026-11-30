//! The assassin's sword swap (07000004): `DroneAnim_EventFunc` 0x13b750 cases 3 / 4 [M] move entity
//! 0x02000312 (weapon 0x63's third-person mesh) between datum 100 and datum 0x28;
//! `NDrone2_DSTATE_NinjaStand` 0x16b990:21-22 [M] puts it on datum 100 at her start.
//! On skin 0x0500001E datum 100 hangs on bone 3 (the upper back) and datum 0x28 on bone 21 (the
//! left hand) [D skin datums]. The one carrier of events 3 / 4 is the slash 060003bd, frames 22 / 151
//! [D event census], played in NinjaSword 0xAC.
//!
//! The draw used to have no slot for the entity, so the sword never showed on her back or in her
//! hand. `sword_shows_on_the_back_then_in_the_hand` fails on that code (no `datum_entity` slots)
//! and passes now.
use nf_game::player::Input;

fn iso() -> String { std::env::var("NF_ISO").expect("NF_ISO") }

fn shown(m: &[[f32; 4]; 4]) -> bool { m[0].iter().chain(m[1].iter()).chain(m[2].iter()).any(|v| v.abs() > 1e-6) }

#[test]
fn sword_shows_on_the_back_then_in_the_hand() {
    let iso = iso();
    let mut scene = nf_view::load(&iso, "07000004.bin", false).expect("load 07000004");
    let ni = scene.sim.as_ref().unwrap().drones.list.iter().position(|d| d.present && d.skin == 0x0500_001e).expect("the assassin [D]");
    let slots: Vec<(usize, u8)> = scene.attachments.iter().enumerate()
        .filter_map(|(k, a)| a.datum_entity.map(|s| (k, s)))
        .filter(|&(k, _)| scene.sim.as_ref().unwrap().char_drone[scene.attachments[k].character as usize] == Some(ni))
        .collect();
    assert_eq!(slots.iter().map(|s| s.1).collect::<Vec<_>>(), vec![0, 1], "one back slot (datum 100) and one hand slot (datum 0x28)");
    let (back, hand) = (slots[0].0, slots[1].0);
    // Bones: datum 100 → bone 3, datum 0x28 → bone 21 [D].
    assert_eq!((scene.attachments[back].bone, scene.attachments[hand].bone), (3, 21));
    // Run until her slash passes event 3 (frame 22) and then event 4 (frame 151).
    let mut seen_back = false; let mut seen_hand = false; let mut seen_back_again = false;
    for _ in 0..4000u32 {
        let sim = scene.sim.as_mut().unwrap();
        sim.drones.health.health = 100.0;
        sim.step_bond(Input::default(), false, false, false);
        let d = &scene.sim.as_ref().unwrap().drones.list[ni];
        let (sb, sh, script, t) = (d.sword_back, d.holstered, d.anim.script, d.anim.time);
        if !(sb || sh) { continue; }
        let fs = scene.frame_state(None, 0.0, Default::default());
        assert_eq!(shown(&fs.attach[back]), sb, "the back slot follows sword_back (script {script:x?} t {t})");
        assert_eq!(shown(&fs.attach[hand]), sh, "the hand slot follows the event-3 state (script {script:x?} t {t})");
        assert!(!(sb && sh), "one datum at a time");
        if sh { assert_eq!(script, Some(0x0600_03bd), "only the slash draws it"); }
        if sb && !seen_hand { seen_back = true; }
        if sh { seen_hand = true; }
        if sb && seen_hand { seen_back_again = true; break; }
    }
    assert!(seen_back, "NinjaStand put the sword on her back before the first slash");
    assert!(seen_hand, "event 3 put it in her hand");
    assert!(seen_back_again, "event 4 put it back");
}

/// The sister: a guard of another skin carries no sword slots (the kind-0xB gate), and the shared
/// datum ids on guard skins (100 / 0x28 on bone 35, 07000004 [D]) stay empty.
#[test]
fn other_drones_carry_no_sword_slots() {
    let iso = iso();
    let scene = nf_view::load(&iso, "07000004.bin", false).expect("load 07000004");
    let fs = scene.frame_state(None, 0.0, Default::default());
    let mut n = 0;
    for (k, a) in scene.attachments.iter().enumerate().filter(|(_, a)| a.datum_entity.is_some()) {
        assert_eq!(scene.characters[a.character as usize].skin.hashcode, 0x0500_001e, "sword slots only on the assassin's skin");
        // Before her NinjaStand ENTER (load time, no tick run) no datum holds the sword.
        assert!(!shown(&fs.attach[k]), "slot {k} empty before NinjaStand");
        n += 1;
    }
    assert!(n >= 2, "the assassin's two slots exist");
}
