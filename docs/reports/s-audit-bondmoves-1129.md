# Audit: the Bond moves (007 bonus), 11-29

Result: no difference a player could notice was found. No code changed. One code-level divergence
(not visible) and one disc oddity are recorded below for the queue.

## Award path [M]

- `Trigger_Calc` 0x1b1900:12-17: every tick, channels 0x65..=0x6E that read non-zero call
  `PlrStat_DoneBondMoment(0, ch)`.
- `PlrStat_DoneBondMoment` 0x199448: `slot < 8`; SP gate `Mission_Status()` in {0,1} (2 = failed,
  3 = dead, 6 = complete all refuse); only when `BondMoments[ch-0x65] == 0`: flag = 1,
  `PlrMissionStats+0x20 += 1`, `glb_blokes[0]+0x948 = 200` (the HUD 007 flash). Counts once per id.
- `HUD_UpdateHealthPane` 0x19b9c8:232-260: the flash counts down by FRAME_RATE_MUL per update; the
  sprite bounces while the timer is above 100, sits still below, hides at 0.
- The sting is level data: a SoundTrigger (0xF9) whose ON channel is the bond channel.
- Score page: row 0 of the `ScoringTable` entry for the mission's base map (count = target).
- The flags and the count carry across a mission's parts (`Player_RamSave`/`RamLoad`), reset only on
  a base-map `Mission_Init` (`PlrStat_ResetForMission` 0x1993a0).

## Per-mission targets [L ee_start_05, the port's SCORING_TABLE / SCORE_TARGETS]

Exchange 2, Double Cross 2, Night Shift 2, Chain Reaction 2, Phoenix Fire 2, Countdown 1,
Equinox 0 (the driving entries have their own rows). The bond ids are distinct within each mission,
so the carry never collides.

## Every Bond-move trigger [D] and the port check

| Level | Id | What the player does [D] | Raised by | Chime | Port check |
|---|---|---|---|---|---|
| 02 | 101 | the two stacked plates in order | SEQ #396 (TouchOnce #500 ch61, #501 ch62) | #435 333 | probe: awards (the plates overlap the body, order not separable headless) |
| 02 | 102 | reach three spots before the #389 spot (it locks them via ch129) | AND #388 (TouchOnce #385-387) | #436 333 | probe: awards |
| 02 | 106 | stand in zone #402 when guard #443 dies (death ch 138) | SEQ #403 | #434 333 | writers present; headless shot moved Bond out of the zone, unproven end to end |
| 02 | 103 | stand in zone #404 when guard #458 dies (ch 140) | SEQ #405 | #437 335 | writers present; probe shot missed, unproven |
| 03 | 104 | stand in zone #471 when guard #399 dies (ch 132) | SEQ #472 | #490 333 | probe: SEQ out rose 1 tick after the death channel; no award because the probe run had already failed the mission (status 2), which the game also refuses |
| 03 | 105 | zone #473 when guard #390 dies (ch 134) | SEQ #474 | #491 333 | writers present, unproven |
| 05 | 101 | the truck ride park | AND #316 | #82 331 | bond_moves_live (passes) |
| 05 | 105 | the four courtyard plates #311-314 | AND #80 | #81 332 | probe: awards |
| 06 | 103 | cut the group-0 wires of fusebox #747 with the laser before any group-1 wire (a group-1 cut zeroes +0x5C) | FuseBox_Update 0x1adfe8 | #712 331 | wires register at load (probe); cut path covered by fusebox_06_live |
| 07 | 102 | AND #430 of ch 76/77/78 | none found | none (0xF9 #447 has id 0xffff) | no writer of 76/77/78 in 07000007, 07F00007 or 07800007 placements or scripts; looks unreachable in the game too, unproven |
| 08 | 104 | the three plates #99-101 | AND #102 | #106 333 | probe: awards |
| 0a | 103 | plates #752, #753, #754 in that order | SEQ #755 | #756 333 | probe: awards in order, refuses reverse order (matches the 0x1b1e04 time test) |
| 0b | 101 | reach #357 without standing in the ch-13 zones #270-277 (lock) | TouchOnce #357 | #288 333 | probe: awards |
| 0b | 102 | shoot down copter #328 | Copter_Update death arm, +0x72 | none | copter.rs ports the death write |
| 0c | 101 | sniper tower plate | TouchOnce #478 | #541 333 | probe: awards |
| 0c | 102 | plate #476 | Touch #476 | #563 330 | probe: awards |
| 0d | 103 | ride the shipping crane (plate on the gantry) | script 060009ef stream 2 TouchOnce | #516 333 | covered by interactables_0700000d_live |
| 11 | 102 | fall through the vent plate into the storeroom | TouchOnce #235 | #286 331 | covered by interactables_07000011_live |
| 12 | 101 | shoot down copter #707 | Copter_Update death arm | #747 333 | copter.rs ports it |
| 14 | 101 | cut fuseboxes #833, #291, #919 (ch 209, 34, 111) | AND #324 | #325 331 | the five boxes and their wires exist (probe) |

Levels with no bond writer: 01, 04, 09, 13, 15, 16, 1b (1b's targets are 0), 4a.

## Divergence table

| Function | Address | Port | Difference | Visible? | Fixed? |
|---|---|---|---|---|---|
| Trigger_Update case 4 (SEQ) | 0x1b1a78, disasm 0x1b1d94-0x1b1e94 | triggers.rs `kind::SEQ_AND` | the port deletes a SEQ trigger whose out is 0x65..0x6E once it fires (latching the channel); the game's case 4 has no delete, only case 3 (AND) does, so a SEQ out drops when its inputs drop | no: every bond SEQ's chime is one-shot, and those with keep 0 (0a #756) have latched TouchOnce inputs | no |
| Trigger_Calc award point | 0x1b1900:12-17 | drone.rs end-of-tick fold | the port awards at the end of the tick that raised the channel, the game at the next frame's Trigger_Calc | no (one tick) | no |
| PlrStat_DoneBondMoment | 0x199448 | progress.rs | the port bounds the index to 10; the game has no bound (only called with 0x65..0x6E) | no | no |
| HUD flash | 0x19b9c8:232-260 | scene.rs hud_tick + hud.rs | matches (200 on a new moment, -1 per tick, none for moments carried in) | n/a | n/a |

## Unproven

- Whether 07's 76/77/78 have a writer outside the level data (a code table): the decompile has no
  constant index write to those channels.
- The 02/03 "kill the guard while standing in the zone" moves were not driven to an award headless.
