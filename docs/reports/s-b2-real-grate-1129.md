# s/b2-real-grate-1129: three stream-b2 reds, all test-side

Base: s/stream-b2-1129 (f7926399d). Test-only changes; no game code touched, no stream change.

## fix_ss_grate_live (3 tests) - red on master too
Cause: master 4859bc135 (the use key is ignored while a script holds Bond). 07000002 opens on
a scene, and the tests pressed E during it. The game does the same: `Player_Disable(player, 0)`
writes BLData+0x94A = 0 [M 0x195f70:16] and `Player_Update` returns before any input arm while
it is not 1 [M 0x193600:80-87]. Fix: skip the opening scene (the game's skip action) before the
presses, as the other use-key tests do. Red before (4 tests: 3 failed), green after (4/4).

## fix_ally_death_live::tasing_the_01_ally_fails_the_mission_without_a_label
Cause: stream-c (kerb-chop rounding) moves the room's fight. The guards #158/#168/#169 shoot
Bond while he tases the ally; on the stream-c tree he dies at tick 217 of the tase loop (on the
tree before it he lived on 16 health), goes to hands and fires nothing more, so the fall never
comes. Fix: hold Bond's health through the tase loop. Red before, 7/7 after.

## fix_npc_doors_live::the_escort_opens_the_interior_doors_on_his_route
Cause: stream-c moves the follow. Opening door #2 lets guards #270/#271 in from 20.4/22.3 off
the waiting lead, just past the harness's 20 band; the harness stepped Bond out of the lead's
way instead of fighting, guard #270's round killed the lead, and the mission restarted
(level_exit set, the follow loop stopped at (6.5, 6.3, 13.2)). Fix: a 25 band for the stall
scan, and the pre-fight top-up only below 8 rounds (with 11 left the top-up walk wedged at
door #2 for 6 x 3000 ticks). Green after: the escort passes the doors at (-20.0, 6.3, 14.6).

## Unproven
Whether the game's guards #270/#271 reach the lead at that point in a real playthrough.
