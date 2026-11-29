# s/audit-senses-1129: guard senses and alarms against ACTION.ELF

**RNG: this branch can move the shared random stream** on levels where the alarm channel 0x96
rises while a guard is still playing his start script (he now finishes the script before the
alarm takes him, so the draws behind his combat land later). No walk was re-tuned.

Scope: sight cones and ranges, hearing (gunfire, impacts, footsteps), guards alerting guards,
the alarm channel and its rebroadcast, alarm panels, security cameras (sensors), the stealth
fail paths. Entry points: `DroneVision_*` 0x175af0..0x178520, `Sound_Alertness` 0x1ddc48,
`DroneFunc_HandleSoundAlerts` 0x148a30, `Drone_InitComms` 0x139520, `Drone_SM_RouteMsg`
0x172128, the HeardNoise / RunToAlarm / PressAlarm / DonePressAlarm DSTATEs, `Sensor_Update`
0x1af618, `DroneFunc_SetMissionFailReason` 0x13e560, `DroneFunc_CheckAlarmRaised` 0x1453a8.

## Fixed

1. **The alarm rebroadcast skips guards that are playing a script** [M]. `Drone_InitComms`
   0x139520:255-260 sends msg 0x1e every 30 frames while ch 0x96 is on through
   `Drone_Message(0, 0x1e, 0, 0)` → `Drone_SM_BroadcastMsg` 0x175aa8 (receiver 0, delay 0) →
   `Drone_SM_RouteMsg` 0x172128. Its receiver-0 walk skips any drone in state 1 (WaitSwitch),
   3 (PlayScript), 0xf (HostageDead), 0x47 (Dead) or 0x48 (Fade) [M 0x172128:107-142]. The port
   sent the alarm to every present, enabled drone, and its PlayScript arm put a scripted guard
   straight into Attack. Now a guard keeps playing his script when the alarm sounds and takes
   the next rebroadcast once the script ends. Code: `Drones::broadcast_reaches` (drone.rs) used
   by the alarm loop. Test: `alarm_broadcast_skips_scripts_live` (07000003: the two
   start-script 0x060005e6 guards in PlayScript at tick 120 stay in PlayScript on the alarm
   tick, and both leave it within 20 s). It fails on the old code (guard 12 went to 0x5a on the
   first alarm frame) and passes on the new.

## Divergence table

| Function | Address | Port location | Difference | Visible? | Fixed? |
|---|---|---|---|---|---|
| `Drone_SM_RouteMsg` broadcast walk (alarm) | 0x172128:107-142 | drone.rs alarm loop in `Drones::tick` | port delivered msg 0x1e to drones in states 1/3/0xf/0x47/0x48 | yes: scripted guards broke off their scripts on the alarm | yes |
| `Drone_SM_RouteMsg` broadcast walk (alarm) | 0x172128:107-142 | same loop | the game does not filter on the enabled bit (+0x4f8 & 0x100); the port still skips disabled drones. A disabled guard outside state 1 would get the alarm in the game and attack once enabled | unproven: needs a level where a guard is disabled outside WaitSwitch while ch 0x96 rises | no (kept, recorded) |
| `Drone_InitComms` alarm gate | 0x139520:255 | same | game fires only when `DAT_0029aa88 + 0x1e < frame` with the stamp starting at 0, so no broadcast in the first 30 frames; port fires at once | no (ch 0x96 is never on in the first 30 frames of a level) | no |
| `Drone_SM_BroadcastMsg` shout/scream (0x11/0x12) | 0x175aa8, 0x145e28 | `pending_shout` drain | already a documented deviation in the code (same tick, flat 20 u, the state skip not applied); `ShoutFromOtherDrone` 0x177a30 returns 0 so the game's scream moves nobody | yes, but documented and kept on purpose for the party guests | no |
| `DroneVision_LogSeenOpponent` | 0x1780a8 (disasm 0x178144-0x178184) | drone.rs sight pass, `detected_logged` | on 07000007 the game counts the detection only while Bond's weapon class is 2..0x46 or 0x6a..0x71; the port also counts classes 0 and 1. Also team > 3 is counted by the game, not by the port | no: Bond's no-weapon class is 0x47 (fists), handled the same in both; no team > 3 drone found | no |
| `DroneVision_HaveOpponentSight` prop 0x55 arm | 0x175ef0:96-99 | not ported | `SetMissionFailReason(10)` on the first sighting for prop 0x55 (the MissionFailer mode) | no: no drone placement on any level sets prop 0x55 in either behaviour block [D census over `dev::LEVELS`] | no |
| `DroneVision_HaveOpponentSight` mode-4 self-msgs | 0x175ef0:87-89 | drone.rs sight pass | the 0xf self-msg and the 8 s delayed msg 10 are not sent (the music event is) | unproven | no |
| `NDrone2_DSTATE_HeardNoise` ENTER | 0x173be8 | drone.rs `(HEARD_NOISE, ENTER)` | `Drone_AlertStatusSet(1)` not called | no: the status byte is read only by the facial anims | no |
| `DroneFunc_HandleSoundAlerts` | 0x148a30:63 | drone.rs sound pass | the game drops a sound whose position has no cel (`build_FindCel` 0); the port keeps it | no: sounds come from in-world positions | no |
| `DroneVision_OpponentVisibility` | 0x175af0 | `Drone::visibility_formula` | sight range 0 divides by zero in the game; port returns 0 | no | no |

