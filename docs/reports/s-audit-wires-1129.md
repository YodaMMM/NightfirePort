# Audit: Bond's special movement bodies (s/audit-wires-1129)

Scope: `Player_Wire` 0x197658 (hand-over-hand), `Player_CollWire` 0x197130 (walk-in and jump grab),
the jump grab arm of `Player_HandleJump` 0x1916b0, `Player_Zipline` 0x197f50, `Player_CollCreepWall`
0x196758 and `Player_Creep` 0x1969d0 (the wall shimmy enter, move and exit), `Player_CollLadder`
0x196118 and `Player_Climb` 0x196310 (ladder grab, top and bottom exits), the writers of BLData+0x160,
and the drown hit of `Player_MonitorAir` 0x191a70. Skipped by assignment: `Player_SSGrapple`,
`Intersect_CylGeom`.

Shared random stream: not moved by either fix in normal play. The drown change only moves the tick
on which `pain_generic` draws, and only while Bond is out of air.

## Fixed

1. **The wall shimmy reads the strafe axis.** `Player_Creep` reads `Input_Actionf(slot, 1, 1)`
   [M 0x1969d0:126-133]; action 1 is the side axis (`Player_Move` 0x191dd0:65-66 reads action 2 as
   forward and action 1 as strafe; `Input::strafe` is action 1, input.rs). The port read
   `input.forward`, so on 05, 0d and 41 the shimmy moved on forward/back and ignored left/right.
   Now a strafe past 0.5 moves toward the matching end and exits there; forward does nothing.
   Test: `player::tests::the_wall_shimmy_moves_on_strafe_not_forward` (fails on the old code). The
   05 walks and the vent tests now drive the shimmy with strafe.
