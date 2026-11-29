# Pack cut-scene start: the 20-frame fade hold (s/pack-nis-1129)

Moves the shared random stream on levels with pack cut-scenes (02, 07, 08, 0b, 14, 16, 4a): each
pack scene now starts one simulated tick later, after a 19-frame freeze. Walks were not re-tuned:
walkreal_07000008 (4 real-damage walks) and walkreal_07000014 (2 walks + the sabotage leg) go red
here and are green on master.

## The game's path [M]

1. `SP_Update` 0x1dbda8 case 0 (state 0, trigger bits & mask): after the start checks
   (health, `Mission_Status`, the 0x06000994 music gate), `isLoadable(SP+0x1c)` 0x1d69a0. When it
   is non-zero and SP+0x38 is 0: `SP+0x38 = 1; GameFlow_PushState(20.0f, 0xd, 0xff); return;`.
   The return skips `SP_LoadScript`, `Script_Play`, the out-channel write and the damage tail.
   SP+0x38 has no other writer. The next state-0 trigger takes the normal start, and
   `SP_LoadScript` 0x1dbc08 runs `LoadableLoad` (the blocking pack load) before `Script_Load`.
2. `isLoadable` reads `LoadableFiles` (16 slots), filled by `LoaderProcess` 0x1d4880 case 0xc from
   the archive's type-0xC entries: u32 script hash, u8 pack byte. It returns the byte.
3. `GameFlow_PushState` 0x1c9f38, state 0xd: `Camera_SetFade(6, 20.0, 0xff, 1)`. If it refuses
   (viewer 6 already runs a mode-1 fade, 0x1bbdd8:10), nothing is pushed. Otherwise state 0xe goes
   on the stack.
4. `Camera_SetFade` 0x1bbdd8: alpha +0x228 = 0, step +0x22c = (60/20)·0.016666668·0.003921569·255
   = 0.05000001f, flag +0x235 = 1, colour black.
5. `GameFlow_Main` 0x1c98c8 case 0xe: while +0x235 == 1, `Camera_UpdateAll` only, SkipCodeFrame = 1
   (no `Game_Run`: no Mission_Update, no objects, no scripts). Once it is not 1: pop, SkipCodeFrame
   = 0, `Game_Run` runs. GameState+0x34 still counts every frame (the bump precedes the switch).
6. `Camera_UpdateGlbVars` 0x1bada0: alpha += step; leaving [0, 1] sets the flag to 2; the next
   update sets it to 0. `Game_Draw` draws the fade only while the flag is non-zero.

Timing: the push frame's own `Game_Run` ends with `Camera_UpdateAll` (after the object walk,
0x1c9790), so it adds step 1. Step 20 (alpha 1.0000001f) lands on the 19th frozen frame. The
20th frame after the push runs the game, and the SP (mask 1: its out channel is still on) starts.
On screen: about a third of a second of the frozen view fading to black, then the scene.

## Every pack cut-scene [D]

Type-0xC records per level and the SPs whose slot-A script is one of them (census over
`nf_view::dev::LEVELS`). Only state-0 SPs (mode 0, mask != 0) reach the latch. Mode-1 SPs are
state 7 and go through `SP_LoadScript` directly, with no fade.

