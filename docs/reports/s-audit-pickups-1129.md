# Audit: pickups (s/audit-pickups-1129)

System: ammo, weapon, armour and key pickups, the take reach, carry limits, the auto-switch, the
take messages and sounds, respawns. Entry points `Pickup_Update` 0x18e148, `Pickup_Handler`
0x18e650, `Player_EquipWeapon` 0x1a8a58, `Player_EquipAmmo` 0x1a8d18 and their callees. The
run-time push-out (`DroneWeap_DropWeapon` 0x17a2a0 / `Pickup_Create`'s sphere push) is covered by
another branch and was not touched.

The single-player take path is a close match to the decompile: the touch test (radius + 1.1,
distance from the player's position, line of sight from his sphere centre, first taker returns),
the refusal rules (full ammo, armour at 50, an unloaded first-person model), the clip-first ammo
rule, the carry caps (`ammo_data+2`, static), `Upgrade_Weapon` and the 0x1f/0x25 ammo remap, the
per-kind take sounds (0xF5 / 0x141 / 0x14C, else the placement's), the messages (0x200000D,
0x200000E, 0x200000F, 0x2000010, 0x2000013, 0x200004A, the kind-4 label, 180 ticks SP / 90 MP),
the respawn tail and the lifetimes all agree. The two fixes below are match-only.

## Fixes

1. **Professional Mode takes the old gun away** [M 0x18e650:167-205]. In a match with
   Professional Mode on (`MPSettings+0x1BC`, the lobby's Player Mods row), picking up a weapon the
   player does not own removes the first owned record in 2..=0x47 that is not the set's spawn
   weapon base (clip and owned byte zeroed, carried rounds kept), and if that was the gun in hand
   the hand switches to the new one. The port let a player carry every gun. `Inventory::take_pro`,
   used by the local take, the online local take and the shared per-slot inventory.
   Test: `pickup::tests::professional_mode_takes_the_old_gun_away`.
2. **An AR weapon set brings the launcher's ammo pile** [M 0x18f1b0:49-62, disasm
   0x18f280-0x18f31c]. When the weapon-set table entry is the AR (State of the Art kind 7,
   Phoenix Weapons kind 10, Explosives 1 kind 11, or Random), the game creates a second pickup
   beside the AR: kind 1, the 0x1B launcher's id, one 0x1B clip, glist 0x020007C4, at +0.1 on x
   and z, at rest, respawn 3. The port made only the AR. `Pickup::create_from_set_pile`, appended
   by `Scene::placed_pickups_from_placement` (the one list both the draw and sim builds use).
   Tests: `pickup::tests::an_ar_set_pickup_brings_its_launcher_pile`,
   `mp_pickups_visible_live::an_ar_weapon_set_puts_the_launcher_pile_beside_each_ar`.
   Needs a render look in a match: the pile draws through the existing by-model fallback
   (`obj` None), not checked on screen here.

Neither fix touches the shared random stream.

## Divergence table

| Function | Address | Port location | Difference | Visible? | Fixed? |
|---|---|---|---|---|---|
| Pickup_Handler (human, MP) | 0x18e650:167-205 | pickup.rs `take_ex` | Professional Mode one-gun eviction missing | yes (MP, Professional Mode on) | yes |
| Pickup_CreateFromSet | 0x18f1b0:49-62 | pickup.rs `create_from_set_row` | AR entry's kind-1 0x1B pile (glist 0x020007C4) not created | yes (MP sets with the AR) | yes |
| Pickup_CreateFromSet | 0x18f31c | (none) | `obj+0xE8 = 0.5` on the pile after the create; reader not traced | unknown | no |
| Pickup_Handler (bot, MP) | 0x18e650:62-99 | mp/botweap.rs:583 | Professional Mode eviction for bots (the class-2 arm scans 2..0x52 and skips 0x3B under a scenario flag) not modelled; noted there already | yes (MP bots, Professional Mode on) | no, queue |
| Player_EquipWeapon | 0x1a8a58 (entry gate) | drone.rs `take_pickup` / `update_pickups_net` | the first-person "loaded" gate reads `weapon_data[take id]+0xDC`; the port reads the RAW id's. Differs only where the remap changes the record (6 → 2/4/6/8, MP 4 → 2, 8 → 6) and the two skins differ in presence | rare (taking an unowned remapped handgun on a level without the raw skin) | no |
| Player_EquipWeapon | 0x1a8a58 (SP upgrade arm) | pickup.rs `equip_weapon` | a record whose base is 0x33 clears `BLData+0x286` (record 0x11's owned byte); no level gives both | no (no disc case: 0x11 is placed only on 0700000c, base-0x33 records only on the station kit) | no |
| Pickup_Handler message | 0x18e650:260-276 | scene.rs taken messages | language 1 swaps the ammo message's arguments (name, count) | only with that language | no |
| Pickup_Create | 0x18dda0:128-133 | pickup.rs `create_placed` | sound word 0 is stored as 0xFFFF (silent); the port keeps 0 | no (no kind 2/4/5 placement carries 0 [D census]; kinds 0/1/3/6 override the sound) | no |
| Pickup_Create | 0x18dda0 | pickup.rs `create_placed` | the port turns a kind-0 rounds-0 placement into `clip_size` rounds; the game keeps 0 (owned → ammo take refused, pickup stays) | no in placements (every rounds-0 kind-0 row sits in a template map at the origin [D]); script spawns not counted | no |
| Pickup_Update fall | 0x18e148:115-149 | pickup.rs `fall` | landing on a moving object (class not 2/5/0x11/0x1A) inherits its velocity and keeps falling; the port rests on static geometry only | rare (a drop landing on a lift or vehicle) | no |
| Pickup_Update | 0x18e148:193-201 vs fall | drone.rs `update_pickups` | port spins before the fall, game after | no (only the matrix order; kind 6 / MP) | no |
| Player_IsBetterWeapon | 0x1a6eb0 | pickup.rs `is_better_weapon` | game keeps the LAST matching slot, port the first | no (the 18 `BestWeapon` bases are distinct [L ee_start_05]) | n/a |

## Checked and matching

`Pickup_CreateSimple` 0x18f348 (refused ids 1/0x45/0x47/0x50/0x51/0x53, 0x6a/0x6e → 0x33, the
SP/MP lifetimes 7200/1800), `Pickup_Create`'s argument order from `parsemap_create_dynamic_objects`
(disasm 0x1d05ac-0x1d05ec: lifetime 0 for placements, label +0x44), the set respawn 3,
`Player_EquipAmmo` (clip-first for flag 0x10, the return value), `Player_EquipKey`,
`Upgrade_Weapon` (u32 tables, idempotent under the double call in `Player_EquipWeapon`), the
armour refusal and hard 50.0, the hidden-pickup take, the lifetime not running on a touch tick.

## Unproven

- The pile's on-screen look and its `obj+0xE8 = 0.5` store.
- Professional Mode online: the shared slot inventory gets the same eviction, but no two-instance
  match was run.

## Tests run

- `cargo test -p nf-game --lib pickup::` 20/20 pass; with each fix neutralised the two new tests fail.
- nf-view live: mp_pickups_visible_live 3/3, mp_pickup_take_live 2/2, local_match_bot_pickups_live 3/3, fix_pickups_ammo_live 4/4, pickups_g029_live 4/4; walkreal_07000001 7 pass (1 ignored, pre-existing), walkreal_07000005 17/17, walkreal_07000008 6 pass (1 ignored, pre-existing).
