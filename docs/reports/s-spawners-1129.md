# Spawner audit (s/spawners-1129)

STREAM: yes. One fix changes how many `Rand_Rand` draws a spawner makes in a tick where the
picked spot is in Bond's view (fewer draws than before).

Scope: `DroneSpawner_Create` 0x1378d0, `DroneSpawner_Init` 0x137aa0, `DroneSpawner_SpawnDrone`
0x137cb0, `DroneSpawner_Control` 0x137e68, `DroneSpawner_Delete` 0x13a338,
`DroneSpawner_DroneDelete` 0x13a3b8, `NDrone2_SetupGroups` 0x149ca0, `Drone_PositionVisible`
0x13a7a0, `DroneVision_LineOfSightToObject` 0x178390, `NDrone2_CreateObj` 0x14d7c8,
`NDrone2_PostLoad_Init` 0x14d890 (the spawn's init chain). Port: crates/nf-game/src/spawners.rs,
the spawner arm of `Drones::tick` and `Drones::attach_level` in crates/nf-game/src/drone.rs.

## Every spawner on every SP level [D]

`Level::parse` over the 07*.bin main maps, placement kind 0xF1. Params: p0 mode, p1 group,
p2 max alive (0 = template count), p3 waves (0 = 32000), p4 start ch, p5 stop ch, p6 done ch,
p7 kill ch, p8 min distance (0 = 10). Templates = kind-0x0F placements whose p4 equals the
group and whose p2 (minimum difficulty) passes, counted for difficulty 1/2/3.

| level | # | mode | grp | max | waves | start | stop | done | kill | min | templates 1/2/3 |
|---|---|---|---|---|---|---|---|---|---|---|---|
| 01 | 297 | 2 | 1 | 2 | 1 | 0b | - | - | - | 3 | 5/5/5 |
| 05 | 266 | 2 | 1 | 1 | 1 | - | - | - | - | 10 | 2/2/2 |
| 05 | 268 | 2 | 2 | 0 | 1 | 22 | - | - | 43 | 4 | 2/2/2 |
| 06 | 730 | 2 | 1 | 1 | 1 | 12 | - | - | - | 10 | 2/2/2 |
| 06 | 733 | 3 | 2 | 1 | 1 | 12 | - | - | - | 10 | 2/2/2 |
| 06 | 734 | 2 | 3 | 1 | 1 | 12 | - | - | - | 10 | 2/2/2 |
| 06 | 735 | 2 | 4 | 2 | 1 | 37 | - | - | - | 5 | 2/2/2 |
| 08 | 266 | 2 | 4 | 0 | 2 | 2c | - | - | - | 10 | 2/2/2 |
| 08 | 267 | 2 | 3 | 0 | 2 | 2c | - | - | - | 10 | 2/2/2 |
| 08 | 268 | 3 | 1 | 4 | 1 | 49 | - | - | - | 0 | 8/8/8 |
| 08 | 269 | 3 | 2 | 2 | 1 | 2a | - | - | - | 0 | 3/3/3 |
| 08 | 271 | 2 | 5 | 0 | 1 | 2c | - | - | - | 5 | 2/2/2 |
| 0a | 691 | 2 | 1 | 1 | 1 | 83 | - | - | - | 3 | 2/2/2 |
| 0a | 692 | 2 | 2 | 1 | 1 | 84 | - | - | - | 3 | 4/4/4 |
| 0a | 697 | 2 | 3 | 1 | 1 | 85 | - | - | - | 3 | 7/7/7 |
| 0a | 698 | 2 | 4 | 1 | 1 | 86 | - | - | - | 3 | 2/2/2 |
| 0a | 705 | 2 | 5 | 1 | 1 | 87 | - | - | - | 3 | 2/2/2 |
| 0a | 709 | 2 | 6 | 1 | 1 | 88 | - | - | - | 3 | 3/3/3 |
| 0b | 267 | 2 | 2 | 2 | 1 | 56 | - | - | 57 | 3 | 4/4/4 |
| 0b | 268 | 2 | 3 | 6 | 1 | 57 | - | - | - | 3 | 6/6/6 |
| 0c | 62 | 2 | 3 | 4 | 1 | 06 | - | - | - | 10 | 8/8/8 |
| 0c | 264 | 2 | 1 | 0 | 1 | - | - | - | 04 | 10 | 3/3/3 |
| 0c | 279 | 2 | 4 | 4 | 1 | 04 | - | - | - | 10 | 10/10/10 |
| 0c | 280 | 2 | 5 | 2 | 4 | 04 | - | - | - | 10 | 0/0/0 (deleted by Init) |
| 0c | 340 | 2 | 6 | 2 | 1 | - | - | - | - | 10 | 4/4/4 |
| 0c | 407 | 2 | 2 | 4 | 1 | 1b | - | - | - | 10 | 8/8/8 |
| 0d | 236 | 2 | 2 | 6 | 1 | 01 | - | - | - | 10 | 9/9/9 |
| 0d | 261 | 2 | 6 | 6 | 3 | 05 | - | 27 | - | 5 | 5/5/5 |
| 0d | 263 | 2 | 4 | 0 | 1 | 07 | - | - | - | 10 | 2/6/6 |
| 0d | 362 | 2 | 5 | 4 | 1 | 2d | - | 07 | - | 10 | 6/6/6 |
| 0d | 395 | 2 | 7 | 3 | 1 | 01 | - | - | - | 5 | 5/5/5 |
| 0d | 553 | 2 | 8 | 3 | 3 | 58 | - | - | - | 5 | 3/3/3 |
| 11 | 184 | 3 | 1 | 2 | 2 | 15 | 16 | - | 1d | 10 | 0/4/4 |
| 11 | 220 | 3 | 2 | 2 | 1 | 35 | - | - | 1d | 10 | 2/2/2 |
| 11 | 240 | 3 | 3 | 2 | 1 | 38 | - | - | 1d | 10 | 0/2/2 |
| 11 | 259 | 3 | 4 | 1 | 1 | - | - | - | 35 | 0 | 1/1/1 |
| 11 | 277 | 3 | 5 | 1 | 1 | 0c | - | - | 12 | 5 | 0/1/1 |
| 11 | 278 | 3 | 6 | 1 | 1 | 0d | - | - | 15 | 10 | 1/1/1 |
| 11 | 287 | 3 | 7 | 1 | 1 | - | - | - | 38 | 1 | 1/1/1 |
| 12 | 647 | 3 | 1 | 2 | 5 | 08 | - | - | - | 7 | 0/2/2 |
| 12 | 716 | 2 | 2 | 1 | 1 | - | - | - | 06 | 0 | 1/1/1 |
| 12 | 717 | 2 | 3 | 1 | 1 | 06 | - | - | 04 | 0 | 1/1/1 |
| 12 | 748 | 2 | 20 | 1 | 1 | - | - | - | 01 | 10 | 1/1/1 |
| 12 | 774 | 3 | 9 | 2 | 1 | 21 | - | - | - | 3 | 0/2/2 |
| 13 | 57 | 3 | 2 | 2 | 3 | 29 | - | - | - | 10 | 0/1/2 |
| 13 | 61 | 3 | 1 | 4 | 0 | 2a | - | - | - | 14 | 4/4/4 |
| 14 | 273 | 2 | 1 | 0 | 1 | 0b | - | - | a0 | 1 | 2/3/3 |
| 14 | 282 | 2 | 2 | 1 | 1 | 0e | - | - | 02 | 1 | 2/2/2 |
| 14 | 298 | 2 | 3 | 0 | 1 | 0e | - | - | 02 | 1 | 2/2/2 |
| 14 | 369 | 2 | 6 | 1 | 1 | 01 | - | - | a0 | 1 | 2/2/2 |
| 14 | 372 | 2 | 7 | 0 | 1 | 02 | - | - | a0 | 1 | 4/4/4 |
| 14 | 380 | 2 | 8 | 0 | 1 | 03 | - | - | a0 | 1 | 2/2/2 |
| 14 | 394 | 2 | 9 | 2 | 4 | 8c | - | - | 13 | 1 | 2/3/4 |
| 14 | 446 | 2 | 10 | 2 | 3 | 09 | - | - | 0d | 1 | 1/3/4 |
| 14 | 477 | 2 | 12 | 2 | 0 | 29 | 54 | - | - | 10 | 2/2/6 |
| 14 | 705 | 2 | 5 | 0 | 1 | 0a | - | - | a0 | 1 | 5/6/6 |
| 14 | 1007 | 2 | 13 | 7 | 1 | 8c | 65 | - | 13 | 1 | 4/5/7 |
| 14 | 1018 | 2 | 14 | 4 | 1 | 09 | - | - | 0d | 1 | 2/4/4 |
| 14 | 1019 | 2 | 15 | 7 | 1 | 13 | - | - | 29 | 1 | 4/6/7 |
| 14 | 1020 | 2 | 16 | 6 | 1 | 0d | 54 | - | - | 0 | 2/5/6 |
| 15 | 388 | 3 | 1 | 2 | 1 | f6 | - | - | - | 1 | 2/2/2 |
| 16 | 254 | 2 | 1 | 0 | 1 | 8e | - | - | 15 | 1 | 6/6/6 |
| 16 | 257 | 2 | 6 | 0 | 1 | f0 | - | - | f1 | 1 | 4/4/4 |
| 16 | 293 | 2 | 7 | 0 | 1 | f2 | - | - | - | 1 | 4/4/4 |
| 16 | 343 | 2 | 2 | 1 | 0 | 33 | - | - | 34 | 1 | 1/1/1 |
| 1b | 163 | 2 | 1 | 0 | 1 | 73 | - | c2 | - | 0 | 2/2/2 |
| 1b | 165 | 2 | 2 | 3 | 1 | 74 | - | - | - | 0 | 3/3/3 |
| 1b | 170 | 2 | 3 | 3 | 1 | 75 | - | - | - | 0 | 3/3/3 |
| 1b | 173 | 2 | 4 | 3 | 1 | 76 | - | - | - | 0 | 3/3/3 |
| 1b | 177 | 2 | 5 | 3 | 1 | 77 | - | - | - | 0 | 3/3/3 |
| 1b | 181 | 2 | 6 | 4 | 1 | 78 | - | - | - | 0 | 4/4/4 |
| 1b | 187 | 2 | 7 | 1 | 1 | 0a | - | - | - | 0 | 1/1/1 |
| 1b | 188 | 2 | 0 | 1 | 1 | - | - | - | 0a | 0 | group 0: Control returns |
| 4a | 227 | 2 | 1 | 2 | 1 | 1c | - | - | 18 | 0 | 5/5/5 |
| 4a | 233 | 2 | 2 | 2 | 1 | 17 | - | - | 19 | 0 | 5/5/5 |
| 4a | 240 | 2 | 3 | 2 | 1 | 18 | - | - | 1a | 0 | 5/5/5 |
| 4a | 248 | 2 | 4 | 2 | 1 | 19 | - | - | 1b | 0 | 5/5/5 |
| 4a | 255 | 2 | 5 | 2 | 1 | 1a | - | - | - | 0 | 5/5/5 |
| 4a | 261 | 2 | 6 | 2 | 1 | 1b | - | - | - | 0 | 5/5/5 |

No level has two spawners on one group (`DAT_00298e9c[group]` keeps only the last one, and
`NDrone2_SetupGroups` 0x149ca0 only inits groups 0..30; the highest SP group is 20). No mode-3
spawner sits on 0c or 0d, so the mode-3 re-arm stinger (0x137e68:191-200) never plays in SP.
Spawners with no start channel start with screening off (+0x1F set at Init): 05 #266, 0c
#264/#340, 11 #259/#287, 12 #716/#748.

## Divergence table

| function | address | port | difference | visible? | fixed? |
|---|---|---|---|---|---|
| DroneSpawner_Control slot walk | 0x137e68:212-232 | spawners.rs `update` | A visible-spot abort ends the tick's slot walk in the game: `Drone_PositionVisible`'s ray (`DroneVision_LineOfSightToObject` 0x178390:19) bumps `DAT_00299092` and Control returns when it moved. The port tried every other empty slot with fresh draws, so it could bring in a guard at a hidden spot the same tick, and drew more. The old comment said the counter never moves there. | slight (spawn timing; stream) | yes |
| Drone_PositionVisible counter bump | 0x178390:19 | drone.rs `drone_position_visible` | The spawner's ray bumps the shared LOS counter `los_probes` in the game; the port does not bump it from this probe. The port's other counter readers snapshot at their own entry, so no reader sees the difference today. | no | no |
| DroneSpawner_Control kill cleanup | 0x137e68:235-288 | spawners.rs kill-latch arm | The game removes every non-null slot, corpses included (no alive test on this path); the port skips dead guards. Only guards that died since the spawner's last tick still hold a slot, so on the latch tick the game removes those corpses at once and the port leaves them. | barely (one-tick window) | no |
| SpawnDrone success vs port body pool | 0x137cb0:58-81 | drone.rs spawner arm `free(i)` | The game's spawn always gets an object. The port needs a free draw body when the template's earlier guard is still present (alive or a corpse not yet gone); the pool holds 3 per skin (scene.rs NPC_POOL). When it is empty the attempt fails and retries next tick with a new draw. Multi-wave spawners (0d #261, 0d #553, 12 #647, 13 #57, 14 #394/#446/#477) can wait on corpses fading. | possible (late reinforcements) | no (draw-side limit) |
| SpawnDrone spot | 0x137cb0:28-43 | drone.rs `spot` | The game measures and ray-tests the record's raw placement position (+0xC10); the port uses the template's floor-snapped load position. | no (sub-unit) | no |
| Spawn init chain timing | 0x14d890 / 0x175838 | drone.rs `started = false` | The game runs `PostLoad_Init` (DefaultInit, FindOpponent, SM_InitObject) inside the spawner's tick; the port runs the sight draws there and the state ENTER on the guard's first own tick. The draw count matches; only the interleaving with later objects in the same frame can differ. | no | no |

Checked equal (no difference): Create's field copies and the defaults (waves 0 → 32000, min 0
→ 10.0); Init's max clamp to the census count, the +0x1F rule, the template removal, and the
deletion when no template passes the difficulty gate; Control's early-outs, the p7 latch, the p4
one-shot, the p5 stop (pause when latched, delete otherwise), the alive scan (class 2, not
removed, no 0x600 dead flags, health > 0), the waves-exhausted done write and its wait, the wave
rollover, the mode 2 and mode 3 arms and the cleanup's level split; SpawnDrone's draw over the
template count, the usable walk, the distance screen and the visibility abort, the
`Rand_Rand(10000)` stamp, and the DefaultInit sight re-roll draws (0x14b300:380-461).

## Tests

- nf-game `spawners::tests::a_visible_spot_ends_the_ticks_slot_walk`: fails on the old code
  (two draws, a spawn at the second slot), passes on the new.
- Walk binaries run, all green: walkreal_0700000d_live (2 passed, 2 ignored), walkreal_07000014_live (9 passed, 1 ignored), walkreal_0700004a_live (4), walkreal_0700001b_live (19), fix_finale_live (5). None went red.
