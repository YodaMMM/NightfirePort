# Audit: level hand-offs and part-to-part carry (s/audit-carry-1129)

Scope: what carries between mission parts (weapons, ammo, gadgets, keys, armour, health, the
SSYS block, mission tally, objective states, switch channels), what resets, where Bond starts,
and the start kit per level and difficulty on a direct (cold) start.

Result: no player-visible divergence found. No code changed. One latent ordering difference is
recorded below (row 9); a disc census shows no shipped data reaches it through triggers or
player-start gates.

## Functions read against the port

| Function | Address | Port location | Difference | Visible? | Fixed? |
|---|---|---|---|---|---|
| `Player_InitWeapon` | 0x1a7ef8 | nf-game/src/player.rs `init_level_loadout_ex` | Every case (01..1b, default, MP arm) and the common tail match: kits, round counts, held weapon, armour 0 on 07, armour 50 on 18-1b, the owned-handgun / owned-0x10 continuation gates, the fists fallback, the re-save. The 50 Hz 0x59 pick is not modelled (USA disc is 60 Hz). | no | n/a |
| `Player_InitAmmoWeapons` | 0x1a17f8 | player.rs `init_ammo_weapons` | The `DAT_002a373c != 0` arm (all-weapons cheat: everything owned with default clips) is not modelled; retail play has the flag 0. | no (cheat only) | no |
| `Player_RamSave` | 0x195670 | player.rs `RamSave::capture` + `with_tally/with_mission/with_ssys`; nf-view `warm_exit_save` | All fields carried except `switch_channels_hold` (0x26fe90) and `switch_channels_prev` (0x26fd90); prev is kept per consumer. | no case found | no |
| `Player_RamLoad` | 0x1957a8 | player.rs `RamSave::restore`, `continue_boost`; drone.rs tally restore; lib.rs ssys pre-seed | Matches, including the difficulty boost pick (1 Easy, 2 Medium, else Hard; all 50.0 on retail) and the boost write-back. | no | n/a |
| `Player_Init` | 0x1910f8 | lib.rs load_impl start block; player.rs `player_skin_hash` | Health 100, armour 0, skin per level, p3 2 (zero-g) and p3 3 (crouch) match. The p3 == 1 arm (swim start, substate 3) is not ported; disc census: no level's type-0x24 start carries p3 1 (only 14 = 3, 1b = 2). | no (no data) | no |
| `Player_Start` | 0x190fd0 | player.rs `pick_start` | Matches (kind-1 only, gate pass then first-kind-1 fallback). | no | n/a |
| `Mission_Init` | 0x182270 | mission.rs `Mission::init` | Matches (modes 1/2/4/0, BaseMap/order lookup, warm keeps BaseMap when the level has no row). | no | n/a |
| `PlrStat_ResetForMission` | 0x1993a0 | drone.rs Mission_Init latch, `progress.reset_for_mission` | Matches (part-0 levels; wiped before the tally restore). | no | n/a |
| `ResetMap_GameInit` / `ResetMap_Load` order | 0x1d5080 / 0x1d6360 | drone.rs Mission_Init latch vs lib.rs load_impl restore | Game order on a warm load: `Mission_Init` writes the current + future parts' condition channels to their init values, then `Player_RamLoad` (inside `Player_InitWeapon`) copies all 256 saved channels back over them, so on RamLoad-case levels the carried values win. The port restores at build and runs `Mission_Init` on the first tick, so the init values win. Census (all mission exits on the disc): no LOAD_LEVEL trigger's success/fallback channel and no trigger `out` on the previous level is a condition channel of the next level's current or future parts, every init value is 0, and no player-start gate is such a channel. Script and object writers were not censused. | not shown | no |
| `ResetMap_LevelToLoad` | 0x1d3800 | lib.rs `level_archive_name`, flow | Matches (0x71 remap, warm flag). | no | n/a |
| `Trigger_Activate` LOAD_LEVEL arm | 0x1b2318 | triggers.rs, drone.rs exit_hold | Matches (ch 99/0x62/0x61/0x60 refusals, key gate and locked message, success/fallback write, 300 fade, save). The port captures the save at the end of the frozen hold; the world is frozen so player state is unchanged. | no | n/a |
| `Script_EventHandler` event 0x12 | 0x1d94c0 | nis.rs `Request::LoadLevel`, drone.rs | The port also fires `Music_Event(3,1)` on this path; the game's event 0x12 only saves and loads (the music event belongs to the trigger arm). The load kills the sound immediately after, so no audible effect was shown. | unproven | no |
| `P_ENDMISSION_Handler` | 0x216618 | death.rs `fail_choose_restart/_quit`; lib.rs `fail_restart_save` | Matches. On fresh-kit levels the game never applies the boosted buffer health (no RamLoad there); the port applies it, but the entry save on those levels always holds 100 (or 50 armour on 1b), so the result is the same. | no | n/a |
| `C_GCPAUSE_Handler` restart | 0x204408 | cold reload to BaseMap | Matches. | no | n/a |
| `Upgrade_Weapon` / `Menu_SetBonus` | 0x1a8f30 / 0x1ff898 | pickup.rs `upgrade_weapon`; progress.rs `upgrades_from_bonus` | Matches. | no | n/a |

## Difficulty on a direct start

`Player_InitWeapon` reads the difficulty only to write `MAX_AUTO_AIM_DIST_NEAR/MIDL`, which
nothing in ACTION.ELF reads. `Player_Init` sets health 100 and armour 0 on every difficulty.
The start kit is the same on all difficulties; the port matches.

## Unproven

- Whether any NIS script or object on a previous part writes a condition channel of the next
  part's objectives (row 9). If one does, the game would show that objective as done on
  arrival and the port would not.
- Whether the extra `Music_Event(3,1)` on the script-driven exit is audible before the load.
