# s/mp-batch2-1129: multiplayer batch (player rules, match Q-Claw)

This branch moves no shared random-stream draw. Local-match and online damage outcomes change (the player-rules fixes),
so the 16-slot online digest is re-pinned (`mp_perf_16_live`, 49 kills). The players commit alone gives the same digest.

Combines:
- s/audit-mp-players-1129: local-match pain skips the SP difficulty factor. Bot rounds spend the armour first, offline
  and online. A local respawn clears the armour.
- s/audit-mp-arenas-1129: the match Q-Claw reel caps at 0.5 a tick (`grapple_pull_cap`).
- The multiplayer half of s/audit-gadgets-1129: the match reel's line-of-sight exit. `Player_SSGrapple`
  0x192860:85-90 sends the reel to phase 4 (the walk the next tick, :65/:68-72) when `MPSettings+0x180` is set and
  `Collide_LineOfSight(obj+0x30, point, cel, ..., 8)` fails. The port casts `line_of_sight_scoped(cel, pos, point,
  LOS_PROBE_8)`. Single player casts no line. Its reel cap duplicated the arenas branch's, so it is taken once.
  Not taken here: the single-player feet exit (the 15-tick hold) and the claw hang point.

Check aids (test only, read by nothing in the sim):
- `NF_NET_GRAPPLE=0|1`: the flag host's Grapple row.
- `NF_MP_ARMOUR="slot:amount,..."`: the starting armour, online at the match start and in a `--mp-match` load.
- `NF_MP_HPLOG=1`: one `[hplog]` line each time a human slot's health, armour or grapple state changes.

## Tests

- nf-game --lib: 1123 passed. This includes `a_match_reel_drops_on_a_blocked_line_and_single_player_casts_none`,
  which is red without the exit.
- `mp_grapple_reel_live` now also pins that the clear match reel arrives and hangs (phase 2), not phase 4. A one-off
  survey of every latched arena point (10 points on 07000024/27/28/29/25/4b) found all reels hanging and none dropped.
- All 60 mp_* / local_match_* binaries, cross_process_determinism, walkreal 01/05/14 and nf-view --lib: green except
  the two below.
  - `mp_site_damage_offline_live::an_explosive_damages_and_destroys_the_site_offline` fails the same way on
    origin/master 8e817fb84 (team scores [0, 0]). It was already red before this branch.
  - `movie::lag_tests::the_briefing_decodes_well_ahead_of_real_time` read 41.8 fps under three parallel binaries and
    passes when run alone.

## Unproven

- How often a live match reel meets a blocked line. No arena reel tested here was cut.
- The two-window runs have not been done yet (no game windows on this machine during the batch).
