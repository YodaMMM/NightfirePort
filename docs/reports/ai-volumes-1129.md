# AI volumes and zones (s/ai-volumes-1129)

STREAM: yes, on paper only. The fix changes what an ally (team 2) sees, which can change its state picks and the shared random stream on levels with an ally and shadow boxes (02, 08, 16). walkreal 02, 08 and 16 results are listed below.

## The system [M]

`Drone_AIVolume_Create` 0x1376c0 (placements 0xF5 and 0xF8 through `parsemap_create_dynamic_objects` 0x1d04f0:496-503, gated on `param_7`: `ResetMap_Load` 0x1d6360:146 passes 1, the template pass `parsemap_parsemap` 0x1d1cf0:65 passes 0; plus `Script_CreateEntity` 0x1d8968's 0xF5 arm) makes a class-0x3E box and adds it to `AIBoxList` 0x2706c8. Node fields: `+0x10` half-extents (|glist max - min| / 2 x the scale triple), `+0x20` factor = p0 x 0.01, `+0x24` kind from p1 (0 -> 0, 1 -> 2, 2 -> 1, 4 -> 3, 3 and anything else: not written), `+0x26/+0x28/+0x2c` p4/p2/p3 copies. On 07000005, or for p1 = 4, the rotation z is negated and the centre lifted 1.5 x scale y.

`AIBoxList` has exactly three readers in the decompile (grep of `AIBoxList` over every function):

| Reader | Address | Kind read | What it does in play |
|---|---|---|---|
| `Drone_ProcessOpponents` | 0x1390c0 | 0 | Bond's factor (product of the kind-0 boxes holding obj+0x30, x0.75 in substate 4 crouch) and each drone's `+0x22C` from its opponent's position |
| `Drone_VisibilityForPosition` (from `DroneVision_ProcessDroneSight` 0x176a28:92) | 0x13a1f8 | 0 | each sighted drone's own factor into `+0x52C`; its only reader (0x1390c0:50-52) is always overwritten, so it has no effect |
| `Drone_PointInAnyAIBox` (from `DroneMove_AstronautCombat` 0x154618:94) | 0x13a290 | 3 | zero-g astronaut strafe points must fall inside a kind-3 box (1b returns 1 on an empty list) |

`DroneVision_OpponentVisibility` 0x175af0 multiplies the sight value by `+0x22C` unless the drone has `+0x4FC` alert bits and `+0x50C` >= 1.0. A factor of 0 hides Bond completely outside the 2 u close probe.

No guard restrict area, no-go zone, cover volume, sniper zone, chase/attack gate or entry-alert reads this list. Kinds 1 and 2 have no reader. Those other systems (triggers, AI points, cover nodes) are separate classes and not part of this group.

## Divergence table

| Function | Address | Port | Difference | Visible? | Fixed? |
|---|---|---|---|---|---|
| Drone_ProcessOpponents | 0x1390c0:44-91 | drone.rs Drones::tick_inner | Port gave every drone Bond's factor. Game: a drone whose opponent is another drone or a copter takes the factor at THAT object's position, no crouch term; no opponent leaves `+0x22C` stale | Yes: an ally's sight of a guard in a shadow or lit box followed where Bond stood (Bond in a 0.25 box multiplied the ally's sight of every guard by 0.25) on 02, 08, 16 | Yes |
| Drone_ProcessOpponents | 0x1390c0:46 | same | A team-1 drone with no opponent pointer: game leaves `+0x22C` stale, port writes Bond's factor | No: the port's team 1 always targets Bond, and visibility is 0 without an opponent (0x175af0:20-23) | No |
| Drone_AIVolume_Create | 0x1376c0:100-116 | aivolume.rs build, scene.rs script drain | p1 = 3 or other values leave `+0x24` unwritten; port maps them to 0 | No: no volume on the disc has p1 outside {0, 4} [D] | No |
| Intersect_PointOOBox | 0x1e8ec0 | aivolume.rs AiVolume::contains | Game dots with the raw matrix rows, port normalises them | No: every row is unit length, including the 05 truck script volume over 1200 ticks [D probe] | No |
| Drone_VisibilityForPosition / +0x52C | 0x13a1f8, 0x176a28:92 | none | Port does not keep `+0x52C` | No: always overwritten before use | No |
| Drone_PointInAnyAIBox | 0x13a290:13-16 | drone.rs astronaut_move_pick | 1b with an empty list returns 1 | No: 1b has one kind-3 box | No |
| Drone_AIVolume_Delete | 0x13a1d0 | none | No volume is ever deleted in the port | Unproven: only the 05 truck script volume could be deleted (if its script deletes the stream entity); the port then keeps the last box | No |

Unproven: whether anything else reads class-0x3E objects by class rather than through `AIBoxList` (the flags `|0x30` at 0x1376c0:73 were not traced).

## Fix

`Drones::tick_inner` builds the `+0x22C` value per drone from its opponent pointer before the opponent refresh, as the game reads the pointer the previous control pass left: Bond -> Bond's factor, a drone or copter -> `visibility_factor` at its position, none on team 2 -> unchanged. Test `ai_volume_opponent_tests::an_ally_reads_its_target_guards_shadow_box_not_bonds` fails on the old code (left 1.0, right 0.5) and passes on the new.

## Every AI volume on every level [D]

From `Level::parse` over `nf_view::dev::LEVELS`, main map only (the other maps hold only the AI_ShadowVolume / AI_SoundVolume templates at the origin, which the template pass never creates). 07000005 also gets the truck script volume (0x06000A22 stream 2, glist 0x0200040C "AI-Invisible Box", factor 0, a hiding box that rides the truck). Centres are the raw placement translation (05 adds the 1.5 x scale-y lift). 0xF8 AI_SoundVolume is never placed in a main map. Levels with no row have no volume: 01, 04, 0b, 0d, 11, 12, 13, 15, 4a and the MP maps.

Port honours all of them [M]: kind 0 through `aivolume::visibility_factor` into `Drone::light` and `visibility_formula`, the kind 3 box through `astronaut_move_pick`.