Checked and matching (no player-visible difference found): `DroneVision_CanSeeObjectFrom`
0x176f18, `OpponentVisibility` 0x175af0 (range × (2·alert+1), the 22.5° pad, the sine
fall-off, the AI-volume factor gate), `ObjectVisibility` 0x1781a8, `SeekOpponentLOS` 0x175cb8,
`ProcessDroneSight` 0x176a28 (the 15-frame wait, the < 0.7 store, the round robin),
`HaveOpponentSight` 0x175ef0 (reaction gate, the 0x3c bit, mode-4 music), `EnemyLookForOpponent`
0x177ed0 (PlayScript full-alert gate, team-3 rule with the 09/0a exception, 0.66 / prop 0x51,
cover and run-past refusals), `EnemyAlerts` 0x177c18, `AlertSound` 0x177800 (prop 0x1f,
0x400000 deaf bit, 50 u, 0c/0d voice 5/6, 14's state 0x1b, the mode rows, 0.2 / 0.66),
`ShoutFromOtherDrone` 0x177a30 (returns 0), `FindAlertedDrones` 0x1767d0,
`DetermineAlertCheck` 0x1766f8, `ConsiderAlerted` 0x176250, `DroneCanSeeDrone` 0x1760b0,
`Sound_Alertness` 0x1ddc48 (inner/outer fall-off, id 0x248, ids 0x11c/0x11d on 09/0a),
`Sound_ZeroAlertness` 0x1de2a8, footsteps (`AnimObjectUpdate` 0x1befd8 and `Effect_Player`
0x1cec48 set alertness 0: guards never hear Bond's steps, same in the port),
`HeardNoiseAware` 0x16af20, `HeardNoiseSuspect` 0x16b0e0, `HeardNoiseTalk` 0x149920,
`NewSightTalk` 0x13f420, `RunToAlarm` 0x1736f8, `PressAlarm` 0x168ea8, `DonePressAlarm`
0x1737d0, `CheckAlarmRaised` 0x1453a8, `SetMissionFailReason` 0x13e560, `Sensor_Update`
0x1af618 (sweep, 31-tick alert, 2 s trip, 61-tick loss, beeps, hum, disable channel).

## Tests run

- `alarm_broadcast_skips_scripts_live`: new, fails on the old code, passes.
- `fix_searchlight_alarm_live` 2/2, `fix_searchlights_guards_live` 2/2: pass.
- walkreal 07000003 7/7 (3 probes ignored), 07000006 8/8 (1 ignored as before), 07000014 9/9
  (1 ignored as before): pass, no re-tune.
- `nf-game --lib alarm`: 10/10 pass.

## Unproven / open

- Whether the game delivers the alarm to a disabled guard outside WaitSwitch (row 2) changes
  anything a player sees on a shipped level.
- Which writer raises ch 0x96 on 07000014 in real play (the level audit lists it as a live check).
