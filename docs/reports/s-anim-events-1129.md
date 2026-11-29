# s/anim-events-1129: guard and civilian animation events

STREAM: yes. Every guard body-script sound now draws the game's pitch `Rand_Rand(500)`, and fading
scripts' sounds draw it too.

## Dispatch

`AnimProcessScriptCmds` 0x1c1b38 runs each script's op-4 markers. Kind 2 calls the script's
OnEvent pointer (+0x70). Only `DroneAnim_SetHTAnim` 0x13b1c8 arms it, always to
`DroneAnim_EventFunc` 0x13b750. The other kinds run inline: 0 / 4 / 5 are footsteps, 1 is the
player's +0x964 toggle, 3 is `Sound_StopAllWithId`, 6 is the body effect and 7 is the anim bullet.
Op 1 plays a sound with a `Rand_Rand(500)` pitch draw [M].

## Event census [D]

The census covers every FILES.BIN archive's kind-5 scripts. The "on" column gives the archives that carry the script (first few).

| event | game action [M 0x13b750] | carriers (script frame) | port |
|---|---|---|---|
| 1 | ThrowGrenade (gated) | 06000186 f137, 0600027c f118, 06000333 f118, 060003bf f95, 060003c1 f82, 060003cb f51, 060003cc f42, 060003cd f78, 060003ce f37, 06000406 f70, 0600040e f65, 0600084e f78, 06000850 f86, 06000851 f69 | at the frame (another branch owns the throw) |
| 2 | ChangeWeapon(+0x45) | 060001b3 f43, 060001c2 f36, 06000251 f459, 06000330 f233, 06000407 f50, 0600043b f109, 06000449 f206, 06000516 f227 | at the frame |
| 3 / 4 | weapon entity to holster / hand | 060003bd f22 / f151 (04, 16, 41) | `holstered` bool; the model swap is not drawn (visual, not touched) |
| 5 | CloseCombatImpact(1) (gated) | 060003bd f45 | at the frame |
| 6 | msg 0x20 to self (gated) | 0600053c f17, 0600053f f17, 06000578 f23, 0600077e f21 | at the frame |
| 7 | +0x579 = 0 (early end) | 06000251 f426 | at the frame |
| 8, 0xc, 0xd, 0 | none (default case) | 060007ac f24; 060001b0/1b1/330/516; 06000813/814; 19 scripts | none |
| 9 | PlaceTertiary = ThrowGrenade (gated) | 060007ac f73 (12, 41) | at the frame |
| 10 | CloseCombatImpact(1) (gated) | 0600026b f40, 060002ba f47, 0600033d f31, 060005cf f43, 060005d0 f43, 06000974 f14 | at the frame |
| 0xb | CloseCombatImpact(2) (gated) | 0600026a f55, 060002b9 f50, 0600033c f50, 060006e0 f50, 06000972 f19 | at the frame |
| 0xe | hostage death msg (gated) | 060003e9 f1 | on s/level-audit-hostages-1129, not master |
| 0xf / 0x10 / 0x12 | fire flags +0x20 / +0x21 | 158 / 284 / 54 scripts | at the frame |

"Gated" means `0.0 < drone+0xAC` and `script == *(drone+0x530)`.

Other op-4 kinds: footsteps 4 / 5 (249 / 253 scripts) and 0 (4) are ported. Stop-sound 3 (060004e8 id 0x12,
06000488 id 0x3d, 060007ee id 0x5c7) is ported. Body effect 6 (29 scripts) is ported. Kind 1 (0600049a,
060004d7, 060004d8, player weapon anims) is not a drone path. Kind 7 (06000858 f584/640/661/679, 07000016
only) is not ported, and which object plays that script is untraced.

## Timing

The game's in-window test is `prev <= f <= cur`. A per-command bit (+0x7c) makes it fire once on
entry, which matches the port's `(from, to]` window. Every ported event fires on its frame, and none
waits for the anim end.

## Divergences

| function | port | difference | visible? | fixed? |
|---|---|---|---|---|
| AnimObjectUpdate 0x1befd8:137-153 / AnimScriptTick 0x1c2630 | drone.rs `update_anim` | The game runs the commands of the scripts fading out of a blend: their sounds, footsteps and ungated events (2, 3, 4, 7, 0xf, 0x10, 0x12). The port only advanced their clocks. | yes: a step or anim sound landing in a blend was silent, and a fire anim cut mid-blend left +0x20/+0x21 set | yes |
| AnimProcessScriptCmds 0x1c1b38 case 1 | drone.rs `run_script_commands` | One `Rand_Rand(500)` per fired body-script sound. The facial and cutscene paths drew it, but the guard body scripts did not. | stream only | yes |
| op-4 kind 7 | none | anim bullet + muzzle light + smoke | 07000016 only, player unknown | no |
| events 3 / 4 | `holstered` | `AnimDatumSetEntity` slot 0x28 / 100 model swap | visual | no (visual) |

## Tests

`crates/nf-game/tests/anim_events_live.rs`:
- `fading_script_runs_its_ungated_events_only`: a fading script's 0x10 clears the fire flags, and a fading punch does not hit.
- `body_script_sounds_draw_the_pitch_rand`: 060002ba's sound frame draws once more than a quiet frame, for both the playing and the fading script.

Both fail on the old code and pass on the new.

## Unproven

- Whether a fading script also runs its commands on the tick its fade ends. The port runs them on that tick, but the game's delete order in `AnimFrameResolve` was not traced.
- The Rand order when a grenade event and a sound fire in the same tick.

## Walks run (not re-tuned)

- walkreal_07000002_live: 4 pass; `walk_the_castle_all_objectives_real_health_00agent` goes red at :1114. It is stream-sensitive, and whether it also fails on master was not checked.
- walkreal_07000005_live: 17 / 17 pass.
- walkreal_07000012_live: 4 / 4 pass.
