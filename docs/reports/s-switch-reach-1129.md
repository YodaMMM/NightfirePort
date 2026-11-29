# Switch reach (s/switch-reach-1129)

## What changed

`UseObjects::player_activate` (crates/nf-game/src/useobj.rs) had two ways to toggle a switch:
the game's route through the switch's embedded ScriptPlayer entity, and a port-only walk that
toggled any switch whose placement origin sat within 1.0 of the use point, from any side.

The game has only the first. `Player_Activate` 0x1a5170 sends a hit script entity (class 0 with
`obj+0xE4` set) to `SP_Activate` 0x1dc338 [M 0x1a5170:121-122]. Its class-0x39 link arm refuses
when `Mat_GetDir(entity+0x90) · (activator+0xC0 − entity+0xC0) < 0`, then calls `Switch_Activate`
0x1b02a8 [M 0x1dc338:44-61]. The class walk has no 0x39 case [M 0x1a5170:126-175], and
`Switch_Create` 0x1adcc0 leaves the switch with no glist (`obj+0xD8 = 0`), so the switch object
itself is never hit. The port-only walk is removed.

No random stream change.

## Every switch, and how it is reached

`Level::parse` over `nf_view::dev::LEVELS`, main-map placements of type 0x29 [D]: 25 on the story
levels (07000009: 12, 0700000a: 9, 0700000b: 1, 07000014: 2, 07000016: 1, none elsewhere) and
8 on the multiplayer map 07000046. The live sim list matches the disc one for one.

Eleven of them (0700000a #617-#620, #628-#631, and 07000046 #43-#45) sit on channel 0x61, which
`Switch_Activate` refuses to the player [M 0x1b02a8:20-21]. Every other switch toggled from a
stand in front of its entity's faces, with the facing test held and the old walk gone:

| Level | Switch | Channel | Placement | Front stand |
|---|---|---|---|---|
| 07000009 | #71 | 0x37 | (0, 0, 0), art placed by its show | (-20.91, -368.34, 26.43) |
| 07000009 | #76 | 0x7d | (7.76, -368.05, 68.52) | (6.27, -368.34, 68.54) |
| 07000009 | #77 | 0x7d | (-9.11, -368.05, 68.48) | (-7.62, -368.34, 68.46) |
| 07000009 | #78 | 0x7c | (18.74, -368.05, 43.17) | (17.26, -368.34, 43.19) |
| 07000009 | #79 | 0x7d | (-0.83, -368.05, 13.61) | (-0.81, -368.34, 15.10) |
| 07000009 | #251 | 0x7c | (21.72, -371.75, 19.84) | (21.74, -372.00, 21.32) |
| 07000009 | #252 | 0x7c | (25.05, -367.95, 32.92) | (23.59, -368.34, 33.38) |
| 07000009 | #253 | 0x7c | (25.05, -375.33, 37.80) | (23.57, -376.00, 37.82) |
| 07000009 | #262 | 0x7c | (11.75, -375.74, 28.61) | (10.27, -376.00, 28.63) |
| 07000009 | #263 | 0x7c | (-12.65, -375.74, 28.61) | (-11.17, -376.00, 28.59) |
| 07000009 | #264 | 0x7c | (0.55, -375.81, 48.74) | (0.52, -376.00, 47.26) |
| 07000009 | #276 | 0x7d | (-23.06, -368.05, 37.20) | (-23.08, -368.34, 35.71) |
| 0700000a | #643 | 0x3b | (0, 0, 0), art placed by its show | (0.89, 1.09, 7.23) |
| 0700000b | #249 | 0x09 | (1.34, 48.03, -2.64) | (1.74, 47.86, -1.22) |
| 07000014 | #279 | 0xde | (56.36, 1.64, 42.90) | (54.82, 1.08, 42.92) |
| 07000014 | #306 | 0x4f | (44.31, 1.64, 24.36) | (44.33, 1.08, 25.91) |
| 07000016 | #346 | 0x90 | (7.02, 1.16, -155.61) | (5.73, 0.89, -156.40) |
| 07000046 | #6, #7, #20, #55, #58 | 0x0a, 0x12, 0x1e, 0x26, 0x8c | multiplayer | all reached |

No switch is reached only by the removed walk, so nothing keeps it.

## What a player would notice

E no longer flips a switch from behind its panel or through a thin wall. The old walk did that
at 12 stands found on 07000009 (#76, #78, #264, #276), 0700000a (#643, the laser switch, from
next to the world origin) and 07000014 (#279, #306). E from the front works as before.

## Tests

- New `switch_reach_live`: `switch_list` (the disc count), `reach_<level>` for every story level
  plus 07000046, and `behind_panel_does_nothing` (14 stands behind a panel with the use point
  within 1.0 of the switch's origin; on the old tree 12 of them toggle and the test fails).
- nf-game unit tests rewritten onto the SP route (`switch_toggles_channel_and_skips_alarm` now
  also checks that E at a switch's origin with no entity does nothing, which fails on the old tree;
  the inhibit gate and one-shot tests run through the entity).

- Five tests stood behind or beside a panel and pressed E. They now press from the front: the
  07000016 button (interactables_07000016_live, kiko_button_real_walk_live's fresh-load sister,
  spurious_complete_16_live, all from the walkreal lane's stand (6.3, 1.2, -155.45)), the 07000009
  ch 0x7D pull (interact_07000009_live, now 1.5 on the -x side), and the 0700000b keycard lock
  (walk_0700000b_live, held on the front stand for six press edges).
- Green: nf-game lib (1115), switch_reach_live (24), every interactables_* binary,
  interact_07000009_live, use_key_census_live, use_pick_census_live, laser_scripts_live,
  ssys_wire_live, fix_finale_live, kiko_button_real_walk_live, spurious_complete_16_live,
  walk_0700000b_live, mp_world_sync_live, walkreal_07000009/0a/0b/14_live.
- walkreal_07000016_live: 18 pass. `walk_the_chasers_defeat_completes_the_mission_on_real_damage_00agent`
  fails: Bond dies in the chaser stage at tick 17520, before the button. It fails the same way, at
  the same tick, with master's useobj.rs, so it was already failing and this branch does not cause it.

## Unproven

- The front stands are a search over each entity's faces, not a walk from the level start. Whether
  each stand is on the route a player takes was not checked.
- Switches on maps other than the main map were not counted (the port creates switches from the
  main map only).
