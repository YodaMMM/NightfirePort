# Front-end menu logic audit (s/audit-frontend-1129)

Scope: profile/codename save, options persistence, mission select and difficulty unlocks, the
medal and reward unlock table (bonus bits, MP characters and scenarios, upgrades, cheats), the
Dossier pages' values. Values and states only; draw and layout were not touched. The Records
medal (fixed in 4235fbcc5) was skipped. No change touches the shared random stream.

The port's window build opens everything by default (`UNLOCK_ALL`, off only with `--locked`), so
the unlock divergences below show with `--locked`; the Dossier divergence shows in every build.

## Fixed

1. **MP character reward ids.** `Menu_UnlockMPSkins` 0x1ff2f8's switch (jump table 0x308510, ids
   0x26..0x37; each arm stores 1 at `mp_characters + row*0x18 + 0x10`) [M, decoded from the disc
   bytes] maps ids to rows 12..28. Six port rows carried the wrong id: row 17 (0x28 -> 0x2a),
   20 (0x2d -> 0x28), 22 (0x31 -> 0x30), 23 (0x30 -> 0x31), 25 (0x2a -> 0x2d), 26 (0x2c -> 0x26).
   Row 26 was tied to 0x2c, an id no reward or switch arm ever sets, so it could never open.
   The rows' preview textures match the RewardsTable tier textures of the corrected bits [D
   0x2bc920 +0x30..+0x3c], which cross-checks the decode.
2. **Earned MP unlocks.** `mp_character_locked` / `mp_scenario_locked` (and the online lobby's
   copies) locked every reward row unconditionally unless everything was unlocked: earned rewards
   opened nothing. They now read the earned kind-1 bits (characters, the OR of the four bonus
   words, the 0xff arm P_MPBOTCHOOSE passes [M 0x210cd8:17]) and the scenario page walk's kind-2
   mask [M 0x1ff698:52-90]. New helper `nf_game::progress::reward_mask`.
3. **Dossier Rewards and Gadgets/Weapons reads without a codename.** `reward_rows` and
   `wheel_row` read only the loaded profile; the game reads the `bonus` global
   [M Menu_GetLevelBonuses 0x1ffe98 -> Menu_HasMedal(level, n, 0); Menu_GetObjectUpgradeLevel
   0x2025f8], which a no-codename session also fills. They now use `saved_progress()` like the
   Records page already did. `unlock_mp_settings` reads the same layer.

Tests: `crates/nf-view/tests/mp_reward_unlocks.rs` (5 tests; all 5 fail on the old code, pass on
the new; one decodes the jump table straight off the ISO's ACTION.ELF).

## Divergence table

| Function | Address | Port location | Difference | Visible? | Fixed? |
|---|---|---|---|---|---|
| Menu_UnlockMPSkins | 0x1ff2f8 | menu.rs `MP_CHARACTERS` reward column | 6 rows had the wrong reward id; row 26 never opened | yes (locked mode: wrong character opens per medal/code; one never opens) | yes |
| Menu_UnlockMPSkins / C_SBMPBTCHOOSE | 0x1ff2f8 / 0x210f08 | menu.rs `mp_character_locked`, mp_lobby.rs `character_locked` | earned bits ignored, reward rows always locked | yes (locked mode) | yes |
| Menu_UnlockMPSettings / C_SBMPSCEN | 0x1ff698 / 0x20c600 | menu.rs `mp_scenario_locked`, mp_lobby.rs `scenario_locked` | mask computed but never consulted; reward scenarios always locked | yes (locked mode) | yes |
| Menu_GetLevelBonuses / C_RBDSREWARDS | 0x1ffe98 / 0x20c248 | menu.rs `reward_rows` | profile only, no session layer | yes (no codename: earned stamps missing) | yes |
| Menu_GetObjectUpgradeLevel (Dossier wheels) | 0x2025f8 | menu.rs `wheel_row` | profile only, no session layer | yes (upgrade caption missing) | yes |
| Menu_GetMPSkins | 0x1ffc98 | menu.rs `Page::MpSetup` state 3, `mp_setup_char_sel` | the game lists only unlocked characters; the port listed all 29 and allowed a locked pick | yes (locked mode) | yes: arrows skip locked rows, Confirm refuses one, a locked stored skin re-selects the first row |
| Menu_GetMPSkins side/team filters | 0x1ffc98:28-55 | menu.rs `Page::MpSetup` | the game also drops rows by side in team games and by the `mp_stuff[0x378/0x379]` one-per-side bytes | not checked | no |
| Menu_UnlockMPSkins per-controller arm | 0x1ff2f8 (param != 0xff) | menu.rs `mp_skin_mask` | port always uses the OR of all words (the 0xff arm) | marginal (single profile) | no |
| PlrStarts_ProcessRewardCounter | 0x199210 | progress.rs `process_reward_counter` | counter 0 returns false (game reads desc[0], bit 0 kind 0) | no (no caller passes 0) | no |
| Menu_SetLevelBonus | 0x1ffa10 | progress.rs `set_level_bonus` | matches (counters medal..1, new-reward flag, next-level flag, 0x0700001B game-complete) | - | - |
| Menu_SetBonus | 0x1ff898 | progress.rs `upgrades_from_bonus` | matches | - | - |
| Menu_UpgradeCheat | 0x1fffe8 | secret_codes.rs `upgrade_cheat` | game counts/sets only kind-4 descriptors; port matches any kind by raw bit. Equivalent for every shipped grant id (0..24 hit only kind-4 slots 1..4) | no | no |
| Menu_HasMedal / Menu_GetBestMedal | 0x202580 / 0x2024e8 | progress.rs `medal_set`, ptp.rs | matches | - | - |
| RewardsTable + text | 0x2bc920 | progress.rs `REWARDS_TABLE`, `REWARD_TEXT` | all 12 rows match the ELF bytes | - | - |
| C_SBNFDFCTY | 0x216ca8 | menu.rs difficulty wheel | `difficulty` +0x10 is 1 on all 3 rows [D 0x2df4c0]; no writer; port never locks | - | - |
| C_SBNFMAP | 0x20b8d8 | menu.rs `unlocked_row` | matches, plus a port choice opening the row after a driving row | port choice | - |
| LS_LoadPlrSettings / LS_LoadGlobalSettings | 0x1cd5b8 / 0x1cdbc8 | profile.rs | field order and widths match | - | - |
| Menu_SpecialCodenameCheck | 0x200238 | secret_codes.rs | not re-audited this pass | - | - |
| C_SBNFCN, C_SBCNSELECT, C_SBCNOPTIONS, Menu_EnumSaves, MemCard_* | various | profile.rs / menu.rs | not audited this pass | - | - |

4. **Setup page character list.** Per-player character pick now holds only open rows
   [M Menu_GetMPSkins 0x1ffc98:24-27]; the unlock-everything default keeps all 29.

Row names: the names on screen always came from the disc's text bank (`bind(label)`); only the
source comments changed. USATxt binds 0x22d = May Day (row 22), 0x22e = Elektra King (row 23)
[D]; `every_character_row_names_from_the_disc` pins every row to non-empty disc text (it passes
on the old code too, since display was never affected).

## Unproven

- The side/team arm of Menu_GetMPSkins is not ported (see table).
