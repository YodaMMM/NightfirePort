# scripts-0a-0c-1129: the level script data of 0700000a / 0700000b / 0700000c

Random stream: unchanged (replay_parity_0700000a/0b green, all three walkreal binaries green unchanged).

Method. `crates/nf-view/tests/scripts_0a_0c_live.rs` loads each level through the real path
(`nf_view::load`) and (1) dumps every kind-7 script in the level's script lib (own archive + the
loadable packs merged at load) with every timed record that is not a key or wait: events, sounds,
cameras, sub-scripts, typed entities [D]; (2) drives every script player the load mounted
(placed 0xD9 plus the switch / GT / copter SPs) alone from a fresh load: its `SP_Hit` input raised
the way the game reads it (bit 1 = the p6 channel, bit 4 = `SP_Activate`), its gate channel open,
stepped for the script length + 120 ticks, with every channel change logged and compared with the
script's own event-0xD / 0x11 / 0x12 records [M Script_EventHandler 0x1d94c0 cases 0xd / 0x11 /
0x12, SP_Update 0x1dbda8]; (3) drives every trigger and mux (inputs raised, or Bond stood in the
volume) and every SimpleScript (channel raised or E-activated) from a fresh load. The decoders
were checked against `Script_CreateEntity` 0x1d8968 (typed-entity arms), `SP_CreateScriptPlayer`
0x1db9a8, `SP_Update` 0x1dbda8, `Script_Update` 0x1da998, `Trigger_Calc` 0x1b1900,
`Trigger_Update` 0x1b1a78 and `SoundTrigger_Update` 0x1b2790.

Event 0xD with value 0: the store at 0x1d975c (`sb a0,0(v0)`) sits in the delay slot of the
`beqz v1` at 0x1d9758, so it runs for value 0 too; only the time stamp is skipped. The port's
`set_script` reading (master) is right; a zero write does clear a channel (0b's 060009f9 s2 t10
clears ch 0x77, observed in the drive).

## Fixed

| record | game [M] | port before | visible | test |
|---|---|---|---|---|
| 0a out-0 Touch plates #608 #609 #611 #612 #622 #623 #655-#662 (the `laser` emitter rows, mask 8) | `Trigger_Update` case 2 writes only `if (out != 0)` [0x1b1a78:83]; `Trigger_Calc` clears only a non-zero out [0x1b1900]; TouchOnce falls into the same write. ch 0 is never written. | `calc` / `Trigger::update` wrote `ch[0] = 1` while Bond touched one. `SoundTrigger_Update` reads its OFF channel unguarded [0x1b2790:15], so every OFF-0 sound trigger on 0a (all 6: the zone sounds #734/#737/#740, the alarm sounds #751 ch 0x61 and #781 ch 0x81, #756) deleted itself the first tick Bond touched an emitter. | yes: after touching an emitter, the alarm sounds no longer play | `scripts_0a_0c_live::out0_laser_plates_leave_ch0_and_the_sound_triggers_alone_0a` (old code: ch 0 lit, sound triggers 6 → 0; new: 6 → 6), `triggers::tests::out0_plates_never_write_channel_0` |

Census (`out0_plate_census`, every `nf_view::dev::LEVELS` archive): 0700000a is the only level
with out-0 player/drone touch plates (14).

## Script players (all drives match the script data)

