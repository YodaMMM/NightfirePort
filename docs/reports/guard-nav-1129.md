# guard-nav-1129: guard navigation audit (route planning, following, stuck, step gate)

Moves the shared random stream: yes. Chasing guards now keep their move anims where they used to
stop (the blocked code), some guards now go to DroneStuck / CombatNoRoute where they used to chase
(the A* start cel). Walk levers were not re-tuned.

Built on the step-bounds cel fix (s/guard-floor-1128, cherry-picked as the first commit): the
combat-move probes `NDrone2_CanStepRight` 0x14f808 and family end in `AINetwork_BoundsTest`
0x157d80 on cels.

## Fixed

1. Blocked follow code. `AINetwork_FollowRoute` 0x15b110 answers 0xc only when the route's byte +2
   is set, else 9 [M disasm 0x15b1a8-0x15b1cc]. Nothing in ACTION.ELF stores to that byte (no
   `sb`/`sh` at +2 of a route, none at drone +0x862/+0x972; the only `sh` at +0x860/+0x970 write the
   +0 flag half-word) [M disasm scan], and it reads 0 on every drone of the ten EE snapshots in
   work/ (07000001, 07000002, 07000005) [L]. The port returned 0xc. `NDrone2_MoveToObject` 0x151618
   and `NDrone2_MoveToGoalPosition` 0x1517d8 keep 0xc and map 9 to 0 (moving), so in the game a
   chaser, cover runner or goal runner whose creep is blocked keeps its move anim; the port's
   stopped and aimed or looked about. `follow::BLOCKED` is now 9; the mission/patrol consumers
   test the constant or both codes, unchanged.
   Test: nav::tests::a_blocked_follow_answers_9 (old: 12, new: 9).
2. A* start node in the drone's own cel. `AINetwork_DoAStarPath` 0x1571b0 searches start nodes
   with `AINetwork_NodeSearchCel` 0x156e18 on the route's start CelPos (route+0x20, cel = obj+0x20
   from `AINetwork_CalcRoute` 0x156ba8): only that cel's +0x24 node list; the retry over cel+0x28
   hands it the same search block (a0 = sp+0x60 both calls, no store between) [M disasm
   0x1572f0-0x1573b8]; none found answers 5 [M 0x1573ac-0x1573b8] -> DroneStuck 0x7f ->
   CombatNoRoute. The port took the nearest node of any cel. `Network::astar` takes `start_cel`;
   `Route::to_position_cel` passes the drone's `obj_cel` from the chase and goal-position builds
   (`None` keeps the old search for callers with no drone).
   Test: nav::tests::astar_starts_only_from_a_node_in_the_drones_own_cel (old: [0,1,2] for a
   cel-2 drone, new: [1,2]; 5 for a cel with no node).
   Seen on walkreal_07000014: a guard at (-20.7, 0.4, -14.6) in cel 30 whose four cel-30 nodes all
   fail the move test (the cel bounds test agrees) now answers 5 for ~140 ticks instead of starting
   from cel 31's node 357.
## Found, tried, reverted

- Sideways step gate. `DroneAnim_SetCombatMoveAnim` 0x13cfb0 lets a prop-0x42 guard take step
  0x5a/0x5b when `DroneMove_DistanceToNextRouteNode` 0x155e90 < 3 and |`DroneMove_NextRouteAngle`
  0x154568| < 2.618 (2.793 while already stepping) [M 0x13cfb0:84-95, 287-298]. 0x155e90 returns
  Drone+0x660, last written by `NDrone2_FollowRoute` 0x155be0 as Dist2D(feet, move target)
  [M disasm 0x155c84-0x155ca4]; 0x154568 is acos(Normalise(obj pos - move target) .
  Normalise(creep end - creep start)), 0 above 0.9998 [M disasm 0x154568-0x154610]. The port reads
  the next node's distance and the turn at that node. With the game's pair swapped in,
  walkreal_07000001 went red three ways: guard d#12 left the floor in the west stairwell at tick
  4289 (-31.53, 0.07, 14.88), the real-damage walk died to #15, and the plate AND-touch walk failed.
  The step's root motion has no ledge test in the port, so the swap waits on that. Reverted; the
  finding is noted at `Route::next_node_turn`.

## Divergence table

