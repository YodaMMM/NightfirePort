# guard-floor-1128: a 07000001 guard side-steps off the west stairwell and leaves the level

Moves the shared random stream: guard combat-step choices change wherever a step's destination
lies in no cel (or a cel the move ray does not reach). One walk lever re-pinned (below).

## Reproduction on origin/master 13531b226

- The old walk variants first: the four 01 walks (d1 plain, d1/d2 real damage, the exit fade) on
  their own levers, then 11 pause levers x the three exit walks, with a per-tick guard check in
  the shared walker (a live team-1 guard below y -20, or removed by the cel relink). No guard
  fell on any of them. The y about -1e6 readout itself cannot recur on master: since 823ff190b a
  guard that leaves every cel is removed (`control_handle_cel_change` 0x133288 ->
  `Drone_FellOutMap` 0x13a878 [M], already pinned by drone_fell_out_map_07000001_live).
- Real input, new test `guards_crowded_at_the_west_stairwell_keep_the_floor`: walk from the
  spawn to the west corridor, cross the ch-0xF slab, then walk Bond into the nearest live guard
  for 60 s. On master guard #4 (skin 0x500003a) retreats into the west stairwell, takes a
  STEP_AIM_RIGHT (0x74) heading west at (-33.0, 5.9, 9.9), walks through the stairwell's west
  wall (x -33.99, a one-sided wall facing east [D collision rays]) past the stair edge (floor
  ends at x -34.0) and falls; he is removed at tick 6306 at (-33.70, 0.08, 10.24). The test
  FAILED on master with exactly that.

## The game's rule [M]

- The stairwell (x -34..-31.8, z 8.76..17) carries no AI boundary wall at stair height: door
  wall #77 (0x800) and the 0x400-passable #63 are mask-skipped, and #102 sits at the upper floor's
  y 9.65 (band [9.25, 12.9]) [D the port's wall list]. So the bounds push cannot hold him.
- What stops the game's guard is the step CHOICE: `NDrone2_CanStepRight` 0x14f808 (and every
  Can* probe) builds the destination feet + 1.8 local x, looks up its cel with `build_FindCel`
  (then `NDrone2_FindCel`, the same lookup) [M 0x14f808:82-87], and calls `NDrone2_MoveTest`
  0x155330 with the drone's own obj+0x20 cel for A and that cel for B. MoveTest's
  `AINetwork_BoundsTest` 0x157d80 returns 0 unless B's cel is on the straddle list from A's cel
  [M :112-126, :218]. x -34.8 is in no cel, so the game refuses the step.
- The port's `choice_clear` ran the flat every-wall `bounds_test` with no cels, so the step was
  taken.

## Fix

`Drone::choice_clear` (crates/nf-game/src/drone.rs) uses the existing cel-aware
`Network::bounds_test_cels` with the drone's `obj_cel` and `find_cel(destination)` when the world
has cels (the flat test stays for the cel-less harness). Every Can* stand-in and the strafe
UPDATE's blocked exit go through it.

## Tests

- New: walkreal_07000001_live::guards_crowded_at_the_west_stairwell_keep_the_floor. Master:
  FAILED (guard #4 removed at t6306). Fix: ok. With the fix the first 0x74 step ends at x -32.97
  and the next west step is refused.
- walkreal_07000001_live::the_plate_refuses_bond_alone went red on the fix (guard #3 shot the
  contact, mission restart). Lever re-pinned 100/30 -> 1000/60 [L the 10-value sweep: all but
  100/30 and 250/30 pass].
- Targeted binaries on the fix (whole binary each):
  walkreal_07000001_live 8 passed / 1 ignored (pre-existing), drone_fell_out_map_07000001_live 2,
  npc_doors_live 6 / 1 ignored, fix_guard_misc_live 6, stuck_guard_combat_05_live 2,
  walkreal_07000002_live 5, walkreal_07000003_live 7 / 3 ignored, walkreal_07000005_live 17,
  walkreal_07000007_live 6, walkreal_07000009_live 9, walkreal_0700000b_live 8. All green.
- Not run: the other walkreal binaries (04, 06, 08, 0a, 0c family, 0d, 11-16, 1b, 41, 4a) and the
  full suite.

## Unproven

- Live check not run (no PCSX2 on this machine today): crowd guard #4 into the west stairwell
  and confirm the game never takes a step west past x -34 there.
- The shared walker's guard check (observation only, `Walker::guard_fell`, printed under
  NF_GUARD_FALL_TRACE) is on every walk but asserted only in the new test.
