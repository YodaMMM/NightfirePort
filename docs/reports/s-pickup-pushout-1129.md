# s/pickup-pushout-1129: run-time pickup push-out

## Game path [M]
- `DroneWeap_DropWeapon` 0x17a2a0: the held gun's bone matrix (`AnimGetBoneWorldTrans`), moved to
  the dropper's obj+0x30 when the ray from there to the gun hits geometry, then
  `Pickup_CreateSimple` 0x18f348.
- `Pickup_CreateSimple` passes param 10 (at rest) = 0 for every create (`sw zero,8(sp)` at 0x18f44c).
- `Pickup_Create` 0x18dda0, falling arm (param 10 == 0): `Mat_Copy` of the create matrix (:112),
  `build_PointOnFloor` (:150-152), `Control_BuildWorldSph` (:155, obj+0x80 = glist+0x10 through the
  CREATE matrix), `Mat_Align2Up` (:164-165, obj+0x80 not rebuilt), `Collide_SphereIntersect`
  (radius obj+0x8C, mask 0x50d) on that obj+0x80, the push added to obj+0xC0, then the lowering.

## Port state before this branch
The push-out was already on master for guard and captain drops (since the 11-21 stream batch),
but it took the sphere from the upright (aligned) matrix, and the multiplayer death drops (human
and bot) had no push at all.

## Change
- `Pickup::push_out(m0, world)` uses the create matrix for the sphere centre.
- The push runs at the create (`drop_weapon`, `drop_grenades`, the MP human and bot death drops).
- `NF_DROPCENSUS=1` prints a per-drop census line (no push / upright push / create push).

## Census (walkreal 07000001 + 0700000d, 103 real drops)
- Take centre blocked from the dropper: 0 with no push, 0 on master, 0 with this branch.
- Pushed: 13 on master, 13 here; push difference over 1 cm: 1 drop. Centre gap between the two
  matrices: max 0.033, mean 0.004 (gun models are centred near their origin).
- 0700001b's walk drops nothing.

## Not changed, recorded
`Pickup_Create`'s lowering and `Pickup_Update`'s rest read `glist+0x24`. The runtime glist holds
min at +0x20 and max at +0x30 (`Drone_AIVolume_Create` 0x1376c0:77-78), so +0x24 reads as min.y;
the port uses |centre.y|. Unproven (the min row's offset is not read live), and it changes the
resting height (a visible change), so it is left as is.
