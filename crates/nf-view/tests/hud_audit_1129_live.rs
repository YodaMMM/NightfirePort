//! audit-hud-1129: the objective banner's queue nodes and chimes against `Text_AddMsg` 0x1b0c30 and
//! `HUD_UpdateStatusPane` 0x19c310.
//!
//! 1. A Fail notice (life 180 [M Mission_MonitorObjectives 0x1827d8:75], a "new" label) never
//!    reaches case 3's flash window (`time + 60 > 300` [M 0x19c310:206]), so the pane opens it in
//!    the steady branch: PlayMe2nd 469 once and NO 1532 [M :219-235].
//! 2. A long objective is queued one node per wrapped line, each with its share of the life,
//!    floored at 60 [M 0x1b0c30:190-290, disasm 0x1b1024-0x1b106c], so each line opens the pane
//!    on its own: 07000007's "Rendezvous ..." (68 chars, the break after "as " at 57) is two
//!    nodes, 251 and 60 ticks; the first flashes 11 ticks with 1532, then 469, the second opens
//!    steady with its own 469.

use nf_game::mission::LEVELS;
use nf_game::player::Input;

fn iso() -> Option<String> { std::env::var("NF_ISO").ok() }

fn banner_sfx(sim: &mut nf_view::scene::Sim, out: &mut Vec<(u32, u32)>, t: u32) {
    sim.drones.audio.update(None, ([0.0; 3], [0.0, 0.0, 1.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]), &|_| false);
    for c in sim.drones.audio.take_commands() {
        if let nf_game::sound::Cmd::Start { id, .. } = c {
            if matches!(id, 0x5fc | 0x1d5 | 0x1d4) { out.push((t, id)); }
        }
    }
}

#[test]
fn a_fail_notice_plays_469_alone() {
    let Some(iso) = iso() else { eprintln!("NF_ISO not set, skipping"); return };
    let mut scene = nf_view::load(&iso, "07000005.bin", false).expect("load");
    // Let the level's own opening announce run out first.
    for _ in 0..400 {
        let sim = scene.sim.as_mut().unwrap();
        sim.step_bond(Input::default(), false, false, false);
    }
    let sim = scene.sim.as_mut().unwrap();
    sim.hud.objective_msgs.clear();
    banner_sfx(sim, &mut Vec::new(), 0); // drop the opening announce's chimes
    let label = LEVELS.iter().find(|l| l.level == 0x0700_0005).unwrap().objectives[0].text;
    sim.drones.mission_events.push(nf_game::mission::Event::Objective { label, is_new: false, ticks: 180, failed: true });
    let mut sfx = Vec::new();
    let mut shown = false;
    for t in 0..240u32 {
        let sim = scene.sim.as_mut().unwrap();
        sim.step_bond(Input::default(), false, false, false);
        if sim.hud.objective_msgs.front().is_some_and(|m| m.failed) { shown = true; }
        banner_sfx(sim, &mut sfx, t);
    }
    assert!(shown, "the Fail notice displays");
    let ids: Vec<u32> = sfx.iter().map(|&(_, id)| id).collect();
    assert_eq!(ids, vec![0x1d5], "a Fail notice opens in the steady branch: 469 alone, no 1532 [M 0x19c310:206-235], got {sfx:?}");
}

#[test]
fn a_wrapped_objective_queues_one_node_per_line() {
    let Some(iso) = iso() else { eprintln!("NF_ISO not set, skipping"); return };
    let mut scene = nf_view::load(&iso, "07000007.bin", false).expect("load");
    let mut nodes: Vec<(String, f32)> = Vec::new();
    let mut sfx = Vec::new();
    for t in 0..360u32 {
        let sim = scene.sim.as_mut().unwrap();
        sim.step_bond(Input::default(), false, false, false);
        banner_sfx(sim, &mut sfx, t);
        if nodes.is_empty() && !sim.hud.objective_msgs.is_empty() {
            nodes = sim.hud.objective_msgs.iter().map(|m| (m.text.clone(), m.life)).collect();
        }
    }
    let lives: Vec<f32> = nodes.iter().map(|n| n.1).collect();
    assert_eq!(nodes.len(), 2, "two wrapped lines, two nodes: {nodes:?}");
    assert!(nodes[0].0.starts_with("Rendezvous") && nodes[1].0 == "party guest", "{nodes:?}");
    assert_eq!(lives, vec![251.0, 60.0], "300 * 57/68 + 0.5 = 251; 300 * 11/68 + 0.5 = 49, floored to 60");
    let ids: Vec<u32> = sfx.iter().map(|&(_, id)| id).collect();
    assert_eq!(ids, vec![0x5fc, 0x1d5, 0x1d5], "line 1: 1532 then 469; line 2 opens steady: 469, got {sfx:?}");
    let gap = sfx[1].0 - sfx[0].0;
    assert!((8..=12).contains(&gap), "line 1's flash window is 251 - 240 = 11 ticks, 469 after +{gap}");
}
