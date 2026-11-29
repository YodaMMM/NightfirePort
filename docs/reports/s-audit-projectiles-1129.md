# Audit: Bond's projectile weapons (s/audit-projectiles-1129)

Scope: the rocket launchers (0x2c-0x2f), the grenade launcher (0x2a/0x2b), hand grenades
(0x34-0x36), the remote mine 0x37, the tripbomb 0x3a, the satchel family 0x3b-0x40/0x6c, the
darts (0x41/0x43/0x44), Oddjob's hat 0x45 and the smoke canister 0x69, against `Bullet_init`
0x12c5a0, `Bullet_update` 0x12e7b0, `Bullet_CollisionHandler` 0x12ce80,
`Bullet_handle_object_destruction` 0x12cd98, `Bullet_DoTrails` 0x12d890, `Bullet_homing`
0x12f358, `Bullet_heatseekable` 0x12f248 and `Player_WeaponInitBullet` 0x1a4bf0. The guard
throw side (`DroneWeap_ThrowGrenade`) was out of scope.

Port locations: the thrown family rides `crates/nf-game/src/grenade.rs` (`Grenade::update`) and
the Drones tick's grenade loop in `crates/nf-game/src/drone.rs`; the launch is the grenade arm of
the fire path in `crates/nf-view/src/scene.rs`; rockets, darts and the other non-grenade rounds
are `PlayerBullet` (`fire_player`, `update_player_bullets`, the `Bullet_homing` port) in
`drone.rs`.

Record flags used below [L ee_start_05.bin weapon_data @0x2bf150, dumped through
`WeaponData::from_action_elf`]: 0x2a +0x6C 0x828 / +0x70 0x4; 0x2b 0x828 / 0x280; 0x34 0x8c08 /
0x280; 0x35 0x8c08 / 0x2280; 0x36 0x8c0a / 0x20280; 0x37 0x8c08 / 0x18300; 0x3a 0xc08 / 0x80100;
0x3b 0xc08 / 0x300; 0x45 0x20c08 / 0x100; 0x59/0x5b 0xc08 / 0x2300 (speed 0); 0x2c 0x12204 / 0x4;
0x2e 0x32200 / 0x4. No grenade-path record carries the +0x6C 0x200 quarter-speed bit.

## Divergences

| Function | Address | Port location | Difference | Visible? | Fixed? |
|---|---|---|---|---|---|
| `Player_WeaponInitBullet` | 0x1a4bf0:154-164, 226-245 | scene.rs, grenade arm of the fire path | The game re-aims every round, the thrown family included, from the shifted start (head / datum-0 midpoint) at the snapped aiming point: `Vec_Normalise(aim - start)`. The port's grenade arm moved the start but threw along the raw view ray, so throws landed off the crosshair by the head-hand offset (0.23 u at a floor point 2.2 u out on 07000015). | Yes: satchels, tripbombs and close frags land beside the crosshair | Yes |
| `Bullet_CollisionHandler` | 0x12ce80:194-206 (char contact, bVar7 = 0) | drone.rs grenade loop | A `+0x70 & 0x4` contact round on the grenade path (the MGL 'Grenade' 0x2a) detonates on the first solid node of its pick, guards included. `Grenade::update` tests the world only, so the round flew through the guard and burst on the wall behind him (8.5 u away in the test). | Yes | Yes |
| `Bullet_CollisionHandler` | 0x12ce80:118-125 (char contact with +0x70 & 0x80); :232-249 (a 0x100 record hitting class 2/3 sets state 1, iStack_100 = 1, into the bounce block) | grenade.rs `Grenade::update` | Bouncing records (0x2b, 0x34-0x36) bounce off a guard's body (`Control_InheritVelocity(10.0)`, then the reflect), and sticky records (0x37, 0x3a, 0x3b, 0x45) bounce off a guard instead of sticking. The port's grenades pass through guards (only the hat has its own contact kill). | Yes: a frag thrown at a guard should bounce off him | No (needs the body hit normal and the velocity inheritance; queue it) |
| `Bullet_CollisionHandler` | 0x12ce80 LAB_0012d4bc vs LAB_0012d478 | grenade.rs bounce arm | The `hit + normal * 0.04` park sits in the 0x100 stick arm only; the bounce block for 0x80 records moves the round by `HITTEST+0x10 * FRAME_RATE_DIV` (zeroed every tick by `Collide_Update` 0x1ea398:50). The port parks every bounce at `hit + normal * 0.04`. The writer of HITTEST+0x10 is not traced. | No (millimetres) | No |
| `Bullet_CollisionHandler` / `Bullet_update` | 0x12ce80 bounce block (`BU+0x104 = 1` when HITTEST+0x14 > 0); 0x12e7b0 case 1 gravity gate `BU+0x104 == 0` | grenade.rs `resting` | The game's zero-speed round gets gravity again next tick unless the collision push was upward; the port latches `resting` and never moves it again. The end state matches (the round sits); the per-tick re-contact (and any 0x51c sounds below count 15) is not measured. | Unproven | No |
| `Bullet_update` | 0x12e7b0 default case (state 0) | grenade.rs | The spawn tick applies no gravity (the arm lives in case 1); the port adds one gravity step on the spawn tick. The game's move also uses the pre-gravity speed with the post-gravity direction. | No (0.003 u) | No |
| `Bullet_DoTrails` | 0x12d890 fuse arm (0x59 and 0x5b never decrement) | grenade.rs fuse | Records 0x59/0x5b (+0x70 0x2300, speed 0) never tick their fuse in the game; the port's grenade path would tick it and run the flash branch at 210. No SP pickup or loadout granting them was found in this pass (not checked exhaustively). | Unproven reach | No |
| `Bullet_handle_object_destruction` | 0x12cd98, via a round's pick | drone.rs `Grenade::round_pick` | The port lets a round destroy only STUCK gadgets. In the game any class-5 object the pick reaches whose record passes (+0x68 & 0x4000, +0x70 & 0x80204: the frag 0x34 passes) blows up when shot. Whether a flying or resting frag's glist (0x20002af) is pickable (collision triangles, obj+0xF0 & 0x20) is not traced. | Unproven | No |
| `Bullet_homing` | 0x12f358 (`obj+0xF6 != 0` early return) | drone.rs homing block | Not ported. obj+0xF6 is the first-bounce latch; the homing rockets detonate on contact, so the arm looks unreachable for them. | No | No |
| `Bullet_update` guided arm | 0x12e7b0:191-202 | drone.rs `steer_missile` | The game zeroes a steering input that pushes past +-0.995 of vertical when the direction is already past it; the port clamps at the limit (already noted in the code). | Rare (steering straight up or down) | No |
| `Bullet_homing` (hat path) | 0x12f358:92 `Collide_LineOfSight(..., 8)` | drone.rs grenade loop, hat homing | The hat's lock uses the plain world segment; the rocket path uses the bit-8 drop trace (`segment_bullet_clear`). Foliage blocks the hat's lock in the port, not in the game. | Rare | No |

