# s/audit-nis-1129: cut-scene (NIS) player logic audit

Scope: script-player start/end, skip, subtitles, hand-back to gameplay, letterbox timing, pause
during cut-scenes. Draw code not touched. The random stream is not moved by this branch.

Functions read in full (decompile vs port): `SP_Update` 0x1dbda8, `SP_Hit` 0x1dc470,
`SP_LoadScript` 0x1dbc08, `SP_Activate` 0x1dc338, `SP_UnPause` 0x1dca58, `Script_Play` 0x1db588,
`Script_Update` 0x1da998, `Script_FFwd` 0x1dac78, `Script_CameraStart` 0x1d9140,
`Script_CameraEnd` 0x1db348, `Script_KillStream` 0x1d9860, `Script_Free` 0x1da880,
`Script_EventHandler` 0x1d94c0, `Player_Enable` 0x195498, `Player_Disable` 0x195f70,
`Sound_DoSubtitle` 0x1dde58, `Text_FlushAllSubtitles` 0x1b15c8, `Text_UpdateMsg` 0x1b11d8,
`Text_Update` 0x1b1510, `Collide_SphereIntersect` 0x1ec940 / `Collide_PickObj` 0x1eae80 (sphere
arm), and every `ScriptCam` reader. Port: `crates/nf-game/src/nis.rs`, `subtitle.rs`,
`crates/nf-view/src/scene.rs` (hand-back drain), `crates/nf-game/src/drone.rs` (camera/fade drain),
`crates/nf-view/src/lib.rs` (skip key, pause gate, HUD hide).

Disc census (every kind-7 script in every 07*.bin archive [D]): every camera-flag script opens its
camera at t0; no script fires event 0x10 (no-cameras) or 0x13 (ScriptCam latch); no non-camera
script carries a camera op. Event 6 hand-back modes: 0 almost everywhere; 2 on 0x06000994 (05) and
0x0600085c (1b); 1 on 0x060006cf (4a) and 0x06000633 (16); 0xff on 0x06000080 (03). Only 05 has a
creepwall or wire for a non-zero mode to reach.

## Divergence table

