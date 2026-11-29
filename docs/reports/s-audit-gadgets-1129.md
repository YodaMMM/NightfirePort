# Audit: Bond's gadgets (s/audit-gadgets-1129)

Scope: the gadget arms of `Player_WeaponFiring` 0x1a5460 and `Player_Activate` 0x1a5170, followed
into their callees: the Q-Claw (Player_SetGrapplePoint, Player_InitGrapple, Player_SSGrapple,
Bullet_Delete's claw arm), the laser watch (Player_LaserPointer, Lock_Update case 0 kind 1), the
Q-Decryptor and keypads (Lock_Update cases 0/3/4/5), the Q-Worm (PCQWorm_Update/Activate), the
Micro-Camera and Remote Mine hints, the stunner and the tranquilizer dart guard states
(NDrone2_DSTATE_Taser / StunDart*), and the goggles (HUD_MonitorNightSight).

No change here moves the shared random stream.

## Fixed

| Function | Address | Port | Difference | Fix |
|---|---|---|---|---|
| Player_SSGrapple | 0x192860:96-104 | nf-game/src/gadget.rs `grapple_tick` | The reel's pull cap is `MPSettings+0x180 == 0 ? 1.5 : 0.5`. The port always used 1.5, so a multiplayer Q-Claw reel ran three times too fast. | `GrappleState::mp` + `grapple_pull_cap`. Set from `Sim::mp` for the local body and `true` for networked bodies. Test `a_multiplayer_reel_caps_its_pull_at_half_a_unit_per_tick` fails on the old cap (pull reads 1.5) and passes on the new one. |

## Divergence table (not fixed)

| Function | Address | Port location | Difference | Visible? | Fixed? |
|---|---|---|---|---|---|
| Player_SSGrapple | 0x192860:79-88 | gadget.rs `grapple_tick` phase 1 | In MP the reel ends (phase 4) when `Collide_LineOfSight(player+0x30, point, cel, player, grapple obj, 8)` fails. The port has no LOS break. | MP only: a reel through a closing gap or an obstacle keeps going | No. The port's point is the object's centre, not the bolt's contact point (row below), so a straight LOS to the centre can clip the mount wall. That needs the bolt position first. |
| Player_SSGrapple | 0x192860:84-86 | gadget.rs `grapple_tick` phase 1, player.rs `grapple_tick` | The reel also ends when the feet flag (`AnimObj+0x60 & 8`, from `Player_FeetOnPoint` in `Player_CollisionHandler` 0x1949a8:76, which runs for substate 2) is set and the 15-tick timer BL+0x15E (`Player_SetGrapplePoint` 0x195da0) has expired. The port forces `grounded = false` and never ends a reel early. | Only on a reel that drags Bond along a floor or onto a ledge top before he is within 2.0 of the point | No. No proven level spot hits it. A port fix would need the feet probe run on the reel tick. Open question: does any shipped grapple point reel Bond along a floor for more than 15 ticks? |
| Player_SetGrapplePoint / Bullet_Delete | 0x195da0, 0x12e660:50-55 | scene.rs claw latch, gadget.rs `pick_grapple_point_walled` | The hang point is the claw bolt's position when it dies (`bullet+0xC0`), not the grapple object's centre. The reel's arrival test (< 2.0) runs against that point. The port reels toward the centre. | Possibly: Bond may hang slightly short of where the game hangs him | No. The bolt's per-tick step (where it sits on the contact tick) is not traced. |
| Player_SSGrapple tail | 0x192860:132-146 | none | The point and Bond's y follow the grapple object's motion (`obj+0xC0 - obj+0x40`), and the link drops when `obj+0xFE & 1`. | No: every grapple point found is static | No |
| Player_WeaponFiring claw gate | 0x1a5460:515-528 | scene.rs `use_block` | `BL+0x160 != 0` (a claw bolt in flight, set in Bullet_init 0x12c5a0:260 and cleared in Bullet_Delete 0x12e660:38) refuses a second fire. The port has no bolt and latches at once. | No | No |
| Lock_Update case 5 | 0x1ae3d8:346-364 | scene.rs `pda_tick` | The decryptor screen's solved digits are the lock's real KeyCodes digits (DAT_002a37d8). The port shows a hash of the code index. The scramble digit uses `Rand_Rand(10)` from the shared stream on each odd progress tick with a contact. The port draws nothing. | The digits on the decryptor screen differ from the keypad's code. The RNG draws shift the shared stream during a decode. | No. The screen is draw data, which is off limits here. The RNG half would move the shared random stream, so it needs the stream batch. |
| Player_WeaponFiring decryptor digits | 0x1a5460:155-194 | scene.rs `pda_tick` | After a decode ends, the view model keeps the digits for FRAME_RATE ticks (+0xF6), then clears all four datums. The port's `pda_hold = 60` matches. | n/a | Matches |
| Player_LaserPointer | 0x1a65d8 | scene.rs `laser_sight` | Beam mesh, flicker and dot only. | Visual only | Out of scope (draw) |
| Player_SSScanMode | 0x193098 | none | Entered only through the debug fly toggle (`debug_scanmode`, C_CHCHFLY_Handler 0x215c70). It is not a gadget. | Unreachable in normal play | No |
| HUD_MonitorNightSight | 0x19e9d8 | nf-game/src/hud_pane.rs `MonitorNightSight::tick` | Read in full: the guard ladder, the goggles arm, the 0 → 1 → 2 → 0 cycle and the +3 / -1 battery with an 1800 cap all match. | n/a | Matches |
| Lock_Update case 0 kind 1 | 0x1ae3d8:47-121 | lock.rs `burn` / `idle_tick` | The burn rates (3 for 0x4E, 10 for 0x4F), the grace of 2, the +1 refill and the < 4 completion with sound 0x249 all match. | n/a | Matches |
| Lock_Update case 5 decode | 0x1ae3d8:296-374 | lock.rs `decrypt_tick` | The +1/+3 rates, the -4 decay, the 3000 cap, the thresholds of (4-d)*40, the reset to 5 and sounds 0x5db/0x5da all match. | n/a | Matches |
| PCQWorm_Update / Activate | 0x1aee20, 0x1b0840 | useobj.rs, drone.rs | The install on a 0x58 contact, the code message 0x2000014, the KeyCodes flag and the channel write all match. | n/a | Matches |
| DSTATE_Taser / StunDart family | 0x162b98, 0x163430, 0x163570, 0x163700 | drone.rs `handle_taser` / `handle_dart` | Read in full: the enter, re-arm, wake and drop bands all match. | n/a | Matches |

## Tests run

- `cargo test -p nf-game --lib grapple`: 10 passed. The new test failed with the old cap restored.
- nf-view, all green: gadget_grapple_live 1/1, grapple_skybridge_07000012_live 1/1,
  mp_enviro_mods_live 8/8, mp_world_sync_live 9/9, walkreal_07000005_live 17/17,
  walkreal_0700000d_live 2/2 (2 ignored), walkreal_07000014_live 9/9 (1 ignored).
