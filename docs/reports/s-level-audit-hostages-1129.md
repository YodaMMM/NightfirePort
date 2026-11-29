# Level audit: hostage and civilian set pieces (s/level-audit-hostages-1129)

**This branch changes game behaviour the 02 and 03 walks depend on and can move the shared random
stream on those levels. The execution clock is confirmed live [L audits/live-1129-hostage/near.txt];
the walks are re-pinned on the branch (tally below).**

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
| 02, 03 | execution anim event 0xE | `DroneAnim_EventFunc` 0x13b750:78-85 (`SendMsg(0xB, 10, own, +0x2B0 partner)`) | drone.rs `event_func` | unported (an old census placed the event only on 07000029): the hostage's death message came only from the anim's done-msg 5, ~100 ticks late | yes: live, the geisha is in HostageDie ~60 ticks after state 9 while the killer is still in 9 [L near.txt] | yes |
| 02, 03 | HostageDie / HostageDead | 0x1725a0, 0x172628 | drone.rs HOSTAGE_DIE / HOSTAGE_DEAD | states and fail rule match (fall anim 0x40 → Dead; prop 0x53 → fail reason 9 → ch 0x60; 600-tick fade); the fall's danim 193 runs 171 ticks in the port vs 90-110 in the game [L near.txt: 0x0b in (550,560], 0x0f in (650,660]] | a little (the mission fails ~1 s later) | no (anim timing; which danim/speed the game picks is unproven) |
| 02 | HostageIdle / HostageHide | 0x15ce60, 0x15cfe0 | drone.rs | matches (anims 0x24 / 0x19, the 20-unit armed poll) | - | - |
| 02, 03 | killer dialogue | `NDrone2_MonitorTalkToMissionObj` 0x144340, `TalkToMissionObj` 0x14a8b8 | drone.rs | matches (pinned by hostage_killer_07000002_live) | - | - |
| 02, 03 | sighting self-message 0xf | 0x175ef0:87 `SendMsgSelf(0xf, 0, 0, 0)` | not sent | no killer or hostage state has a case 0xf; Global drops it | no | n/a |
| 06 | truck driver 0x32..0x35 | 0x160bd0 / 0x160d98 / 0x160ed0 / 0x161030 | drone.rs TRUCK_DRIVER_* | matches the 1:1 port documented in docs/systems/rook-door-06.md | - | - |

## Fixes

1. The execution clock: the first-sighting msg 10, the Global route into state 9, state 9 holding
   its 1 s clock, and the execution anim's event 0xE that sends the hostage's death message.
   Port, Bond three units from killer #5: sighted +0, state 9 +480, geisha HostageDie +552, killer
   back to 0x67 +640. Game [L near.txt, 10-frame samples]: state 9 +480, HostageDie +530..+550,
   killer back to 0x67 +630..+650.
2. The paired killer's hold bit (`stationary`), cleared again at the execution or a no-hostage
   state 9 entry when no special-death script is set.
3. HostageKiller's forced-attack arm (msg 0x1f).

Tests: `crates/nf-view/tests/hostage_execute_clock_live.rs` (02 execution clock and timing, 02
hold bit, 02 kill-in-window sister, 03 servant execution), and the unit test
`hostage_killer_joins_a_neighbours_alarm` in drone.rs. The two 02 clock/hold tests fail on the
old code (state 9 never entered; hold bit false); the forced-attack unit test fails on the old code
(the message dropped).

## Random stream and the walks

The walks now meet the execution rule itself. A player answers a spotted killer before his clock
ends, or stays out of his line; the re-pins do that with real input only and no assertion changed:
- walker `answer_hostage_killers` (opt-in, the 03 walks and the 02 captor approaches): a killer who
  has seen Bond (`ever_seen_3c`) is answered at once, ahead of return fire. Bond runs in without
  return fire or blocker fights until a clean line within 5 u opens, takes the shot with the glass
  sight, then walks back along the legs he came by.
- walker `leg_abort_on_spotted` (opt-in): `walk_the_castle_all_objectives_to_the_exit` stops its
  west-wing legs the moment killer #5 has seen Bond. That walk and the 00 Agent walk step on the
  plate's north half: the port's LOS sweep puts killer #5's line on the strip z 3.2-4.8, and the
  game's killer never saw (-35.2, 6.5, 5.05) [L plate.txt].
- `killing_a_servant_fails_the_mission` shoots the servant nearest the spawn (#1). Before Bond
  could reach the far one, #1's killer executed #1 and the mission failed on HIS shot. Bond's own
  fire still kills the servant.

Tally (this branch, targeted runs): 7 of the 9 red walks are green again: 02
to_the_exit, courtyard_sniper_pin_stair_bottom_agent; 03 walk_the_full_route_and_complete_every_objective,
_real_damage, _real_damage_agent, walk_the_alpine_route_to_the_exit and
killing_a_servant_fails_the_mission. walkreal_07000002_live goes 4/1 and walkreal_07000003_live
6/1 (3 ignored). The other hostage and level binaries are green: hostage_execute_clock 4/0,
hostage_killer 5/0, hostage_save 3/0, hostage_rescue_msgs 1/0, interactables 02 18/0 and 03 9/0,
walk 02 and 03 2/0 each.

Still red, both 00 Agent real-health walks:
- `walk_the_castle_all_objectives_real_health_00agent` (02): the plate step is now out of killer
  #5's line, but the walk's later return to the room still crosses the strip (frame 16438). The
  answer then fires the silenced P99 with 2+15 rounds (the walk's quiet discipline) and runs dry
  before the 24-health captain dies, so geisha 1 is executed ("geisha 1 saved", :1145). It needs an
  armed re-entry: the 0x1c or a scoop before the room, plus a stop sweep.
- `walk_the_full_route_and_complete_every_objective_real_damage_00agent` (03): killer #11 dies to
  the answer, but the walk back from the servant room wedges on the lane-2 leg at (12.8, -26.6)
  (6000-tick cap). Two other retrace variants (the planned nav nodes, the arrived leg positions)
  fixed this walk's wedge but turned the d1 and real-damage walks red; the breadcrumb retrace is
  kept.

## Unproven

- The killer's facing during the execution (the unported `SetupHostageExecute` writes) needs a
  live look.
- The HostageDie fall length (171 ticks in the port, 90-110 in the game).