| Level | # | Glist | Centre (x,y,z) | Half-extents | p0 -> factor | p1 -> kind | What it does |
|---|---|---|---|---|---|---|---|
| 07000002 | 350 | AI_ShadowVolume | -44.02,1.13,45.58 | 2.50, 6.00, 1.45 | 200 -> 2 | 0 -> 0 | lit area: Bond's visibility x2 |
| 07000002 | 351 | AI_ShadowVolume | -83.96,1.13,45.58 | 2.50, 6.00, 1.45 | 200 -> 2 | 0 -> 0 | lit area: Bond's visibility x2 |
| 07000002 | 352 | AI_ShadowVolume | -67.87,1.13,45.58 | 2.50, 6.00, 1.45 | 200 -> 2 | 0 -> 0 | lit area: Bond's visibility x2 |
| 07000002 | 353 | AI_ShadowVolume | -76.20,1.13,10.56 | 2.50, 6.00, 1.45 | 200 -> 2 | 0 -> 0 | lit area: Bond's visibility x2 |
| 07000002 | 354 | AI_ShadowVolume | -77.93,1.13,8.12 | 2.50, 6.00, 1.45 | 200 -> 2 | 0 -> 0 | lit area: Bond's visibility x2 |
| 07000002 | 355 | AI_ShadowVolume | -86.39,1.13,-19.46 | 2.50, 6.00, 1.45 | 200 -> 2 | 0 -> 0 | lit area: Bond's visibility x2 |
| 07000002 | 356 | AI_ShadowVolume | -86.39,1.13,-30.94 | 2.50, 6.00, 1.45 | 200 -> 2 | 0 -> 0 | lit area: Bond's visibility x2 |
| 07000002 | 357 | AI_ShadowVolume | -29.60,1.13,-29.71 | 2.50, 6.00, 1.45 | 200 -> 2 | 0 -> 0 | lit area: Bond's visibility x2 |
| 07000002 | 358 | AI_ShadowVolume | -41.38,1.13,-36.39 | 2.43, 6.00, 2.40 | 200 -> 2 | 0 -> 0 | lit area: Bond's visibility x2 |
| 07000002 | 359 | AI_ShadowVolume | -75.87,1.13,-20.60 | 3.62, 6.00, 3.48 | 200 -> 2 | 0 -> 0 | lit area: Bond's visibility x2 |
| 07000002 | 360 | AI_ShadowVolume | -69.15,1.13,-3.56 | 5.84, 6.00, 3.20 | 200 -> 2 | 0 -> 0 | lit area: Bond's visibility x2 |
| 07000002 | 361 | AI_ShadowVolume | -48.20,1.13,-1.89 | 5.84, 6.00, 3.20 | 200 -> 2 | 0 -> 0 | lit area: Bond's visibility x2 |
| 07000002 | 362 | AI_ShadowVolume | -82.82,1.13,18.79 | 4.01, 6.00, 3.17 | 200 -> 2 | 0 -> 0 | lit area: Bond's visibility x2 |
| 07000002 | 363 | AI_ShadowVolume | -23.52,1.13,-8.18 | 7.04, 6.00, 4.80 | 50 -> 0.5 | 0 -> 0 | shadow: Bond's visibility x0.5 |
| 07000002 | 364 | AI_ShadowVolume | -72.58,1.13,28.18 | 15.02, 6.00, 18.80 | 50 -> 0.5 | 0 -> 0 | shadow: Bond's visibility x0.5 |
| 07000002 | 365 | AI_ShadowVolume | -35.94,1.13,34.39 | 21.69, 6.00, 12.63 | 50 -> 0.5 | 0 -> 0 | shadow: Bond's visibility x0.5 |
| 07000002 | 366 | AI_ShadowVolume | -73.80,1.13,-15.03 | 13.47, 6.00, 23.74 | 50 -> 0.5 | 0 -> 0 | shadow: Bond's visibility x0.5 |
| 07000002 | 367 | AI_ShadowVolume | -45.42,1.13,-32.69 | 14.82, 6.00, 5.96 | 50 -> 0.5 | 0 -> 0 | shadow: Bond's visibility x0.5 |
| 07000002 | 368 | AI_ShadowVolume | -45.42,1.13,-6.95 | 14.82, 6.00, 6.56 | 50 -> 0.5 | 0 -> 0 | shadow: Bond's visibility x0.5 |
| 07000002 | 428 | AI_ShadowVolume | -26.00,1.13,42.64 | 1.58, 6.00, 1.64 | 200 -> 2 | 0 -> 0 | lit area: Bond's visibility x2 |
| 07000002 | 429 | AI_ShadowVolume | -23.44,1.13,43.50 | 0.47, 6.00, 0.70 | 200 -> 2 | 0 -> 0 | lit area: Bond's visibility x2 |
| 07000003 | 501 | AI_ShadowVolume | -8.19,9.26,-33.06 | 2.88, 1.84, 2.44 | 50 -> 0.5 | 0 -> 0 | shadow: Bond's visibility x0.5 |
| 07000005 | 17 | AI_ShadowVolume | 106.55,23.42,104.09 | 4.58, 2.84, 11.88 | 25 -> 0.25 | 0 -> 0 | shadow: Bond's visibility x0.25 |
| 07000005 | 39 | AI_ShadowVolume | 75.22,18.57,87.33 | 4.87, 1.84, 11.76 | 25 -> 0.25 | 0 -> 0 | shadow: Bond's visibility x0.25 |
| 07000005 | 48 | AI_ShadowVolume | 98.18,23.31,106.18 | 1.50, 1.50, 1.50 | 0 -> 0 | 0 -> 0 | hiding box: guards cannot see Bond inside (x0) unless under 2 u or fully alerted |
| 07000005 | 49 | AI_ShadowVolume | 97.00,22.84,108.59 | 1.50, 1.50, 1.50 | 0 -> 0 | 0 -> 0 | hiding box: guards cannot see Bond inside (x0) unless under 2 u or fully alerted |
| 07000005 | 50 | AI_ShadowVolume | 98.24,19.74,106.20 | 1.50, 1.50, 1.50 | 0 -> 0 | 0 -> 0 | hiding box: guards cannot see Bond inside (x0) unless under 2 u or fully alerted |
| 07000005 | 51 | AI_ShadowVolume | 96.86,20.04,108.92 | 1.50, 1.50, 1.50 | 0 -> 0 | 0 -> 0 | hiding box: guards cannot see Bond inside (x0) unless under 2 u or fully alerted |
| 07000005 | 52 | AI_ShadowVolume | 98.21,17.24,106.18 | 1.50, 1.50, 1.50 | 0 -> 0 | 0 -> 0 | hiding box: guards cannot see Bond inside (x0) unless under 2 u or fully alerted |
| 07000005 | 53 | AI_ShadowVolume | 97.09,16.99,108.72 | 1.50, 1.50, 1.50 | 0 -> 0 | 0 -> 0 | hiding box: guards cannot see Bond inside (x0) unless under 2 u or fully alerted |
| 07000006 | 541 | AI_ShadowVolume | 57.08,38.05,22.65 | 1.87, 1.87, 1.87 | 25 -> 0.25 | 0 -> 0 | shadow: Bond's visibility x0.25 |
| 07000006 | 542 | AI_ShadowVolume | 23.16,38.20,4.05 | 1.41, 1.19, 1.73 | 50 -> 0.5 | 0 -> 0 | shadow: Bond's visibility x0.5 |
| 07000006 | 543 | AI_ShadowVolume | 23.27,38.07,6.82 | 1.50, 1.50, 1.50 | 50 -> 0.5 | 0 -> 0 | shadow: Bond's visibility x0.5 |
| 07000006 | 544 | AI_ShadowVolume | 19.20,38.27,9.42 | 1.50, 1.50, 1.50 | 50 -> 0.5 | 0 -> 0 | shadow: Bond's visibility x0.5 |
| 07000006 | 545 | AI_ShadowVolume | 22.15,38.19,9.43 | 1.50, 1.50, 1.50 | 50 -> 0.5 | 0 -> 0 | shadow: Bond's visibility x0.5 |
| 07000006 | 546 | AI_ShadowVolume | 25.09,38.21,9.38 | 1.50, 1.50, 1.50 | 50 -> 0.5 | 0 -> 0 | shadow: Bond's visibility x0.5 |
| 07000006 | 547 | AI_ShadowVolume | 28.04,38.26,9.42 | 1.50, 1.50, 1.50 | 50 -> 0.5 | 0 -> 0 | shadow: Bond's visibility x0.5 |
| 07000006 | 548 | AI_ShadowVolume | 31.06,38.20,9.42 | 1.50, 1.50, 1.50 | 50 -> 0.5 | 0 -> 0 | shadow: Bond's visibility x0.5 |
| 07000006 | 549 | AI_ShadowVolume | 33.99,38.23,9.40 | 1.50, 1.50, 1.50 | 50 -> 0.5 | 0 -> 0 | shadow: Bond's visibility x0.5 |
| 07000006 | 550 | AI_ShadowVolume | 35.65,38.29,9.48 | 1.50, 1.50, 1.50 | 50 -> 0.5 | 0 -> 0 | shadow: Bond's visibility x0.5 |
| 07000006 | 551 | AI_ShadowVolume | 36.97,38.40,9.48 | 1.50, 1.50, 1.50 | 50 -> 0.5 | 0 -> 0 | shadow: Bond's visibility x0.5 |
| 07000006 | 552 | AI_ShadowVolume | 43.34,38.40,25.38 | 1.50, 1.50, 1.50 | 400 -> 4 | 0 -> 0 | lit area: Bond's visibility x4 |
| 07000006 | 553 | AI_ShadowVolume | 43.63,38.57,23.60 | 1.50, 1.50, 1.50 | 400 -> 4 | 0 -> 0 | lit area: Bond's visibility x4 |
| 07000006 | 554 | AI_ShadowVolume | 39.91,38.35,9.46 | 1.50, 1.50, 1.50 | 50 -> 0.5 | 0 -> 0 | shadow: Bond's visibility x0.5 |
| 07000006 | 555 | AI_ShadowVolume | 42.81,38.33,9.44 | 1.50, 1.50, 1.50 | 50 -> 0.5 | 0 -> 0 | shadow: Bond's visibility x0.5 |
| 07000006 | 556 | AI_ShadowVolume | 44.51,38.01,10.52 | 1.50, 1.50, 1.50 | 0 -> 0 | 0 -> 0 | hiding box: guards cannot see Bond inside (x0) unless under 2 u or fully alerted |
| 07000006 | 557 | AI_ShadowVolume | 46.16,37.89,12.15 | 1.50, 1.50, 1.50 | 50 -> 0.5 | 0 -> 0 | shadow: Bond's visibility x0.5 |
| 07000006 | 558 | AI_ShadowVolume | 48.22,37.70,14.16 | 1.50, 1.50, 1.50 | 0 -> 0 | 0 -> 0 | hiding box: guards cannot see Bond inside (x0) unless under 2 u or fully alerted |
| 07000006 | 559 | AI_ShadowVolume | 49.81,38.08,16.43 | 1.50, 1.50, 1.50 | 50 -> 0.5 | 0 -> 0 | shadow: Bond's visibility x0.5 |
| 07000006 | 560 | AI_ShadowVolume | 49.61,38.12,18.47 | 1.50, 1.50, 1.50 | 0 -> 0 | 0 -> 0 | hiding box: guards cannot see Bond inside (x0) unless under 2 u or fully alerted |
| 07000006 | 561 | AI_ShadowVolume | 49.61,38.09,21.03 | 1.50, 1.50, 1.50 | 50 -> 0.5 | 0 -> 0 | shadow: Bond's visibility x0.5 |
| 07000006 | 562 | AI_ShadowVolume | 49.61,38.09,23.56 | 1.50, 1.50, 1.50 | 50 -> 0.5 | 0 -> 0 | shadow: Bond's visibility x0.5 |
| 07000006 | 563 | AI_ShadowVolume | 49.49,38.14,26.08 | 1.50, 1.50, 1.50 | 50 -> 0.5 | 0 -> 0 | shadow: Bond's visibility x0.5 |
| 07000006 | 564 | AI_ShadowVolume | 19.61,38.05,23.28 | 1.50, 1.50, 1.50 | 400 -> 4 | 0 -> 0 | lit area: Bond's visibility x4 |
| 07000006 | 565 | AI_ShadowVolume | 21.73,38.25,21.47 | 1.50, 1.50, 1.50 | 400 -> 4 | 0 -> 0 | lit area: Bond's visibility x4 |
| 07000006 | 566 | AI_ShadowVolume | 20.97,38.15,0.28 | 1.50, 1.50, 1.50 | 50 -> 0.5 | 0 -> 0 | shadow: Bond's visibility x0.5 |
| 07000006 | 567 | AI_ShadowVolume | 19.04,38.20,0.27 | 1.50, 1.50, 1.50 | 50 -> 0.5 | 0 -> 0 | shadow: Bond's visibility x0.5 |
| 07000006 | 568 | AI_ShadowVolume | 18.56,38.19,-2.52 | 1.50, 1.50, 1.50 | 50 -> 0.5 | 0 -> 0 | shadow: Bond's visibility x0.5 |
| 07000006 | 569 | AI_ShadowVolume | 18.55,38.19,-5.38 | 1.50, 1.50, 1.50 | 50 -> 0.5 | 0 -> 0 | shadow: Bond's visibility x0.5 |
| 07000006 | 570 | AI_ShadowVolume | 18.56,38.19,-8.20 | 1.50, 1.50, 1.50 | 50 -> 0.5 | 0 -> 0 | shadow: Bond's visibility x0.5 |
| 07000006 | 571 | AI_ShadowVolume | 18.61,38.33,-11.13 | 1.50, 1.50, 1.50 | 50 -> 0.5 | 0 -> 0 | shadow: Bond's visibility x0.5 |
| 07000006 | 572 | AI_ShadowVolume | 33.79,38.29,-4.54 | 1.50, 1.50, 1.50 | 200 -> 2 | 0 -> 0 | lit area: Bond's visibility x2 |
| 07000006 | 573 | AI_ShadowVolume | 30.84,38.49,-2.78 | 1.50, 1.50, 1.50 | 200 -> 2 | 0 -> 0 | lit area: Bond's visibility x2 |
| 07000006 | 574 | AI_ShadowVolume | 29.11,38.12,-0.04 | 1.50, 1.50, 1.50 | 200 -> 2 | 0 -> 0 | lit area: Bond's visibility x2 |
| 07000006 | 575 | AI_ShadowVolume | 33.75,38.18,-7.14 | 1.50, 1.50, 1.50 | 200 -> 2 | 0 -> 0 | lit area: Bond's visibility x2 |
| 07000006 | 576 | AI_ShadowVolume | 36.21,38.40,-7.01 | 1.50, 1.50, 1.50 | 200 -> 2 | 0 -> 0 | lit area: Bond's visibility x2 |
| 07000006 | 577 | AI_ShadowVolume | 36.24,38.27,-4.01 | 1.50, 1.50, 1.50 | 200 -> 2 | 0 -> 0 | lit area: Bond's visibility x2 |
| 07000006 | 578 | AI_ShadowVolume | 33.82,38.12,-1.98 | 1.50, 1.50, 1.50 | 200 -> 2 | 0 -> 0 | lit area: Bond's visibility x2 |
| 07000006 | 579 | AI_ShadowVolume | 36.27,38.27,-0.37 | 1.50, 1.50, 1.50 | 200 -> 2 | 0 -> 0 | lit area: Bond's visibility x2 |
| 07000006 | 580 | AI_ShadowVolume | 33.06,38.27,0.17 | 1.50, 1.50, 1.50 | 200 -> 2 | 0 -> 0 | lit area: Bond's visibility x2 |
| 07000006 | 581 | AI_ShadowVolume | 19.44,38.29,-13.76 | 1.50, 1.50, 1.50 | 50 -> 0.5 | 0 -> 0 | shadow: Bond's visibility x0.5 |
| 07000006 | 582 | AI_ShadowVolume | 22.46,38.33,-13.80 | 1.50, 1.50, 1.50 | 50 -> 0.5 | 0 -> 0 | shadow: Bond's visibility x0.5 |
| 07000006 | 583 | AI_ShadowVolume | 25.42,38.03,-13.80 | 1.50, 1.50, 1.50 | 75 -> 0.75 | 0 -> 0 | shadow: Bond's visibility x0.75 |
| 07000006 | 584 | AI_ShadowVolume | 28.52,38.28,-13.79 | 1.50, 1.50, 1.50 | 75 -> 0.75 | 0 -> 0 | shadow: Bond's visibility x0.75 |
| 07000006 | 585 | AI_ShadowVolume | 12.52,40.09,36.27 | 1.50, 1.50, 1.50 | 100 -> 1 | 0 -> 0 | neutral (x1) |
| 07000006 | 586 | AI_ShadowVolume | 12.38,40.03,21.20 | 1.50, 1.50, 1.50 | 100 -> 1 | 0 -> 0 | neutral (x1) |
| 07000006 | 587 | AI_ShadowVolume | -8.37,42.00,34.72 | 1.50, 1.50, 1.50 | 200 -> 2 | 0 -> 0 | lit area: Bond's visibility x2 |
| 07000006 | 588 | AI_ShadowVolume | -9.00,42.08,22.73 | 1.50, 1.50, 1.50 | 200 -> 2 | 0 -> 0 | lit area: Bond's visibility x2 |
| 07000006 | 589 | AI_ShadowVolume | -8.26,42.00,37.82 | 1.50, 1.50, 1.50 | 200 -> 2 | 0 -> 0 | lit area: Bond's visibility x2 |
| 07000006 | 590 | AI_ShadowVolume | -8.96,42.29,25.98 | 1.50, 1.50, 1.50 | 200 -> 2 | 0 -> 0 | lit area: Bond's visibility x2 |
| 07000006 | 591 | AI_ShadowVolume | -16.17,42.00,9.97 | 1.50, 1.50, 1.50 | 100 -> 1 | 0 -> 0 | neutral (x1) |
| 07000006 | 592 | AI_ShadowVolume | -13.21,42.00,10.42 | 1.50, 1.50, 1.50 | 100 -> 1 | 0 -> 0 | neutral (x1) |
| 07000006 | 593 | AI_ShadowVolume | -10.22,42.00,10.29 | 1.50, 1.50, 1.50 | 100 -> 1 | 0 -> 0 | neutral (x1) |
| 07000006 | 594 | AI_ShadowVolume | -17.94,38.45,8.18 | 1.50, 1.50, 1.50 | 25 -> 0.25 | 0 -> 0 | shadow: Bond's visibility x0.25 |
| 07000006 | 595 | AI_ShadowVolume | -15.50,38.37,7.96 | 1.50, 1.50, 1.50 | 50 -> 0.5 | 0 -> 0 | shadow: Bond's visibility x0.5 |
| 07000006 | 596 | AI_ShadowVolume | -15.69,38.00,5.00 | 1.50, 1.50, 1.50 | 50 -> 0.5 | 0 -> 0 | shadow: Bond's visibility x0.5 |
| 07000006 | 597 | AI_ShadowVolume | -15.83,38.16,2.05 | 1.50, 1.50, 1.50 | 50 -> 0.5 | 0 -> 0 | shadow: Bond's visibility x0.5 |
| 07000006 | 598 | AI_ShadowVolume | -15.59,38.40,-1.04 | 1.50, 1.50, 1.50 | 75 -> 0.75 | 0 -> 0 | shadow: Bond's visibility x0.75 |
| 07000006 | 599 | AI_ShadowVolume | -12.52,38.40,-1.16 | 1.50, 1.50, 1.50 | 75 -> 0.75 | 0 -> 0 | shadow: Bond's visibility x0.75 |
| 07000006 | 600 | AI_ShadowVolume | -9.43,38.21,-1.16 | 1.50, 1.50, 1.50 | 75 -> 0.75 | 0 -> 0 | shadow: Bond's visibility x0.75 |
| 07000006 | 601 | AI_ShadowVolume | 0.35,38.00,-2.21 | 1.50, 1.50, 1.50 | 75 -> 0.75 | 0 -> 0 | shadow: Bond's visibility x0.75 |
| 07000006 | 602 | AI_ShadowVolume | -2.63,38.29,-1.03 | 1.50, 1.50, 1.50 | 75 -> 0.75 | 0 -> 0 | shadow: Bond's visibility x0.75 |
| 07000006 | 603 | AI_ShadowVolume | -4.54,38.00,12.34 | 1.50, 1.50, 1.50 | 50 -> 0.5 | 0 -> 0 | shadow: Bond's visibility x0.5 |
| 07000006 | 604 | AI_ShadowVolume | -4.58,38.00,15.34 | 1.50, 1.50, 1.50 | 50 -> 0.5 | 0 -> 0 | shadow: Bond's visibility x0.5 |
| 07000006 | 605 | AI_ShadowVolume | -4.67,38.05,18.34 | 1.50, 1.50, 1.50 | 50 -> 0.5 | 0 -> 0 | shadow: Bond's visibility x0.5 |
| 07000006 | 606 | AI_ShadowVolume | 10.76,37.54,32.87 | 1.50, 1.50, 1.50 | 100 -> 1 | 0 -> 0 | neutral (x1) |
| 07000006 | 607 | AI_ShadowVolume | 13.19,37.60,32.66 | 1.50, 1.50, 1.50 | 100 -> 1 | 0 -> 0 | neutral (x1) |
| 07000006 | 608 | AI_ShadowVolume | 10.81,37.56,24.60 | 1.50, 1.50, 1.50 | 100 -> 1 | 0 -> 0 | neutral (x1) |
| 07000006 | 609 | AI_ShadowVolume | 13.28,37.66,24.74 | 1.50, 1.50, 1.50 | 100 -> 1 | 0 -> 0 | neutral (x1) |
| 07000006 | 610 | AI_ShadowVolume | -8.25,42.00,18.71 | 1.50, 1.50, 1.50 | 75 -> 0.75 | 0 -> 0 | shadow: Bond's visibility x0.75 |
| 07000006 | 611 | AI_ShadowVolume | -3.16,42.18,17.92 | 1.50, 1.50, 1.50 | 25 -> 0.25 | 0 -> 0 | shadow: Bond's visibility x0.25 |
| 07000006 | 612 | AI_ShadowVolume | 0.17,42.18,17.66 | 1.50, 1.50, 1.50 | 25 -> 0.25 | 0 -> 0 | shadow: Bond's visibility x0.25 |
| 07000006 | 613 | AI_ShadowVolume | 3.15,42.00,17.66 | 1.50, 1.50, 1.50 | 25 -> 0.25 | 0 -> 0 | shadow: Bond's visibility x0.25 |
| 07000006 | 614 | AI_ShadowVolume | 12.57,40.03,18.73 | 1.50, 1.50, 1.50 | 100 -> 1 | 0 -> 0 | neutral (x1) |
| 07000006 | 615 | AI_ShadowVolume | 11.99,40.20,38.99 | 1.50, 1.50, 1.50 | 100 -> 1 | 0 -> 0 | neutral (x1) |
| 07000006 | 616 | AI_ShadowVolume | 3.59,42.23,39.47 | 1.50, 1.50, 1.50 | 25 -> 0.25 | 0 -> 0 | shadow: Bond's visibility x0.25 |
| 07000006 | 617 | AI_ShadowVolume | 0.60,42.00,39.44 | 1.50, 1.50, 1.50 | 25 -> 0.25 | 0 -> 0 | shadow: Bond's visibility x0.25 |
| 07000006 | 618 | AI_ShadowVolume | -2.37,42.00,39.46 | 1.50, 1.50, 1.50 | 25 -> 0.25 | 0 -> 0 | shadow: Bond's visibility x0.25 |
| 07000006 | 619 | AI_ShadowVolume | -5.21,39.04,35.68 | 1.50, 1.50, 1.50 | 50 -> 0.5 | 0 -> 0 | shadow: Bond's visibility x0.5 |
| 07000006 | 620 | AI_ShadowVolume | -5.25,39.00,32.70 | 1.50, 1.50, 1.50 | 50 -> 0.5 | 0 -> 0 | shadow: Bond's visibility x0.5 |
| 07000006 | 621 | AI_ShadowVolume | -5.32,38.05,29.77 | 1.50, 1.50, 1.50 | 50 -> 0.5 | 0 -> 0 | shadow: Bond's visibility x0.5 |
| 07000006 | 622 | AI_ShadowVolume | -5.26,38.01,26.88 | 1.50, 1.50, 1.50 | 50 -> 0.5 | 0 -> 0 | shadow: Bond's visibility x0.5 |
| 07000006 | 623 | AI_ShadowVolume | -5.30,38.90,23.84 | 1.50, 1.50, 1.50 | 50 -> 0.5 | 0 -> 0 | shadow: Bond's visibility x0.5 |
| 07000006 | 624 | AI_ShadowVolume | -4.72,38.15,21.22 | 1.50, 1.50, 1.50 | 50 -> 0.5 | 0 -> 0 | shadow: Bond's visibility x0.5 |
| 07000006 | 625 | AI_ShadowVolume | -1.73,38.15,22.25 | 1.50, 1.50, 1.50 | 50 -> 0.5 | 0 -> 0 | shadow: Bond's visibility x0.5 |
| 07000006 | 626 | AI_ShadowVolume | 1.44,38.20,21.87 | 1.50, 1.50, 1.50 | 50 -> 0.5 | 0 -> 0 | shadow: Bond's visibility x0.5 |
| 07000006 | 627 | AI_ShadowVolume | -2.00,38.01,24.86 | 1.50, 1.50, 1.50 | 50 -> 0.5 | 0 -> 0 | shadow: Bond's visibility x0.5 |
| 07000006 | 628 | AI_ShadowVolume | 4.15,38.00,24.57 | 1.50, 1.50, 1.50 | 50 -> 0.5 | 0 -> 0 | shadow: Bond's visibility x0.5 |
| 07000006 | 629 | AI_ShadowVolume | 4.78,38.31,21.90 | 1.50, 1.50, 1.50 | 50 -> 0.5 | 0 -> 0 | shadow: Bond's visibility x0.5 |
| 07000006 | 651 | AI_ShadowVolume | 13.09,40.04,-35.36 | 1.50, 1.50, 1.50 | 50 -> 0.5 | 0 -> 0 | shadow: Bond's visibility x0.5 |
| 07000006 | 652 | AI_ShadowVolume | 15.89,38.81,-35.41 | 1.50, 1.50, 1.50 | 50 -> 0.5 | 0 -> 0 | shadow: Bond's visibility x0.5 |
| 07000006 | 653 | AI_ShadowVolume | 19.09,40.00,-38.61 | 1.50, 1.50, 1.50 | 50 -> 0.5 | 0 -> 0 | shadow: Bond's visibility x0.5 |
| 07000006 | 654 | AI_ShadowVolume | 22.16,40.40,-38.82 | 1.50, 1.50, 1.50 | 50 -> 0.5 | 0 -> 0 | shadow: Bond's visibility x0.5 |
| 07000006 | 655 | AI_ShadowVolume | 25.37,41.00,-38.95 | 1.50, 1.50, 1.50 | 50 -> 0.5 | 0 -> 0 | shadow: Bond's visibility x0.5 |
| 07000006 | 656 | AI_ShadowVolume | 25.91,41.00,-42.05 | 1.50, 1.50, 1.50 | 50 -> 0.5 | 0 -> 0 | shadow: Bond's visibility x0.5 |
| 07000006 | 657 | AI_ShadowVolume | 32.71,41.00,-33.55 | 1.50, 1.50, 1.50 | 200 -> 2 | 0 -> 0 | lit area: Bond's visibility x2 |
| 07000006 | 658 | AI_ShadowVolume | 35.58,41.00,-36.33 | 1.50, 1.50, 1.50 | 200 -> 2 | 0 -> 0 | lit area: Bond's visibility x2 |
| 07000006 | 659 | AI_ShadowVolume | 32.21,41.00,-36.29 | 1.50, 1.50, 1.50 | 200 -> 2 | 0 -> 0 | lit area: Bond's visibility x2 |
| 07000006 | 660 | AI_ShadowVolume | 35.77,41.00,-33.42 | 1.50, 1.50, 1.50 | 200 -> 2 | 0 -> 0 | lit area: Bond's visibility x2 |
| 07000006 | 707 | AI_ShadowVolume | 28.40,36.23,46.14 | 1.50, 1.50, 1.50 | 25 -> 0.25 | 0 -> 0 | shadow: Bond's visibility x0.25 |
| 07000006 | 773 | AI_ShadowVolume | 31.61,36.23,46.12 | 1.50, 1.50, 1.50 | 25 -> 0.25 | 0 -> 0 | shadow: Bond's visibility x0.25 |
| 07000006 | 774 | AI_ShadowVolume | 31.48,36.23,42.96 | 1.50, 1.50, 1.50 | 25 -> 0.25 | 0 -> 0 | shadow: Bond's visibility x0.25 |
| 07000006 | 775 | AI_ShadowVolume | 28.35,36.23,42.96 | 1.50, 1.50, 1.50 | 25 -> 0.25 | 0 -> 0 | shadow: Bond's visibility x0.25 |
| 07000006 | 776 | AI_ShadowVolume | 28.61,36.23,39.85 | 1.50, 1.50, 1.50 | 25 -> 0.25 | 0 -> 0 | shadow: Bond's visibility x0.25 |
| 07000006 | 777 | AI_ShadowVolume | 31.48,36.23,39.87 | 1.50, 1.50, 1.50 | 25 -> 0.25 | 0 -> 0 | shadow: Bond's visibility x0.25 |
| 07000006 | 778 | AI_ShadowVolume | 28.58,36.23,36.81 | 1.50, 1.50, 1.50 | 25 -> 0.25 | 0 -> 0 | shadow: Bond's visibility x0.25 |
| 07000006 | 779 | AI_ShadowVolume | 31.41,36.23,36.81 | 1.50, 1.50, 1.50 | 25 -> 0.25 | 0 -> 0 | shadow: Bond's visibility x0.25 |
| 07000006 | 780 | AI_ShadowVolume | 28.28,36.23,35.19 | 1.50, 1.50, 1.50 | 25 -> 0.25 | 0 -> 0 | shadow: Bond's visibility x0.25 |
| 07000006 | 781 | AI_ShadowVolume | 31.38,36.23,35.21 | 1.50, 1.50, 1.50 | 25 -> 0.25 | 0 -> 0 | shadow: Bond's visibility x0.25 |
| 07000007 | 357 | AI_ShadowVolume | 95.48,49.07,-87.56 | 2.54, 2.13, 7.54 | 0 -> 0 | 0 -> 0 | hiding box: guards cannot see Bond inside (x0) unless under 2 u or fully alerted |
| 07000008 | 243 | AI_ShadowVolume | 107.21,33.25,-121.07 | 2.05, 1.50, 1.06 | 25 -> 0.25 | 0 -> 0 | shadow: Bond's visibility x0.25 |
| 07000008 | 283 | AI_ShadowVolume | 139.43,48.00,-98.51 | 4.28, 1.50, 1.61 | 50 -> 0.5 | 0 -> 0 | shadow: Bond's visibility x0.5 |
| 07000008 | 284 | AI_ShadowVolume | 132.43,46.59,-101.34 | 4.28, 2.62, 1.64 | 50 -> 0.5 | 0 -> 0 | shadow: Bond's visibility x0.5 |
| 07000009 | 249 | AI_ShadowVolume | 21.66,-378.60,22.81 | 3.58, 1.83, 2.94 | 50 -> 0.5 | 0 -> 0 | shadow: Bond's visibility x0.5 |
| 0700000a | 1 | AI_ShadowVolume | -7.47,0.00,14.76 | 0.83, 1.50, 1.19 | 75 -> 0.75 | 0 -> 0 | shadow: Bond's visibility x0.75 |
| 0700000a | 2 | AI_ShadowVolume | -28.69,0.00,26.93 | 2.71, 1.50, 4.64 | 75 -> 0.75 | 0 -> 0 | shadow: Bond's visibility x0.75 |
| 0700000a | 3 | AI_ShadowVolume | -38.10,0.00,21.63 | 0.85, 1.50, 0.91 | 75 -> 0.75 | 0 -> 0 | shadow: Bond's visibility x0.75 |
| 0700000a | 4 | AI_ShadowVolume | -17.96,0.00,15.85 | 0.61, 1.50, 2.55 | 75 -> 0.75 | 0 -> 0 | shadow: Bond's visibility x0.75 |
| 0700000a | 5 | AI_ShadowVolume | -35.69,0.00,21.38 | 1.56, 1.50, 1.16 | 50 -> 0.5 | 0 -> 0 | shadow: Bond's visibility x0.5 |
| 0700000a | 6 | AI_ShadowVolume | -12.28,0.00,-4.89 | 1.57, 1.16, 0.40 | 50 -> 0.5 | 0 -> 0 | shadow: Bond's visibility x0.5 |
| 0700000a | 7 | AI_ShadowVolume | -26.84,0.00,16.58 | 0.56, 1.50, 1.82 | 75 -> 0.75 | 0 -> 0 | shadow: Bond's visibility x0.75 |
| 0700000a | 8 | AI_ShadowVolume | -17.19,0.00,-4.88 | 0.63, 1.16, 0.42 | 50 -> 0.5 | 0 -> 0 | shadow: Bond's visibility x0.5 |
| 0700000a | 9 | AI_ShadowVolume | -9.25,0.00,-2.64 | 1.51, 1.16, 1.79 | 50 -> 0.5 | 0 -> 0 | shadow: Bond's visibility x0.5 |
| 0700000a | 10 | AI_ShadowVolume | 18.28,0.00,13.19 | 4.94, 1.16, 1.67 | 50 -> 0.5 | 0 -> 0 | shadow: Bond's visibility x0.5 |
| 0700000a | 11 | AI_ShadowVolume | -11.79,0.00,-13.97 | 1.02, 1.50, 0.92 | 50 -> 0.5 | 0 -> 0 | shadow: Bond's visibility x0.5 |
| 0700000a | 12 | AI_ShadowVolume | -13.90,0.00,-31.04 | 0.70, 1.50, 0.82 | 50 -> 0.5 | 0 -> 0 | shadow: Bond's visibility x0.5 |
| 0700000a | 13 | AI_ShadowVolume | -22.37,0.00,19.18 | 5.06, 1.50, 0.77 | 75 -> 0.75 | 0 -> 0 | shadow: Bond's visibility x0.75 |
| 0700000a | 14 | AI_ShadowVolume | -11.18,0.00,-28.47 | 0.57, 1.50, 0.79 | 50 -> 0.5 | 0 -> 0 | shadow: Bond's visibility x0.5 |
| 0700000a | 15 | AI_ShadowVolume | -11.55,0.00,-30.05 | 0.86, 1.50, 0.82 | 50 -> 0.5 | 0 -> 0 | shadow: Bond's visibility x0.5 |
| 0700000a | 16 | AI_ShadowVolume | -12.03,0.00,-31.66 | 1.25, 1.50, 0.86 | 50 -> 0.5 | 0 -> 0 | shadow: Bond's visibility x0.5 |
| 0700000a | 17 | AI_ShadowVolume | -13.10,0.00,-35.69 | 1.72, 1.50, 3.29 | 50 -> 0.5 | 0 -> 0 | shadow: Bond's visibility x0.5 |
| 0700000a | 18 | AI_ShadowVolume | -20.54,0.00,-36.04 | 0.78, 1.50, 1.15 | 50 -> 0.5 | 0 -> 0 | shadow: Bond's visibility x0.5 |
| 0700000a | 19 | AI_ShadowVolume | -33.60,0.00,-28.89 | 0.94, 1.50, 1.63 | 50 -> 0.5 | 0 -> 0 | shadow: Bond's visibility x0.5 |
| 0700000a | 20 | AI_ShadowVolume | -38.49,0.00,-23.40 | 1.32, 1.50, 2.81 | 50 -> 0.5 | 0 -> 0 | shadow: Bond's visibility x0.5 |
| 0700000a | 21 | AI_ShadowVolume | -38.27,0.00,-17.42 | 4.73, 1.50, 2.50 | 50 -> 0.5 | 0 -> 0 | shadow: Bond's visibility x0.5 |
| 0700000a | 22 | AI_ShadowVolume | -38.55,0.00,-12.67 | 0.46, 1.50, 1.43 | 50 -> 0.5 | 0 -> 0 | shadow: Bond's visibility x0.5 |
| 0700000a | 23 | AI_ShadowVolume | -43.25,0.00,-12.54 | 1.09, 1.50, 2.57 | 50 -> 0.5 | 0 -> 0 | shadow: Bond's visibility x0.5 |
| 0700000a | 24 | AI_ShadowVolume | -37.77,0.00,17.59 | 3.73, 1.50, 2.57 | 75 -> 0.75 | 0 -> 0 | shadow: Bond's visibility x0.75 |
| 0700000a | 25 | AI_ShadowVolume | -43.73,0.00,-8.93 | 0.94, 1.50, 1.09 | 50 -> 0.5 | 0 -> 0 | shadow: Bond's visibility x0.5 |
| 0700000a | 26 | AI_ShadowVolume | -44.90,0.00,-7.11 | 0.61, 1.50, 0.87 | 50 -> 0.5 | 0 -> 0 | shadow: Bond's visibility x0.5 |
| 0700000a | 27 | AI_ShadowVolume | -38.69,0.00,0.82 | 0.61, 1.50, 0.56 | 50 -> 0.5 | 0 -> 0 | shadow: Bond's visibility x0.5 |
| 0700000a | 28 | AI_ShadowVolume | -33.71,0.00,0.64 | 0.84, 1.50, 0.75 | 50 -> 0.5 | 0 -> 0 | shadow: Bond's visibility x0.5 |
| 0700000a | 29 | AI_ShadowVolume | -30.85,0.00,0.70 | 1.17, 1.50, 1.48 | 50 -> 0.5 | 0 -> 0 | shadow: Bond's visibility x0.5 |
| 0700000a | 30 | AI_ShadowVolume | -28.88,0.00,10.08 | 1.51, 1.50, 0.49 | 50 -> 0.5 | 0 -> 0 | shadow: Bond's visibility x0.5 |
| 0700000a | 31 | AI_ShadowVolume | -30.03,0.00,11.68 | 0.35, 1.50, 1.12 | 50 -> 0.5 | 0 -> 0 | shadow: Bond's visibility x0.5 |
| 0700000a | 32 | AI_ShadowVolume | -32.35,0.00,6.03 | 0.46, 1.50, 1.10 | 50 -> 0.5 | 0 -> 0 | shadow: Bond's visibility x0.5 |
| 0700000a | 33 | AI_ShadowVolume | -33.51,0.00,7.61 | 1.68, 1.50, 0.49 | 50 -> 0.5 | 0 -> 0 | shadow: Bond's visibility x0.5 |
| 0700000a | 34 | AI_ShadowVolume | -44.03,0.00,29.94 | 2.45, 1.50, 1.99 | 50 -> 0.5 | 0 -> 0 | shadow: Bond's visibility x0.5 |
| 0700000a | 35 | AI_ShadowVolume | -43.97,0.00,15.18 | 2.47, 1.50, 8.34 | 75 -> 0.75 | 0 -> 0 | shadow: Bond's visibility x0.75 |
| 0700000a | 36 | AI_ShadowVolume | -3.02,0.00,34.91 | 2.47, 1.50, 2.02 | 50 -> 0.5 | 0 -> 0 | shadow: Bond's visibility x0.5 |
| 0700000a | 37 | AI_ShadowVolume | -7.98,0.00,33.72 | 2.47, 1.50, 2.02 | 50 -> 0.5 | 0 -> 0 | shadow: Bond's visibility x0.5 |
| 0700000a | 38 | AI_ShadowVolume | -12.03,0.00,31.28 | 2.47, 1.50, 2.02 | 50 -> 0.5 | 0 -> 0 | shadow: Bond's visibility x0.5 |
| 0700000a | 39 | AI_ShadowVolume | 4.40,0.00,17.49 | 2.26, 1.50, 3.86 | 50 -> 0.5 | 0 -> 0 | shadow: Bond's visibility x0.5 |
| 0700000a | 40 | AI_ShadowVolume | -30.08,0.00,21.38 | 4.18, 1.50, 1.21 | 75 -> 0.75 | 0 -> 0 | shadow: Bond's visibility x0.75 |
| 0700000a | 41 | AI_ShadowVolume | -11.27,0.00,-3.95 | 0.53, 1.16, 0.53 | 75 -> 0.75 | 0 -> 0 | shadow: Bond's visibility x0.75 |
| 0700000a | 42 | AI_ShadowVolume | -8.89,0.00,11.08 | 1.13, 1.16, 2.20 | 75 -> 0.75 | 0 -> 0 | shadow: Bond's visibility x0.75 |
| 0700000a | 43 | AI_ShadowVolume | 9.42,0.00,-3.32 | 2.37, 1.16, 0.52 | 75 -> 0.75 | 0 -> 0 | shadow: Bond's visibility x0.75 |
| 0700000a | 44 | AI_ShadowVolume | 18.28,0.00,9.72 | 4.94, 1.16, 1.81 | 75 -> 0.75 | 0 -> 0 | shadow: Bond's visibility x0.75 |
| 0700000a | 45 | AI_ShadowVolume | 22.37,0.00,0.26 | 0.90, 1.16, 1.55 | 75 -> 0.75 | 0 -> 0 | shadow: Bond's visibility x0.75 |
| 0700000a | 46 | AI_ShadowVolume | 1.28,0.00,35.04 | 1.66, 1.50, 2.02 | 75 -> 0.75 | 0 -> 0 | shadow: Bond's visibility x0.75 |
| 0700000a | 47 | AI_ShadowVolume | -11.33,0.00,-17.99 | 0.56, 1.50, 3.09 | 75 -> 0.75 | 0 -> 0 | shadow: Bond's visibility x0.75 |
| 0700000a | 48 | AI_ShadowVolume | -16.25,0.00,-30.56 | 1.68, 1.50, 0.53 | 75 -> 0.75 | 0 -> 0 | shadow: Bond's visibility x0.75 |
| 0700000a | 49 | AI_ShadowVolume | -13.20,0.00,-29.51 | 0.86, 1.50, 0.82 | 75 -> 0.75 | 0 -> 0 | shadow: Bond's visibility x0.75 |
| 0700000a | 50 | AI_ShadowVolume | -12.61,0.00,-27.82 | 0.96, 1.50, 0.97 | 75 -> 0.75 | 0 -> 0 | shadow: Bond's visibility x0.75 |
| 0700000a | 51 | AI_ShadowVolume | -17.22,0.00,-35.38 | 2.21, 1.50, 2.80 | 75 -> 0.75 | 0 -> 0 | shadow: Bond's visibility x0.75 |
| 0700000a | 52 | AI_ShadowVolume | -24.96,0.00,-33.27 | 4.35, 1.50, 2.99 | 75 -> 0.75 | 0 -> 0 | shadow: Bond's visibility x0.75 |
| 0700000a | 53 | AI_ShadowVolume | -14.61,0.00,29.02 | 0.64, 1.50, 2.57 | 75 -> 0.75 | 0 -> 0 | shadow: Bond's visibility x0.75 |
| 0700000c | 516 | AI_ShadowVolume | 5.78,11.21,-111.02 | 1.51, 3.17, 1.39 | 0 -> 0 | 0 -> 0 | hiding box: guards cannot see Bond inside (x0) unless under 2 u or fully alerted |
| 0700000c | 517 | AI_ShadowVolume | 5.72,11.21,-154.48 | 1.51, 3.17, 1.39 | 0 -> 0 | 0 -> 0 | hiding box: guards cannot see Bond inside (x0) unless under 2 u or fully alerted |
| 0700000c | 518 | AI_ShadowVolume | 5.11,11.27,-113.97 | 3.01, 1.68, 1.41 | 0 -> 0 | 0 -> 0 | hiding box: guards cannot see Bond inside (x0) unless under 2 u or fully alerted |
| 0700000c | 519 | AI_ShadowVolume | 40.15,9.92,-209.61 | 1.51, 3.17, 1.39 | 0 -> 0 | 0 -> 0 | hiding box: guards cannot see Bond inside (x0) unless under 2 u or fully alerted |
| 07000014 | 307 | AI_ShadowVolume | 34.50,2.97,37.74 | 1.15, 1.50, 1.03 | 100 -> 1 | 0 -> 0 | neutral (x1) |
| 07000014 | 308 | AI_ShadowVolume | 31.73,2.97,46.41 | 1.15, 1.50, 1.03 | 100 -> 1 | 0 -> 0 | neutral (x1) |
| 07000014 | 309 | AI_ShadowVolume | 40.80,3.16,43.14 | 1.15, 1.50, 1.03 | 100 -> 1 | 0 -> 0 | neutral (x1) |
| 07000014 | 310 | AI_ShadowVolume | 45.30,3.16,43.14 | 1.15, 1.50, 1.03 | 100 -> 1 | 0 -> 0 | neutral (x1) |
| 07000014 | 311 | AI_ShadowVolume | 45.30,3.16,63.42 | 1.15, 1.50, 1.03 | 100 -> 1 | 0 -> 0 | neutral (x1) |
| 07000014 | 312 | AI_ShadowVolume | 40.80,3.16,63.42 | 1.15, 1.50, 1.03 | 100 -> 1 | 0 -> 0 | neutral (x1) |
| 07000014 | 313 | AI_ShadowVolume | 49.95,3.16,44.93 | 1.15, 1.50, 1.03 | 100 -> 1 | 0 -> 0 | neutral (x1) |
| 07000016 | 236 | AI_ShadowVolume | 26.71,5.67,-96.12 | 6.43, 1.50, 5.52 | 25 -> 0.25 | 0 -> 0 | shadow: Bond's visibility x0.25 |
| 07000016 | 237 | AI_ShadowVolume | 25.70,-0.42,-107.67 | 5.55, 5.43, 3.32 | 25 -> 0.25 | 0 -> 0 | shadow: Bond's visibility x0.25 |
| 07000016 | 238 | AI_ShadowVolume | 21.31,5.67,-103.12 | 5.14, 1.50, 1.55 | 25 -> 0.25 | 0 -> 0 | shadow: Bond's visibility x0.25 |
| 07000016 | 239 | AI_ShadowVolume | 17.62,5.67,-107.86 | 2.44, 1.50, 3.38 | 25 -> 0.25 | 0 -> 0 | shadow: Bond's visibility x0.25 |
| 07000016 | 240 | AI_ShadowVolume | 17.49,-0.48,-109.10 | 2.44, 1.50, 4.45 | 25 -> 0.25 | 0 -> 0 | shadow: Bond's visibility x0.25 |
| 07000016 | 241 | AI_ShadowVolume | 10.92,-0.48,-112.43 | 4.13, 1.50, 1.92 | 25 -> 0.25 | 0 -> 0 | shadow: Bond's visibility x0.25 |
| 07000016 | 242 | AI_ShadowVolume | -3.22,-0.48,-113.10 | 2.79, 1.50, 0.77 | 25 -> 0.25 | 0 -> 0 | shadow: Bond's visibility x0.25 |
| 07000016 | 243 | AI_ShadowVolume | -12.76,-0.48,-91.46 | 3.14, 1.50, 12.13 | 25 -> 0.25 | 0 -> 0 | shadow: Bond's visibility x0.25 |
| 07000016 | 244 | AI_ShadowVolume | -4.14,-0.48,-76.87 | 11.52, 1.50, 3.20 | 25 -> 0.25 | 0 -> 0 | shadow: Bond's visibility x0.25 |
| 07000016 | 245 | AI_ShadowVolume | -10.30,-0.48,-110.42 | 4.11, 1.50, 6.83 | 50 -> 0.5 | 0 -> 0 | shadow: Bond's visibility x0.5 |
| 07000016 | 246 | AI_ShadowVolume | 3.22,-0.48,-112.43 | 3.59, 1.50, 1.92 | 50 -> 0.5 | 0 -> 0 | shadow: Bond's visibility x0.5 |
| 07000016 | 247 | AI_ShadowVolume | -8.44,-0.48,-96.55 | 1.15, 1.50, 1.03 | 50 -> 0.5 | 0 -> 0 | shadow: Bond's visibility x0.5 |
| 07000016 | 248 | AI_ShadowVolume | -8.35,-0.48,-91.11 | 1.52, 1.50, 3.30 | 50 -> 0.5 | 0 -> 0 | shadow: Bond's visibility x0.5 |
| 07000016 | 353 | AI_ShadowVolume | 4.89,-0.40,-68.67 | 3.14, 1.50, 6.87 | 25 -> 0.25 | 0 -> 0 | shadow: Bond's visibility x0.25 |
| 0700001b | 145 | AI_ShadowVolume | 38.19,-5.12,-0.39 | 15.12, 11.07, 33.33 | 50 -> 0.5 | 4 -> 3 | zero-g strafe zone: astronaut guards pick strafe points only inside it |

## Tests run

- nf-game lib: 1120 passed, 4 ignored (includes the new test). ai_live: 40/40. fix_script_objects_live: 3/3.
- walkreal_07000002_live 5/5, walkreal_07000008_live 6/6 (1 ignored, already ignored on master), walkreal_07000016_live 18/18 (1 ignored, already ignored on master). None went red.
