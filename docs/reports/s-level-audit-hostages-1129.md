# Level audit: hostage and civilian set pieces (s/level-audit-hostages-1129)

**This branch changes game behaviour the 02 and 03 walks depend on (and can move the shared
random stream on those levels): walkreal_07000002_live 3 red, walkreal_07000003_live 6 red. Walks
not re-tuned.**

Scope: the hostage killers and their hostages on 07000002 (two geishas) and 07000003 (two
servants), the hostage-fail rules, and the 07000006 civilians (the truck driver, mode 0x17, the
only team-3 drone on that level).

## Census (`Drone` list after load, every drone of mode 4/5/0x17, team 3, or props 0x53/0x55) [D]

| level | drone | mode | team | enable ch | death ch | rescue ch (p6) | props |
|---|---|---|---|---|---|---|---|
| 07000002 | #5 killer | 4 | 1 | 0x17 | 0x88 | - | 0x3c |
| 07000002 | #16 killer | 4 | 1 | 0x19 | 0x8c | - | 0x3c |
| 07000002 | #23 geisha 1 | 5 | 3 | 0x17 | 0x60 | 0x49 | 0x53 0x54 |
| 07000002 | #24 geisha 2 | 5 | 3 | 0x19 | 0x60 | 0x4a | 0x53 0x54 |
| 07000002 | #22 civilian | 7 | 3 | 0x16 | 0x60 | - | 0x3c 0x53 0x54 |
| 07000003 | #2 killer | 4 | 1 | 0x25 | 0x86 | - | 0x3c |
| 07000003 | #11 killer | 4 | 1 | 0x21 | 0x84 | - | 0x3c |
| 07000003 | #0 servant | 5 | 3 | 0x25 | 0x60 | 0x50 | 0x3c 0x53 0x54 |
| 07000003 | #1 servant | 5 | 3 | 0x21 | 0x60 | 0x4f | 0x3c 0x53 0x54 |
| 07000003 | #13 civilian | 7 | 3 | 0x24 | 0x60 | - | 0x3c 0x53 0x54 |
| 07000006 | #15 truck driver | 0x17 | 3 | 0xb9 | 0x63 | 0x37 | 0x3c 0x53 0x54 |

No drone on the three levels carries prop 0x55 (the first-sighting fail, fail reason 10 [M
0x175ef0:93-96]), so that rule has no player-facing case here.

## Divergence table

