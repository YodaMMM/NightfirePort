# s/b2-real-satchel-1129

Base: s/stream-b2-1129 (f7926399d at branch time).

## Fixed (test expectations, game-true port behaviour)

- `fix_satchel_stick_play_live::second_satchel_at_the_same_wall_sticks`: after a placement the next
  satchel comes up through the draw (view state 0xc's end, then the draw at 1.25
  [M Player_SetWeaponAnimObj 0x1a2e38 case 0xc :521-551]), and a press under the draw is spent on
  the view-state gate [M 0x1a5460:631-648]. The test pressed during that draw, so the second throw
  never happened. It now waits for the draw, and `throw_once` waits for a NEW satchel (it used to
  return at once because the first one was already out).
- `fix_party_mission_live::the_07000008_safe_chain_works_in_play` and
  `fix_safe08_live::the_safe_pickups_take_after_the_safe_opens`: after the bolt-134 burn the trigger
  lets go and the Lazer Watch plays its 0x400 release script (view state 8
  [M 0x1a2e38 case 9's 0x400 arm]); the bolt-135 press landed under it and was spent
  [M 0x1a5460:631-648]. Not a stance problem. Both tests now wait for the release to end.

## Not fixed: 07000001 guard #12 leaves the floor (port bug, open)

`walkreal_07000001_live::guards_crowded_at_the_west_stairwell_keep_the_floor` stays red.
- The step choice at (-32.69, 3.94, 12.86), state 0x5f, step (+1.50, -0.99): feet y 3.34 is under
  boundary wall #63's band (post y 5.92 - 2.4 = 3.52 [D AI network]), so `AINetwork_BoundsTest`
  passes in the game as well as in the port. `NDrone2_MoveTest` 0x155330 has no floor test [M].
- The step walks through a static wall at x -32.178 that faces the stairwell (normal -x, y 3.3 to
  5.5 [D collision]). Nothing is below the corridor floor (5.34) east of it, so he falls out.
- The port's network-walking guard ignores static geometry (`probe_move`'s free branch). The game's
  drone capsule is a mode-0x800 HITTEST; `Collide_Pick` 0x1eb320 picks the straddled cels' own
  collision for it, `Intersect_CylGeom` pushes it out, and `Drone_CollisionHandler` 0x140968 adds
  that DeltaP (+0x3e0) to obj+0x30 [M]. So the game most likely holds him at the wall's west face.
- Unproven: whether `NDrone2_DoCollision` is on for this guard at that moment (the near-player gate
  reads differently in docs/systems/drone-collision.md and in drone.rs), and whether a capsule push
  for every guard keeps the other walks green. It changes guard movement on every level and moves the
  random stream, so it was not made here.
- Side finding: the Can* probes pass near = 0 to `AINetwork_BoundsTest` (disasm 0x14f7cc-0x14f7d8:
  t1 = 0, t2 = 1, which MoveTest forwards as t1 = 0 [0x15545c]), while `choice_clear` passes
  near = true. The port is stricter than the game there. Not changed.

## Tests run (nf-agent4, -j 3)
- fix_satchel_stick_play_live: 9/9 pass (the second-satchel test failed before the change).
- fix_party_mission_live: 9 pass, 6 ignored (the safe chain failed before).
- fix_safe08_live: 5/5 pass (the safe pickups test failed before).
- walkreal_07000001_live guards_crowded...: still red (trace above).
