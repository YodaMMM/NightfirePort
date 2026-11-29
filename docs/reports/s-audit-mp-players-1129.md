# Audit: multiplayer player rules (s/audit-mp-players-1129)

Fixes (all MP only; they need a two-instance check before merging):

1. **Falls, hurt volumes, drowning and blasts in a local match took 75% damage.** `Player_HandlePain`
   0x1902c8 branches on `MPSettings+0x180` before any scaling [M :28-53]: the difficulty
   multipliers live in the SP arm only; the match arm scales by the Player Mods block (located-hit
   multipliers, Professional Mode x3). The match's menu confirm leaves the difficulty word at 1
   [M 0x20ec00:150], so the port's local match applied the SP Easy static 0.75 [M 0x30cc50] to every
   location -1 pain, and Professional Mode never tripled them. `PlayerHealth::mp_rules` now carries
   the match rules (set each match tick in `Sim::step_bond`) and `PlayerHealth::apply` takes the
   match arm when it is set. Online was already right (`net_world_pain`).
2. **Bot rounds ignored the human's armour** (offline and online). The bot fire path in
   `step_mp_bots` took the scaled damage straight off the health, so the armour pickup did nothing
   against bots and the armour bar never moved. It now runs `player_pain_mp` (armour first, the
   health the remainder, below 1.0 reads 0) [M 0x1902c8:84-134]; online it updates `mp_armour`.
3. **A local-match respawn kept the old armour.** `MP_ReSpawn` zeroes `BL+0x8B0`/`+0x8B4` on every
   human respawn [M 0x185368:68-69]. After a fall, kill-floor or drowning death (types 1..7 bypass
   the armour) the local player respawned with the pool still full. `step_mp_death_respawn` and the
   round restart in `step_mp_scenario_sync` now zero it (online already did, `mp_armour`).

Random stream: no fix adds or removes a draw. Fixes 1 and 2 change damage amounts in matches, so
local-match outcomes (who dies when) differ from before; no single-player path changes
(`mp_rules` is `None` outside a match).

Tests: `crates/nf-view/tests/mp_player_rules_live.rs` (4 tests; all 4 fail on the old code: fall
15 vs 20, Professional fall 15 vs 60, the first bot hit took 20 health and 0 armour, respawn armour
30 vs 0).

## Divergence table

| Function | Address | Port location | Difference | Visible? | Fixed? |
|---|---|---|---|---|---|
| Player_HandlePain (arm split) | 0x1902c8:28-53 | bullet.rs `PlayerHealth::apply` | local match applied the SP difficulty factor (0.75) to falls/hurt/drown/blasts; no Professional x3 | yes | yes (1) |
| Player_HandlePain (armour) | 0x1902c8:84-134 | scene.rs `step_mp_bots` human hit | bot rounds skipped the armour and the below-1 floor | yes | yes (2) |
| MP_ReSpawn | 0x185368:68-69 | scene.rs `step_mp_death_respawn`, `step_mp_scenario_sync` | local respawn kept the armour | yes (after a type 1..7 death) | yes (3) |
| MP_ReSpawn | 0x185368:71-72 | rules.rs `human_health` | handicap + 100 | - | matches |
| MP_ReSpawn / MP_EquipPlayer | 0x185368:74 | scene.rs `mp_equip_local` | spawn kit per set re-granted | - | matches (mp-respawn-ammo tests) |
| Respawn invulnerability | - | - | the game has none: no pain early-out reads the spawn stamp obj+0xEC (its readers are MP_HitBy's 4-tick object-touch window, the death timers, MP_PlayerKilled) | - | matches (port has none) |
| Pickup_Handler armour | 0x18e650:220-225 | pickup.rs `take_ex` / scene.rs | refuse at >= 50, set 50; humans have no health pickup arm | - | matches |
| Pickup_Handler Professional Mode (human) | 0x18e650:167-205 | pickup.rs `take_pro` | ported on master by the pickups audit | - | already fixed |
| Player_DealWithObjHit hit sound | 0x194458:229-236 | mpfx.rs `MpShotHit::Human` | the game plays 0x600 for a head hit (part 5, MP only), 0x412 otherwise; the port always plays 0x412 | yes (audible) | no, queue |
| Player_HandlePain glow | 0x1902c8:126-130 | mpfx.rs `MpShotHit::Human` | the glow adds the raw round damage; the game adds the scaled damage (x4 Multi), so bot hits glow weaker | small | no, queue (visual) |
| Player_HandlePain types 5..7 | 0x1902c8:88-93 | scene.rs offline pain paths | the game writes the last-shooter word 0xfffe on a fall/drown/explosive-volume pain, so the "you killed" message (MP_PlayerKilled 0x188f70:102-112) goes to nobody; offline the port keeps the old shooter, who gets the message and the frag | yes (a bot credited for your fall) | no, queue (kill credit needs the HitByList lifetime, see the modes audit) |
| Player_HandlePain early out | 0x1902c8:24-26 | - | no pain while `MPSettings+0x184` is set and the flow state is not 2; port gate not checked | unknown | no |
| Player_DealWithObjHit bot perk | 0x194458:120-140 | bots.rs `bot_damage_trait_scale` | x1.5 / x1.25 | - | matches |
| MP_RegisterBulletHit | 0x1857c0 | rules.rs `register_bullet_hit` | friendly-fire gate, team-hit messages, 3 s timer match; last-shooter write order differs (modes audit row) | maybe | no (modes audit) |
| Bot round body part | 0x194458:195 | scene.rs `step_mp_bots` | port hits the torso only (no head/limb split for bot rounds), documented stand-in | yes with Location Damage | no |

## Unproven

- The two-instance online path for fix 2 (`mp_armour` from bot rounds) was not run on two windows;
  `mp_pain_options_live` and `mp_world_sync_live` (two headless sims, hash-checked) pass.
