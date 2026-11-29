# Copter guns: barrel aim and gun B flash (s/copter-guns-1129)

Follows the copters audit (s/audit-copters-1129), its two open draw rows. Draw-side only: the sim
keeps the script pose for every part, so the firing math, the part spheres, the collide set and
the random stream are unchanged.

## The game [M]

- `Copter_FireGun` 0x17d828:55-62: on EVERY call while gun A (`rec+0x44`) is registered, before
  the fire cadence test, `Mat_LookAt(gun+0x90, gun+0xC0, target, CONSTANT_UP1, CONSTANT_UP2)` on
  gun A and gun B (`rec+0x48`), target = Bond's obj+0x30 with y + 0.5. It is called each tick of
  state 2 while `attackmode.159` is odd (0x17dbb8:194-198).
- `Mat_LookAt` 0x1df088: row 2 = normalize(target - eye), row 0 = normalize(up x row 2) with up =
  (0,1,0), or (1,0,0) when |up . row 2| > 0.999, row 1 = normalize(row 2 x row 0), translation =
  eye. Rows come out unit length. The constants: boot 0x1c7e78:69-79.
- Gun B: a shot primes its +0xF4 to 2 and clears obj+0xF0 bit 0x10 (0x17d828:94-95).
  `Copter_Update`'s head (0x17dbb8:104-113), every tick after the gate, sets bit 0x10 when the
  counter is 0 or counts down from 1. Gun B shows on the shot tick and the next one, hidden otherwise.
- Order: `control_add_object_to_list` 0x134698 inserts at the head and the walk (0x1336f8:54-68)
  runs head first. The copter's SP is made after the copter object (`Copter_Create` 0x17d340:46 then
  :68), so the SP poses the guns first and the copter turns them; the draw shows the turned pose.
  Script entities are unlinked from the walk (`Script_CreateEntity` 0x1d8968:170-174) and posed only
  by `Script_Interp` 0x1d9a08:99-110 (obj+0x90 only).

## The port

- `copter.rs`: `Copter::gun_b_hidden` (the head rule and the shot clear), `Copter::gun_aim`
  (set on every `fire_gun_tick` call, cleared at the top of `update`), `gun_look_at` (`Mat_LookAt`).
- `drone.rs`: gun B's hidden bit goes into `Scripts::hidden_objs` each tick (the copter pass and
  again after the copter SP's walk update, for the tick the SP first registers its parts);
  `copter_gun_look_at` runs right after the copter SP's `update_player` and writes the turned
  matrices to `Scripts::draw_pose`.
- `nis.rs` / `scene.rs`: `draw_matrix` reads `draw_pose` in the draw's entity reads
  (`script_entity_k`, `script_entity_index`, `entities`).
- Parts: 08 gun A 0x02000369 (stream 8 of 0x06000051), gun B 0x02000368 (stream 10); 12 gun A
  0x0200062E (stream 11 of 0x060005BD), gun B 0x0200062F (stream 13). All kind-0x31 entities, scale 1.

## Why draw-only

Writing the turned matrix into the sim object moved the shots: the port's gun round starts from
gun A's part-sphere centre (the audit's documented deviation; the game uses gun+0xC0, which the
turn does not move), so the turn swung the start point and the 08 Agent real-damage walk died at
the Hind. Draw-only keeps the shots exactly as on master.

## Tests

- `copter.rs` unit: `gun_b_shows_for_two_ticks_after_a_shot`, `fire_gun_aims_on_every_call`,
  `gun_look_at_builds_the_games_basis`.
- `copter_guns_live` (08 and 12, Bond held ahead of the nose): on every aimed tick the drawn gun A
  row 2 points at the target (cos > 0.9999) with a level row 0; gun B is drawn on exactly the shot
  ticks and the next ones; off the attack the script pose stands. Fails on the old code (cos 0.9986
  at the first attack tick on 08, 0.9968 on 12).

## Renders (headless --shot)

Gun B is the nose gun's muzzle-flash model. The old port drew it on every frame along the script
pose (a flame stuck under the nose between shots); now it shows on the shot tick and the next one,
aimed at Bond, and the nose gun turns toward him between shots. Seen on 08 and 12.

## Unproven

- The real-game look of the turn and the flash (a live check is pending).
- The muzzle start: the game adds the aim to gun A obj+0x30; for an unlinked script entity what
  writes +0x30 is not traced. The check prints +0x30 beside +0xC0.
- The game's zero-length `Mat_LookAt` arm (target on the eye) is not modelled.