| Level | Record (hash, pack) | SP | mode / mask / out | Latch reached |
|---|---|---|---|---|
| 07000001 | 06000087, 1 | #277 | 1 / 0 | no (mode 1) |
| 07000002 | 0600007f, 2 | #399 | 0 / 1 / 0x35 | yes |
| 07000002 | 06000084, 1 | #400 | 1 / 0 | no (mode 1) |
| 07000007 | 06000072, 2 | #419 | 0 / 1 / 0x15 | yes |
| 07000007 | 06000073, 1 | #420 | 0 / 1 / 0x48 | yes |
| 07000008 | 06000077, 1 | #294 | 0 / 1 / 0x49 | yes |
| 07000008 | 06000078, 2 | #296 | 0 / 1 / 0x53 | yes |
| 07000009 | 060004f8, 1 | none placed | | no |
| 0700000b | 060004fa, 2 | #177 | 0 / 1 / 0x2d | yes |
| 0700000b | 060004f9, 1 | #246 | 0 / 1 / 0x33 | yes |
| 0700000b | 060004fb, 3 | none placed | | no |
| 0700000d | 0600068f, 1 | #377 | 1 / 0 | no (mode 1) |
| 0700000d | 0600073a, 2 | none placed | | no |
| 07000011 | 06000655, 1 | none placed | | no |
| 07000013 | 06000646, 1 | none placed (debug menu only) | | no |
| 07000013 | 060006d7, 2 | #65 | 1 / 0 | no (mode 1) |
| 07000014 | 06000833, 1 | #276 | 0 / 1 / 0x7e | yes |
| 07000014 | 0600062f, 2 | #382 | 0 / 1 / 0x08 | yes |
| 07000014 | 06000848, 3 | #407 | 0 / 1 / 0x09 | yes |
| 07000016 | 06000632, 2 | #263 | 0 / 1 / 0x82 | yes |
| 07000016 | 06000631, 1 | #262 | 0 / 1 / 0x81 | yes |
| 07000016 | 06000633, 3 | none placed | | no |
| 0700001b | 0600085c, 1 | #147 | 1 / 1 | no (mode 1) |
| 0700001b | 0600085f, 2 | none placed | | no |
| 0700004a | 060006cf, 1 | #289 | 0 / 1 / 0x40 | yes |
| 0700004a | 060006cf, 1 | #273 | 0 / 1 / 0x83 | dead (0x83 has no writer) |
| 0700004a | 060006d3, 2 | #276 | 0 / 1 / 0x84 | yes |

All 15 state-0 pack SPs are mask 1, so the second trigger needs only the out channel to stay on
through the freeze (nothing runs during it). No pack SP is mask 4 (use key), which would need a
second press.

## Port change

- `nf_formats::level::Level::loadable`: the type-0xC records.
- `nis::Player::{pack_latch, loadable}` (+0x38, isLoadable), `Scripts::mark_loadable`, set at the
  end of `Drones::attach_level_world`.
- `Player::update` case 0: the latch, `Request::PackFade` and the early return.
- `Drones::pack_hold` (`PackHold`: the exact f32 alpha accumulation, the done flag) from the
  request, refused while an exit hold or another pack hold stands. `tick_pack_hold` freezes the
  sim for the 19 frames and counts `Drones::frame` (GameState+0x34) on.
- `Sim::step_bond` / `Sim::step`: the hold check ahead of the exit hold (no mission update).
- `Drones::exit_fade_view` returns the pack fade when no exit hold stands (both are viewer 6's
  fade object), so the existing overlay draws it. No draw code changed.

## Tests

- `pack_nis_hold_live` (new): the census pin of the 15 state-0 pack SPs [D], and the 0700004a
  lobby scene SP #276: no start on the trigger tick, alpha one step, 19 frozen frames (scripts
  hold, frame counter runs), start on the 20th. Fails on the old code (latch disabled: panics at
  "the first trigger latches SP+0x38").

- The two walkers' `wait_enabled` now also wait out `Drones::pack_hold`: the freeze comes before
  the scene disables Bond, so the old check returned on the first frozen frame.
- `walkreal_0700004a_live` 4/4, `walkreal_07000007_live` 6/6, `interactables_07000014_live` 10/10,
  `capture_placement_07000014_live` 1/1: green.
- `walkreal_07000008_live`: 3/7. Red: the four real-damage walks (deaths at tick 5018 and 22631, a
  6000-tick wedge at the stair head). The plain walk passes.
- `walkreal_07000014_live`: 7/10. Red: `walk_the_infiltration_to_the_delta_exit` and the sabotage
  leg (6000-tick wedge at node 63, 1.7 from the target beside the open door at (-29.9, 1.2, 23.7)),
  and the 00 Agent real-damage walk (death at tick 16659). Master passes both binaries (run
  11-29 on 600662140). The cause is the shifted timeline after the pack scenes; not traced further.

## Not proven

- The fade and the freeze are read from the decompile only. Live check written:
  audits/live-1129-packnis/check.md (local).
- `LoadableLoad`'s real load time is not modelled. On the console the load blocks inside the
  pop frame's `Game_Run`; how long the black frame stays up depends on the disc read.
- Scripts in type-0xC records that no placement names (09, 0b, 0d, 11, 13, 16, 1b above) may be
  started by other creators (`SP_Create` callers); not traced.
