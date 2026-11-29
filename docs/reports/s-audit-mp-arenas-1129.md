# s/audit-mp-arenas-1129: multiplayer arena objects audit

No change here moves the shared random stream. One fix, MP only (needs the two-instance check):

- **In a match, the Q-Claw reels at the game's speed.** The reel ramps 0.05 a tick up to 0.5 in a
  match and to 1.5 in single player [M `Player_SSGrapple` 0x192860:96-101; disasm 0x19295c-0x192998:
  `lw v1,0x180(MPSettings)`, the MP arm loads 0x3f000000, the SP arm 0x3fc00000]. The port reeled at
  1.5 everywhere, so a match grapple pulled three times too fast. `GrappleState` now carries the match
  flag (`mp`), set at the latch (local Bond: `Scene::mp.is_some()`; net remotes: always set, they exist
  only in a match). Single player is unchanged.

## Scope

Arenas 0x07000023..0x29 and 0x0700004b, plus 0x07000046. The placement kinds the arenas carry
[D `nf-extract level-survey`]: 0x19 sound/path, 0x20 Break, 0x24/0x2a sky, 0x25 MP spawn, 0x26 MP
object, 0x31 FuseBox, 0x34 GunImp, 0x3a Grapple, 0x47 static, 0xd9 script player, 0xda Car, 0xdb Door
(Sub Pen), 0xe1 Destroy, 0xe2 SS (Ravine), 0xe3 Flicker, 0xe4 Hurt, 0xeb Trigger_Touch (Sub Pen),
0xf0 Pickup, 0xff. Every create/update function behind those kinds was grepped for an MP branch
(`MPSettings`/`MPGame` reads); the ones with one are listed below, plus the vehicles.

## Divergence table

| Function | Address | Port location | Difference | Visible? | Fixed? |
|---|---|---|---|---|---|
| Player_SSGrapple | 0x192860:96-101 | gadget.rs `grapple_tick` | Reel cap 0.5 in a match, port 1.5 | yes, the reel speed | **yes** |
| Player_SSGrapple | 0x192860:85-88 | gadget.rs / player.rs `grapple_tick` | In a match the reel ends (substate 0) on any tick where `Collide_LineOfSight(obj+0x30, BL+0x140, mask 8\|4, ignoring Bond and the grapple object +0x154)` is blocked. The port has no such exit (`world.rs LOS_PROBE_8` already names the mask) | rarely: a reel whose line is cut drops Bond | no: needs the port's point to sit in open air off the hook mesh, unproven; a wrong LOS would kill every match grapple |
| Car_Activate / Player_Activate class 0x28 arm | 0x131c48, 0x1a5170:142-145 | car.rs `Car::activate` exists, no caller | The arenas' tanks/helicopters (Enviro-Mods Vehicles row) draw but cannot be used: the Use press never reaches `Car_Activate`. The game's arm has no MP gate | yes | no: `Car_Update` 0x1307d8 (about 600 lines: tank branch, shell/MG fire) is unported |
| Car_Update / Car_CollisionHandler / Car_Deactivate / HUD_UpdateCarPane | 0x1307d8, 0x131838, 0x131d88, 0x1a15a0 | car.rs (state machine, no wiring) | No driving, no vehicle fire, no 30 s respawn (0x708), no RC-car HUD pane in play | yes, follows from the row above | no |
| Car_Create, Random option | 0x1305b0:36-43 | lib.rs:1904 `create_walk` (shared stream) vs scene.rs MISC_KINDS (private `seed ^ 0x43415253` stream) | The sim's car list and the drawn variant roll Random from two different streams, so a Random match can store a tank where a heli is drawn. Harmless while the cars are not usable | no (latent) | no |
| Car_Create, non-MP load | 0x1305b0:13-16, 29-58 | scene.rs MISC_KINDS (SP arm draws 0xda with `heli = false`) | Off a match the gate passes and option word 0 falls to the helicopter byte, the body swapped to 0x2000194 and raised 1.5. The port's SP draw shows the tank body. Only 07000046 carries an SP 0xda placement [D census] | only if 07000046 is reachable (below) | no: draw code |
| Pickup_Handler | 0x18e650:324-327 | scene.rs:6821 | Take message 90 ticks in a match, 180 SP | matches | - |
| Pickup_Create | 0x18dda0:138-144 | scene.rs `placed_pickup_from_placement` | Every MP pickup spins | matches | - |
| Pickup_CreateFromSet | 0x18f1b0 | pickup.rs `create_from_set_row` | Set row from MPSettings+0x1B4, respawn 3 (30 s), AR grenade pile | matches | - |
| Pickup_Update | 0x18e148:183-189, 221-260 | pickup.rs / drone.rs, bots.rs | State-2 respawn wait `FRAME_RATE_INT * respawn * 10`; bot takers in a match | matches | - |
| Door_DoMsg | 0x135f18:13 | door.rs `do_msg` | No door hint text in a match | matches | - |
| GunImp_Create / GunImp_Activate | 0x131f20:52-63, 0x132f00:28 | gunimp.rs, scene.rs | Emplacements row gate, turret = weapon set / Rand(10) | matches (Random roll on a private stream, documented) | - |
| Destroy_Create / Destroy_Update | 0x12c318:14-15, 0x12c4f8 | scene.rs, props | Explosive Scenery row gate; no MP respawn in the game either | matches | - |
| Hurt volumes (kill floors) | 0x13fff0 class-0x27 MP arm, 0x188f70:190-195 | scene.rs bot/player hurt arms | Type 6 kill floors on 0700004b/07000025/07000026 kill and score | matches | - |
| MP_Pickup_Process | 0x18a168 | bots.rs:3378 (`v == 0 \|\| v < now`) | The game clears expired visit stamps, the port treats an expired stamp as free; same choice. The game's loop clears 4 floats per pickup only | not checked further (bots) | - |

## 07000046

- The archive carries one 0xda vehicle, a Q-Worm PC (0x35), 3 doors, 10 SS movers, 7 hurt volumes
  (the Icicles) [D level-survey].
- No aligned 0x07000046 word exists anywhere in ACTION.ELF and no decompiled function names the code
  (the only hits are unaligned bytes inside code) [D byte search]. The MP map wheel `mp_level` lists
  only the eight arenas [M menu.rs MP_MAP_ROWS]. So no shipped table loads it; whether some computed
  code reaches it is unproven.
- If it is loaded off a match, `Car_Create` makes the vehicle (helicopter variant on option 0) and
  `Player_Activate`'s class-0x28 arm would let Bond take it: no MP gate on either [M 0x1305b0:13-16,
  0x1a5170:142-145, 0x131c48]. In the port it is drawn only (see the table).

## Tests

- `nf-game --lib grapple`: 10 passed, including the new `the_match_reel_caps_at_half_a_unit_per_tick`
  (red on the old cap: "match reel: 0.5 a tick (got 1.5000019)").
- `nf-view --test mp_grapple_reel_live` (new, real path: Skyrail 07000024 loaded as a match with
  the Grapple row on, Bond under grapple point 1, the claw drawn and fired through the scene's fire
  arm): 1 passed, reel 41 ticks, max step 0.500, pull 0.500. Red on the old cap: max step 1.350.
- `grapple_skybridge_07000012_live` 1/1, `grapple_hook_live` 3/3, `mp_enviro_mods_live` 8/8,
  `walkreal_07000014_live` 10/10.

## Unproven / for the real game

- The MP grapple line-of-sight exit: how often a live match reel is cut by it.
- Whether anything in the game loads 07000046.
