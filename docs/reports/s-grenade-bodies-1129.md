# Grenades against guards' bodies (s/grenade-bodies-1129)

Follow-up to s/audit-projectiles-1129 (its commit is cherry-picked as the base of this branch:
the MGL contact arm and the crosshair re-aim it adds are the same hunks).

## What the game does [M]

**The pick.** A thrown round's HITTEST is armed every flying tick (`Bullet_update` 0x12e7b0
tail :425-465). A move under half the probe radius (`max(0.25, obj+0x8C)`, 0.25 for the grenade
family) uses the 0x101 point form: a 0.25 sphere at the pre-move position. Any longer move uses
the 0x201 ray form, from the pre-move position along the flight, `max(1.0, move)` long. A guard
is a jointed object (obj+0xFA & 8, no glist collision), so `Collide_Intersect` 0x1ebaa8 hands
it to `Collide_Jointy` 0x1ec180. That function tests the guard's `AnimGetCollData` boxes in
list order, and the first box that takes the round wins:
- 0x101 (`Intersect_PointOOBox`): the contact normal HITDATA+0x10 = normalise(sphere centre -
  box centre).
- 0x201 (`Intersect_RayBox` in the box's frame): HITDATA+0x10 = -normalise(the ray direction
  rotated INTO the box frame). The rotated direction is stored at sp+0xA0 (0x1ec320 `sqc2 vf3`),
  then `Vec_Normalise` 0x1e3000 and `Vec_Negate` 0x1e4e68 write it out (0x1ec39c-0x1ec3b0). It is
  never rotated back to world space.
- Both arms write HITDATA+0x50 = 0 (surface 0, bounce coefficient 0.5).

**The response** (`Bullet_CollisionHandler` 0x12ce80):
- `+0x70 & 0x80` records (0x2b, the frag 0x34, the stun grenade 0x35, the smoke grenade 0x36):
  `Control_InheritVelocity(10.0)`, then the bounce block LAB_0012d4bc (:118-125, bVar7 = 0).
- `+0x100` records hitting class 2/3/0x15 (the mine 0x37, the tripbomb 0x3a, the satchel
  family, the hat 0x45): obj+0xF4 = 1 and iStack_100 = 1. There is no stick and no park; they
  get the same bounce block (:232-249). Sticky charges do NOT stick to a guard.
- The bounce block: the round keeps the tick's move (the 0.04 park is the stick arm's only), the
  counter counts, the 0x51c sound plays on even counts below 15, and a closing contact
  (v·n <= 0) reflects the direction about the normal and halves the speed. Below 0.01, or at the
  20th count, the speed zeroes.
- `+0x70 & 0x4` (the MGL 'Grenade' 0x2a) bursts on the body (the base commit's arm).
- The contact does no damage: `NDrone2_DealWithObjHit` 0x13fff0 case 5 drops kinds 0x2a, 0x2b,
  0x34-0x37 and 0x3a for any shooter, and the satchel family's HITTEST damage is zeroed by
  `Bullet_update`'s id switch.

**Shooting a frag** [M + D]: not possible. `Control_SetGList` 0x134960 copies the glist flags
into obj+0xF0. The frag, stun, smoke and MGL meshes (0x20002af, 0x2000726, 0x200071f,
0x2000860) carry 0x28a0, whose 0x20 bit `Collide_PickObj` 0x1eae80's always-on mask drops, and
they have no collision triangles [D, the scene's glist flags and shapes on 07000005/15/16]. The
mine, tripbomb and satchel meshes (0x880, with collision) stay pickable, as the port already
models for stuck gadgets. Nothing to port.

## Port

- `grenade.rs`: `body_contact` (the two Jointy forms) and `Grenade::update_with_bodies` (the
  bounce block for a body contact nearer than the world contact). `update` is the body-free call.
- `drone.rs` grenade loop: the live guards' boxes (present, enabled, not a corpse, NPCs running,
  within 3 u, the thrower skipped) go to the 0x80/0x100 records, except the hat 0x45 (its own
  contact pass) and the 0x4 contact records.

What the port does not model:
- `Control_InheritVelocity`: the guard's per-tick motion carried into the round.
- The char contact's `Effect_Create`.
- Corpse bodies: the game's dead branch keeps a capsule, and whether Jointy picks a corpse's
  boxes is not traced.
- The +0x100 hat's body bounce.

## Outcome, and what is unproven

- The slow satchel (point form) bounces off the guard's chest and never sticks to him. On the
  old code it flew through and stuck to the wall 2 u behind.
- The frag (ray form) counts the body as a contact (the 0x51c clicks), but on the tested lane
  the box-frame normal faces along the flight (v·n > 0), so the reflect is skipped and it flies
  on through him. That is the decompile's rule applied to the port's posed boxes. The real
  game's outcome for a frag thrown at a guard's chest is NOT live-checked, and it depends on the
  box matrices matching the game's AnimGetCollData orientation.

## Tests

`crates/nf-view/tests/grenade_bodies_live.rs` (both fail on the old code: 0 contacts; the
satchel reaches 2.0 of a 1.2 lane and sticks to the wall):
- `a_frag_flying_into_a_guard_counts_his_body_as_a_contact`
- `a_satchel_bounces_off_a_guard_and_does_not_stick_to_him`

Walks run (none re-tuned):
- Green: walkreal 0700004a_satchel, 07000001, 07000003, 07000004, 07000013, 07000014 and 07000015.
- Red: `walkreal_07000011` (real_damage_00agent, Bond dies at tick 8255) and `walkreal_07000016`
  (chasers real_damage_00agent, tick 17520). These fail identically (same tick, same position)
  on the base without this work, so they are pre-existing.

The grenade and satchel binaries (fix_grenade_*, fix_satchel_*, fix_weapon_*modes,
grenade_bounce_debris, guard_grenade_throw, thrown_satchel_pose, satchel_digits_4a,
camera_beam_satchel_wreck, projectile_audit) and the nf-game `grenade` lib tests all pass.
