# s/audit-water-1129: water system audit

Scope: entering and leaving water, swim movement, diving and surfacing, the air meter (drowning
timing excluded, fixed elsewhere), currents, weapons under water, guards and water, water level
changes (the 07000046 plane), and the underwater state other systems read.

The random stream is not touched by either change (no draw added or removed; no SP walk path is
expected to reach the new branches, see below).

## Where water exists on the disc [D census over `nf_view::dev::LEVELS`]

- 0xC023 water cels: 07000002 (5 placements, 4 room cels), 07000016 (1, the silo pool),
  07000041 (1, the MP pool: surface -2.766, floor -3.816, a 1.05 deep basin).
- SimpleScripts with the water-plane flag (param 7): one, 07000046 #54 `WaterLevel`, channel
  0x26 (#55, a kind-0x29 placement, carries 0x26 in its param 0; its role is not traced here), 2 keys y -14.82 -> -9.06 over 300 ticks.
- No current or flow mechanic exists in the player's water functions (nothing in
  `Player_InWater`, `Player_MonitorAir`, the case-3 tail of `Player_Update` or the
  `Player_Collision` water arm pushes the player sideways).

## Fixed

1. **Water-plane SimpleScripts set their cel's surface** [M `SS_Update` 0x1a9948:134-136,
   `SS_Create` 0x1a9c58:48-50]. Every update of an SS whose ext+0x2A (param 7) is set writes
   obj+0x84 (its world-sphere centre y, as last built) into `cel+0x90` of its cel. The port had
   no reader for param 7, so 07000046's room never became water. Now `Ss::water` +
   `SsList::water_levels` carry the write and the Sim applies it to the cel holding the sphere
   centre. Test: `water_switch_46_live::the_pool_plane_sets_and_raises_its_cels_water`
   (-500 on the old code; -14.82 at rest, rising to -9.06 after ch 0x26).
2. **A match player never swims; a root under the surface stops gravity** [M `Player_InWater`
   0x195e50:17-20: with `MPSettings+0x180` set the arm skips `ChangeSubState(3)`;
   `Player_Collision` 0x194df0:99-149: the default substate arm jumps past `WldGravity`, the
   ground zeroing, the +-45 clamp and `pos += vel` when the root is under `cel+0x90`]. The port
   entered the swim substate in MP and always applied gravity to the walk. `LadderCtx::mp` carries
   the flag (`Drones::mp_master != 0`) on both the local and the remote tick. Tests:
   `player::tests::a_match_player_wades_instead_of_swimming` (old: swims; with the MP gate but no
   gravity skip: sinks to -15.9),
   `water_switch_46_live::a_match_player_walks_through_the_07000041_pool` (old: substate 3).

What a player would notice from these: as far as the shipped maps go, very little.
- 07000046's `WaterLevel` plane has collision (object flags 0x41, material 0 tris, not in the
  0x20/0x1000 skip masks of `Collide_PickObj` 0x1eae80:72-90). The rising plane lifts whoever
  stands on it, so no root or head ends up under the new surface. The fix is a parity change. If
  the plane is not solid in the real game, the room becomes a flood trap, and that is unproven.
  A live check would settle it: on 07000046, stand in the room under the plane at rest, set ch
  0x26, and see whether the player is lifted or submerged.
- 07000041's pool is shallower than the standing root (floor + 1.1 sits above the cel's top), so
  walking in from the bank never enters the water cel in either mode. The MP change shows only
  when the root ends up under the surface by some other route.
- SP: the walk reaches the new gravity skip only on a substate fallback tick (ladder/wire/zipline
  dismount with the root under the surface). `Player_Collision` runs the same skip there.

## Divergence table

