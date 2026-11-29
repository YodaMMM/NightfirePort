# s/kerb-chop-1128: the cylinder push, the fall and the spine in the game's rounding

Trajectory-shifting change: every walk's floating-point path moves (the fall and the walk
integration now round like the game). The shared random stream itself is not touched, but
walk timing moves, so walkreal binaries outside 05/15/16 were not run and may need levers.

## The arithmetic
The traces come from PCSX2, whose EE runs the VU0 macro ops and the FPU add/sub/mul toward
zero, the FPU add/sub after clearing the smaller operand's bits past one guard position, and
`div.s` and `sqrt.s` to nearest (PCSX2 switches the MXCSR to nearest for both). Read per op in
`Intersect_CylGeom` 0x109da0 and `ASH_vecutil_Dist2Tri` 0x109770 (asm: sqrt.s 0x10a590,
0x10a6c0, 0x109ac4; div.s 0x10a22c, 0x10a5a4; sub.s 0x10a5d8; the centroid add.s/mul.s
0x10a3f8-0x10a470; everything else VU). world.rs `pf` holds that model. The earlier branch
chopped `sqrt.s` and used guard-bit adds; both are corrected here.

`Player_Collision` 0x194df0 integrates `vel += WldGravity * REC_FRAME_RATE` and
`pos += vel * REC_FRAME_RATE` with VU `vmulbc` + `vadd` (:107-114, :189-197), and builds the
spine A/B with VU adds. The port used round-to-nearest `/ 60.0`. The game's fall velocities
read -0.16333334, -0.32666668, -0.49, -0.6533333, -0.8166666, -0.9799999 [L 16 kerb settle,
raw bits], which only the chopped VU ops give. player.rs now does those ops in the game's
rounding. `pos += push` stays one chopped `vadd` (0x1949a8:136-140).

With these, the 16 kerb landing reproduces the game's root bits tick for tick (new test
ring16_kerb_live::the_kerb_foot_landing_matches_the_games_bits: the fall, the 0.00659 landing
push, the one 5-ulp follow-up push, then the hold). On master the fall is already 1 ulp off by
tick 6 (1088197142 vs 1088197141). The identity-cel commit (parseentity_fixup_entity 0x1d00c0,
Collide_Intersect 0x1ebaa8) is kept as it was.

## The 05 gatehouse platform
The truck tests' walk target (99.0, 106.6) lies past the step platform's west edge: there is no
floor between y 15.8 and 30 at x < 99.4 there [D the cel tris]. The r 0.7 arrival left Bond
resting on the platform's edge contact alone. Under round-to-nearest that rest held. Under the
game's rounding the contact drops every third tick, a gravity tick follows, and Bond rolls off
the edge in about 700 ticks and falls to y 16.9. The plate is created at script tick 1884, so it
never fired. The four truck tests now walk to (100.0, 107.2), mid-platform and inside the plate
quad. Whether the game's Bond also rolls off that edge is not measured.

## Test fixes
- interactables_0700000d_live: the walk-over placement put the root at y 6.3, under the floor
  plane (6.4969). That spine crosses the plane, where the game's push is zero [M 0x109da0
  `fVar30 == 0.0`]. Placed at 7.6.
- interactables_07000015_live: the ladder test's sister required y 40.2..40.7 at the 15 walkway
  placement. The game's Bond there alternates y 39.4..40.34 [L]. The band is now 39.0..40.7.
- Levers (walkreal 05 x2, 15 x4, 16 x2), from sweeps on this tree.

## Tests run (this tree)
walkreal_07000005 17/0, walkreal_07000015 9/0, walkreal_07000016 18/0 (1 ignored, as on
master), ring16_kerb_live 2/0, collide_push_live 7/0, rest_height_live 3/0, fix_08_collision
4/0, fix_08_collision2 2/0, capsule_push_07_doorway 1/0, sleeper_push 1/0, walk_07000015 2/0,
interactables_07000015 19/0, interactables_0700000d 11/0, the four truck tests green, nf-game
lib world::/player:: 37/0.

## Unproven
- The 15 walkway placement (85.2, 40.5, -2.4): the port now stays on the walkway (x 84.97..85.45,
  z -2.77..-2.17, y max 40.43 at tick 0) where master slid to the north strip. The game's x is
  85.2..85.7 and its first frames differ: the game builds that spine along the body matrix up
  (tilted for the first frames), and the port uses world up. Not changed here.
- Whether the game rolls off the 05 platform edge like the port now does.

## Stream batch reds (2026-11-29)
Rebased on master 9f7b345f3. Each red was split by turning the three parts (identity cels, push
rounding, fall/spine rounding) on one at a time. The identity flag is read for every query kind,
point, ray and cylinder alike [M Collide_Intersect 0x1ebaa8:142-296]. The toward-zero ops already
live only in the cylinder push and in Bond's own integration. No part reaches a path the game
computes differently, so nothing was rescoped.
- 08 fusebox laser, 08 safe bolt 135 (fix_party_mission, fix_safe08): the stance teleports put the
  root 0.2 above the floor, so the spine crossed the floor plane. The game gives zero push there
  [M 0x109da0 `fVar30 == 0.0`; L 07000008 frame trace: DeltaP 0 at the bolt-135 placement]. Bond
  stayed sunk and the beam aimed low. The old push lifted him. The stands now start 1.1 above the
  floor.
- 05 ch 67 plate, 01 exit-fade doorway, 0c deck south, 14 tripbomb west drop, 11 top flight east:
  each one passes with a walk lever, so these are timing knife-edges, not blocked geometry.
- 0a south stand: the stand lay 0.2 from a 0.58-high seat block, inside the capsule. Walks reached
  it only by riding up the block. It is moved 0.4 north, inside the probe-clear band. The 0a and
  0b recordings and the keyboard trace are re-recorded (pos and vel move by ulps).
- The rest were fight deaths or route shifts, fixed with levers. Six walks die in fights under
  every lever tried (18 to 37 values, single and double stops), on both trees: 06 real_damage_00agent,
  0d c5 real_damage, 11 lower floor real_damage_00agent, 13 warm chain real_damage, 16 chasers
  real_damage_00agent, and 14 infiltration real_damage (master + this branch only).
