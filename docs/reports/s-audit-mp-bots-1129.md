# MP bots audit (s/audit-mp-bots-1129)

Fixes on this branch (both MP only; neither touches single-player):

1. Professional Mode one-gun rule for bots: a bot taking a new weapon now drops its other pickup
   gun (the start weapon, the fists and an attacker's bomb stay) [M Pickup_Handler 0x18e650:62-87].
2. A bot keeps its opponent for `FRAME_RATE(60) x aim-mul x 20` unseen frames (6 to 20 s, longer
   up close), read from the aim byte, as the game does [M NDrone2_FindOpponent 0x1424e0:319-321,
   BOT_getAggressionMul 0x126468]. The port held it 0.1 to 0.33 s (FRAME_RATE taken as 1) and
   read the aggression byte.

Fix 2 changes bot decisions in every match (and so the order of MP random draws in a match);
fix 1 only with Professional Mode on. Neither touches the single-player stream. MP changes need
the two-instance check on this PC before merging.

Tests: `professional_mode_bot_carries_one_pickup_gun` (botweap.rs) and
`held_opponent_survives_seconds_unseen` (bots.rs) fail on the old code and pass on the new.
Also green: nf-game lib `mp::` (89), mp_lockstep, local_match_bot_pickups_live,
mp_bot_objectives_live (10 modes), mp_bots_live, mp_bots_moving_live, mp_bot_scan_live,
mp_bot_weapons_live, mp_bot_combat_ranges_live, mp_pickup_take_live, mp_bot_body_sounds_live,
cross_process_determinism.

## Divergence table

| Function | Address | Port location | Difference | Visible? | Fixed? |
|---|---|---|---|---|---|
| Pickup_Handler (bot arm) | 0x18e650:62-87 | botweap.rs `BotArsenal::take_pickup` | Professional Mode eviction scan missing (the port's comment said settings had no +0x1BC; they do: `capture_reward`) | yes: bots stockpile every gun | yes |
| Pickup_Handler (player arm) | 0x18e650:170-200 | pickup.rs `Inventory::take_ex` | the same one-gun rule is missing for human players too: scan from 3 up to 0x47 skipping the set's start weapon; when the start weapon is weapon 2 or `BL+0x1d2` (weapon 2 held) is clear it scans, else it drops weapon 2; the drop clears `+0x1b8/+0x1ba` and, when it is the drawn weapon, switches to the new one (`anim+0x63`) | yes | no (player inventory system, queue it) |
| NDrone2_FindOpponent hold | 0x1424e0:319-321 | bots.rs `find_opponent` | FRAME_RATE taken as 1 (hold 20x too short); multiplier read from aggression (+0xB4) instead of aim (+0xB5); close-range factor clamped after the multiply instead of before | yes: bots drop a target the moment it breaks line of sight | yes |
| NDrone2_FindOpponent scan tail | 0x1424e0 tail | bots.rs `find_opponent` | the port overwrites a held opponent with the scan pick; the game's scan miss keeps it (documented [S] port choice) | maybe: target switching | no |
| Attack-state give-up | (no game counterpart) | bots.rs step, `unseen_ticks > 300` | [S] stand-in for the unported 0xD1 BotAttackNoRoute / heartbeat combat block; drops a hidden opponent after 5 s in attack states | yes: shorter chase than the game's hold now allows | no (needs 0xD1 + the heartbeat combat block lifted) |
| BOTSTATE_checkAttackMove | 0x126a40:33-42 | bots.rs `check_attack_move` | the King of the Hill refusal (scenario 0x40000800 / 0x60001000 on the hill) is not modelled: a bot on the hill may strafe off it | yes in KOTH | no |
| BOTSTATE_EvasiveMove | 0x129368 | bots.rs `botstate_evasive_move` | rolls 0xD9/0xDA are mapped but their states have no handler; the port notes the 0x79/0x7a arms are dead on this disc (NDrone2_EvasiveMove returns 0/0x77/0x78 for bots) | no (unreachable per the port's disasm note; not re-verified here) | no |
| BotAttackCrouch | 0x16fe80 | none | state not ported; no port path enters 0xD8 | not reachable in the port | no |
| BotAttackRunChangePosition | 0x16fb20 | none | state not ported | unknown: game callers not traced | no |
| BotCover* (0xE0-0xE8) | 0x1702e0-0x170f38 | none | cover states not ported | unknown: game callers not traced | no |
| BotDoorOpen | 0x1716d0 | bots.rs `bot_goto_goal_msg3` sets 0xF6, no msg-3 handler | a bot in 0xF6 would stand still; `move_to_goal_position` never returns route code 10, so the port never enters it | no (unreachable today) | no |
| BotGuardFriendFollow / Idle | 0x1718e0 | none | not ported | unknown | no |
| Trait states Guardian..Assassin | 0x174a28-0x174c20 | trait logic in `pick_goal` | the 72-byte state bodies are not dispatched; trait behaviour lives in the goal pick | not checked | no |
| BotSeenDroneShot / BotHeardNoise | 0x1752b0 / 0x1752f8 | none | not dispatched | unknown | no |
| BotAttackNoOpponent | 0x174cd0 | bots.rs (msg 3 -> idle) | stub, matches | no | n/a |
| BOT_getMovePossibility | 0x1265d0 | bots.rs `get_move_possibility` | matches | n/a | n/a |
| BOTSTATE_chooseCombatMove | 0x129218 | bots.rs `choose_combat_move` | matches (draw order pinned by existing tests) | n/a | n/a |
| BOT_getAggressionMul | 0x126468 | bots.rs `aggression_mul` | matches (used for the re-arm); find_opponent had its own wrong copy (fixed above) | n/a | n/a |
| BOT_getMovementSpeedMul | 0x126568 | bots.rs `move_to_goal_position` | 0.7 / 1.0 / 1.3 by +0xB6, matches | n/a | n/a |
| BOT_setDroneStats | 0x126318 | bots.rs `drone_stat_bytes` | matches | n/a | n/a |
| BOTWEAP_EquipWeapon / EquipAmmo | 0x12a138 / 0x12a308 | botweap.rs | match on the lines read | n/a | n/a |
| BOTSTATE_pickupWeaponChangeChoice | 0x129728 | bots.rs `pickup_choice` | the (has, 0) gate is read as a pending choice next tick; the game runs it inline the same tick | maybe one tick | no |

Not reviewed in this pass: BOTSTATE_pickGoal (3360 B), BOTSTATE_processGoals, gotoGoal,
setGoalPickPrefs, the flag-carry and bomb goal arms, BOT_respawn, BOT_handlePain beyond the
existing pins, NDrone2_DSTATE_BotGlobal (4404 B). These carry their own [M] pins in bots.rs and
need a separate line-by-line pass.

Unproven: whether the longer hold changes how often bots finish objectives in a long match (the
ten mode tests stay green); how the game's attack states use a held but unseen opponent beyond
the 0x10-frame run arm, since 0xD1 is not ported.
