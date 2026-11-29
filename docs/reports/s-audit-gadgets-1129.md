# Audit: Bond's gadgets (s/audit-gadgets-1129)

Scope: the gadget arms of `Player_WeaponFiring` 0x1a5460 and `Player_Activate` 0x1a5170, followed
into their callees: the Q-Claw (Player_SetGrapplePoint, Player_InitGrapple, Player_SSGrapple,
Bullet_Delete's claw arm), the laser watch (Player_LaserPointer, Lock_Update case 0 kind 1), the
Q-Decryptor and keypads (Lock_Update cases 0/3/4/5), the Q-Worm (PCQWorm_Update/Activate), the
Micro-Camera and Remote Mine hints, the stunner and the tranquilizer dart guard states
(NDrone2_DSTATE_Taser / StunDart*), and the goggles (HUD_MonitorNightSight).

No change here moves the shared random stream.

Second pass (single-player grapple): the feet exit and the multiplayer line-of-sight drop are ported and wired. The hang point is ported as code with a test, but not wired; see the divergence table.

## Fixed

| Function | Address | Port | Difference | Fix |
|---|---|---|---|---|
| Player_SSGrapple | 0x192860:96-104 | nf-game/src/gadget.rs `grapple_tick` | The reel's pull cap is `MPSettings+0x180 == 0 ? 1.5 : 0.5`. The port always used 1.5, so a multiplayer Q-Claw reel ran three times too fast. | `GrappleState::mp` + `grapple_pull_cap`. Test `a_multiplayer_reel_caps_its_pull_at_half_a_unit_per_tick` (fails on the old cap). |
| Player_SSGrapple | 0x192860:51-52, :85-90, :65, :68-72; Player_SetGrapplePoint 0x195da0:23 | gadget.rs `grapple_tick`, player.rs `grapple_tick` / `feet_band` | The reel ends (phase 4, then the walk substate next tick) when the feet flag is set and the 15-tick hold BL+0x15E has run out. The flag comes from `Player_FeetOnPoint`, which `Player_CollisionHandler` 0x1949a8:75-77 runs for the grapple substate. The port never ended a reel early. | `GrappleState::{timer, feet}`. The reel tick runs the FeetOnPoint down-ray band after the move. Tests: `the_reel_ends_on_grounded_feet_only_after_the_hold_and_on_a_blocked_line_only_in_mp` and `a_reel_dragged_along_the_floor_ends_once_the_15_tick_hold_runs_out`. Both fail with the exit disabled. |
| Player_SSGrapple | 0x192860:85-88 | gadget.rs `grapple_tick`, player.rs `grapple_tick` | In a multiplayer match the reel ends when `Collide_LineOfSight(obj+0x30, point, obj+0x20, player, hook, 8)` fails. Single-player never casts the ray (the `||` short-circuit). | The caller's `line_of_sight_scoped(cel, pos, point, LOS_PROBE_8)`. Covered by the same gadget test, which panics if single-player casts the ray. |

### The floor-reel survey (`grapple_reel_survey_live`)

Every grapple point on every single-player level was fired at from every type-2 icon within 50.0: 41 pairs. The test settles Bond under the icon, aims and holds the fire through the real sim path. Results:

- Two reels end on the feet exit, and both leave Bond standing on the ledge top where they ended:
  - 0700000c, icon 7 to point 1: ends after 23 reel ticks at y 10.13, then stands at y 10.61.
  - 07000011, icon 0 to the point: ends after 18 ticks at y 53.00, then stands at y 53.38.
- No shipped reel drags Bond along a floor.
- The rest hang (16 pairs) or never latch. The 07000014 mouths' and SkyBridge points hang after 6 to 11 ticks. The 05 pulleys hang after 22 and 32 ticks.
- The test pins that a feet exit always leaves Bond standing.

The flag's second source, the HITTEST walkable count `+0x9C` [M 0x194188:128-131], is not read [S]. A probe with the port's capsule straddle as that count ended two more reels mid-air on 0700000c and 07000011. On 07000011 icon 0 it dropped Bond 9 units. The count's behaviour on a reel needs a live check: on 07000011, fire from the icon at (-5.81, 46.38, 24.39) at the point (-0.48, 55.86, 23.93), and see where the reel ends and whether Bond lands on the ledge.

## Divergence table (not fixed)

| Function | Address | Port location | Difference | Visible? | Fixed? |
|---|---|---|---|---|---|
| Bullet_Delete / Player_SetGrapplePoint / Bullet_update / Collide_PickObj | 0x12e660:55, 0x195da0, 0x12e7b0:116-120, :382-387, :441-475, 0x1eae80:91-107 | gadget.rs `pick_grapple_latch`, `grapple_bolt_speed`, `claw_hang_point` (ported, tested); scene.rs `claw_latch` (still the centre) | The hang point is the claw bolt's own position when it stops (`bullet+0xC0`), not the hook's centre, and the reel's < 2.0 arrival runs against it. The bolt moves `record+0x20` a tick (0.6667 for 0x50, 1.3333 for 0x51 [L]). Each tick's pick segment runs `max(step, 1.0)` from the pre-move position and hits when its closest point lies inside the hook's own sphere (no bolt radius). For a centre aim the stop sits about 0.5 to 1.2 short of the hook; the test case gives 19.17 for a hook at 20. | Yes: Bond hangs about 0.8 lower or further back | Code and test (`the_claw_hangs_bond_where_the_bolt_stops_not_at_the_hook_centre`), not wired into the latch. Wired, it turned 10 walk tests red: 07000014's mouths shaft entry hung at y 2.28 under the 2.40 vent lane (8 tests), and 0700000d's gantry landing missed its plate (2 tests). The bolt's random first step `(Rand_FRand(0.5)+0.5)*speed` moves the stop by up to 0.33 either way, enough to decide both routes. Live question: on 07000014, fire the claw from (45.2, -0.6, 42.95) at grapple #626 (45.30, 4.79, 42.86). Where does Bond's root hang (y), and can he land on the 2.40 lane? |
| Collide_PickObj (claw acceptance) | 0x1eae80:91-107 | gadget.rs `pick_grapple_point` / `pick_grapple_latch` | The port accepts a claw shot whose path passes within the hook radius + 1.0 (the bolt's obj+0xE8). The game's 0x200/0x201 segment arm tests the hook's own radius (obj+0x8C) with no bolt radius, so a shot skimming 0.64 to 1.64 from the hook latches in the port and misses in the game. | Yes: a near-miss that latches | No. 07000014's shaft entry relies on the 1.0 sweep (its header says so). |
| Bullet_update / Bullet_Delete | 0x12e7b0, 0x12e660:50-55 | scene.rs claw fire | The claw latches only when its bolt arrives. At 0.6667 a tick, a 16-unit shot takes about 24 ticks (0.4 s) of flight before the reel starts. The port latches on the press. The bolt's first-tick `Rand_FRand(0.5)` draw (and any later draws in its flight) is skipped on a latched press. | The reel starts about 0.4 s early on a long shot | No. Porting the flight delay changes every walk that grapples, and the draw moves the shared random stream. |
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

- nf-game lib: `grapple`, `reel_dragged` and `player::` filters, all green. The two exit tests failed with the exit disabled. The multiplayer cap test failed with the old cap.
- nf-view, all green on the final code (the hang point not wired):
  - gadget_grapple_live 1/1, grapple_skybridge_07000012_live 1/1 and grapple_reel_survey_live 1/1 (41 pairs).
  - mp_enviro_mods_live 8/8 and mp_world_sync_live 9/9.
  - walkreal_07000005_live 17/17, walkreal_0700000c_live 6/6, walkreal_0700000d_live 2/2 (2 ignored), walkreal_07000011_live 4/4 and walkreal_07000014_live 9/9 (1 ignored).
  - walkreal_0700000a_live 15/15 (run with the first pass).
