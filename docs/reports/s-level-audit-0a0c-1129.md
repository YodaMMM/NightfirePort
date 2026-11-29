# level-audit-0a0c-1129: Night Shift 0700000a and Chain Reaction 0700000c, full pass

Random stream: the one fix can move it, but only on ticks where a turret used to fire at a
disabled Bond (a script holding him, or the keypad page open). The 0a/0b/0c/12 walks and both
replay-parity binaries stay green with it (below). No walk was re-tuned.

## Scope and method

The unique kinds come from `Level::parse` over all 34 archives in `nf_view::dev::LEVELS` (the
main map's placement kinds, counted per level [D]):

- 0a only or nearly only: 0x27 GT (0a 6, 0b 5, 12 3), 0x35 PCQWorm (0a 3, four other levels 1
  each), 0x29 Switch (0a 9), 0xef OR mux (0a 9), 0x28 Sensor (0a 2), 0xe4 HurtPoly (0a 5), 0x20
  vending glass.
- 0c only or nearly only: 0xdc raw Trigger (0c 3, nowhere else), 0xfd CamSubject (0c 2, 0d 2,
  41 1), 0x3e Wire (0c 4), 0xe7 ThirdCam (0c 4), 0x3b DynamicObject (0c 5), 0xfa ThirdIcon (0c 15),
  0x2e Lock as burnable hinges, 0xe2 SS hatch/vents.

For each class the game's create/update/hit/activate functions were read in the decompile and
held against the port function named in the table. The two levels' chains were then driven
through the real input in a headless walker: the #607 laser into the #640/#641 wall guns and
back out, both security cameras' cones (a placement grid round each lens), and the baseline
interactables and walkreal binaries for both levels.

## Table

| level | class | game function (address) | port location | difference | visible? | fixed? |
|---|---|---|---|---|---|---|
| 0a | 0x27 GT wall guns #636-641 | `GT_Track` 0x17f9c8:124 | drone.rs GT walk (cands), scene.rs `Player` build | the game adds the player as a target only while `BL+0x94a != 0`. `Player_Disable` 0x195f70:16 clears that byte, and so does the keypad page (`Lock_Update` 0x1ae3d8 case 3, until case 4 closes it). The port added Bond whenever he was alive, so the guns kept firing at a Bond who was held by a script or typing a code | yes: the guns shoot a Bond who cannot move | **FIXED** (`Player::disabled`; test `ceiling_guns_hold_fire_while_bond_is_disabled`) |
| 0a | 0x27 GT | `GT_Update` 0x180498 case 4 / death gate | gt.rs `update` | the game holds the shot counter ext+0xF0 as an s16: facing-1 guns store 0xFFFF = -1, so `0 < hp` never decrements and `hp == 0` never kills them. The port's u16 counts down from 65535 | no (65535 shots is about 55 minutes of continuous fire) | no |
| 0a | 0x27 GT | `GT_Update` case 0 | gt.rs `update` DORMANT | case 0 calls `GT_Track` without storing the result in ext+0xBC. The port's `track` stores it | no (case 4's first track returns the same target) | no |
| 0a | 0x27 GT | `GT_Track` 0x17f9c8 cone/LOS | drone.rs GT walk | the game takes the cone and LOS from the muzzle and script-A base to target+0x80 (the sphere centre). The port uses the turret position and `player.pos` | [S] small; not measured | no |
| 0a | laser #607 → OR #667 → ch 0x0F → #640/#641 | `Trigger_Update` 0x1b1a78, `Trigger_MultiplexOrIn` 0x1b2d38, `GT_Update` cases 0-4 | triggers.rs, gt.rs | none. Walked: the guns go to state 1 at the crossing, reach COMBAT about 105 ticks later and fire. After Bond leaves, ch 0x0F drops, they re-holster 0.5 s later, then fold to DORMANT | - | - |
| 0a | 0x28 Sensor cameras #616/#627 (outs 0x1D/0x1E → guns #639, #636/#637) | `Sensor_Update` 0x1af618, `Sensor_InCone` 0x1af4f0 | sensor.rs | none. Grid probe: both lenses see Bond inside their range-7 cone | - | - |
| 0a | 0x2E keypads #646/#648/#729/#732 | `Lock_Activate` 0x1aed00, `Lock_Update` 0x1ae3d8 case 3/4 | drone.rs keypad, lock.rs | none. The older audit's GAP-1 (no keypad E path) is stale: the page, the code match and the unlock are ported and pinned. Case 3's `+0x94a = 0` now also reaches the guns (row 1) | - | - |
| 0a | 0x35 PCQWorm #683/#684/#688 | `PCQWorm_Create` 0x1b07a8, `PCQWorm_Update` 0x1aee20, `PCQWorm_Activate` 0x1b0840 | useobj.rs | none (the p3 bullet arm, the p2 E arm, the keycode reveal and `KeyCodes[+4]` all match) | - | - |
| 0a | 0x29 alarm switches #617-631, KeyboardLasers #643 | `Switch_Activate` 0x1b02a8 | useobj.rs | none (the player's ch-0x61 refusal is pinned). #643's gate ch 0x3C has no writer on 0a [D] | - | - |
| 0a | 0xE2 vent grate #663, lift doors #524/#525 | `SS_Update` 0x1a9948, `SS_Activate` 0x1a9ea8 | ss.rs | none (the vent crawl and drop pass in qclaw_vent_0a_live) | - | - |
| 0a | 0x22 ladder #686, 0x3A grapple #785 | `Player_Climb` 0x196310, `Grapple_Create` 0x198298 | ladder.rs, gadget.rs | none | - | - |
| 0a | 0x20 vending glass #378/#379 | `Break_ApplyDamage` 0x12c128 | breakable.rs | none (pinned) | - | - |
| 0a | 0xE4 HurtPoly #745-749 | `Hurt_Update` 0x17e5d0 | hurt.rs | none (pinned) | - | - |
| 0a | objectives ch 0x47/0x48/0x49/0x4A, fail ch 0x61, exit #59 | `Mission_MonitorObjectives` 0x1827d8, `Trigger_Activate` 0x1b2318 | mission.rs, mission/c0700000a.rs | none | - | - |
| 0a | docs | - | docs/levels/0700000a(-audit).md | the GT scripts are p2/p3 = **0x06000041/42** [D], and both are in the archive. The docs said 0x06000071/72 and "not in the archive". Corrected | - | doc fixed |
| 0c | 0x2E hinge locks #139-142, VentLatch #182 | `Lock_Update` 0x1ae3d8 case 0 kind 1 (0x4E −3, 0x4F −10 per contact tick, unlock under 4, sound 0x249, +1 regrow after a 2-tick grace) | lock.rs `burn`/`tick` | none | - | - |
| 0c | 0xEC #505 AND → ch 0x12 → SS #138/#179 | `Trigger_MultiplexIn` 0x1b2c68, `SS_Update` 0x1a9948 | triggers.rs, ss.rs | none (fix_level_0c_live) | - | - |
| 0c | 0xE2 hatch #138, vents #180/#184, winches #351/#364/#377, secret door #544 | `SS_Update` / `SS_Operate` 0x1a9df8 | ss.rs | none code-side. The posed render of the sweeps is draw-only and was not touched | draw | no (draw) |
| 0c | 0xFD CamSubject #414/#454 | `CamSubject_Update` 0x1bc668 (a bullet with id 0x54 → ch p0, then self-delete) | props.rs | none | - | - |
| 0c | 0xDC raw plates #275-277 | `Trigger_Create` 0x1b1720 direct map | triggers.rs `apply_raw_dc_map` | none (fixed by the earlier audit) | - | - |
| 0c | 0x3E wires #282-284 (incl. the #283 ride), zipline #512 | `Wire_Create` 0x1981d8, `Player_Wire` 0x197658 | wire.rs, player.rs | none found. walkreal_0700000c rides all three ring wires | - | - |
| 0c | 0xFA ThirdIcon ×15 | `ThirdIcon_Create` 0x197070, `ThirdIcon_Update` 0x196e80 | wire.rs icons | none | - | - |
| 0c | 0xE7 ThirdCam ×4, 0x3B DynamicObject ×5 | `ThirdCam_Create`, `DynamicObject_Update` 0x18d3b8 | worldobj.rs | view and fade only (show/hide on channels, distance alpha) | draw | no (draw) |
| 0c | yard plates (ch 4/6/0x1B waves), parapet, display ground → walkway | `Trigger_Update`, `DroneSpawner_Control` 0x137e68, collision | triggers.rs, spawners.rs, world | none new. The parapet and plates traversal is the route lane's and walkreal_0700000c is green | - | - |
| 0c | objectives ch 0x1B/0x1C (0x23 lands on 0d), exit #556 | mission records [L], `Trigger_Activate` | mission.rs | none | - | - |
| both | 0xF0 kind-6 "007" pickups | `Pickup_Create` 0x18dda0 medal gate | pickup.rs | D-004 (known, task-sized, unchanged) | yes | no |

