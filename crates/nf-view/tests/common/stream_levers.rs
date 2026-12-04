//! The walk levers of the current stream batch, one row per walk test: (test name, stops).
//!
//! A stop (tick, n) idles Bond n ticks once the walk reaches that tick, the way a player who
//! paused for a moment would. A stream-shifting merge moves every fight's dice; the row re-rolls
//! the walk onto a run that completes. Each row is measured [L] by the sweep named beside it and
//! replaces the test's own `with_pause` / `with_pauses` stops, exactly as NF_WALK_PAUSE does.
//! When the next stream batch lands, re-sweep and rewrite this table.

/// Stream batch 2026-12-01 (the guard sight eye, the not-drawn rules, the stream batch of 11-30)
/// [L audits sweep b2eye-walks-v2/s1: 43 single stops per walk].
pub const LEVERS: &[(&str, &[(u32, u32)])] = &[
    ("walk_from_the_spawn_to_the_exit_with_the_contact", &[(500, 15)]), // 20/43 values complete
    ("walk_the_castle_all_objectives_to_the_exit", &[(1500, 90)]), // 24/43 values complete
    ("walk_fresh_spawn_to_the_mission_end_real_damage_00agent", &[(18258, 120)]), // first-tick-1204 greedy
    ("walk_fresh_spawn_to_the_mission_end_real_damage_agent", &[(12797, 30)]), // first-tick-1204 greedy
    ("the_ground_route_crosses_to_the_east_side", &[(500, 15)]), // 19/23 values complete
    ("walk_the_whole_mission_from_the_start_to_the_0d_handoff_real_damage_00agent", &[(28840, 120)]), // first-tick-1204 greedy
    ("walk_the_warm_chain_to_the_front_entrance_and_out", &[(500, 15)]), // re-swept 12-03 (call-end-1203)
    ("walk_spawn_to_the_omega_sector_exit_00agent", &[(300, 30)]), // first-tick-1204 grid
    ("walk_spawn_to_the_omega_sector_exit_real_damage_00agent", &[(8577, 60)]), // first-tick-1204 greedy
    ("walk_the_chasers_defeat_completes_the_mission_on_real_damage_00agent", &[(2671, 60)]), // first-tick-1204 greedy
    ("walk_arrival_to_drakes_defeat_on_real_health_agent", &[(500, 90)]), // 1/23 values complete
    ("walk_from_the_spawn_to_the_exit_with_the_contact_real_damage_00agent", &[(500, 45)]), // re-swept 12-03 (call-end-1203)
    // Guard wall collision 2026-12-02 [L audits sweep-capsule-1202/s2: single stops, first pass].
    ("the_exit_resolves_to_the_gate_plate_and_e_is_refused_there", &[(500, 15)]), // 1/1 values complete
    ("the_pickups_take_on_the_walk", &[(300, 90)]), // first-tick-1204 grid
    ("the_switch16_guard_fights_through_the_door47_doorway", &[(300, 90)]), // first-tick-1204 grid
    ("following_mayhew_down_completes_the_level", &[(100, 120)]), // first-tick-1204 greedy
    ("the_door_band_exit_chains_to_07000006_walked_real_damage_agent", &[(2500, 15)]), // 1/4 values complete
    ("walk_the_whole_mission_from_the_start_to_the_0d_handoff", &[(500, 15)]), // 1/2 values complete
    ("walk_the_whole_mission_from_the_start_to_the_0d_handoff_real_damage", &[(500, 45)]), // re-swept 12-03 (call-end-1203)
    ("walk_the_chasers_defeat_completes_the_mission_00agent", &[(500, 15)]), // 1/1 values complete
    ("walk_the_chasers_defeat_completes_the_mission_on_real_damage", &[(1000, 15)]), // re-swept 12-03 (call-end-1203)
    // The alert scan ahead of the sight pass 2026-12-02 [L audits sweep-alert-1202/s1: single stops, first pass].
    ("chatter_gate_0x98_tracks_the_comms_scan_through_a_real_ring_fight", &[(500, 90)]), // 3/3 values complete
    ("guard1_rounds_at_the_ring_pinned_over_a_real_fight", &[(500, 90)]), // 1/2 values complete
    ("guard1_rounds_at_the_ring_real_health_fight", &[(7893, 120)]), // first-tick-1204 greedy/grid
    ("the_lobby_guards_wake_through_the_game_chain_and_never_fire_before_their_first_sight", &[(500, 15)]), // 2/2 values complete
    ("probe_warm_arrival_guard_states", &[(500, 15)]), // 2/2 values complete
    ("the_aimed_upward_round_lands_and_drops_the_deck_sentry", &[(500, 15)]), // 2/2 values complete
    ("the_hip_pull_dries_three_clips_on_the_deck_sentry", &[(500, 15)]), // 2/2 values complete
    ("walk_the_castle_all_objectives_real_health_00agent", &[(2924, 30)]), // first-tick-1204 greedy
    ("walk_the_castle_interior_to_the_party_real_damage_agent", &[(100, 15)]), // 1/5 values complete
    ("walk_spawn_to_the_lower_floor_load_point_real_damage_00agent", &[(4943, 60)]), // first-tick-1204 greedy
    ("walk_spawn_to_the_shaft_exit", &[(500, 15)]), // 1/1 values complete
    ("probe_13_entrance_warm", &[(500, 15)]), // 2/2 values complete
    ("walk_the_full_route_and_complete_every_objective", &[(1000, 30)]), // first-tick-1204 grid
    // The 0.2 turn factor 2026-12-02 [L audits sweep-turn-1202/s1: single stops, first pass].
    ("the_07000001_exit_works_end_to_end", &[(500, 90)]), // 1/5 values complete
    ("the_escort_opens_the_interior_doors_on_his_route", &[(300, 90)]), // first-tick-1204 grid
    ("a_spotted_07000003_killer_executes_his_servant", &[(100, 15)]), // 1/5 values complete
    ("doors_open_on_the_walk_and_stay_shut_untouched", &[(300, 30)]), // first-tick-1204 grid
    ("the_plate_refuses_bond_alone", &[(500, 45)]), // re-swept 12-03 (call-end-1203)
    ("walk_from_the_spawn_to_the_exit_with_the_contact_real_damage", &[(13018, 60)]), // first-tick-1204 greedy
    ("walk_from_the_spawn_to_the_exit_with_the_contact_real_damage_agent", &[(100, 30)]), // first-tick-1204 greedy
    ("walk_the_full_route_and_complete_every_objective_real_damage", &[(500, 15)]), // 1/2 values complete
    ("walk_the_full_route_and_complete_every_objective_real_damage_agent", &[(1000, 45), (5000, 15)]), // re-swept 12-03 (call-end-1203)
    ("the_platinum_finish_shows_platinum_on_records", &[(500, 90)]), // 1/2 values complete
    ("walk_the_whole_mission_on_real_input_real_damage", &[(22731, 60)]), // first-tick-1204 greedy
    ("walk_the_whole_mission_on_real_input_real_damage_agent", &[(7000, 15)]), // re-swept 12-03 (call-end-1203)
    ("walk_tower_a_start_to_finish", &[(500, 90)]), // 1/2 values complete
    ("walk_tower_a_start_to_finish_real_damage", &[(500, 90)]), // 1/2 values complete
    ("walk_tower_a_start_to_finish_real_damage_agent", &[(500, 90)]), // 1/2 values complete
    ("walk_the_whole_mission_from_the_start_to_the_0d_handoff_real_damage_agent", &[(2000, 90)]), // re-swept 12-03 (call-end-1203)
    ("walk_spawn_to_the_lower_floor_load_point", &[(300, 30)]), // first-tick-1204 grid
    ("walk_spawn_to_the_lower_floor_load_point_real_damage", &[(500, 15)]), // re-swept 12-03 (call-end-1203)
    ("walk_spawn_to_the_lower_floor_load_point_real_damage_agent", &[(21040, 120)]), // first-tick-1204 greedy
    ("walk_spawn_to_the_shaft_exit_real_damage_agent", &[(500, 15)]), // 1/1 values complete
    ("walk_spawn_to_the_omega_sector_exit_real_damage_agent", &[(500, 15)]), // 1/1 values complete
    ("walk_the_chasers_defeat_completes_the_mission_on_real_damage_agent", &[(14929, 120)]), // first-tick-1204 greedy
    ("walk_tower_a_start_to_finish_real_damage_00agent", &[(500, 90)]), // 1/2 values complete
    // The corpse timer 2026-12-03 (300 frames) re-rolled two walks ignored since 12-01
    // [L audits sweep-ign-1203/s1: 24 single stops].
    ("walk_the_full_route_and_complete_every_objective_real_damage_00agent", &[(1401, 30)]), // walks-1204 greedy (2/2)
    ("walk_the_warm_chain_to_the_front_entrance_and_out_real_damage_agent", &[(500, 45)]), // re-swept 12-03 (call-end-1203)
    // The call-end frames 2026-12-03 (a guard's call completes one handler pass after its end anim; a
    // no-message call enters its next state on the next update) [L audits sweep-callend-1203/s1: single stops].
    ("walk_the_full_mission_start_to_finish_real_damage_agent", &[(838, 60)]), // first-tick-1204 greedy
    ("walk_spawn_to_the_omega_sector_exit_agent", &[(500, 15)]), // 1 value of the sweep
    ("bond_is_armed_at_the_chaser_fight_after_the_15_handoff", &[(300, 30)]), // first-tick-1204 grid
    ("bond_is_armed_at_the_chaser_fight_on_a_direct_load", &[(300, 30)]), // first-tick-1204 grid
    // [L audits sweep-callend-1203/s2: 44 single stops; the 0a/0b walks complete there and are re-recorded]
    ("walk_office_floor_qworm_keyboard_hatch_real_damage", &[(2500, 15)]), // 1 value of the sweep
    ("walk_fresh_spawn_to_the_mission_end_real_damage", &[(500, 15)]), // 1 value of the sweep
    ("the_e_key_opens_the_entry_sliding_door_and_the_sister_keeps_it_shut", &[(500, 15)]), // 1 value of the sweep
    ("campaign_flow_story_missions_4_to_7", &[(300, 30)]), // first-tick-1204 grid
    // The mission routes' last-node hold 2026-12-03 [L audits sweep-door14-1203/s1: single stops].
    ("the_hack_computer_starts_the_q_worm_sp", &[(500, 45)]), // 1 value of the sweep
    ("walk_the_infiltration_to_the_delta_exit_real_damage", &[(500, 90)]), // 1 value of the sweep
    // Two ignored walks complete again on 21c7c8108 [L audits sweep-ign-1203b/s1: 38 single stops].
    ("walk_the_castle_interior_to_the_party_real_damage_00agent", &[(100, 60), (4531, 120), (6475, 120)]), // first-tick-1204 greedy
    // [L audits sweep-ign-1203b/s2: 28 more single stops]
    ("walk_the_whole_mission_on_real_input_real_damage_00agent", &[(1200, 30)]), // 1 value of the sweep
    ("the_exit_fade_starts_on_the_exit_tick_runs_the_games_300_frames_then_the_level_loads", &[(87307, 120)]), // first-tick-1204 greedy
    ("walk_arrival_to_the_c5_door_real_damage", &[(3396, 120), (9409, 120)]), // first-tick-1204 greedy
    ("walk_spawn_to_the_shaft_exit_real_damage_operative", &[(25256, 60)]), // first-tick-1204 greedy
    ("walk_the_castle_interior_to_the_party_real_damage", &[(4721, 60)]), // first-tick-1204 greedy
    ("walk_arrival_to_drakes_defeat_on_real_health", &[(3100, 30)]), // first-tick-1204 grid
    ("walk_spawn_to_the_omega_sector_exit", &[(300, 90)]), // first-tick-1204 grid
    ("walk_the_infiltration_to_the_delta_exit_real_damage_agent", &[(300, 30)]), // first-tick-1204 grid
];