| level | class / state | game function | port location | difference | visible? | fixed? |
|---|---|---|---|---|---|---|
| 02, 03 | killer first sighting | `DroneVision_HaveOpponentSight` 0x175ef0:88-90 | drone.rs vision pass (`ever_seen_3c` rise) | the mode-4 self-message 10 at 8 s (`FRAME_RATE_INT << 3`, no state filter) was not sent: a spotted killer never started the execution clock | yes: in the game a killer left alive 8 s after he spots Bond executes his hostage and the mission fails (ch 0x60) | yes (`msg::EXECUTE` through `delayed_msgs`) |
| 02, 03 | Global msg 10 | `NDrone2_DSTATE_Global` 0x15b830:50-57 | drone.rs `(GLOBAL, msg::EXECUTE)` | no arm: mode 4, AI-active, health > 0 → HostageKillerAttack 9 | yes (same chain) | yes |
| 02, 03 | HostageKillerAttack 9 UPDATE | 0x15c940:53-55 (`SeenAndAttacking` only) | drone.rs `(HOSTAGE_KILLER_ATTACK, msg::UPDATE)` | port left for Attack on any sight, so the state never held its 1 s clock | yes | yes (holds; the music tally of SeenAndAttacking 0x145150 stays unported) |
| 02, 03 | HostageKillerAttack 9 ENTER | 0x15c940:22-50 | drone.rs `(HOSTAGE_KILLER_ATTACK, msg::ENTER)` | clock was timer C (cleared on any state change; the game's is a queued message that survives one); no hostage-health test; no alert status 1; the no-hostage arm kept the hold bit | partly (the clock) | yes |
| 02, 03 | killer msg 10 swallowers | stun/dart/taser/knock-out/death/fade DSTATEs (`case 10: return 1`) | drone.rs `(TASER \| ... \| FADE, msg::EXECUTE)` | new message: these states drop it, as in the game | yes (a stunned or darted killer loses the clock) | yes |
| 02, 03 | killer hold bit | `NDrone2_DSTATE_HostageKiller` 0x15c728:24-25 (`+0x4F8 \|= 0x10` on a pairing) | drone.rs pairing block (`stationary`) | not set: a paired killer left his post in combat (combat moves, cover runs) | yes: in the game he fights from beside the hostage until the execution | yes |
| 02, 03 | HostageKiller msg 0x1f | 0x15c728:90-92 → `DroneFunc_DoForcedAttack` 0x148c60 | drone.rs FORCED_ATTACK arm | no arm: a neighbour's alarm was dropped in GLOBAL, the killer stayed in his hostage stance | yes: in the game he joins the fight a nearby guard raises | yes |
| 02, 03 | HostageKiller ENTER | 0x15c728:19-29 | drone.rs `(HOSTAGE_KILLER, msg::ENTER)` | `+0x4F8 \|= 0x2000` is the shared UNAWARE fold (present); fine | no | n/a |
| 02, 03 | pairing facing | `NDrone2_SetupHostageKiller` 0x144030:60-80, `SetupHostageExecute` 0x14a808 | not ported | the killer and hostage goal positions (+0x670) and facing yaws (+0x694) toward each other are not written | maybe: the killer may not face the hostage while aiming the execution | no (facing / pose work; needs a render look) |
| 02, 03 | Hostage 0x0a ENTER anim | 0x15cb78:16-17 `CallAnim(0, 0x21)` | drone.rs `(HOSTAGE, msg::ENTER)` plays COWER 0x19 | the kneel anim id differs | yes (pose) | no (visual, off limits; recorded) |
| 02, 03 | Hostage case 3 captor read | 0x15cb78:24-36 | drone.rs Hostage captor block | the captor's death is read from the tick-head snapshot, one tick late | no | n/a |
| 02, 03 | HostageSaved | 0x15ccf0 / `DroneFunc_HostageSaved` 0x1441c0:9-11 | drone.rs HOSTAGE_SAVED ENTER + rescue drain | the game returns early (no count, no message) when the rescue channel is already on; the port always counts | no (nothing else writes 0x49/0x4a/0x4f/0x50 [D]) | no |
| 02, 03 | HostageDie / HostageDead | 0x1725a0, 0x172628 | drone.rs HOSTAGE_DIE / HOSTAGE_DEAD | matches (fall anim 0x40 → Dead; prop 0x53 → fail reason 9 → ch 0x60; 600-tick fade) | - | - |
| 02 | HostageIdle / HostageHide | 0x15ce60, 0x15cfe0 | drone.rs | matches (anims 0x24 / 0x19, the 20-unit armed poll) | - | - |
| 02, 03 | killer dialogue | `NDrone2_MonitorTalkToMissionObj` 0x144340, `TalkToMissionObj` 0x14a8b8 | drone.rs | matches (pinned by hostage_killer_07000002_live) | - | - |
| 02, 03 | sighting self-message 0xf | 0x175ef0:87 `SendMsgSelf(0xf, 0, 0, 0)` | not sent | no killer or hostage state has a case 0xf; Global drops it | no | n/a |
| 06 | truck driver 0x32..0x35 | 0x160bd0 / 0x160d98 / 0x160ed0 / 0x161030 | drone.rs TRUCK_DRIVER_* | matches the 1:1 port documented in docs/systems/rook-door-06.md | - | - |

## Fixes

1. The execution clock (one change, three arms): the first-sighting msg 10, the Global route into
   state 9, and state 9 holding its 1 s clock. Measured on 07000002 with Bond three units from
   killer #5: sighted at tick 192, state 9 at 672 (+480), geisha 1 down at 843, ch 0x60 raised.
2. The paired killer's hold bit (`stationary`), cleared again at the execution or a no-hostage
   state 9 entry when no special-death script is set.
3. HostageKiller's forced-attack arm (msg 0x1f).

Tests: `crates/nf-view/tests/hostage_execute_clock_live.rs` (02 execution clock and timing, 02
hold bit, 02 kill-in-window sister, 03 servant execution), and the unit test
`hostage_killer_joins_a_neighbours_alarm` in drone.rs. The two 02 clock/hold tests fail on the
old code (state 9 never entered; hold bit false); the forced-attack unit test fails on the old code
(the message dropped).

## Random stream and the walks

The changes alter when paired killers move and fight on 07000002/07000003 (a held killer skips
combat moves), so the shared stream on those two levels can shift. More directly, the walks now
meet the execution rule itself: `walkreal_07000002_live` goes 2 passed / 3 failed on this branch.
`walk_the_castle_all_objectives_to_the_exit` stands at the ch-0x17 plate for 923 ticks with
killer #5 in view (first sighting at frame 3645, 11.8 units), so geisha 1 is executed before the
walk's captor fight (state 0x0f at the step-2 assert); `courtyard_sniper_pin_stair_bottom_agent`
and `walk_the_castle_all_objectives_real_health_00agent` fail on "geisha 1 saved" for the same
reason. `walkreal_07000003_live` goes 1 passed / 6 failed: the four full-route walks fail on
"servant 1 alive when Bond arrives" (killer #11 sights Bond on the approach and executes servant
#1 first), `walk_the_alpine_route_to_the_exit` sees the failed mission reload 07000003 where it
expected the key-gate refusal, and `killing_a_servant_fails_the_mission` finds the servant
executed rather than killed by Bond's fire. These walks were authored against a port with no execution clock; they need a faster
captor fight (or an approach out of the killer's view) and were not re-tuned here.

## Unproven

- The killer's facing during the execution (the unported `SetupHostageExecute` writes) needs a
  live look.
- The 8 s clock is pinned from the decompile; no live capture of an execution was taken.