| level | SP (placement) | scripts / modes / mask / out | what the drive saw | game reading | differs? |
|---|---|---|---|---|---|
| 0a | #60 KeyboardMH | 06000597 / 64 / 4 / 0x3a | preload state 1; E → played to 26, state 3, ch 0x3a = 1 → AND #741 → 0x49 | state 1 → 2 on bit 4, out = 1 | no |
| 0a | #681 M.Hatch indicator | 06000708 / 64 / 1 / 0x3a | ch 0x3a → played to 62, state 5 (stay) | same | no |
| 0a | #685 vent storeroom | 06000744 / 64 / 4 / 0 | E → played to 64, obj type change at t61 (0x19 replaces type 0) | `Script_CreateEntity` deletes on a type change | no |
| 0a | #779 Q-Worm screen | 060009f0 / 1 / 1 / 0x48 | plays from load, holds at t0 (event 3 p0 0), released by ch 0x48 (`SP_UnPause`), ends state 5 | state 7 → 2; case 2 unpause | no |
| 0a | #780 Q-Worm loop | 06000951 / 8 / 1 / 0x48 | loops from load; trigger only zeroes the delay (no second script) | case 6: delay = 0, no swap | no |
| 0a | 8 alarm-switch SPs #617-#631 | 0600006f / 8 / 1 / 0 | parked at t1 (event 3 hold) | switch-driven; class-3 E refused on ch 0x61 [M 0x1b02a8] | no |
| 0a | switch #643 KeyboardLasers | 06000664 / 8 / 1 / 0 | parked at t3 | switch-driven (keyboard_lasers test) | no |
| 0a | 6 GT turrets #636-#641 (2 SPs each) | 06000041 + 06000042 / 8 | parked at t1 | GT-driven | no |
| 0b | #128 bridge | 06000037 / 64 / 1 / 0x9 | ch 9 → played; ch 0xa = 1 at t246 | s0 t246 event 0xD [0xa,1] | no |
| 0b | #140 terminal | 06000035 / 64 / 1 / 0xa | ch 0xa → played; ch 0xb = 1 at t485; s8 t485 spawns the 0xEA use plate (out 6, mask 4) as a live trigger | s10 [0xb,1]; `Trigger_TouchOnce` arm | no |
| 0b | #177 roof cut-scene | 060004fa / 0 / 1 / 0x2d | ch 0x2d → played 2450; ch 0x2a/0x77 at 2448, 0x57/0x59 at 2449; no near-end fade (hash in the no-fade set) | s6/s12/s13/s14/s15 0xD rows | no |
| 0b | #232 paternoster | 06000048 + 06000a09 / 8,1 / 1 / 0x75 | loops; holds 499 ticks at t0 and t630 (event 3 p0 500) | same | no (the carry is GAPS GAP-4) |
| 0b | #246 arrival cut-scene | 060004f9 / 0 / 1 / 0x33 | played 690 | no channel rows | no |
| 0b | #298 / #347 Q-Worm screens | 060008bd / 060009ee | loop / play from load | no channel rows | no |
| 0b | #325 fall death | 0600098a / 0 / 1 / 0x7b | ch 0x62 = 1 at t103 → level restart | s6 [0x62,1]; death NIS: no fade, no skip | no |
| 0b | #326 vent | 060009f9 / 64 / 1 / 0x77 | ch 0x77 → plays, clears 0x77 at t10, holds at t23 (event 3 p0 0) until E | s2 [0x77,0]; event 3 hold | no |
| 0b | #355 files wedge | 060009fb / 1 / 1 / 0x4e | plays from load, no channel rows; ch 0x4e is OR #295's output | same | no |
| 0b | switch #249 | 0600066d / 8 / 1 / 0 | parked at t1; E path writes ch 9 at t58 (interactables_0b) | s2 [9,1] | no |
| 0b | 5 GT turrets (#174 #175 #291 #292 #293) | 06000041 + 06000042 | parked | GT-driven | no |
| 0b | copter #328 | 060008bf + 060008be / 8,8 / 0 | hidden until gate ch 0x2a | `Copter_Create` hides the SP [M 0x17d340:73-74] | no |
| 0c | #341 forklift | 06000762 / 8 / 0 | loops; sub-script 0600083b on s9/s10 | same | no |
| 0c | #542 shuttle exhaust | 0600090c / 8 / 0 | loops; subs 06000834 / 0600083a | same | no |

Scripts in the libs with no player: 06000027 / 0600004f / 06000052 / 060007c4 (the hard-coded
effect scripts, every level), 0600006f on 0b/0c, 060004fb (0b, 07A0000b pack) and 06000044 /
06000045 / 060008bc (0c). 060004fb and the 0c pack's 06000726 (0780000c, 3825 ticks, camera) are
the cut-scene viewer's entries (`C_NIS_Handler` 0x205f10:49/51), never played in a level; 06000726
is not in the port's 0c lib because 0700000c has no type-0xC record for it, matching the game.

Typed script entities on these levels: 0xEA (0b 06000035 s8, ported as a live trigger), and
0x19 / 0x2F / 0xDB / 0x27, which `Script_CreateEntity` 0x1d8968 builds as plain glist objects
(no arm for them); the port draws them as plain entities. No Text, Fade or LoadLevel (0x12) record
occurs in any of the three levels.

## Triggers, muxes, SimpleScripts

Every player-mask (8) Touch / TouchOnce fired from inside its volume except: 0a #754 (TouchOnce
0x80, the SEQ #755 Bond-moment input, y 4.2: the drop-to-floor placement landed below it; not
investigated further) and 0b #273 #274 #276 #277 (the moving ch-0x0d beams, position-dependent).
Use-mask (4) plates (0b #166 #327 #356, 0c #558), bullet-mask (2) plates (0c #275-#277) and the
drone-mask (0x10) plates (0a #613 #615 #624 #626 #649 #650) are not touch-driven by design. Every
AND / OR / SEQ / OUT whose inputs are not Touch outputs wrote its out on the first tick; the
others (inputs cleared by `Trigger_Calc` each tick) follow their plates, as in the game. The two
LOAD_LEVEL rows (0a #59, 0c #556) have gate 0 and fire only from E (walk tests). SimpleScripts:
0a #524/#525 (state 1, wrap to 0), #663 and 0b #98 (E sweep), 0c #180/#184 (ch 0x54 sweep) moved;
0c #138/#179 (ch 0x12 = AND #505) and #544 (ch 8 = AND #560) follow their muxes; the 0c winches
#351/#364/#377 are bullet-driven (mask 2).

## Found, not fixed

| record | game [M] | port | visible? |
|---|---|---|---|
| every SP's p6 channel | `SP_CreateScriptPlayer` zeroes `switch_channels[p6]` at create [0x1db9a8: `switch_channels[+0x30] = 0`] | not done | no: `Player_RamLoad` runs after the object create (`ResetMap_Load` 0x1d6360:146 → `Player_Start` :154) and restores the carried channels, and nothing writes these channels before the create |
| SP `isLoadable` arm (0b #177 / #246 packs) | `GameFlow_PushState(20.0, 0xd, 0xff)` loading screen on first trigger [0x1dbda8 state 0] | packs merged at load, no screen | barely: no loading pause before the two 0b cut-scenes |

## Tests run

- scripts_0a_0c_live: 1 passed (+ 2 ignored dumps run by hand)
- nf-game lib `triggers::`: 33 passed
- walkreal_0700000a_live 15/0, walkreal_0700000b_live 8/0, walkreal_0700000c_live 6/0
- interactables_0700000a_live 15/0, interactables_0700000b_live 14/0, interactables_0700000c_live 7/0
- replay_parity_0700000a 1/0, replay_parity_0700000b 1/0

Unproven: whether the walking player's body reaches an emitter volume on a normal route (the test
stands Bond in #655's volume).