2. **The drown hit follows the game's frame counter.** The hit is `air < 1.0 &&
   GameState+0x34 % (FRAME_RATE*0.5) == 0` after the clamp, outside the drain/refill branches
   [M 0x191a70:133-143]. The port counted 30 of Bond's own low-air ticks, so the first hit always
   came 30 ticks after the air ran out (the game: 0 to 29), and a surfaced Bond whose air still read
   under 1.0 was never hit. `LadderCtx` now carries `frame` (the Sim's `Drones::frame`).
   Test: `player::tests::the_drown_hit_lands_on_the_frame_counter_phase` (fails on the old code).
   Unproven: the port counter's phase against the game's at level start (GameState+0x34 is session
   state), so the exact tick of the first hit on a given run is not pinned, only the rule.

## Divergence table

| Function | Address | Port | Difference | Visible? | Fixed? |
|---|---|---|---|---|---|
| Player_Creep | 0x1969d0:126 | player.rs `creep_tick` | read forward instead of strafe (action 1) | yes, the shimmy keys | yes |
| Player_MonitorAir | 0x191a70:133-143 | player.rs `monitor_air` | own 30-tick counter instead of `GameState+0x34 % 30`; no hit on low-air refill ticks | yes, first drown hit up to 29 ticks late | yes |
| BLData+0x160 | writers Bullet_init 0x12c5a0:260 (set 1 when the fired weapon's +0x6c has 0x4000 and the owner is the player), Bullet_Delete 0x12e660:38 (cleared when +0x70 & 0x40), MP_ReSpawn 0x185368:74 (cleared) | none | while set, `Player_Move` 0x191dd0:78-83 zeroes all three move axes, `Player_WeaponFiring` 0x1a5460:520 refuses the 0x50/0x51 fire, `Player_GrappleSetRope` 0x192728:39 reads it. The port's Q-Claw latches at once (`claw_latch`, no bolt flight), so Bond can move during the flight the game freezes | likely (Bond walks while the claw flies) | no, Q-Claw owner's code; which records carry +0x6c bit 0x4000 is not yet dumped |
| Player_Enable | 0x195498:88-115 | scene.rs `PlayerEnable` drain | with param 3 set (Script_Free passes SCRIPTINFO+0xAB6 [M 0x1da880:44-46]) the game runs a radius-2 sphere query and grabs a wire (class ',') or a creep wall ('+') it overlaps. The port drops `mode` and never grabs | unproven: no NIS with +0xAB6 != 0 near a wire or wall has been found yet | no |
| Player_Climb | 0x196310:45-48 | player.rs `climb_tick` | the action dismount reads `Input_Action(7, 1)` (held); the port reads the jump press edge. A jump held into the grab drops the game's Bond at once (60-tick lockout) and keeps the port's on the ladder | minor | no (Input has no held jump bit) |
| Player_Creep | 0x1969d0:158-163 | player.rs `creep_tick` | a reversal while the move anim plays first stops (mode 1 with input 2, or 2 with 1, becomes 0); the port reverses at once | minor feel | no (motion feel) |
| Player_Creep | 0x1969d0:172-219 | player.rs `creep_tick` | speed is the anim root motion (scripts 0x600046d/71/6f/75, rate x1.5); the port uses a constant 0.02/tick | feel | no (motion feel, documented) |
| Player_Creep | 0x1969d0:118-121 | player.rs `creep_tick` | the end test: B wins when both ends are within 1.0 | no (every shipped wall is over 9 long) | no |
| Player_CollCreepWall | 0x196758:94-112 | player.rs `start_creep` | floor ray starts at closest.y + 5.0, the port's at + 4.5 | no case found | no |
| Player_CollWire | 0x197260-0x19728c | player.rs `grab_wire` | the zipline refusal measures the closest point to the lower end; the port measures Bond's feet | no (every zipline icon sits at the high end, census below) | no |
| Player_CollWire | 0x1974b8-0x197538 | player.rs `grab_wire` | the reach correction reads sequence 0x4000536 frames 0 and 0x170 (the sequence has 101 frames; how AnimFrameCopy treats 368 is untraced); for a zipline the game's vector is uninitialised stack, the port applies the hand-over-hand delta | no, erased by the grab anim | no |
| Player_CollWire | 0x197540-0x197570 | none | the third-person camera's start yaw/pitch (viewer +0x1e4/+0x1e8/+0x1f0) | camera | no (camera, not audited) |
| Player_HandleJump | 0x1916b0:118-147 | player.rs `physics_tick` jump arm | the game ranks wires by obj+0x30 (origin); the port by the sphere centre | no (same pick at every ctx-3 icon on 02/05/08/0c/0d/41) | no |
| Player_HandleJump | 0x1916b0:118-150 | player.rs `physics_tick` jump arm | the game's wire grab runs before the headroom line of sight; the port needs headroom first | no case found | no |
| Player_Wire | 0x197ecc-0x197f48 | player.rs `wire_tick` | a finished move with no input writes mode 10 for one tick (the `bVar10 = 10` in the condition) before the idle; the port goes straight to 6 | no (one tick) | no |
| Player_Wire | 0x1978a0 | player.rs `wire_tick` | the drop zeroes viewer+0x1f0 | camera | no |
| Player_Zipline | 0x197f50 | player.rs `zipline_tick` | matches | n/a | n/a |
| Player_CollLadder | 0x196118 | player.rs `ladder_grab` | matches | n/a | n/a |

Census [D, `Level::parse` over `dev::LEVELS`]: wires on 02 (1), 05 (1), 08 (1 zipline), 0c (3 + 1
zipline), 0d (1 + 2 ziplines), 41 (1, one type 1, 3 ziplines); creep walls on 05 (2), 0d (1), 41 (2).

## Tests run

- `nf-game --lib player::tests`: 24 passed (both new tests fail on the old code, checked).
- `nf-view`: fix_swim_vent_live, fix_wallhug_camera_live, wire_live, camera_surf_eye_live,
  fix_swim_live all pass; interact_07000005_live 11/11, walkreal_07000005_live 17/17 (both 05
  shimmies now driven by strafe), walkreal_0700000d_live 2/2 (2 ignored as before).