| Function | Address | Port location | Difference | Visible? | Fixed? |
|---|---|---|---|---|---|
| SS_Update water write | 0x1a9948:134-136 | ss.rs `SsList::tick`, scene.rs after the drones tick | param 7 SS never wrote `cel+0x90` | not on shipped content (solid plane, see above) | yes |
| Player_InWater MP arm | 0x195e50:17-20 | player.rs `enter_water` | MP entered the swim substate | MP only; no shipped MP map lets a player's root under a surface by walking | yes |
| Player_Collision water skip | 0x194df0:99-149 | player.rs `physics_tick` (`wading`) | the walk took gravity and integrated vel with the root under the surface | MP (as above); SP only on dismount fallback ticks | yes |
| Player_Collision water skip, swim | 0x194df0:144 | player.rs `physics_tick` (`swimming`) | the game's gate is root-under-surface, the port's is the substate: a swimmer whose root sits between surface and surface + 0.3 (pushed up by a slope while still in substate 3) gets gravity in the game, none in the port | marginal (a 0.3 band on a bank) | no |
| Player_InWater 0x100 flag | 0x195e50:16 | not modelled | `*(obj+0xdc)+0x60 \|= 0x100` while the root is within 0.3 of the surface | no known reader in this audit | no |
| Player_InWater entry and the case-3 swim exit, `+0x130 = 2` | 0x195e50:25, 0x193600:189 | not modelled (player.rs notes "+0x130 not modelled") | entering and leaving water starts the view-pitch auto-level: BL+0x8a8 eases to BL+0x8ac (0 after a walk tick) at 0.075/tick, while 0x957 == 0, until a look input sets +0x130 = 1 [M Player_Update 0x193600:262-280, Player_Aiming 0x1a1d28:72]. The same machine runs on foot through option byte PlayerSetting+0x07 (default 1 [M Input_Init 0x17edd8]) on speed-class changes [M Player_SSWalk 0x192310:55-68]; the port has neither | yes: the view levels out after a dive or a climb-out when the look is left alone | no: camera feel, left for a decision |
| Player_MonitorAir no-cel early return | 0x191a70:52-54 | player.rs `monitor_air` | obj+0x20 == 0 returns before any air change; the port refills against the -500 default | no (a cel-less player only when out of the world) | no |
| Player_MonitorAir head | 0x191a70:50-53 | player.rs `monitor_air` | the game tests the animated head bone, the port the fixed standing eye (already documented in the code) | small: threshold height differs by the bone's offset | no (needs a skeleton) |
| Player_MonitorAir zero-g surfaced | 0x191a70:57, :98 | scene.rs `swim_prev_under` | in substates 8/9 the game takes the refill/surfaced arm under water (`surfaced = 1`, the gasp); the port keys the sounds and the fire refusal on `underwater`, which ignores the substate | no (no space level has a water cel [D census]) | no |
| Drone_CollisionHandler water skip | 0x140968:163-170, 254-262 | drone.rs `collision_handler` | a drone whose root + 0.3 is under its cel's surface takes no gravity and no `pos += vel` (it hangs in the water); the port has no drone water at all and lets it sink | rare: a guard dying into the 07000002 bath pools would float near the surface in the game and lie on the bottom in the port. Guards 8-12 there stand on the pool walkways at y 5.4-6.3 | no: needs a per-drone cel link (Drones carry none); queue it |
| Player_Aiming scope under water | 0x1a1d28:188-191 | input.rs `PadDriver::tick` | already ported (x0.4 / x0.7) | - | already |
| Player_WeaponFiring under water | 0x1a5460:503-506 | scene.rs `under_block` | already ported | - | already |
| Player_PositionCamera eye ease | 0x18f5d8:113-128 | player.rs `monitor_air` | already ported | - | already |
| Env_WaterRipple | 0x17c118 | env.rs, scene.rs, drone.rs | already ported | - | already |
| HUD_UpdateAirPane | 0x1a11c8 | nf-view hud.rs | draw side, not reviewed (off limits) | - | - |
| Bubble_Update | 0x1aca48 | none | no caller found in the decompile; draw-only particle | - | - |

## Tests run

- `cargo test -p nf-game --lib -- player:: ss::`: 38 passed.
- `water_switch_46_live` (new): 2 passed; both fail on the old code (checked by disabling each
  change).
- `fix_swim_live` 4, `fix_swim_entry_live` 2, `swim_height_02_live` 2, `ladder_underwater_02_live` 6,
  `fix_ladder_water_live` 4, `simplescript_live` 2: all passed.
- walkreal_07000002_live 5/5, walkreal_07000041_live 15/15 passed. walkreal_07000016_live 18/19:
  `walk_the_chasers_defeat_completes_the_mission_on_real_damage_00agent` fails (Bond dies at tick
  17520 at (-13.44, -21.98, -172.46)). It fails identically with both changes switched off, so
  it was already failing before this branch.