| Function | Address | Port | Difference | Visible | Fixed |
|---|---|---|---|---|---|
| AINetwork_FollowRoute | 0x15b110 | nav.rs follow::BLOCKED | blocked code 0xc vs the game's 9 | yes: chasers stop and aim | yes |
| AINetwork_DoAStarPath start search | 0x1571b0 / 0x156e18 | nav.rs Network::astar | start nodes from any cel vs the drone's own cel only (5 otherwise) | yes: chase vs hold | yes |
| DroneMove_DistanceToNextRouteNode / NextRouteAngle | 0x155e90 / 0x154568 | drone.rs set_combat_move_anim | next-node distance and node turn vs move-target distance and creep-leg angle | yes: step anim choice | no (tried: a 01 stairwell guard fell; reverted) |
| NDrone2_CanStep*/Strafe*/Roll* -> MoveTest | 0x14f640.. / 0x155330 | drone.rs choice_clear | flat walls vs cel BoundsTest | yes: stair falls | yes (guard-floor-1128) |
| AINetwork_CalcRoute direct test | 0x156ba8 | nav.rs Route::to_position | game: MoveTest on cels (A obj+0x20, B dest cel), near 1, no collision ray; port: every wall + a static collision ray at +1 | maybe: direct vs node route around furniture | no |
| AINetwork_CalcRoute route flag 0x80 | 0x156ba8 | to_position | game skips the direct test when route+0 & 0x80; port never does; writer not traced | unknown | no |
| AINetwork_OptimiseRoute | 0x156760 | to_position trim | MoveTestToNode on cels vs flat + ray | maybe | no |
| A* start-node move test | 0x155620 | astar | MoveTestToNode on cels vs flat + ray | maybe | no |
| AINetwork_NodeSearch | 0x15aa88 | nav.rs node_from (aipoint.rs, drone.rs:6227) | no cel restriction (same class as fix 2) | maybe | no |
| AINetwork_NodesForPosition | 0x1586a8 | target_nodes_in | MoveTestFromNode on cels vs flat + ray | maybe | no |
| NDrone2_ReFindMissionPath node pick | 0x153a30 | drone.rs:6670 | MoveTest on cels vs flat + ray | maybe | no |
| NDrone2_CanBackoff / CanMoveToRelativePos | 0x1501a0 / 0x154838 | drone.rs can_move | floor + two rays stand-in vs MoveTest on cels; backoff can still pick a step past a ledge the cel test refuses | yes (rare) | no |
| NDrone2_MoveToObject fresh-route tail | 0x151618 | move_to_object | game resets +0x8e0 and calls MoveTarget_IsRouteNode(0) after a new route; port does not | unknown | no |
| NDrone2_MoveToObject arrival | 0x151618 | move_to_object | compares route+0x8c (not traced for the combat route) vs the port's fixed 2.0 | unknown | no |
| LinkCreep_Decrement start leg | 0x15a148 | Route::follow | game steps back while route+0x80 >= 0 (the start leg is -1); port blocks at index 0; index conventions differ, not settled | unknown | no |
| NDrone2_DSTATE_DroneStuck | 0x165ef0 | drone.rs DRONE_STUCK | matches (DAT_00299024 only 0) | - | - |
| NDrone2_FollowRoute direct code 2 | 0x155be0 | move_to_object | matches (empty route + 0 -> 2) | - | - |
| AINetwork_SetupRouteToObject / VerifyRouteTarget | 0x158948 / 0x15ae68 | move_to_object stamp | matches (rebuild on target stamp) | - | - |

## Tests run (all on this branch)

nf-game lib nav:: 16 passed. Failing-on-old proven for both fixes by reverting each line.
Walk binaries: walkreal_07000001 8 ok / 1 ignored, walkreal_07000005 17 ok, walkreal_07000014
9 ok / 1 ignored, walkreal_07000007 6 ok, walkreal_07000009 9 ok; walkreal_07000002 RED:
walk_the_castle_all_objectives_real_health_00agent ("crossing the doorway sensor raises ch 0x81"),
the stream moved; not re-tuned, and not checked on the base commit.
Live binaries: npc_doors_live 6 / 1 ignored, fix_guard_misc_live 6, stuck_guard_combat_05_live 2,
drone_fell_out_map_07000001_live 2, guard_side_gates_live 4, nav_kick_live 5 / 1 ignored,
cover_selection_live 2; nf-extract builds.

## Unproven

- Fix 2 relies on the port's `find_cel` matching `build_FindCel` for both node cels and drone
  cels; a live check on 07000014 should confirm the guard near (-20.7, 0.4, -14.6) holds in
  CombatNoRoute rather than chasing.
- Fix 1: route+2 could only be nonzero through a store the scan cannot see (a block copy); the
  snapshots show 0 on all 146 drone records.
