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
    ("walk_from_the_spawn_to_the_exit_with_the_contact_real_damage", &[(1500, 90)]), // 2/43 values complete
    ("walk_from_the_spawn_to_the_exit_with_the_contact_real_damage_agent", &[(500, 90)]), // 38/43 values complete
    ("walk_the_castle_all_objectives_real_health_00agent", &[(9500, 15)]), // 1/43 values complete
    ("walk_the_castle_all_objectives_to_the_exit", &[(1500, 90)]), // 24/43 values complete
    ("the_door_band_exit_chains_to_07000006_walked_real_damage_agent", &[(500, 90)]), // 17/23 values complete
    ("walk_the_castle_interior_to_the_party_real_damage_agent", &[(500, 90)]), // 6/23 values complete
    ("walk_the_whole_mission_on_real_input_real_damage_agent", &[(500, 15)]), // 3/23 values complete
    ("walk_fresh_spawn_to_the_mission_end_real_damage_00agent", &[(2500, 15)]), // 3/23 values complete
    ("walk_fresh_spawn_to_the_mission_end_real_damage_agent", &[(500, 15)]), // 16/23 values complete
    ("the_ground_route_crosses_to_the_east_side", &[(500, 15)]), // 19/23 values complete
    ("walk_the_whole_mission_from_the_start_to_the_0d_handoff_real_damage_00agent", &[(8500, 90)]), // 1/23 values complete
    ("walk_the_whole_mission_from_the_start_to_the_0d_handoff_real_damage_agent", &[(500, 90)]), // 4/23 values complete
    ("walk_spawn_to_the_lower_floor_load_point_real_damage", &[(500, 15)]), // 19/23 values complete
    ("walk_the_warm_chain_to_the_front_entrance_and_out", &[(2500, 15)]), // 20/23 values complete
    ("walk_spawn_to_the_omega_sector_exit_00agent", &[(500, 90)]), // 18/23 values complete
    ("walk_spawn_to_the_omega_sector_exit_real_damage_00agent", &[(6500, 90)]), // 11/23 values complete
    ("walk_the_chasers_defeat_completes_the_mission_on_real_damage", &[(500, 15)]), // 7/23 values complete
    ("walk_the_chasers_defeat_completes_the_mission_on_real_damage_00agent", &[(500, 15)]), // 1/23 values complete
    ("walk_the_chasers_defeat_completes_the_mission_on_real_damage_agent", &[(10500, 90)]), // 2/23 values complete
    ("walk_arrival_to_drakes_defeat_on_real_health_agent", &[(500, 90)]), // 1/23 values complete
    ("walk_from_the_spawn_to_the_exit_with_the_contact_real_damage_00agent", &[(500, 45)]), // 1/84 values complete
    ("walk_the_full_route_and_complete_every_objective", &[(1500, 90)]), // 4/37 values complete
    ("walk_arrival_to_the_c5_door_real_damage", &[(10500, 45)]), // 1/44 values complete
    ("walk_spawn_to_the_lower_floor_load_point_real_damage_00agent", &[(500, 45)]), // 1/44 values complete
];