## The fix

`crates/nf-game/src/drone.rs`: `Player::disabled` (new). The GT walk's player candidate now
requires `!player.disabled` [M 0x17f9c8:124].

`crates/nf-view/src/scene.rs`: sets it to `self.disabled || (keypad open && keypad page drawn)`.
That is the same condition under which `step_bond` hands the pad to the keypad page.

Test (`interactables_0700000a_live::ceiling_guns_hold_fire_while_bond_is_disabled`): Bond walks
through #607 on real input and the wall guns hit him. With Bond disabled, 180 ticks pass with no
health loss and every gun's target clears. Sister: enabled again, they fire within 300 ticks.
On the old gate it fails (`left: 0.0, right: 78.4`: the guns kill the held Bond).

## Unproven

- That the real game's guns go silent during a keypad entry follows from the code [M], but no
  live capture was taken (no PCSX2 in this task). The PCSX2 question: on 0700000a, trip a laser
  that arms a gun with LOS to a keypad (for example ch 0x10 → #639 near keypad #648), open the
  keypad, and watch `GT_Track` (0x17f9c8) return 0 while `BL+0x94a` is 0.
- The cone/LOS endpoint row (muzzle and target+0x80) was not measured.

## Tests run (this branch, release, -j 3)

interactables_0700000a_live 15/15 (the new test included), interactables_0700000c_live 7/7,
walkreal_0700000a_live 15/15, walkreal_0700000c_live 6/6, walkreal_0700000b_live 8/8,
walkreal_07000012_live 4/4, gun_turrets_live 3/3, keypad_entry_live 10/10,
replay_parity_0700000a 1/1, replay_parity_0700000b 1/1, fix_npcs_live 4/4. nf-extract builds.
The four 0a/0c baselines were also green before the change.
