# Audit: objectives and mission flow (s/audit-objectives-1129)

Scope: objective records, completion and fail conditions, the objective and mission banners, the
end-of-mission score and medals, the Bond moves tally, the pause SCORE tab and the level hand-offs.
Every function below was read in the decompile and compared with its port counterpart in full.
No change here moves the shared random stream.

## Fixed

1. Pause SCORE tab, Health Remaining: the Current column showed a fixed 100. The game prints the
   row-6 value `fptoui(PlrMissionStats+0x1C)` there and the literal 100 only in the Target column
   [M C_GCPAUSE_Handler 0x204408: row+0x80 to cell 0x80001, "100" to cell 0x80002].
2. Pause SCORE tab, Accuracy Rating: the port rounded `hits / fired * 100`; the game's row-5 value is
   the integer `hits * 100 / fired` (truncated) [M PlrStat_GetScore 0x1984b0:74-78], printed "%d".
   2 of 3 now reads 66, not 67. Pause SCORE Time now rounds to the nearest second as
   `Timer_Seconds2String` does (`fptoui(t * 0.01 + 0.5)`) [M 0x1deaa8].
3. `PlrStat_LogShotHitScenery` clamps the enemy-hit count to the fired count after its decrement
   [M 0x198408:21-24]; the port only decremented, so a blast that hit several enemies off one round
   could leave the accuracy above 100.
4. "Mission Fail" banner life: `Mission_Update` case 2 gives `Text_AddMsg` VIDEO_FRAME_RATE*4 = 240
   ticks [M 0x182c60 disasm 0x182dac-0x182dc8; L ee_start_05 VIDEO_FRAME_RATE = 60]; 300 is the
   case's TimeOut before the fail menu. The port showed the banner for 300, so it never cleared before
   the menu. It now clears a second before.

## Divergence table

| Function | Address | Port | Difference | Visible? | Fixed? |
|---|---|---|---|---|---|
| Mission_Init | 0x182270 | nf-game mission.rs `init` | FailLabel init: game 0xffffffff (`_heap_size` = -1), port 0; the HUD treats 0 as none | no | no |
| Mission_Init | 0x182270 | mission.rs | record modes, channel resets, warm/cold BaseMap: match | - | - |
| Mission_NumVisObjectives / ObjectiveState | 0x182540 / 0x182630 | mission.rs `vis_walk` | match | - | - |
| Mission_MonitorObjectives | 0x1827d8 | mission.rs `monitor` | success AND is a BITWISE byte AND of the raw channel values (`and a0,a0,a1` at 0x1828c0): a condition channel holding an even non-zero value blocks success in the game; port uses `!= 0`. No census of even values on objective channels was made | unproven | no |
| Mission_MonitorObjectives | 0x1827d8 | mission.rs | game also calls Music_Event(8,1) on the success tick inside the monitor; port fires it once from the event | no | no |
| Mission_Update case 1 | 0x182c60 | drone.rs mission latch | fail music Music_Event(7,1) fires on the ch-99 tick in the game, one tick later in the port (on the case-2 event) | no | no |
| Mission_Update case 2 | 0x182c60 | scene.rs event drain | Mission Fail message life 300 vs 240 | yes | yes |
| Mission_Update case 6/4/7 | 0x182c60 | mission.rs | LevelToEndTo table, timeouts 240/1, pause: match | - | - |
| Mission_Update death arm | 0x182c60 | death.rs | `Player_SetHealth(0, players+0xe0)` not traced further | unproven | no |
| PlrStat_GetScore | 0x1984b0 | progress.rs `get_score` | rows, ceil epsilon, row 4/7/8 arms, difficulty, commit, status-6 wipe: match. Row 7 over-par divides target by (secs/count) in float where the port multiplies first; can differ by 1 point at the epsilon only | no | no |
| PlrStat_LogShotHitScenery | 0x198408 | progress.rs | missing hits clamp | yes (accuracy > 100) | yes |
| PlrStat_Log* (others), DoneBondMoment, ResetForMission, OkToUpdate | 0x1993a0-0x1999e0 | progress.rs | match (the +0x948 HUD flash is the view's) | - | - |
| C_GCPAUSE_Handler SCORE tab | 0x204408 | nf-view lib.rs `mission_end_stats`, menu.rs page 3 | health current fixed 100; accuracy rounded; time truncated | yes | yes |
| Timer_Seconds2String | 0x1deaa8 | menu.rs `time_s` | game prints hours when non-zero (args not recovered by the decompile); port prints minutes past 59 | only past one hour | no |
| P_NFSTATS_Handler | 0x209938 | menu.rs `mission_stats` | reads score rows; not re-audited row by row here | - | - |
| P_ENDMISSION_Handler | 0x216618 | death.rs | Restart / Restart mission / Quit routing: match | - | - |
| DroneFunc_SetMissionFailReason | 0x13e560 | ally.rs | match; reason 0x10 assumes the nearest switch writes 0x61 [S] | - | - |
| NDrone2_DSTATE_FailMission | 0x173f68 | drone.rs | reason 0 → ch 99: match | - | - |

## Unproven / for a live check

- Whether any shipped objective condition channel is ever written with an even non-zero value
  (the bitwise AND above). A trigger/use-object census over every level would settle it.