| Function | Address | Port location | Difference | Visible? | Fixed? |
|---|---|---|---|---|---|
| `Player_Enable` attach pass | 0x195498:89-110 | scene.rs `PlayerEnable` drain | A non-zero enable mode (event 6 param 0) runs a 2.0 sphere pick at the hand-back point and attaches Bond to the first wire (`Player_CollWire`) or creepwall (`Player_CollCreepWall`) hit. The port dropped the mode. On 05 the ledge cut-scene 0x06000994 hands back with mode 2 at (25.51, 32.35, 65.20), 0.275 off the "Wall Hug Short" creepwall's axis: the game resumes the wall crawl, the port left Bond standing on the ledge. | yes | yes |
| `Player_Enable` position | 0x195498:57-68 | `Bond::stand_at` | Game copies the matrix translation into obj+0x30 directly; the port floor-snaps (floor + 1.1). Matches when the key sits at root height, which the disc's hand-back keys do (05 key 266 at floor + ~1.6 is then re-snapped by the crawl entry). | no (not shown) | no |
| `Player_Enable` facing | 0x195498:60-66 | `Bond::stand_at` | Game sets pitch = atan2(dir.y, horiz) from the matrix +Z row as well as yaw; the port sets pitch 0. Every disc hand-back matrix is upright (pitch 0). | no | no |
| `Player_Enable` state | 0x195498 | `Bond::stand_at` → `Bond::new` | Game keeps substate, gravity, crouch etc. and only zeroes velocities; the port rebuilds Bond (gravity back to -9.8, substate walk). Only matters for a hand-back with a matrix on a zero-g level or mid-substate; no disc case found (1b's hand-back has no entity, the port keeps Bond as is). | no case on disc | no |
| `Script_EventHandler` case 6 fallback | 0x1d94c0:125-134 | nis.rs event 6 | No previous kind-1/2 stream: game snapshots the player's matrix at event time; port keeps Bond's matrix at free time. Bond is disabled in between (event 4 runs first on every disc script), so the two agree. | no | no |
| `Script_EventHandler` case 3 | 0x1d94c0:98-116 | nis.rs event 3 | Game also copies each stream object's current position into its previous-position slots (`Vec_Copy2(+0xc0, +0x30, +0x40)`); port has no per-object previous position. | no | no |
| `Script_FFwd` no-cameras arm | 0x1dac78:23-47 | nis.rs `ffwd` | Game flushes subtitles (when ScriptCam set) before the 0x20 check and kills only the first camera stream; port kills all and does not flush. No disc script sets 0x20 [D census]. | unreachable | no |
| `Script_Update` stopped script | 0x1da998:19-110 | nis.rs `Script::update` | Game keeps the skip-fade bookkeeping and the final fade-in running on a stopped script; port returns early when not playing. Only differs when a skipped script stops before its fade length; the disc's scripts end at `length`, where both fire the fade-in the same tick. | no | no |
| `Script_CameraEnd` | 0x1db348 | nis.rs op 0x0f | Game clears the camera-active bit only inside the kill branch; port clears it always. Differs only for a looping camera script ending past its length; none on disc. | no | no |
| `Script_CameraStart` latch | 0x1d9140:18 | nis.rs op 0x0d | Game sets ScriptCam even when 0x20 is set; no disc script sets 0x20. | unreachable | no |
| ScriptCam lifetime vs readers | 0x1db588, 0x1da880, readers 0x193600:72, 0x1ad998:10, 0x19c310:219, 0x1dcc68:87, 0x1c9790:17 | lib.rs `pause_allowed`, ssys, HUD | Game latches ScriptCam from `Script_Play` of a camera script until `Script_Free` of the same hash; the port's readers use "a script camera object is live". Camera ops all start at t0 and end at `length` [D], and stay SPs free the next tick, so the windows differ by about one tick. Not proven for non-stay camera-script SPs (whether any exists, and whether the game then keeps pause blocked); needs a placement census. | maybe (pause one tick) | no |
| `SP_Update` state 0 loadable | 0x1dbda8:99-104 | nis.rs `Player::update` | A streamed (`isLoadable`) script first pushes `GameFlow_PushState(20.0, 0xd, 0xff)` and returns, playing on the next trigger; the port loads eagerly and plays at once. What state 0xd shows (a load fade?) is not traced. | unknown | no |
| `SP_Update` start gate | 0x1dbda8:86-98 | nis.rs `start_allowed` | Game tests the 0x06000994 combat-music refusal on slot A (+0x1C); port on `scripts[cur]`. cur is 0 in state 0. | no | no |
| `SP_Update` state 5 | 0x1dbda8 case 5 | nis.rs | Game flags the object for deletion (freed by the delete pass); port frees in place the same tick. | no | no |
| `SP_Update` damage tail scenery stat | 0x1dc290-0x1dc2c8 | nis.rs damage tail | `PlrStat_LogShotHitScenery(0)` for scripts 0x60007e2..0x60007ea (not 0x60007e3) has no port stat. | end-of-level stats only | no |

Everything else read (skip action 0x19 mapping, death-NIS skip refusal, skip fade length
min(remaining, 45), the catch-up loop, the -22 hand-back fade-in, the near-end fade and its no-fade
hashes, letterbox on at camera start / off at camera kill, HUD hide and message-timer freeze, the
subtitle FIFO, flush at play/skip, `Sound_DoSubtitle` duration and option gate, the timer pause,
the music events 0xB/0xC/5/6, states 0-7, the trigger mask and countdown) matches.

## Fix

`Bond::enable_attach` (crates/nf-game/src/player.rs) picks the wire or creepwall whose world sphere
meets a 2.0 sphere at the hand-back point, nearest first; the scene's `PlayerEnable` drain runs it
when the mode is non-zero and enters the crawl (`start_creep`) or the wire (`grab_wire`).
Test: `crates/nf-view/tests/nis_enable_attach_05_live.rs` drives the level's own ScriptPlayer for
0x06000994 from channel 0x43 through to its free and checks Bond is back in the crawl on #140 at
the hand-back z; a second test checks mode 0 at the same point attaches nothing. Both fail on the
old tree.

Unproven: the hit-list sort order (taken as ascending squared distance; only one candidate on 05),
and the refine step `Collide_Intersect` runs after the pick. The creepwall's own collision quad lies
0.28 from the hand-back point, inside the 2.0 sphere, so the refine also meets it. A live check of
the 05 ledge scene's hand-back (crawl or standing) would settle it.

## Tests run

- `nis_enable_attach_05_live`: 3/3 pass (2 fail on the old tree).
- `walkreal_07000005_live` 17/17, `interactables_07000005_live` 6/6, `walkreal_0700004a_live` 4/4.
- `walkreal_07000016_live` 18/19: `walk_the_chasers_defeat_completes_the_mission_on_real_damage_00agent`
  fails the same way on origin/master (real-damage death in the chaser fight); 16 has no wire or
  creepwall, so this branch does not touch it.
