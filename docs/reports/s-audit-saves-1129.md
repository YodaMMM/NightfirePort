# Audit: profiles and saving (s/audit-saves-1129)

Scope: the codename create / select / delete flow, what the save holds and when it is written,
the load flow, the default codenames and Play without saving. Logic only; the memory-card UI
is the port's file store. The shared random stream is not touched.

## What was already faithful

The save chain itself (PLRS, MSSN, MPSG, GSET, CHET, BNUS in `SaveIFFBlocks` order, the bit
packer, block sizes against the game's own chain), the validator (`Menu_IsValidCodename`), the
results save gate (`PlrStats_DoneBetter` + a saved codename), the prompt's No / re-ask, the
codename wheel's Save Codename row, the overwrite question, the delete and the load / save
error pages all match the decompile and have tests (`memcard_save_flow`, `codename_entry`,
`create_save_live`, `fix_save_profile_live`, `profile.rs` unit tests).

## Divergences

| Function | Address | Port location | Difference | Visible? | Fixed? |
|---|---|---|---|---|---|
| sp_level unlock flags (one global) | 0x2023a0 / 0x202360 | `menu::ProfileSession` | The unlock flags were not carried across front-end managers. Every pause opened a fresh manager on the boot rows 0-1, so Pause > Quit reopened the list on rows 0-1, the next mission's sim was seeded with 0x3 and the next save wrote that mask over the codename. | Yes: a codename lost its unlocked missions after a pause quit (hidden in the default window by the all-missions-open option, plain with `--locked`, and the file itself lost the flags either way) | Yes |
| C_SBNFCN_Handler (Play without saving) | 0x20b390:19-23 | `menu.rs` Page::Codename row 1 | The game maps template 1 (`Menu_MapDefaultCodename(0,1,0xff)`, slot 1): unlocks from the template, bonus word and game-complete byte from it, no saved codename in play. The port left a loaded codename in play: its unlocks and medals, its name on the no-medal results line, and a save prompt that wrote the default session into it. | Yes | Yes |
| Menu_UpdateDefaultCodename | 0x1f8218 (called by 0x208e78:33-36, 0x213528:57-60) | `FrontEnd::update_default_codename` (new) | The default codename's improved results (and the Default row's Save Codename) copy status, bonus and game-complete back into the template in RAM; the next Play without saving resumes them. The port had no templates. | Yes (after the fix above, without this a second Play without saving would restart on rows 0-1) | Yes |
| C_SBNFCN / C_SBCNSELECT New Codename | 0x20b390:46, 0x212f58:33-35 | `FrontEnd::cn_open` | New Codename maps template 0 before the name page. The port kept the previous codename's unlock flags, so a new codename's first save carried the old codename's unlocked missions. | Yes | Yes |
| C_SBCNSELECT Default row | 0x212f58:38-45 | `menu.rs` Page::CnSelect | The Edit Codename list's Default row maps template 1 (the codename in play becomes the default). The port only renamed the wheel. | Minor | Yes (same call) |
| Menu_MapDefaultCodename option bytes | 0x1f7fa8 mask 1/4/8 | `settings.rs` option file | The template also maps the player option bytes (controller style 7, aim, crouch, rumble...), the MP radar / handicap and music / SFX volume. The port keeps one global option file, so switching codename does not switch options. | Yes, only for players who give codenames different options | No (design: one option file) |
| Menu_MapDefaultCodename cheats | 0x1f7fa8 tail | `profile::Cheats` | `CheatInfo`, 0x2a373c, 0x2a3740 are zeroed on every map. The port's cheat bits live in the profile; with no profile in play the reader was not traced. | Unproven | No |
| P_CNNAME create | 0x213790:55 | `Profile::default_codename` | `PlrStats_ResetScoring` zeroes the scoring table before the create save; the port builds a fresh `Progress`. Same data. | No | n/a |
| P_NFRESULTS no-medal line | 0x208e78:145-152 | `FrontEnd::results_enter` | The game picks the codename vs "the next agent" text by slot (`DAT_002e1ae0 < 2`), the port by name length > 1. Same result now that Play without saving clears the name; a one-letter saved codename would still differ. | Rare | No |
| ScoringTable under Play without saving | 0x1f7fa8 mask 2 | `map_default_codename` | The map resets only the mission tallies (`PlrStat_ResetForMission` 0x1993a0), so the best scores of a previously loaded codename stay in RAM. The port now does the same (the session layer keeps the table). | Matches | n/a |

## Tests

- `nf-view --lib headless_app_harness::pause_quit_keeps_the_codenames_unlocked_missions`: fails on the old code (unlocks 3, want 0x3f), passes.
- `memcard_save_flow::play_without_saving_after_a_saved_codename_never_saves`: fails on the old code (the codename stays in play), passes.
- `memcard_save_flow::a_new_codename_starts_on_the_first_two_missions`: fails on the old code (63, want 3), passes.

## Unproven

- The cheat-bit reset on a template map (above).
- `DAT_002e1ae0`'s value when a mission is started without any codename pick (the boot sets
  999 in P_PARISENUM 0x20a648:15; command-line missions skip the front end entirely).
