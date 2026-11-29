# Guard non-combat states: line-by-line audit (s/guard-idle-1129)

Scope: the unaware / investigating guard states of `NDrone2_StateFuncs` 0x29b300 — Idle 0x04,
Alert 0x05, InitPatrol 0x06, Patrol 0x07, WaitSwitch 0x01, ReturnToPatrolPath 0x15, the noise chain
HeardNoise 0xa2 / Aware 0xa3 / Suspect 0xa4 / Alert 0xa5, AlertToPosition 0x62, SearchArea 0x65,
GoToGoalPosition 0x63 (return to post), StandFiddle 0x84, SeenDeadBody 0x9e, CastleChatGuard1
0x36 (the chat pair), SpaceDrake 0xc2 (reached from Idle). Port: `crates/nf-game/src/drone.rs`.

**Random stream: moved.** Fix 1 changes what placement #140 on 0700001b does every tick (SpaceDrake
draws no stand-idle Rand, Idle did). Fixes 2-3 only change blast hits on the listed states.

## Fixed

| # | State (addr) | Difference | Visible | Test |
|---|---|---|---|---|
| 1 | Idle 0x15bf18 ENTER, SpaceDrake 0x16dee0 | Idle ENTER on 0700001b with `+0xD8 == 0x14` goes to SpaceDrake 0xc2 [M :18-24]. The port had the 0xc2 handler but nothing entered it, so the hub Drake (#140) ran a guard's Idle: sight scan, attack, hittable, and he stayed when the fight opened. SpaceDrake also read the drone's wait channel (0 on #140) instead of the fixed `switch_channels[10]` [M :30, :51], and its bullet arm was unreachable (`handle` routes msg 8 first), so bullets hurt him before the gate. | Yes: the Drake standing at the station hub now ignores Bond and shots, and leaves when the fight gate opens. | `guard_idle_tests::the_station_drake_waits_in_space_drake_and_leaves_on_the_fight_gate` |
| 2 | SearchArea 0x165bf0, HeardNoiseAware 0x16af20, HeardNoiseSuspect 0x16b0e0, HeardNoiseAlert 0x16b540, GoToGoalPosition 0x165640 | The 7/9/0x17-0x19 impact group passes allow = 1 [M each case group]. The port used the allow-0 arm for blasts: no ExplosiveImpact stagger (straight to Attack, or for GoToGoal just the damage). | Yes: a grenade that does not kill a searching / noise-checking / homeward guard now staggers him first. | `guard_idle_tests::a_blast_staggers_searching_and_returning_guards` |
| 3 | StandFiddle 0x1687c0 | Cases 6-9/0x17-0x19 → `HandleImpact(SM+4, allow)` [M :31-49]. The port had no impact arm: the blast fell to GLOBAL (no case 9) and did no damage at all. Bullets were already equivalent via GLOBAL. | Yes: a fiddling guard now takes grenade damage and staggers, then resumes the fiddle. | `guard_idle_tests::a_blast_hits_a_fiddling_guard` |

## Not fixed (queue candidates)

| State (addr) | Port location | Difference | Visible? |
|---|---|---|---|
| Idle 0x15bf18 / Alert 0x15c248 case 4 | `(IDLE \| ALERT \| PATROL, msg::IDLE_TIMEOUT)` | The game's look calls pass next state 0 [M Idle :82-90, Alert :52-55]; the port passes the state itself, so the guard re-ENTERs after each look: an extra `SetIdleTimeOut` Rand(5) and a forced stand-idle Rand(3)+Rand(5) per look, the timeout counted from the look's end, and an Idle guard with alertness ≥ 0.66 is switched to Alert (0x21 stance) after its look. Moves the stream on most levels. | Timing of look-arounds (seconds); stance change only for an alerted Idle guard. Needs a live look at what the look anim does when it ends with no follow-up call before changing. |
| Patrol 0x15c498 case 4 | same arm | The alerted (prop 0x25, ≥ 0.66) look 0x36 passes next 0 and does NOT re-arm the timeout [M :50-53]; the port re-enters Patrol, which re-arms (5 + Rand 10) s, so it repeats. | Low: the walk request cancels pending looks while moving (both). Stream. |
| Idle/Alert/Patrol case 4 | same arm | The game always calls CallAnim (its own fallback picks 0x21 / 0x24 when the set lacks 0x4b / 0x22); the port skips the call when `can_do` fails. | Low. |
| Idle 0x15bf18 / Alert 0x15c248 case 5 | none | msg 5 arm (+0x9f2 → EnemyMission, else 0x21 or SetStandIdleAnim(0)). No port arm; msg 5 reaches these states only as an explicit done-message, none found. | No (unreached). |
| Idle/Alert ENTER | `(IDLE \| ALERT \| PATROL, msg::ENTER)` | The game tests `+0x9f2` (pending route nodes) after the optional AssignAIPath; a guard with a leftover route enters EnemyMission even without prop 0x1d. The port only checks the fresh assign. | Unproven; needs a case with a leftover route. |
| HeardNoise 0x173be8 ENTER, Aware/Suspect/Alert ENTER, SearchArea ENTER/0x25, AlertToPosition ENTER | the noise arms | `Drone_AlertStatusSet(1)` / `(0)` writes missing. | No: the port has no reader of `alert_status` besides tests. |
| HeardNoiseAlert 0x16b540 case 0xc | `(HEARD_NOISE_ALERT, msg::TIMER_C)` | The game sets `+0x4F8 \|= 0x4000000` (the port's `sighted`) before Attack. | Low: only gates a later AlertToPosition / SearchArea sound. |
| AlertToPosition 0x165270 case 0xc | `(ALERT_TO_POSITION, msg::TIMER_C)` | At 5 s the game switches to the run 0x1e when the goal is still ≥ radius + 8 away; port does nothing. The UPDATE's own run test (route ≥ 10) mostly covers it. | Low. |
| AlertToPosition case 3 | `alert_to_position_update` | `NDrone2_SeenAndAttacking` when alertness ≥ 1.0 not called. | Unproven. |
| GoToGoalPosition 0x165640 case 3 | `(GO_TO_GOAL, msg::UPDATE)` | The sight gate also skips the scan when `+0x4FC & 0x200000` (the interrogation alert copy) or `param_2+0x16` is set; `SeenAndAttacking` is called first. Port has only the seen / engage-range part. | Low; 0x200000 rides the 05/07/41 interrogation alerts. |
| GoToGoalPosition | arrival tail | The mode-7 arm is single-player only (`MPSettings+0x184 == 0`); port does not test. | No (SP). |
| StandFiddle 0x1687c0 | `(STAND_FIDDLE, msg::TIMER_C \| msg::DOOR)` | The game has no msg 0x20 case here (only 0xc); the port also leaves on msg 0x20. | Only if the fiddle anim 0x23 carries event 6; unproven. |
| CastleChatGuard1 0x1612e0 case 0x1f | `(CASTLE_CHAT_GUARD1, msg::FORCED_ATTACK)` | The game runs `DoForcedAttack` (latch gate, clears the latch, sets 0x20000000); the port enters Attack unconditionally. The sender sets the latch first, so the result matches except the pending bit (FirstAlertState only consults it on 05/07/41; the pair is on 06). | No. |
| SeenDeadBody 0x16acd0 | none | Only `NDrone2_ReactToDroneAlertMsg` 0x1437a0 returns 0x9e, and that is reached from BotGlobal (MP bots) only. | No (SP unreached). |
| WaitSwitch 0x15b960, InitPatrol 0x1724f0, ReturnToPatrolPath 0x172810, SearchArea 0x165bf0 0x24/0x25, HeardNoiseSuspect ENTER/0x23, CastleChatGuard1 1/2/3/5/alerts, StandFiddle 1/3/0xc | as cited in the port | Match. | - |

## Tests run

- `nf-game --lib guard_idle_tests`: 3/3 pass; all 3 fail on the old code (checked with the old
  drone.rs and the same tests).
- walkreal_0700001b_live: 16 pass, 3 red (the three `walk_arrival_to_drakes_defeat_on_real_health*`
  walks: Bond dies at the console phase, every recorded hit from the skin-0x78 astronauts, none from
  #140, so it is the moved stream; not re-tuned).
- fix_finale_live 5/5, walkreal_07000005_live 17/17, walkreal_07000002_live 5/5.

## The 0700001b real-health walks (follow-up)

The three `walk_arrival_to_drakes_defeat_on_real_health*` walks miss console 1. The cause is the moved
stream, not a port bug. Evidence, from the same build with only the Idle → SpaceDrake redirect toggled
by an env switch:

- No round ever reaches #140 in the new run (a counter on SpaceDrake's swallow arm stayed at 0), so he
  does not soak or block the console shots.
- In the old run #140 sits in Idle (0x04) from f49, never sees Bond (`seen` false, alertness 0), and is
  first touched at f8447 (a blast → 0x54). The two runs already latch the first console at different
  frames (3031 vs 3007), well before that. The only thing his Idle does before f8447 is the
  stand-idle and idle-timeout Rand draws (`SetStandIdleAnim` draws only for state 4 [M 0x13ca68:27-42];
  SpaceDrake 0xc2 takes the no-draw arm). Those draws come out of the shared stream that the
  astronauts' fire rolls also use.
- The old run's later contact is itself not game-true: a grenade staggered #140 into 0x54 at f8447
  and a second blast killed him at f12867. SpaceDrake has no case 9 and Global none either
  [M 0x16dee0 switch; 0x15b830], so in the game blasts do nothing to him before the fight gate.

The walks need a re-pin on the new stream. Nothing to fix in the change.