Checked and matching: `Bullet_init` fuse values (210 / 300 / satchel family / 0x69 5.0 / mine
420 or 7777), the 0x200 quarter speed and the `Bullet_DoTrails` 2% ramp, the bounce coefficient
table, the 20-bounce cap and the slow-bounce zero, the 0x51c / 0x15 / 0x13 bounce sound gate, the
contact detonation on walls, the tripbomb 120-tick arm and 6-placed cap, the satchel countdown
and burn scramble, the mine detonator re-arm, the homing scan (1000 u, 0.66 cone, LOS, 0.01 per
axis clamp), `Bullet_heatseekable`'s class 2 and class 0 arms, the guided camera hand-off and the
launch whoosh handle.

## Fixes

1. Thrown projectiles are re-aimed at the crosshair point from the head/hand start
   (`scene.rs`). The aim snap is a pure ray query with no random draws. The MP net shot keeps
   the raw view ray (its replay throws from the slot's head).
2. The grenade launcher's contact grenade bursts on the guard it hits (`drone.rs`, the grenade
   loop: the tick's flight segment against the live drones' hit volumes, nearest first, before
   the world contact is handled).

Neither fix adds or removes random draws. Both change where a thrown round flies or bursts, so
a run that throws a grenade (or fires the MGL at a guard) sees later events (blast debris,
guard reactions) on a different path.

## Tests

`crates/nf-view/tests/projectile_audit_live.rs`:
- `the_frag_is_thrown_at_the_crosshair_point`: old code misses the crosshair point by 0.2256 u,
  new code by 0.0014 u.
- `the_mgl_contact_grenade_bursts_on_the_guard_it_hits`: old code bursts 8.487 u past the guard,
  new code 0.271 u from his spine box.

Re-staged by fix 1 (the laws they pin are unchanged; the old staging relied on the off-crosshair
throw):
- `fix_grenade_types_live::the_stun_stuns_the_guard_for_3600_and_drops_his_weapon`: pitch -0.9
  (81 degrees down) now throws the grenade at Bond's own feet, so the stun lever aims at -0.5.
- `grenade_bounce_debris_live::mgl_contact_blast_on_metal_throws_metal_debris`: the metal premise
  is read along Bond's view ray and the pitch is searched; at pitch 0 the round dropped under a
  thin metal face onto a surface-2 member behind it, at -0.09 it bursts on metal (kind 5).

Walks: `walkreal_0700004a_satchel_live` green. `walkreal_07000011_live` (real_damage_00agent) and
`walkreal_07000016_live` (chasers real_damage_00agent) fail with Bond dying, and fail the same way
with both fixes switched off on this master (pre-existing, not caused here).

## Open questions for a live check

- Does a thrown frag bounce off a guard's body in the real game (row 3)? Throw one at a guard's
  chest from 3 u away.
- Can a resting or flying frag be shot to detonate it (row 8)?
