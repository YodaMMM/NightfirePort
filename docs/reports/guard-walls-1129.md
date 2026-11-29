# s/guard-walls-1129

STREAM: yes. This changes guard positions on every level (and with them the shared random stream).
Base: origin/s/stream-b2-1129.

## The game [M]
- `NDrone2_Collision` 0x140e90 builds the drone HITTEST (Drone+0x3D0) each tick: shape +0x464 = 0x800 when
  `NDrone2_DoCollision` 0x149ec8 holds (else 0, no pick), filter mask +0x468 = 0, cel +0x450 = obj+0x20,
  radius 0.4 (0.55 voice set 0xC), top pos+up·r, bottom pos+up·(r−hip); a down guard is one 0.3 ball.
- `NDrone2_DoCollision`: 0 for `+0x4F8 & 0x200` (off 0700004a) or `& 0x20` clear; else 1, except
  `+0x570 & 2` with no force arm (voice 0x13, +0x538 script, `DroneFunc_NearPlayerCollision` < 2.0, drawn
  counter obj+0xFC). Near the player forces collision ON (docs/systems/drone-collision.md read it backwards;
  fixed). The port already models this gate (`no_physics_now`, `bounded`).
- `Collide_Update` 0x1ea398 picks it: `Collide_Pick` 0x1eb320 returns at once with no cel, else takes each
  straddled cel's own collision (mask & 0x40 clear) and its linked objects (mask & 0x10 clear). That is the
  same pick as the player's walk capsule (Player_Collision 0x194df0 also writes mask 0, shape 0x800).
- `Intersect_CylGeom` 0x109da0 pushes the capsule out; `Drone_CollisionHandler` 0x140968:204-208 adds the
  DeltaP (+0x3E0, all three axes) to obj+0x30.

## The port
- Before: the guard body push read the panes only (`pane_push`); on the AI network the move had no world
  gate, so level walls never held a guard.
- Now: `CollisionWorld::drone_body_push` (the player's scoped capsule pick with the hurt-plane log off)
  runs in `Drone::collision_handler`, applied on all three axes. `pane_push` stays the pane-contact source.

## Tests
- New `walkreal_07000001_live::a_guard_in_the_west_stairwell_wall_is_pushed_back_to_its_face`: guard #12
  placed 0.22 into the wall at x -32.18 is pushed to x -32.577. Old code: x -32.358 (still in the wall). Fails
  old, passes new.
- New `nf-game drone::tests::the_body_capsule_is_pushed_out_of_a_level_wall` (flat world).
- `guards_crowded_at_the_west_stairwell_keep_the_floor` was already green on this base (the `choice_clear`
  cel test); it stays green.

## walkreal sweep (all 28 binaries, not re-tuned)
Each red was re-run with the push switched off to split new reds from base reds.

Red from this change (green with the push off), 15:
- 03 walk_the_alpine_route_to_the_exit, walk_the_full_route_and_complete_every_objective
- 05 the_door_band_exit_chains_to_07000006_walked_real_damage_00agent
- 08 walk_the_whole_mission_on_real_input_real_damage_agent
- 0a bond_stands_at_the_mouth_bridge_edge, west_doorway_repro, walk_office_floor_qworm_keyboard_hatch
  (+ _real_damage, _real_damage_00agent, _real_damage_agent)
- 0b walk_fresh_spawn_to_the_mission_end_real_damage, _real_damage_00agent
- 0c eastroute the_ground_route_crosses_to_the_east_side; 0c walk_the_whole_mission_..._0d_handoff_real_damage_agent
- 16 walk_the_chasers_defeat_completes_the_mission_on_real_damage

Red on the base too (red with the push off), 20:
01 exit_fade, walk_..._real_damage, walk_..._real_damage_agent; 02 all_objectives_real_health_agent;
03 full_route real_damage, real_damage_agent; 04 full_mission real_damage_00agent; 06 interior real_damage_00agent,
real_damage_agent; 08 whole_mission real_damage; 0d arrival_to_the_c5_door_real_damage; 13 warm_chain real_damage;
14 infiltration real_damage; 15 omega_exit_agent, omega_exit real_damage_00agent; 16 chasers real_damage_00agent,
real_damage_agent; 1b drakes_defeat real_health, _00agent, _agent.

Green: 07, 09, 0c barrelrow, 0c ventexit, 11, 11 route, 12, 41, 41 wall, 4a, 4a satchel.

## Unproven
- Whether the 15 new reds are only stream shifts or also guards now stalled by walls/stair risers the game
  climbs (the port has no animated hip, so the y part of the push meets the port's feet snap). Not traced.
- Guard-vs-guard and guard-vs-player capsule contacts (`Collide_PickObj`) are not part of this change.
