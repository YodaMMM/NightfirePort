# s/b2-real-walks-1129: stream batch B2 walk re-pins (0c, 02, 03; 0a checked)

Test-only. Each red walk was bisected over the B2 merge chain, then re-pinned with the walker's
one-shot pause lever from a 12-value NF_WALK_PAUSE sweep on this tree.

| test | first red merge | failure | new lever |
|---|---|---|---|
| walkreal_0700000a bond_stands_at_the_mouth_bridge_edge, west_doorway_repro | guard-combat | an alarm runner reaches the alarm at the west door jink | 1/45 -> 250/30 (landed on the base as 7b190bd83; this sweep agrees) |
| walkreal_0700000c walk_the_whole_mission_..._0d_handoff_real_damage | stream-c | Bond is shot dead on wire #284 (drone #1), so the ride never drops | 1000/60 -> 500/30 |
| walkreal_07000002 walk_the_castle_all_objectives_real_health_agent | stream-c | dies in the bunker ambush before the ch-0x19 plate | 3000/60 -> 1000/60 |
| walkreal_07000003 walk_the_full_route_..._real_damage | anim-events | wedged at the lane doors south | 100/30 -> 6000/60 |
| walkreal_07000003 walk_the_full_route_..._real_damage_agent | guard-combat | servant 0 still alive on arrival | 1500/60 -> 700/45 |

All five causes are stream or timeline moves from merged rules (guard-combat's unarmed Attack
path [M 0x164210:27-30], anim-events' sound pitch draws [M 0x1c1b38], stream-c's game rounding of
the fall and push). No port behaviour changed here.
