# b2-real-hits-1129

Base: s/stream-b2-1129 (7b190bd83). Question: do Bond's close rounds stop landing on guards on this tree (the 14 machine-room clear firing 40+ rounds at 2-3 u for no damage, the 13 lobby stands ending "killed false")?

Verdict: no port bug found. Nothing to bisect.

- Deterministic probe (`close_guard_hits_live`): 14 loaded headless, Bond 2.5 u in front of a standing guard, view on the torso box, single rounds through `Sim::step_bond`. 8/8 land on master 96ce56859 and 9/9 on this tree; 13/13 on current master. Same result on every tree.
- 14 machine-room clear (walk trace, per-round flight segments): the rounds stop on the static map at a half wall's z 30.40 face about 1.2 u in front of Bond (map owner 19, t 0.743 on the Bond-to-chest line). The guard is in COMBAT_NO_SIGHT 0x5c behind it. The line and the stop are identical on master 96ce56859 (t 0.74314). The walk shoots into cover; this tree's stream only puts the fight there.
- 13 stands: the missed guard is in AIM_CROUCH_FIRE 0x70. The game's 0x201 pick ray-tests the posed boxes from `AnimGetCollData` [M Collide_Jointy 0x1ec180:97-150], so a crouched guard's boxes sit low (port: pos -0.95..-0.06). The walker aims at pos + 0.3, standing chest height, and its rounds pass about 0.35 u over his head. Elsewhere in the same run 23 of 24 return-fire rounds landed.

Pins: `rounds_at_a_standing_guard_2_5_u_away_all_land_on_him` and `the_machine_room_half_wall_stops_the_clear_line` (green on this tree).

Not done here: the walker aiming at the torso box instead of pos + 0.3 would answer crouched guards. That moves every walk's stream, so it belongs in its own batch.
