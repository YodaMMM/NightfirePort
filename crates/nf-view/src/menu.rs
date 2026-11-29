//! The front end (fix-menus + fix-menus2): the game's GameFlow state machine and the menu screens drawn
//! from the game's own page data.
//!
//! Evidence base (all [M] unless noted — ACTION.ELF decompile under `work/decomp/ACTION.ELF/`):
//! - `GameFlow_GetState` 0x1c9e80 / `GameFlow_PopState` 0x1c9eb0 / `GameFlow_PushState` 0x1c9f38 /
//!   `GameFlow_Main` 0x1c98c8 — the GameState stack (`GameStateStack` 0x2c7398, `StackIndex` 0x30cece,
//!   64 u32 entries, wraps at 0x40). Push converts 7 → 8 (fade hold) and 0xb → 0xc (frame wait). States
//!   {1, 3, 4, 5, 9} set GameState+0x40 = 1 (skip Game_Draw).
//! - `bootup_bootup` 0x1c7e78 — boot zeroes GameState, sets +0x20 = 0x80000002 (the menu-def file
//!   08000002), +0x1c = 0x40000034 (P_LANGUAGE), +0x18 = 1, +0x28 = 2 [M :22-25, :68 — Ghidra's
//!   `GameState._28_4_` etc. are DECIMAL offsets: _28_ = +0x1c, _24_ = +0x18, _40_ = +0x28].
//! - `Reset_MapLoadSettings` 0x1d6958 / `ResetMap_LevelToLoad` 0x1d3800 / `ResetMap_Load` 0x1d6360 — the
//!   loader (movie wrap for the 0x71/0x73 prefixes, GameState+0xc (`_12_4_`) = current level, `MenuManager_Create`
//!   on the front-end map).
//! - `P_START_Handler` 0x20a408 — the title page: the legal line is `Txt_BindLabel(0x375)`, the "Press
//!   the START button" label 0x10001eb flashing on a 0xf0 = 240-frame cycle, attract at 0xa8c frames.
//! - The menu screens' layouts are the disc's own page data: the kind-8 LevelBin entry `08000002` inside
//!   `07000048.bin` (FILES.BIN) — `MenuManager_Load` 0x21de88 stashes it and `MenuManager_Create`
//!   0x21b908 walks it as a tag stream (BIN_GetDWord/Word/Byte): PAGE −0x10 {u32 page id, u32 file hash,
//!   u32 aux movie, u8 kind, u32 size}; CONTROL −0x07 {u32 name, u8 b, u8 type, u16 x, y, w, h, u16 f1,
//!   u32 d1, u16 f2, u32 d2, u32 d3}; NAME −0x08 (32-byte string); SCRIPT −0x09 {u32, u32}; MSG −0x0a /
//!   MGRMSG −0x0d {u8 msg, u32 a, u32 b}; KMSG −0x0c {u32 target, u8, u32, u32} (the first dword
//!   is the target slot M_MESSAGE+0x8, not a time [M disasm 0x116028-0x116058]); KFRAME −0x0b
//!   {u16 time, u16 x, y, w, h, u32 flags} [M disasm 0x115fbc-0x116004]; SET −0x03 (u16); COMPONENT −0x04 {u16 count, 3×u16, u32 texture hash}; SPRITE −0x05 {8×u16,
//!   u32, u32, f32, f32}; SKIP −0x02 (u32); END −0x0e. MSG 0x18 = Txt_BindLabel, 0x24 = set texture
//!   (0x03xxxxxx hash), 0x1b/0x1c = colours (0x7d6d59ff rewritten to 0x645a49ff [M 0x21b908:233-244]).
//!   Parsed 2026-10-13: 56 pages, 1003 controls, clean END — every layout constant below cites its page.
//!   Coordinates are the game's 640 × 480 menu space; the overlay scales them onto the 512 × 448 screen.
//! - Page ids (menu-def data + page table): 0x40000002 main menu, 0x40000025 select codename,
//!   0x40000023 select difficulty, 0x4000001c single player, 0x4000002b dossier, 0x40000034 P_LANGUAGE
//!   (the boot page — the language-flag page), 0x40000009 P_START, the title shown after boot, 0x4000003b
//!   rewards, 0x40000047 difficulty wheel, 0x40000036 results, 0x40000038 stats, 0x4000000c pause.
//! - The campaign is `sp_level` 0x2df2e0 — 12 × 0x18-byte records {u32, u32 name label, u32 description
//!   label, u32 level, u8 unlocked, ...} [M C_SBNFMAP 0x20b8d8:21 reads +0xc/+0x10]. The records' name
//!   and description labels are the bank-3 Txt ids below; the labels resolve through the language bank
//!   (`Lang`, `Txt_LoadLanguage` 0x1caad0 / `Txt_BindLabel` 0x1cad60). Completing mission *i* unlocks
//!   *i+1* (`Menu_SetLevelBonus` 0x1ffa10 sets sp_level[(i+1)]+0x10 [M :63-65]); a fresh profile has
//!   only the first row unlocked [S: no writer of the other flags was found].
//! - Difficulty confirm → the single player page (`C_SBNFDFCTY` 0x216ca8:10-17 `Menu_ChangePageCloseIris`
//!   0x4000001c); mission confirm → `ResetMap_LevelToLoad(sp_level[i]+0xc, 0, 0)` + push fade + delete
//!   the manager [M `C_SBNFMAP` 0x20b8d8:18-41; the lock gate :21-23]. Locked rows: `if (!menu_unlock_everything &&
//!   !sp_level[i*0x18+0x10]) return` [M 0x20b8d8:21-23].

use crate::gpu::{HudFrame, HudVertex};
use crate::hud::{Hud, Anchor};
use nf_formats::hud::Lang;

/// The game's screen [M hud.rs SW/SH: Viewer+0x10C/+0x110, 512 × 448 shown at 4:3].
const SW: f32 = 512.0;
const SH: f32 = 448.0;
/// The menu pages are authored in a 640 × 480 space (their root control is (0,0,640,480) [M menu-def
/// control 0x40000002/0x40000009]; `FixupResolution` 0x21b908 scales it per output resolution). The
/// overlay maps that space onto the game's 512 × 448 screen.
const MW: f32 = 640.0;
const MH: f32 = 480.0;
fn mx(x: f32) -> f32 { x * SW / MW }
fn my(y: f32) -> f32 { y * SH / MH }

/// A colour 0xRRGGBB on the GS scale with an alpha byte [M hud.rs `gs`].
fn gs(rgb: u32, a: u32) -> [f32; 4] {
    [((rgb >> 16) & 0xff) as f32 / 128.0, ((rgb >> 8) & 0xff) as f32 / 128.0, (rgb & 0xff) as f32 / 128.0, ((a.min(255) >> 1) as f32 / 128.0).min(1.0)]
}

// ---------------------------------------------------------------------------
// GameFlow — the GameState stack machine [M 0x1c9e80/0x1c9eb0/0x1c9f38/0x1c98c8]
// ---------------------------------------------------------------------------

pub const ST_BOOT: u8 = 1;
/// Runs whatever GameState+0xc holds: the front end map 0x7000048, or a mission [M 0x1d6360].
pub const ST_RUNNER: u8 = 2;
pub const ST_MAPLOAD: u8 = 3;
pub const ST_LOCKS: u8 = 4;
pub const ST_MOVIE: u8 = 6;
pub const ST_FADE_HOLD: u8 = 8;
pub const ST_LAUNCH_DRIVING: u8 = 9;
/// Nothing on NTSC-U pushes 10 — every push site is enumerated in the decompile and none has 10
/// [M: `grep -rh "GameFlow_PushState" work/decomp/ACTION.ELF`]. Kept as a constant for completeness.
pub const ST_GAME_UNUSED: u8 = 10;
pub const ST_WAIT: u8 = 0xc;
pub const ST_FADE_IN: u8 = 0xe;

/// The front-end map — the menus run "on" this level [M 0x1d6360: `GameState._8_4_ != 0x7000048`].
pub const FRONTEND_LEVEL: u32 = 0x0700_0048;
/// The title (P_START): page 0x40000009 [M Handler_HandleMessage 0x2029e0:321-323 → P_START_Handler
/// 0x20a408], opened by P_INTRO when the boot logos end [M 0x209e88:50]. (fe-audit: the port used
/// to key it as 0x40000034, which is P_LANGUAGE.)
pub const PAGE_START: u32 = 0x4000_0009;
/// P_LANGUAGE: the page `bootup` asks the first front-end manager for [M 0x1c7e78:24
/// `GameState._28_4_ = 0x40000034` (decimal 28 = +0x1c); 0x2029e0:302-303 → P_LANGUAGE_Handler].
/// The port does not model it (nor P_PS2MEMCARDINIT 0x40000048): `FrontEnd::new` opens the title.
pub const PAGE_LANGUAGE: u32 = 0x4000_0034;

/// `ConvLanguageToFlagIndex` 0x216948 — language enum → flag-spinner row. The standalone function
/// has no callers in the decompile: GCC inlined it into `P_LANGUAGE_Handler` 0x208830 (twice —
/// the spinner preselect at :77-95 and the 9-flag disable loop at :112-135, both the same
/// switch), which is the page-0x40000034 dispatch arm of `Handler_HandleMessage` 0x2029e0:302.
/// The inverse direction (row → language) is `C_LANGUAGE_Handler` 0x208c68:8-24's
/// `LanguageToLoad` table. Ported here so the flag-spinner row math exists for the language
/// page's future draw; every arm below is decompile-pinned [M 0x216948:6-25].
pub fn conv_language_to_flag_index(lang: u32) -> i32 {
    match lang {
        0 => 0,
        1 => 2,
        2 => 1,
        3 => 5,
        4 => 3,
        5 => 4,
        8 => 6,
        _ => -1,
    }
}
/// P_INTRO, the boot EA/MGM logos [M 0x2029e0:427 → P_INTRO_Handler 0x209e88].
pub const PAGE_INTRO: u32 = 0x4000_0032;
/// P_PARISENUM, the memory-card check START opens [M 0x2029e0:531 → P_PARISENUM_Handler 0x20a648].
pub const PAGE_PARISENUM: u32 = 0x4000_004a;
/// P_ESTHERO, the START intro movie page [M 0x2029e0:492 → P_ESTHERO_Handler 0x20a060; opened by
/// P_PARISENUM 0x20a648:43].
pub const PAGE_ESTHERO: u32 = 0x4000_0043;
/// The main menu [M menu-def page 0x40000002: rows NightFire/Multiplayer/Codenames].
pub const PAGE_MAIN: u32 = 0x4000_0002;
/// Select Codename [M menu-def page 0x40000025: header Txt 0x1f2].
pub const PAGE_CODENAME: u32 = 0x4000_0025;
/// Select Difficulty [M menu-def page 0x40000023: header Txt 0x1f8].
pub const PAGE_DIFFICULTY: u32 = 0x4000_0023;
/// Single Player, the mission list [M menu-def page 0x4000001c: header Txt 0x14c].
pub const PAGE_MISSION_SELECT: u32 = 0x4000_001c;
/// The Dossier page [M menu-def page 0x4000002b: header Txt 0x27f].
pub const PAGE_DOSSIER: u32 = 0x4000_002b;
/// Mission Stats [M `Handler_HandleMessage` 0x2029e0:448 — page 0x40000037 → `P_NFSTATS_Handler`
/// 0x209938]; the results page's side action opens it [M `P_NFRESULTS_Handler` 0x208e78 case 0x5e
/// → `Manager_SendMessage(0x44, 0x40000037, 0)`].
pub const PAGE_STATS: u32 = 0x4000_0037;
/// The Dossier's Records table [M menu-def PAGE 0x4000003a (parsed 2026-10-14: header LBL 0x280,
/// hint LBL 0x49e, the mission list 0x10000174 (132,124,376×16), the three score rows + the medal
/// image 0x10000176 (435,282,128×64) TEX 0x0300013d); P_DOSSIER 0x216de0's rows open it
/// [M C_SBDOSSIER 0x216eb0:12-31 — index 0 → 0x4000003a]].
pub const PAGE_RECORDS: u32 = 0x4000_003a;
/// The Dossier's Rewards page [M C_RBDSREWARDS 0x20c248 opens from the wheel's row 1
/// (C_SBDOSSIER 0x216eb0:12-31); the menu-def PAGE record 0x4000003b carries fh 0x80000002, aux
/// 0x07350048 [D parsed 2026-10-15].]
pub const PAGE_REWARDS: u32 = 0x4000_003b;
/// The Dossier's Gadgets page [M C_SBDOSSIER's row 2 → 0x4000003c; PAGE record aux 0x07350048 [D].]
pub const PAGE_GADGETS: u32 = 0x4000_003c;
/// The Dossier's Weapons page [M C_SBDOSSIER's row 3 → 0x4000003d; PAGE record aux 0x07350048 [D].]
pub const PAGE_WEAPONS: u32 = 0x4000_003d;
/// The title layout — the same page as [`PAGE_START`] [M menu-def page 0x40000009: the art + Press START].
pub const PAGE_TITLE_LAYOUT: u32 = PAGE_START;
/// attract-mode: the attract page the no-input timeout opens [M menu-def page 0x40000035: aux 0;
/// `P_START` 0x20a408 / `P_MAIN` 0x20a7b0 send 0x44 with this id at `Menu_GetNoInputCount() ==
/// 0xa8c`; the handler is `P_ATTRACT_Handler` 0x20a1f0].
pub const PAGE_ATTRACT: u32 = 0x4000_0035;
/// attract-mode: the no-input timeout — 0xa8c = 2700 frames = 45 s at the fixed 60 Hz [M
/// `P_START_Handler` 0x20a408 / `P_MAIN_Handler` 0x20a7b0's 0x50 branch:
/// `Menu_GetNoInputCount() == 0xa8c`; the count is `frame_counter` 0x30d164 − `last_action`
/// 0x30d168, incremented per menu tick by `Menu_AlphaUpdate` 0x1f3170].
pub const ATTRACT_FRAMES: u32 = 0xa8c;
/// attract-mode: the attract movie played when the opener is NOT the main menu (always, from the
/// title) [M `P_ATTRACT_Handler` 0x20a1f0's 0x4c: `psiStartBackgroundMovie(0x73a0000|0x48, 0,
/// SFXGetVolume())`; whitelisted by `UsingMovie` 0x107eb8 → 30_FPS/073A0048.PSS].
pub const ATTRACT_MOVIE_A: u32 = 0x073a_0048;
/// attract-mode: the attract movie the MAIN-menu timeouts alternate to [M 0x20a1f0's 0x4c else
/// branch — the opener id 0x40000002 arrives as the 0x4c's param_6 [M `Manager_SendMessage`
/// 0x21c858:345 passes the previous page's id] and the toggled `movie.291` 0x30d368 selects it;
/// `UsingMovie` 0x107eb8 → 30_FPS/073B0048.PSS].
pub const ATTRACT_MOVIE_B: u32 = 0x073b_0048;
pub const PAGE_OPTIONS: u32 = 0x4000_0068;
/// Codenames → "Edit Codename" [L 07000048 page 0x4000001b: header LBL 0x1f1, hint 0x20a; C_GOCODENAMES 0x216b38].
pub const PAGE_CN_SELECT: u32 = 0x4000_001b;
/// "Edit <name>": the codename options wheel [L page 0x4000001d; C_SBCNOPTIONS_Handler 0x213528, table 0x2dfc28].
pub const PAGE_CN_MENU: u32 = 0x4000_001d;
/// The codename-entry / Secret Unlocks page [M Handler_HandleMessage 0x2029e0:372-374 routes
/// 0x40000020 to P_CNNAME_Handler 0x213790; C_SBCNOPTIONS_Handler 0x213528 case 0 opens it].
/// Entered from the codename wheel (0x4000001d) it runs in cheat mode [M 0x213790:31-38] — the
/// Secret Unlocks letter grid; its model is [`SecretEntry`]. From Select Codename 0x40000025 /
/// Edit Codename 0x4000001b it is the PROFILE-name entry — the validator + create flow in the
/// `cn_*` API [M C_KEYBOARD_Handler 0x213a98:45-65].
/// Advanced Options [L page 0x4000002d; P_CNOPTIONS_Handler 0x213f08].
pub const PAGE_CN_NAME: u32 = 0x4000_0020;
/// Advanced Options [L page 0x4000002d; P_CNOPTIONS_Handler 0x213f08].
pub const PAGE_CN_ADVANCED: u32 = 0x4000_002d;
/// Multiplayer Options [L page 0x4000002e; P_CNMPOPTIONS_Handler 0x2144d8].
pub const PAGE_CN_MP: u32 = 0x4000_002e;
/// The codename wheel's row 1 — Controls [M C_SBCNOPTIONS_Handler 0x213528:38-39 case 1 →
/// 0x40000022 → Manager 0x44; L page 0x40000022 aux 0x7350048 kind 3, 52 controls]. Model:
/// docs/systems/cn-controls-page.md.
pub const PAGE_CN_CONTROLS: u32 = 0x4000_0022;
/// Screen Adjust — the picture-offset subscreen of AV Options [L page 0x40000047; C_SBCNOPTIONS
/// 0x213528's row 0x10000137 → Manager 0x44 0x40000047 [M 0x214818:117-126]]. Aux movie 0 [L PAGE record].
pub const PAGE_SCREEN_ADJUST: u32 = 0x4000_0047;
/// AV Options [L page 0x40000031; P_CNAVOPTIONS_Handler 0x214818].
pub const PAGE_CN_AV: u32 = 0x4000_0031;
/// The IN-GAME pause page [M Player_Update 0x193600:73 — pressing Start in a mission runs
/// `MenuManager_Create(0x80000002, 0x4000004b, …, 0x1e, 1, 3)` + `GS_PauseGame(1)`; the page lives in
/// the MISSION archives' own kind-8 menu def (entry 08000001 of each level archive, e.g. 07000001.bin
/// [L parsed 2026-10-14]), NOT the front-end 07000048 stream — the old 0x4000000c id was the NIS page
/// (the handler table maps 0x4000000c → P_NIS_Handler [M Handler_HandleMessage 0x2029e0])]. Its main
/// control is 0x10000028, handled by C_GCPAUSE_Handler 0x204408 — and 0x10000028 is a TYPE-6
/// M_LISTBOX (widget-type byte 6, the List widget [D census, docs/systems/menu-list-widget.md]):
/// the game fills its rows via `List_SendMessage` 0x2196e8 and lays them out per tick with
/// `List_Update` 0x21a598. The port's `ListState` (nf-formats/src/menudef.rs, unported-engine-plumbing-1)
/// models that row/cursor/scroll state; the pause rows this FE draws by hand are that widget's
/// draw side.
/// The IN-GAME NIS page 0x1000003e is `C_NIS_Handler` (0x205f10) [M Handler_HandleMessage
/// 0x2029e0:224]: msg 0x51 binds the level's cut-scene controls → script hashes, 0x4b (shown)
/// boots the level cut-scene (LoadableLoad → Script_Load → Script_Play → Camera_Enable(7)) —
/// unported; the port plays NIS via SP placements + loadable packs only.
pub const PAGE_PAUSE: u32 = 0x4000_004b;
/// The fail/death menu [M Mission_Update 0x182c60:78 — `MenuManager_Create(0x80000004, 0x40000042, …)`;
/// handler P_ENDMISSION_Handler 0x216618; same mission menu def, PAGE record fh=0x80000004 [L]].
pub const PAGE_FAIL_MENU: u32 = 0x4000_0042;
pub const PAGE_RESULTS: u32 = 0x4000_0036;
pub const PAGE_RESULTS_QUIT_TARGET: u32 = 0x4000_001c;

// ── unlock-popups: the post-results unlock pages ──────────────────────────────────────────────
/// The 007 Bonus page [M the page table 0x2029e0:463-466 → P_NFBONUS_Handler 0x209670; PAGE record
/// hash 0x80000002, aux movie 0x07350048, kind 0 [L the menu-def dump 2026-10-15]]. The results
/// page's Confirm opens it while a new reward stands [M 0x208e78:39-52]; its own Back lands on the
/// win page or the mission list [M 0x209670:46-57]. Header Txt 0x2c5, hint 0x2d0, the texture
/// control 0x100001cf and the text list 0x100001d0 [L page 0x40000038's controls].
pub const PAGE_NF_BONUS: u32 = 0x4000_0038;
/// The campaign-win page [M the page table 0x2029e0:569-572 → P_WINGAME_Handler 0x215100; PAGE
/// record with NO controls and no aux movie [L the menu-def dump — the page is the handler's own
/// background movie 0x073f0048]]. Reached from the results/bonus pages while `just_completed`
/// [M 0x208e78:46, 0x209670:50-57]; on the movie's end it sends msg 0x44 → 0x40000030 (credits)
/// with arg 1 [M 0x215100:48].
pub const PAGE_WIN_GAME: u32 = 0x4000_0053;
/// The cheat-medal page [M the page table 0x2029e0:511-513 → P_CHEATMEDAL_Handler 0x2086b0]. Not
/// in the front-end menu-def: its PAGE record (file hash 0x80000002, one list control
/// 0x1000021c) lives in every mission def's 08000001 next to the pause page [D the 2026-10-31
/// scan of every archive's kind-8 entries]; no static code route reaches it [the whole-decompile
/// grep: no msg 0x44 carries 0x4000004c] — the port models the handler's own behaviour.
pub const PAGE_CHEAT_MEDAL: u32 = 0x4000_004c;
/// How many page ticks a Screen Adjust press keeps its arrow lit (the port's press-edge stand-in
/// for the game's while-held +0x142 [S]).
pub const SCREEN_ADJUST_HELD_TICKS: u8 = 6;
/// The option-map keys carrying the picture offset (`PS2ScreenXPos` 0x30c75c / `PS2ScreenYPos`
/// 0x30c760 [M symtab] — the globals' own addresses, outside every row control's 0x10000000 range).
pub const OPT_SCREEN_X: u32 = 0x0030_c75c;
pub const OPT_SCREEN_Y: u32 = 0x0030_c760;

// ── mp-menu-flow: the multiplayer front-end pages ─────────────────────────────────────────────
// All 13 PAGE records verified in the disc's menu-def (08000002 in 07000048.bin, parsed 2026-10-15 —
// every one kind 0 with the list pages' aux movie 0x07350048); the handlers are the decomp files
// named per constant.
/// Join Game [M C_GOMULTIPLAYER 0x216a78:18 — the main menu's Multiplayer row sends the delayed
/// msg 0x44 (page change) to 0x40000019; the page's handler is P_MPJOIN 0x20ca00].
pub const PAGE_MP_JOIN: u32 = 0x4000_0019;
/// Select Scenario [M C_RBMPSTART 0x20d048's ready arm → `Manager_SendMessage(0x44, 0x4000001a)`;
/// P_MPSCENARIO 0x217348. Also C_MPDBG 0x217860's post-debriefing target.]
pub const PAGE_MP_SCENARIO: u32 = 0x4000_001a;
/// Select Map [M C_SBMPSCEN 0x20c600's confirm: disasm 0x20c9a8-0x20c9b4 `lui 0x4000; ori 0x13` —
/// the decompiler dropped the constant; P_MPMAP 0x217468, its open checks source == 0x4000001a
/// (disasm 0x217494-0x217498)].
pub const PAGE_MP_MAP: u32 = 0x4000_0013;
/// The per-agent team/character page [M C_SBMPMAP 0x217538's confirm: disasm 0x217638-0x217644
/// `ori 0x51`; P_MPSETUP 0x20d7a8. P_MPOPTIONS 0x217678:12 checks it as the source.]
pub const PAGE_MP_SETUP: u32 = 0x4000_0051;
/// The MP options hub [M C_SBMPOPTIONS 0x20e818's row cases; P_MPBOTS 0x217790's open checks
/// source == 0x40000012].
pub const PAGE_MP_OPTIONS: u32 = 0x4000_0012;
/// Game Rules (Duration + Points/Lives) [M C_SBMPOPTIONS case 2 → 0x40000014; P_MPRULES 0x20f790].
pub const PAGE_MP_RULES: u32 = 0x4000_0014;
/// Player Mods [M C_SBMPOPTIONS case 3 → 0x40000017; P_MPPLAYERMODS 0x2104d0].
pub const PAGE_MP_PLAYERMODS: u32 = 0x4000_0017;
/// Enviro-Mods [M C_SBMPOPTIONS case 4 → 0x40000028; P_MPENVIROMODS 0x210030].
pub const PAGE_MP_ENVIROMODS: u32 = 0x4000_0028;
/// The AI Bots list [M C_SBMPOPTIONS case 1 → Menu_ChangePageCloseIris 0x40000027; P_MPBOTS
/// 0x217790 / C_SBBOTS 0x210a08].
pub const PAGE_MP_BOTS: u32 = 0x4000_0027;
/// The bot character wheel [M C_SBBOTS 0x210a08:23 → 0x4000003f; P_MPBOTCHOOSE 0x210cd8 /
/// C_SBMPBTCHOOSE 0x210f08].
pub const PAGE_MP_BOTCHOOSE: u32 = 0x4000_003f;
/// The per-bot stats page [M C_SBMPBTCHOOSE 0x210f08's confirm → 0x4000002c; P_MPBOTSETUP 0x211270].
pub const PAGE_MP_BOTSETUP: u32 = 0x4000_002c;
/// The match summary [M C_SBMPOPTIONS row 0 → 0x40000049 (disasm context :105); also Quick Game's
/// landing (C_SBMPSCEN disasm 0x20c978-0x20c984). P_MPCONFIRM 0x20ec00 starts the match.]
pub const PAGE_MP_CONFIRM: u32 = 0x4000_0049;
/// The post-match debriefing [M C_GCPAUSE 0x204408:146 — quitting a match (+0x180 != 0) sets
/// GameState+0x1c = 0x40000033; P_MPDEBRIEFING 0x212198 / C_MPDBG 0x217860].
pub const PAGE_MP_DEBRIEFING: u32 = 0x4000_0033;

// ── net-online-lobby: the port-only online pages (docs/systems/net-online-lobby.md §2) ─────────
// The PS2 game has no online mode — the menu-def (08000002 of 07000048.bin, parsed 2026-10-15)
// has no network page, and the couch route joins through per-pad messages [D; M P_MPJOIN 0x20ca00
// msg 0x6a] — so these ids are the port's own, in a spare 0x5000_0000 block that can never
// collide with the game's 0x4000_00xx pages [S].
/// The Multiplayer mode choice: Local / Host Online / Join Online [S — the game's Multiplayer
/// row lands straight on 0x40000019; the port asks first].
pub const PAGE_MP_MODE: u32 = 0x5000_0001;
/// The host setup page: the port number + Start Listening [S §2.1].
pub const PAGE_MP_HOST: u32 = 0x5000_0002;
/// The join address page: the typed IP:PORT + Connect [S §2.2].
pub const PAGE_MP_NETJOIN: u32 = 0x5000_0003;
/// The client's lobby: the host's choices mirrored read-only until the match starts [S §2.2].
pub const PAGE_MP_LOBBY: u32 = 0x5000_0004;
/// mp-lobby-one-screen: the ONE-screen online lobby (both roles; docs/systems/net-online-lobby.md
/// §6) — a spare id next to the §2 block so the game's 0x4000_00xx and the older port-only ids
/// stay untouched [S].
pub const PAGE_MP_ONLINE_LOBBY: u32 = 0x5000_0005;

/// The GameState stack machine's fields [M addresses in the doc comment].
#[derive(Clone, Debug, Default)]
pub struct GameFlow {
    /// GameStateStack [M 0x2c7398] — the game keeps 64 u32s and wraps; ours grows.
    /// unported-misc-5 — the game's generic STACKINFO container (`Stack_Init` 0x1cce38 in
    /// `MenuManager_Create` 0x21b908 and `Camera_Reset` 0x1b9af0; `Stack_Top` 0x1cced0 in
    /// `Manager_SendMessage` 0x21c858) is this owned `Vec` — the top-of-stack peek and push/pop
    /// order match the game's node list without the manual nodes.
    pub stack: Vec<u8>,
    /// GameState+0x08: the level the loader should fetch [M 0x1d3800/0x1d6360].
    pub level_to_load: u32,
    /// GameState+0x10: the intro-movie code while a 0x71-wrapped level loads [M 0x1d6360].
    pub movie_code: u32,
    /// GameState+0xc: the current level [M 0x1d6360 phase 2].
    pub current_level: u32,
    /// GameState+0x1c: the page `MenuManager_Create` opens on the front-end map [M 0x1c7e78/0x1d6360/0x216618].
    pub page: u32,
    /// GameState+0x18: "a load is pending" — boot sets it to 1 [M 0x1c7e78:68], ResetMap_GameInit clears it.
    pub load_pending: u32,
    /// GameState+0x40: skip Game_Draw this frame [M 0x1c98c8].
    pub skip_draw: bool,
    /// GameState+0x60: the frame counter [M 0x1c98c8 prologue].
    pub ticks: u32,
    /// IsWarmReset [M 0x1d3800 prologue].
    pub warm_reset: bool,
    /// Set while a fade (state 8/0xe) is in flight; the game waits on the fade camera's flag
    /// DAT_002d88c8+0x235 [M 0x1c98c8 cases 8/0xe]. Headless port: a frame countdown.
    pub fade_frames: u32,
    /// The fade camera's busy pair DAT_002d88c8+0x234/+0x235 [M 0x1bbdd8's guard]: a 7/0xd push
    /// runs `Camera_SetFade(6, duration, 1)` first and is ABORTED while a fade is already in
    /// flight [M 0x1c9f88/0x1c9fa8 `beqz $v0` → return with no push]. The flag's lifecycle is
    /// UpdateGlbVars' 1 running → 2 finished → 0 idle [M 0x1bada0:31-47]; the port sets it when a
    /// 7/0xd push converts and clears it when the hold pops.
    pub fade_active: bool,
    /// The state-0xc frame wait [M 0x1c9f38 stores the arg at DAT_002d88c8+0x22c; 0x1c98c8 case 0xc counts down].
    pub wait_frames: u32,
    /// SkipCodeFrame [M 0x1c98c8 case 0xe + LAB_001c9e28]: state 0xe sets it while its fade-in is
    /// running and the Main tail skips `Game_Run` for that frame — the sim freezes under a
    /// fade-in (SP_Update 0x1dbfd8 pushes 20.0f/0xd after a stream-zone load). Per-frame like the
    /// game's: every main_tick recomputes it.
    pub skip_code: bool,
    /// The state-6 movie countdown (the port can't decode the zeroed PSS files; headless model).
    pub movie_frames: u32,
    /// `BGFMVPlaying` [L 0x30c69c]: the host sets this while a real movie decodes; state 6 holds
    /// while it is set and pops when it clears — `psiMovieFinished` is `BGFMVPlaying == 0`
    /// [M 0x1082e8, GameFlow_Main 0x1c98c8 case 6]. Never set by the countdown model.
    pub movie_playing: bool,
    /// A movie-wrapped load is on its way to state 6: `reset_map_level_to_load` set it when the
    /// level wrapped to a 0x71/0x73 code [M 0x1d3800's switch], `load_tick` phase 2 clears it.
    /// The host defers the level load while it stands (the game loads the backdrop, the movie, and
    /// only then the real level — 0x1d6360 phases 0/3).
    pub movie_pending: bool,
    /// The level phase 2 resolved the movie code to [M 0x1d6360 LoadState 2,
    /// `GetLevelToLoadFromMovieCode` 0x1d3560]. The host reads and clears it to schedule the real
    /// level load after the movie (and to drop the front end when it is a mission).
    pub phase2_resolved: Option<u32>,
    /// mission-outros: the active movie's subtitle track — the game SP_Creates the matched script
    /// object beside every whitelisted movie [M `ResetMap_Load` 0x1d6360's script switch:
    /// `hashtable_getitem` → `SP_Create`]; the host loads it off 07000500.bin (`subtitle_track`).
    pub outro_subs: Option<SubtitleTrack>,
    /// mission-outros: the subtitle clock (ticks since the state-6 hold began) — the game's SP
    /// clock runs from the SP_Create [M 0x1db9a8/0x1dbda8]. Fields on their own lines [WORKLOG
    /// lesson 4].
    pub outro_sub_clock: u32,
    /// The state-6 movie clock: one per flow tick (the game's 60 Hz main_tick) while state 6 runs;
    /// the host advances the movie player by the ticks it has not polled yet (`movie_polled`), so the
    /// BGFMVPlaying hold runs at the game's rate whatever the redraw rate [M 0x1081a8 + 0x108060].
    pub movie_clock: u32,
    /// The movie clock ticks the host has already fed to the player.
    pub movie_polled: u32,
    /// mission-outros: the active subtitle right now — (the text label, the ticks left) — the
    /// draw reads it over the movie frame; None between entries.
    pub outro_sub_active: Option<(u32, u32)>,
    /// mission-outros: the no-movie hold armed once — when the PSS can't start (a stubbed
    /// image), the state-6 hold runs the track's length instead of popping at once [S — see
    /// mission_movie_glue].
    pub outro_hold_armed: bool,
}

impl GameFlow {
    /// Boot: stack = [ST_BOOT], the boot page 0x40000034 = P_LANGUAGE [M 0x1c7e78:24]. `Reset_MapLoadSettings`
    /// 0x1d6958 sets GameState+0x8 = 0x7000048 when it is 0 and calls `ResetMap_LevelToLoad(level, 0, 0)`
    /// — the boot load of the front-end map.
    pub fn boot() -> Self {
        // `MenuManager_Init` 0x21b570's job (zero the five 0x1d8-byte manager slots, defaults
        // +0x1c8 = 0x1e, `user_restarted_or_quit` 0x30d8c4 = 0, Component_InitComponents) rides
        // the host's FrontEnd construction; the port folds the manager POOL into one GameFlow +
        // FrontEnd (`MenuManager_Init` caller: ResetMap_GameInit 0x1d5080).
        GameFlow { stack: vec![ST_BOOT], page: PAGE_LANGUAGE, level_to_load: FRONTEND_LEVEL, ..Default::default() }
    }

    /// [M 0x1c9e80]
    pub fn get_state(&self) -> u8 { *self.stack.last().unwrap_or(&0) }

    /// The game's `GameFlow_PushState(float duration, uint state, uint colour)` [M 0x1c9f38 — the
    /// decomp's arg mapping is scrambled; the disasm at the Mission_Update site 0x183054-60 shows
    /// the real ABI: f12 = the duration (60.0f), a0 = the state (7), a1 = the fade colour].
    /// 7/0xd become 8/0xe and run `Camera_SetFade(6, duration, 1)` first — the push is ABORTED
    /// while a fade is already in flight [M 0x1c9f88/0x1c9fa8 `beqz $v0` → return, no push;
    /// SetFade 0x1bbdd8 refuses when its +0x234/+0x235 pair is up]. 0xb becomes 0xc with the
    /// duration stored straight into the fade object's +0x22c counter — no fade, no abort
    /// [M 0x1c9fbc `swc1 $f12, 0x22c($v1)`]. Callers push 60.0 (Mission_Update 0x183054,
    /// MP_Update 0x184ea8), 84.0 (the menu handlers' 0x42a00000 — C_GCPAUSE 0x205cec,
    /// C_SBNFMAP 0x20ba50, P_MPCONFIRM, P_ENDMISSION, C_MPDBG, P_NFMAP; Menu_RunMiniMission),
    /// 30.0/300.0 (the trigger movies 0x1b1a78/0x1b24dc) and 20.0 (SP_Update 0x1dbfd8).
    pub fn push_state(&mut self, s: u8, frames: u32) {
        let pushed = match s {
            7 => {
                if self.fade_active { return; }   // [M 0x1c9f88: SetFade returned 0 — no push]
                self.fade_frames = frames;
                self.fade_active = true;
                ST_FADE_HOLD
            }
            0xd => {
                if self.fade_active { return; }   // [M 0x1c9fa8]
                self.fade_frames = frames;
                self.fade_active = true;
                ST_FADE_IN
            }
            0xb => { self.wait_frames = frames; ST_WAIT }
            other => other,
        };
        self.skip_draw = Self::draw_skip_for(pushed);
        self.stack.push(pushed);
    }

    /// [M 0x1c9eb0]
    pub fn pop_state(&mut self) -> u8 {
        if self.stack.len() > 1 { self.stack.pop(); }
        let s = self.get_state();
        self.skip_draw = Self::draw_skip_for(s);
        s
    }

    /// States {1, 3, 4, 5, 9} skip Game_Draw [M 0x1c98c8's switch after every push/pop].
    pub fn draw_skip_for(s: u8) -> bool { matches!(s, 1 | 3 | 4 | 5 | 9) }

    /// One `GameFlow_Main` iteration [M 0x1c98c8]. The loader's real streaming is driven by the caller
    /// through [`GameFlow::load_tick`] (headless tests finish loads instantly).
    pub fn main_tick(&mut self) {
        self.ticks = self.ticks.wrapping_add(1);
        self.skip_code = false;   // SkipCodeFrame is per-frame [M 0x1c98c8 LAB_001c9e28]
        match self.get_state() {
            // Boot: Mem_Init, bootup (pushes 2), Boot_LoadPTPData, Reset_MapLoadSettings → the boot
            // load of the front-end map [M case 1 + 0x1d6958].
            ST_BOOT => { self.push_state(ST_RUNNER, 0); self.reset_map_level_to_load(self.level_to_load, false, false); }
            // Runner: when a load was requested (GameState+0x18 [M case 2]), push the loader.
            ST_RUNNER if self.load_pending != 0 => { self.load_pending = 0; self.push_state(ST_MAPLOAD, 0); }
            // Movie: pops when the movie finishes or the skip action fires [M case 6,
            // Input_Action(-1, 0x19, 1)]. With a real movie playing (BGFMVPlaying != 0) the state
            // holds — psiMovieFinished is BGFMVPlaying == 0 [M 0x1082e8], and the host clears
            // movie_playing when the decoder ends; the skip goes through skip_movie. The frame
            // countdown only runs when no real movie ever started (the slim ISO's zeroed PSS
            // files, fix-menus' headless model) — mission-outros: it is the subtitle track's
            // length there, so the outro stays up with its text.
            ST_MOVIE => {
                self.movie_clock = self.movie_clock.saturating_add(1);
                // The subtitle script ticks alongside the movie [M 0x1d6360's SP_Create beside
                // psiStartBackgroundMovie; the track's timed Text commands [D 07000500.bin]] —
                // the active entry rides the clock the draw can read.
                if self.outro_subs.is_some() {
                    self.outro_sub_clock = self.outro_sub_clock.saturating_add(1);
                    let t = self.outro_sub_clock;
                    self.outro_sub_active = self.outro_subs.as_ref().and_then(|tr|
                        tr.entries.iter().find(|e| t >= e.tick && t < e.tick + e.show)
                            .map(|e| (e.label, e.tick + e.show - t)));
                }
                if self.movie_playing { return; }
                self.movie_frames = self.movie_frames.saturating_sub(1);
                if self.movie_frames == 0 { self.pop_state(); }
            }
            // Fade holds pop when the fade finishes [M cases 8/0xe — the fade camera's +0x235
            // leaves 1 through UpdateGlbVars' 1→2→0 lifecycle 0x1bada0:31-47; headless countdown,
            // with the pop one tick after the countdown like the game's finished frame]. The pop
            // frees the fade slot so a later 7/0xd push can start again [M 0x1bbdd8's guard].
            ST_FADE_HOLD => {
                if self.fade_frames > 0 { self.fade_frames -= 1; }
                else { self.fade_active = false; self.pop_state(); }
            }
            // 0xe also freezes the sim: SkipCodeFrame = 1 while the fade runs and the Main tail
            // skips Game_Run for that frame [M case 0xe: `Camera_UpdateAll; SkipCodeFrame = 1`].
            ST_FADE_IN => {
                if self.fade_frames > 0 {
                    self.fade_frames -= 1;
                    self.skip_code = true;
                }
                else { self.fade_active = false; self.pop_state(); }
            }
            ST_WAIT => { if self.wait_frames > 0 { self.wait_frames -= 1; } else { self.pop_state(); } }
            _ => {}
        }
    }

    /// The loader body [M 0x1d6360] reduced to its state machine: returns false while more ticks are
    /// needed (a movie wrap costs two calls, a plain load one).
    pub fn load_tick(&mut self) -> bool {
        if self.get_state() != ST_MAPLOAD { return true; }
        if self.movie_code != 0 {
            // Phase 2 [M LoadState 2: `GetLevelToLoadFromMovieCode(GameState+0x10)` maps the 0x71/0x73
            // movie codes back to level codes; 0x07100018 → 0x0700001b is the one special case, and
            // every 0x73 outro code routes to the front-end map 0x7000048 — 0x1d3560's switch].
            let mc = self.movie_code;
            self.movie_code = 0;
            self.movie_pending = false;
            let resolved = match mc {
                // [M 0x1d3560's switch] 0x07100018 → 0x0700001b is the one 0x71 special case, and the
                // enumerated 0x73 codes route to the front-end map 0x7000048 (0x730000f/10 are in the
                // routing list even though 0x730000f is not whitelisted); everything else strips the
                // 0x71/0x73 middle byte (the default arm: `GameState._8_4_ & 0xff00ffff`).
                0x0710_0018 => 0x0700_001b,
                0x0730_0004 | 0x0730_0008 | 0x0730_000b | 0x0730_000d | 0x0730_000f | 0x0730_0010 | 0x0730_0013 | 0x0730_0017 | 0x0730_001b => FRONTEND_LEVEL,
                _ => 0x0700_0000 | (mc & 0xffff),
            };
            self.level_to_load = resolved;
            self.phase2_resolved = Some(resolved);
            // Phase 2 sets +0x1c = 0x40000036 when the resolve lands on the map [M 0x1d6360:
            // `if (uVar4 == 0x7000048) { GameState._28_4_ = 0x40000036; }`] — the results page the
            // outro returns to (Mission_Update 0x182c60 case 4 set it too).
            if resolved == FRONTEND_LEVEL { self.page = PAGE_RESULTS; }
            return false;
        }
        let level = self.level_to_load;
        // Phase 0: only the 0x71/0x73 intro-wrapped codes record a movie code [M 0x1d6360 "the level
        // still carries the 0x71/0x73 prefix"]. The driving codes 0x09xxxxxx load directly.
        if matches!((level >> 20) & 0xff, 0x71 | 0x73) {
            self.movie_code = level;
            self.movie_clock = 0;
            self.movie_polled = 0;
            self.push_state(ST_MOVIE, 0);
            return false;
        }
        self.current_level = level;      // [M phase 2: GameState+0xc]
        // Phase 3 done: pop 3, push 4 (Locks_Init pops itself) [M 0x1d6360 tail].
        self.pop_state();
        self.push_state(ST_LOCKS, 0);
        self.pop_state();
        true
    }

    /// [M 0x1d3800] — a menu asked for a level. `no_intro` = the game's third arg (1 keeps the code as
    /// is; 0 maps story codes to their 0x71 intro wrappers). A DRIVING hash (`Menu_IsDrivingLevel`
    /// 0x202750 — five campaign rows are one, [D] sp_level .data) pushes GameFlow state 9 — the
    /// DRIVING.ELF handover, which the port does not model (nf-game/src/ptp.rs) — so the flow holds
    /// there (states {1,3,4,5,9} skip the draw [M 0x1c98c8]) and the host reports it through
    /// [`FrontEnd::launching_driving`]; no story-code wrap, no on-foot loader (docs/systems/
    /// mission-unlock-flow.md §driving rows).
    pub fn reset_map_level_to_load(&mut self, level: u32, warm: bool, no_intro: bool) {
        self.warm_reset = warm;
        if !matches!(self.get_state(), ST_RUNNER | 7 | ST_FADE_HOLD | 0xd | ST_FADE_IN) { return; }
        self.skip_draw = true; // [M: GameState[0x40] = 1 in the menu states]
        // The driving branch comes FIRST — the game's 0x71 wrap switch is inside the on-foot arm
        // only [M 0x1d3800:104-108: PushState(9) + GameState+8 = the hash, nothing else].
        if nf_game::ptp::is_driving_level(level) {
            self.push_state(ST_LAUNCH_DRIVING, 0);
            self.level_to_load = level;   // GameState+8 [M :108]
            return;
        }
        // [M 0x1d3800's switch wraps exactly these story codes when param_3 == 0; 0x7000048 and the
        // other wrapper/multiplayer codes are not in the switch and pass through. The switch is
        // compiled code — 22 `lui rt,0x710` words at 0x1d392c-0x1d3a40, no jump table [L] — with
        // identity on the low byte for 0x7000001..0x7000016 and two special cases:
        // 0x700001b → 0x7100018 (the Equinox briefing is movie 18; 0x0710001b is not on the disc
        // [D /MOVIES/30_FPS]) and 0x700004a → 0x710004a.]
        let plain = level & 0xff00_ffff;
        let code = if !no_intro && level & 0xff0000 == 0 && ((0x0700_0001..=0x0700_0016).contains(&plain) || plain == 0x0700_001b || plain == 0x0700_004a) {
            if plain == 0x0700_001b { 0x0710_0018 } else { level + 0x0010_0000 }
        } else { level };
        self.level_to_load = code;
        // A wrapped load plays its movie first: the host defers the real load until phase 2
        // resolves [M 0x1d6360 phase 0 → state 6 → phase 2]. (The 0x71/0x73 prefix is the
        // (code >> 20) & 0xff byte — 0x07300004 >> 20 = 0x73 — the same test load_tick phase 0
        // makes.)
        self.movie_pending = matches!((code >> 20) & 0xff, 0x71 | 0x73);
        self.push_state(ST_MAPLOAD, 0);
    }

    /// GameFlow_Main case 6's skip arm: the skip action (0x19, newly pressed) ends the movie
    /// [M 0x1c98c8 case 6 — `Input_Action(-1, 0x19, 1)` → `psiStopBackgroundMovie` → pop]. The
    /// host feeds it from the Confirm keys (the port's stand-ins for the pad's X/Start [S,
    /// docs/systems/input.md §3]) and stops the decoder with it.
    pub fn skip_movie(&mut self) -> bool {
        if self.get_state() == ST_MOVIE { self.pop_state(); true } else { false }
    }

    /// A GameFlow state-6 movie with a headless frame countdown (no real player). fe-audit: the
    /// front-end intro run no longer uses this — P_INTRO/P_ESTHERO play menu background movies with
    /// GameFlow in its runner state [M 0x209e88:62-63, 0x20a060:24-25]; see `FrontEnd::intro_tick`.
    pub fn play_movie(&mut self, frames: u32) {
        self.push_state(ST_MOVIE, 0);
        self.movie_frames = frames;
    }
}

// ---------------------------------------------------------------------------
// The front end pages — layouts from the disc's menu-def (08000002), strings from the language bank
// ---------------------------------------------------------------------------

/// The campaign [M `sp_level` 0x2df2e0's 12 × 0x18-byte records: +0x00 the row's ring-preview texture
/// hash (a 0x03xxxxxx archive id, NOT a Txt label — `Menu_UpdateWheel` 0x1f8388 sends it as msg 0x24 to
/// the Single Player page's preview control 0x10000020 [M 0x20b94c-0x20b984 call site, 0x1f849c-0x1f84b4
/// msg send]); +0x04 name label, +0x08 description label (bank-3 Txt ids), +0x0c level, +0x10 unlocked,
/// +0x14 the locked rows' description label (0x01000009 [L USATxt "Continue playing to unlock this
/// mission."]); the record bytes read back from the EE snapshot at 0x2df2e0 [L work/ee_snapshot.bin].
/// The port keeps the game's level codes verbatim — the 0x09xxxxxx rows are the driving maps
/// (`C_SBNFMAP` passes them straight to `ResetMap_LevelToLoad` [M 0x20b8d8:21-24]).
/// A DRIVING.ELF mission hash (0x09xxxxxx) — no level archive on the disc; the game hands over to
/// the driving executable [M GameFlow state 9, psiLaunchDriving 0x120af0].
///
/// The handover on hardware: `psiLaunchDriving` 0x120af0 memcpy's the 0xa50-byte PTP blob to EE
/// 0x100000, sets flag PTP+0x97c = 1, then calls `RunNextModule` 0x120008 (436 B) with the only
/// `cdrom0:` string in ACTION.ELF — `cdrom0:\\BASE.ELF;1` at 0x2f3b00 (file 0x1eda00) [M ELF
/// bytes]. `RunNextModule` reads the 4 KiB ELF header into 0x1e20000, memsets+loads each program
/// header, closes the fd, re-inits the CD (`sceCdInit(5)`), kills threads 2..0xFF, deletes
/// semaphores 0..0xFF, flushes the caches and jumps to the new `e_entry` — BASE.ELF (the boot
/// loader, ≡ SLUS_205.79) then re-dispatches to DRIVING.ELF from the 0x100000 block [M decomp
/// + DRIVING.ELF's own ACTION/DRIVING/BASE strings at 0x3c5ea8..]. The port stays one process:
/// `launching_driving()` below is the state, the draw is the draw side's.
pub fn is_driving_level(level: u32) -> bool { level >> 24 == 0x09 }

/// The campaign rows' names for port-only messages (the game's own names are Txt labels; these
/// mirror USATxt 0x03000001.. for the notice text) [L the comments on CAMPAIGN].
pub const CAMPAIGN_NAMES: [&str; 12] = ["Paris Prelude", "The Exchange", "Alpine Escape", "Enemies Vanquished",
    "Double Cross", "Night Shift", "Chain Reaction", "Phoenix Fire", "Deep Descent", "Island Infiltration",
    "Countdown", "Equinox"];

pub const CAMPAIGN: [(u32, u32, u32, u32); 12] = [
    // (ring-preview texture, name label, description label, level) = sp_level[i] +0x00/+0x04/+0x08/+0x0c
    (0x0300_0085, 0x0300_0001, 0x0300_0013, 0x0900_0001), // Paris Prelude
    (0x0300_0084, 0x0300_0002, 0x0300_0014, 0x0700_0005), // The Exchange
    (0x0300_00b0, 0x0300_0003, 0x0300_0015, 0x0900_0005), // Alpine Escape
    (0x0300_00b2, 0x0300_0004, 0x0300_0016, 0x0900_0006), // Enemies Vanquished
    (0x0300_008c, 0x0300_0005, 0x0300_0017, 0x0700_0001), // Double Cross
    (0x0300_008e, 0x0300_0006, 0x0300_0018, 0x0700_0009), // Night Shift
    (0x0300_008d, 0x0300_0007, 0x0300_0019, 0x0700_000c), // Chain Reaction
    (0x0300_008f, 0x0300_0009, 0x0300_001b, 0x0700_0011), // Phoenix Fire
    (0x0300_00ae, 0x0300_000c, 0x0300_001e, 0x0900_0002), // Deep Descent
    (0x0300_00af, 0x0300_000e, 0x0300_0020, 0x0900_0003), // Island Infiltration
    (0x0300_0151, 0x0300_0034, 0x0300_0035, 0x0700_0014), // 'Countdown' [L USATxt 0x03000034]
    (0x0300_0142, 0x0300_0011, 0x0300_0023, 0x0700_001b), // 'Equinox' [L USATxt 0x03000011]
];
/// sp_level[i]+0x14 — the description a LOCKED row shows [L ee_snapshot 0x2df2e0+0x14 = 0x01000009 on
/// every locked row; USATxt 0x01000009 = "Continue playing to unlock this mission."] [M
/// `Menu_UpdateWheel` binds +0x08 when unlocked, +0x14 when not].
pub const LOCKED_DESC: u32 = 0x0100_0009;

/// The Weapons page's 27 rows [M `ds_weapons` 0x2dfec8, 27 × 0x18 B (symtab 648); row layout read by
/// `Menu_UpdateWheel` 0x1f8388 (wheel rows bind +0x04, the preview control gets msg 0x24 with +0x00,
/// the description control binds +0x08 when +0x10 ≠ 0 else +0x14) and `C_SBDSWPSCROLL` 0x20bab0
/// (msg 0x40 cursor → +0x0c object id → the suffix)]. Values are the EE snapshot's boot state
/// [L work/ee_start_05.bin 0x2dfec8]; row 0 is the overview `P_DSWEAPONS` 0x217038:11-33 rewrites
/// (see `weapon_overview_row`) — its boot values ARE the level-0 rewrite [L].
pub const WEAPONS_TABLE: [(u32, u32, u32, u32); 27] = [
    // (preview texture, wheel label, description label, upgrade object)
    (0x0300_00f3, 0x33d, 0x359, 0x00), (0x0300_00ed, 0x33f, 0x35b, 0x3f), (0x0300_00ee, 0x340, 0x35c, 0x3f),
    (0x0300_00f0, 0x341, 0x35d, 0x3f), (0x0300_00e9, 0x342, 0x35e, 0x3f), (0x0300_00f8, 0x343, 0x35f, 0x3f),
    (0x0300_00f6, 0x344, 0x360, 0x3f), (0x0300_00e8, 0x345, 0x361, 0x3f), (0x0300_00ec, 0x346, 0x362, 0x3f),
    (0x0300_00fe, 0x347, 0x363, 0x09), (0x0300_00fa, 0x348, 0x364, 0x09), (0x0300_00f1, 0x349, 0x365, 0x3f),
    (0x0300_00f5, 0x34a, 0x366, 0x3f), (0x0300_0191, 0x34b, 0x367, 0x3f), (0x0300_00ef, 0x34c, 0x368, 0x3f),
    (0x0300_00eb, 0x34d, 0x369, 0x3f), (0x0300_00f7, 0x34e, 0x36a, 0x3f), (0x0300_00ea, 0x34f, 0x36b, 0x3f),
    (0x0300_00f4, 0x350, 0x36c, 0x3f), (0x0300_0100, 0x351, 0x36d, 0x3f), (0x0300_00f9, 0x352, 0x36e, 0x3f),
    (0x0300_0101, 0x353, 0x36f, 0x3f), (0x0300_0102, 0x354, 0x370, 0x3f), (0x0300_0103, 0x355, 0x371, 0x3f),
    (0x0300_00ff, 0x356, 0x372, 0x3f), (0x0300_0193, 0x357, 0x373, 0x3f), (0x0300_0192, 0x358, 0x374, 0x3f),
];
/// The Gadgets page's 14 rows [M `ds_gadgets` 0x2e0150, 14 × 0x18 B (symtab 336); same layout; L
/// work/ee_start_05.bin 0x2e0150]. Every row's +0x10 unlocked byte is 1 in the boot state; no
/// runtime writer was found [S]. P_DSGADGETS 0x217190:11-15 overwrites the LAST row's +0x0c object
/// slot with the texture hash 0x030000e5 (60 Hz) / 0x0300018f (50 Hz) — kept static here (0x3f, the
/// same no-suffix effect through 0x2025f8's `param_1 < 0x3f` guard) with the store cited in
/// docs/systems/dossier-pages-data.md.
pub const GADGETS_TABLE: [(u32, u32, u32, u32); 14] = [
    (0x0300_00e6, 0x323, 0x331, 0x12), (0x0300_00c4, 0x321, 0x32f, 0x15), (0x0300_00e2, 0x328, 0x336, 0x03),
    (0x0300_00df, 0x329, 0x337, 0x06), (0x0300_00e1, 0x326, 0x334, 0x0f), (0x0300_00e4, 0x327, 0x335, 0x3f),
    (0x0300_00e5, 0x32a, 0x338, 0x3f), (0x0300_00e7, 0x324, 0x332, 0x3f), (0x0300_00e0, 0x322, 0x330, 0x0c),
    (0x0300_00e3, 0x325, 0x333, 0x3f), (0x0300_0104, 0x32b, 0x339, 0x3f), (0x0300_00fc, 0x32c, 0x33a, 0x3f),
    (0x0300_0190, 0x32d, 0x33b, 0x3f), (0x0300_00fb, 0x32e, 0x33c, 0x3f),
];
/// The RewardsTable's per-row bonus captions and stamp textures [M `RewardsTable` 0x2bc920 entry
/// +0x1c..+0x28 (labels) and +0x30..+0x3c (textures) — the loads `Menu_GetLevelBonuses` 0x1ffe98
/// makes (disassembly-checked: `lw 28/32/36/40` = +0x1c..+0x28, `lw 48/52/56/60` = +0x30..+0x3c);
/// the decompile's `_44_/_48_` prints are a Ghidra framing artifact]. Values [L work/ee_start_05.bin
/// 0x2bc920] in SP_LEVEL_HASHES order. The DESCRIPTORS live in nf-game's REWARDS_TABLE (the same
/// 64-byte entries' +0x04..+0x14).
pub const REWARD_BONUS: [([(u32, u32); 4]); 12] = [
    // [(label, texture); bronze..platinum]
    [(0x2d6, 0x0300_012c), (0x2ec, 0x0300_0111), (0x0100_01f9, 0x0300_0102), (0x2f2, 0x0300_0118)], // 0x09000001
    [(0x2d2, 0x0300_0134), (0x2e9, 0x0300_0116), (0x3a5, 0x0300_00f3), (0x2f1, 0x0300_0108)],       // 0x07000005
    [(0x2d3, 0x0300_0131), (0x2de, 0x0300_00a1), (0x2df, 0x0300_00e2), (0x100_01fc, 0x0300_0196)],  // 0x09000005
    [(0x2d4, 0x0300_0133), (0x2ea, 0x0300_011a), (0x3a6, 0x0300_00df), (0x2ee, 0x0300_0113)],       // 0x09000006
    [(0x2d5, 0x0300_012f), (0x2e0, 0x0300_00a4), (0x3a7, 0x0300_00fa), (0x2ed, 0x0300_011d)],       // 0x07000001
    [(0x2db, 0x0300_012e), (0x2e1, 0x0300_00a3), (0x3a5, 0x0300_00f3), (0x2f0, 0x0300_010b)],       // 0x07000009
    [(0x2d7, 0x0300_0130), (0x3a3, 0x0300_011c), (0x3a8, 0x0300_00e0), (0x2e8, 0x0300_0110)],       // 0x0700000c
    [(0x2d8, 0x0300_012a), (0x2e3, 0x0300_009d), (0x3a5, 0x0300_00f3), (0x3a2, 0x0300_0148)],       // 0x07000011
    [(0x2d9, 0x0300_0198), (0x3a4, 0x0300_0114), (0x3a9, 0x0300_00e1), (0x2ef, 0x0300_010f)],       // 0x09000002
    [(0x2da, 0x0300_0132), (0x2e5, 0x0300_009e), (0x3aa, 0x0300_00e6), (0x3a1, 0x0300_010a)],       // 0x09000003
    [(0x2dc, 0x0300_012d), (0x2e6, 0x0300_00c4), (0x3ab, 0x0300_00c4), (0x2eb, 0x0300_0117)],       // 0x07000014
    [(0x100_01ff, 0x0300_012b), (0x2e7, 0x0300_00a0), (0x3a7, 0x0300_00fa), (0x100_01fb, 0x0300_0194)], // 0x0700001b
];
/// The Gadgets page's upgrade caption per object id [M C_SBDSGTSCROLL 0x20bcc0:82-104's switch —
/// the description becomes `sprintf("%s\n%s", desc, Txt_BindLabel(suffix))` (the format string
/// 0x30d358 is "%s\n%s" [D ACTION.ELF .data]) when the object's upgrade level ≠ 0].
pub fn gadget_suffix(object: u32) -> Option<u32> {
    Some(match object { 0x03 => 0x3b3, 0x06 => 0x3b4, 0x0c => 0x3b5, 0x0f => 0x3b6, 0x12 => 0x3b7, 0x15 => 0x3b8, _ => return None })
}
/// The Weapons page's upgrade captions [M C_SBDSWPSCROLL 0x20bab0:80-89 — only the watch (object 9)
/// gets one, level 1 → 0x3b1, level 2 → 0x3b2; level 3 adds NO suffix].
pub fn weapon_suffix(object: u32, level: u32) -> Option<u32> {
    if object != 9 { return None; }
    match level { 1 => Some(0x3b1), 2 => Some(0x3b2), _ => None }
}

/// A front-end page's aux background-movie code [M the menu-def PAGE record's third dword, stored at
/// M_PAGE+0xC4 by `MenuManager_Create` 0x21b908:169-183 and played as a LOOPING background movie on
/// page change by `Manager_SendMessage` 0x21c858:338 (`Menu_PlayMovie(aux, 0, 1, 0, 0, 0)` — loop = 1;
/// `psiStopBackgroundMovie` when the new page's aux is 0)]. 0 = no movie. Parsed from the disc's
/// menu-def (08000002 in 07000048.bin) 2026-10-13: the main menu carries 0x07330048; P_LANGUAGE
/// 0x40000034 (the boot page, not the title), every list page (codename 0x40000025, difficulty 0x40000023, missions 0x4000001c,
/// dossier 0x4000002b) and the results page 0x40000036 carry 0x07350048; P_INTRO 0x40000032, the
/// title 0x40000009 (Page::Start) and attract 0x40000035 carry 0 (P_INTRO plays 0x7370048/0x7380048 from
/// its handler [M 0x209e88]). The test
/// `menu_movies::the_page_aux_movie_map_comes_from_the_page_data` re-parses the disc's PAGE records
/// and pins this mapping to them.
pub fn aux_movie_for(page_id: u32) -> u32 {
    match page_id {
        PAGE_MAIN => 0x0733_0048,
        PAGE_LANGUAGE | PAGE_CODENAME | PAGE_DIFFICULTY | PAGE_MISSION_SELECT | PAGE_DOSSIER | PAGE_RESULTS
        | PAGE_CN_SELECT | PAGE_CN_MENU | PAGE_CN_ADVANCED | PAGE_CN_MP | PAGE_CN_AV | PAGE_CN_CONTROLS
        | PAGE_NF_BONUS | PAGE_CN_NAME => 0x0735_0048, // 0x40000038 / P_CNNAME PAGE records aux 0x07350048 [D menu-def dump 2026-10-21]
        // The Mission Stats page's PAGE record carries the same backdrop [D page 0x40000037 aux
        // 0x07350048]; PCSX2 shows it behind the list (07000004 finish, 2026-10-31).
        PAGE_STATS => 0x0735_0048,
        // The Dossier's four pages carry the list backdrop too [D page records 0x4000003a..3d aux 0x07350048];
        // PCSX2 shows the movie behind Records and Rewards (2026-11-19, audits/list2-1119) — the port drew the
        // dark plate.
        PAGE_RECORDS | PAGE_REWARDS | PAGE_GADGETS | PAGE_WEAPONS => 0x0735_0048,
        // mp-menu-flow: every MP page's PAGE record carries the same list backdrop (the menu-def
        // dump 2026-10-15: all 13 MP pages aux 0x07350048 [L]).
        PAGE_MP_JOIN | PAGE_MP_SCENARIO | PAGE_MP_MAP | PAGE_MP_SETUP | PAGE_MP_OPTIONS | PAGE_MP_RULES
        | PAGE_MP_PLAYERMODS | PAGE_MP_ENVIROMODS | PAGE_MP_BOTS | PAGE_MP_BOTCHOOSE | PAGE_MP_BOTSETUP
        | PAGE_MP_CONFIRM | PAGE_MP_DEBRIEFING => 0x0735_0048,
        // The port-only online pages (net-online-lobby) sit between Main and the MP Join page, so they
        // take the same list backdrop as their MP neighbours [S: no game record exists for them].
        PAGE_MP_MODE | PAGE_MP_HOST | PAGE_MP_NETJOIN | PAGE_MP_ONLINE_LOBBY => 0x0735_0048,
        _ => 0,
    }
}

/// Mission_Update 0x182c60 case 6's level → outro-code switch [M; snapshot bytes 0x182e60-0x182eb4
/// are lui/ori pairs, no table [L ee_snapshot]]: 0x7000004/08/0b/0d/0f/13/1b map to their own 0x73
/// codes, 0x7000016 → 0x7300017 (the one non-identity entry), everything else → the front-end map
/// (no outro). 0x730000f is not in the `UsingMovie` whitelist [M 0x107eb8], so level 0x700000f's
/// "outro" exits state 6 on frame 1 — its explicit routing entry exists for exactly that.
pub fn outro_for(level: u32) -> u32 {
    match level & 0xff00_ffff {
        0x0700_0004 => 0x0730_0004,
        0x0700_0008 => 0x0730_0008,
        0x0700_000b => 0x0730_000b,
        0x0700_000d => 0x0730_000d,
        0x0700_000f => 0x0730_000f,
        0x0700_0013 => 0x0730_0013,
        0x0700_0016 => 0x0730_0017,
        0x0700_001b => 0x0730_001b,
        _ => FRONTEND_LEVEL,
    }
}

/// mission-outros: the movie-code → subtitle-script map [M `ResetMap_Load` 0x1d6360's script
/// switch — for every whitelisted movie the loader looks the code's script up
/// (`hashtable_getitem`) and `SP_Create`s it beside `psiStartBackgroundMovie`; the pairs below
/// are that switch's arms verbatim]. The scripts are the movies' subtitle tracks [D
/// 07000500.bin's type-7 entries — each decodes to a single stream of timed `Text` commands;
/// the two this task owns: 0x0730004's 0x0600095d (length 2695) and 0x0730013's 0x06000968
/// (length 2292)]. 0 = the code has no arm (no SP is created).
pub fn outro_script_for(movie_code: u32) -> u32 {
    match movie_code {
        0x0730_0004 => 0x0600_095d,
        0x0730_0008 => 0x0600_0962,
        0x0730_000b => 0x0600_0964,
        0x0730_000d => 0x0600_0966,
        0x0730_0013 => 0x0600_0968,
        0x0730_0017 => 0x0600_097a,
        0x0730_001b => 0x0600_096c,
        0x0710_0001 => 0x0600_095a,
        0x0710_0005 => 0x0600_0961,
        0x0710_0009 => 0x0600_0963,
        0x0710_000c => 0x0600_0965,
        0x0710_0011 => 0x0600_0967,
        0x0710_0014 => 0x0600_0969,
        0x0710_0018 => 0x0600_096b,
        _ => 0,
    }
}

/// One timed `Text` of a subtitle track [D 07000500.bin: the script streams decode to
/// `Wait`/`Marker`/`Text{label,time}` sequences; the `Marker` right after each `Text` stamps
/// the absolute tick it shows at, `time` is its display life].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SubtitleEntry {
    pub tick: u32,
    pub label: u32,
    pub show: u32,
}

/// The whole track: the entries in play order + the script's own length (the header's `length`
/// [D 07000500.bin: 0x0600095d → 2695, 0x06000968 → 2292]) — the state-6 hold runs this long
/// when the movie data is absent [S — the port's stand-in for the retail PSS's duration, which
/// the game holds to via `BGFMVPlaying` [M 0x1082e8]; on a stubbed image the game pops at once,
/// the port keeps the outro up with its text].
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SubtitleTrack {
    pub entries: Vec<SubtitleEntry>,
    pub length: u32,
}

/// mission-outros: the subtitle track for a movie code, read off the disc [D
/// FILES.BIN → 07000500.bin (the shared movie PTP the loader fetches first — `LoaderLoad(0,
/// 0x07000500)` [M 0x1d6360 phase 0]), the type-7 script `outro_script_for(code)` names,
/// `Nis::parse`]. None when the code has no script arm or the archive/entry is missing.
pub fn subtitle_track(iso_path: &str, movie_code: u32) -> Option<SubtitleTrack> {
    let hash = outro_script_for(movie_code);
    if hash == 0 { return None; }
    let img = nf_formats::iso9660::IsoImage::open(iso_path).ok()?;
    let (entries, bin) = nf_formats::disc::files_bin_entries(&img).ok()?;
    let fe = entries.iter().find(|e| e.name.eq_ignore_ascii_case("07000500.bin"))?;
    let data = img.read_bytes(bin.lba as u64 * 2048 + fe.offset as u64, fe.size as u64).ok()?;
    let lb = nf_formats::levelbin::LevelBin::parse(&data).ok()?;
    let e = lb.entries.iter().find(|e| e.name == format!("{hash:08x}"))?;
    let blob = lb.data(&data, e);
    let nis = nf_formats::nis::Nis::parse(hash, blob).ok()?;
    // The track: each `Text` stamps at the `Marker` that follows it; the header's `length` is
    // the hold [D the parsed headers].
    let mut out = SubtitleTrack { entries: Vec::new(), length: nis.length as u32 };
    let mut pending: Option<(u32, u32)> = None; // (label, show)
    for (si, st) in nis.streams.iter().enumerate() {
        if si > 0 { break; } // the tracks are single-stream [D the parsed scripts]
        for c in st.decode() {
            match c {
                nf_formats::nis::Cmd::Text { label, time } => pending = Some((label, time as u32)),
                nf_formats::nis::Cmd::Marker(m) => {
                    if let Some((label, show)) = pending.take() {
                        out.entries.push(SubtitleEntry { tick: m as u32, label, show });
                    }
                }
                _ => {}
            }
        }
    }
    Some(out)
}

/// The difficulty choices [M Txt 0x14d/0x14e/0x14f = "Operative"/"Agent"/"00 Agent" (USATxt.dat), the
/// order of menu-def page 0x40000023's wheel rows; the `difficulty` global is 0x2df4c0 [M symtab]].
pub const DIFFICULTIES: [u32; 3] = [0x14d, 0x14e, 0x14f];
/// Each difficulty's description line [M Txt 0x10000006/7/8].
pub const DIFFICULTY_DESCS: [u32; 3] = [0x100_0006, 0x100_0007, 0x100_0008];
/// The main menu's item labels and one-line descriptions [M menu-def page 0x40000002 rows + Txt].
pub const MAIN_ITEMS: [u32; 3] = [0x28, 0x149, 0x14b];
pub const MAIN_DESCS: [u32; 3] = [0x100_0000, 0x100_0001, 0x100_0002];

/// The intro movies the P_INTRO page plays between the title and the front end, in order
/// [M `P_INTRO_Handler` 0x209e88:38-62: `psiStartBackgroundMovie(0x7370048, 0, vol)` then
/// `psiStartBackgroundMovie(0x7380048, 0, vol)` (loop = 0), each waited on with
/// `psiMovieFinished` 0x001082e8; the page change to the next page only after the second ends].
pub const INTRO_MOVIES: [u32; 2] = [0x0737_0048, 0x0738_0048];

/// The headless intro budget: the two movies at 30 fps, one frame per two 60 Hz ticks [M the game
/// decodes one MPEG frame per game tick and skips to even vblanks — 30 fps NTSC, main 0x00109080].
/// Measured on the retail image 2026-10-13: 0x07370048 = 96 pictures (3.2 s, the EON logo),
/// 0x07380048 = 329 pictures (11 s) — 425 × 2 = 850 ticks. The test
/// `menu_movies::the_intro_movie_counts_pin_the_tick_budget` re-measures the disc's files against it.
pub const INTRO_TICKS: u32 = 850;
/// The same budget per movie: 96 × 2 and 329 × 2 ticks [D the picture counts above].
pub const INTRO_MOVIE_TICKS: [u32; 2] = [96 * 2, 329 * 2];
/// The delay C_GONIGHTFIRE / C_GOCODENAMES put on their page change: `__Menu_SendDelayedMessage(0x13,
/// …, 0x44, page, 0)` [M 0x2169b8:36-37, 0x216b38:36-37]. Input is blocked meanwhile (0x68/1, :30).
pub const DELAYED_PAGE_TICKS: u32 = 0x13;
/// The from-Main open's own block on P_NFSELECT / P_CNSELECT: 0x68/1 then a delayed 0x68/0 at 0xf
/// [M 0x20aec0:75-76, 0x212ad0:73-74].
pub const MAIN_OPEN_BLOCK: u32 = 0xf;
/// G-048(1): `Menu_ChangePageCloseIris(page, mgr, ctl)` 0x202190's page-change delay —
/// `__Menu_SendDelayedMessage(10, mgr+page*0x1d8, 0x44, page, DAT_002e1adc)` [M disasm 0x2021e0-0x2021f8:
/// a0 = 0xa, a2 = 0x44, a3 = s1 (the target page), t0 = `lw 0x1adc(0x2e0000)` loaded at call time].
/// The iris close (`Menu_StartIris(1, …)`, :6) starts at once and a delayed 0x68/1 lands one tick
/// later [M :7], so input is blocked from the tick after the call until the 0x44 arrives; the 0x44's
/// own processing lifts it [M 0x21c858:315 `Manager_SendMessage(mgr, 0x68, 0, 0)` on the bit-1-clear
/// arm]. `DAT_002e1adc` (the card-flow MENU_LS's next-page lparam) reads 0 in .data [L ACTION.ELF
/// file offset 0x1dbadc] and P_PARISENUM's 0x4c zeroes it [M 0x20a648:21] — lparam 0 on every walk
/// the port models, so the arrival is the push-open (0x21c858:263: bit 0 clear → the opener is
/// stacked for △).
pub const CLOSE_IRIS_PAGE_TICKS: u32 = 10;

/// boot-flow: the game's boot order [M]: `bootup` 0x1c7e78 opens P_LANGUAGE 0x40000034 →
/// P_PS2MEMCARDINIT (0x218538:18 → 0x40000032) → **P_INTRO 0x40000032** plays [`INTRO_MOVIES`] (the EA
/// Games logo, then MGM Interactive) and opens the title 0x40000009 (P_START) [M P_INTRO_Handler
/// 0x209e88:54 `0x44, 0x40000009`]. START on the title → P_PARISENUM 0x4000004a (the "Checking memory
/// card" box, `Menu_UpdateMessageBox(…, 4, 0)` [M 0x20a648]) → **P_ESTHERO 0x40000043** plays
/// [`ESTHERO_MOVIE`] (the rings/Earth intro) with a 3 s unskippable grace and then opens the main menu
/// 0x40000002 [M P_ESTHERO_Handler 0x20a060: `DAT_002e1c4c = 0xb4`, `psiStartBackgroundMovie(0x73b0048)`,
/// the finish arm's `0x44, 0x40000002`]. Matches PCSX2 from a fresh boot (2026-10-16, no save state).
/// The port used to play the boot logos AFTER Start and never the 0x73B intro.
pub const ESTHERO_MOVIE: u32 = 0x073b_0048;
/// 0x073B0048 is 1756 pictures [D measured 2026-10-16 with `--movie 073B0048 --frame N`] → the headless
/// budget at 30 fps (two 60 Hz ticks per picture).
pub const ESTHERO_TICKS: u32 = 1756 * 2;
/// P_ESTHERO's unskippable grace: `DAT_002e1c4c = 0xb4` = 180 ticks = 3 s, honoured by `Menu_StopMovie`
/// 0x215a50 [M P_ESTHERO_Handler 0x20a060:18].
pub const ESTHERO_GRACE: u32 = 0xb4;

/// Which front-end page is up. The ids are the game's own (the constants above); the enum is the
/// dispatcher the port drives.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page { Start, Main, Codename, Difficulty, MissionSelect, Dossier, Records, Rewards, Gadgets, Weapons, Options, Pause, Results, Stats, CnSelect, CnMenu, CnControls, CnName, CnAdvanced, CnMp, CnAv, ScreenAdjust,
    // mp-menu-flow: the multiplayer front end (page ids in the PAGE_MP_* constants below).
    MpJoin, MpScenario, MpMap, MpSetup, MpOptions, MpRules, MpPlayerMods, MpEnviroMods, MpBots, MpBotChoose, MpBotSetup, MpConfirm, MpDebriefing,
    // net-online-lobby: the port-only online pages (ids in the PAGE_MP_* constants below).
    MpMode, MpHost, MpNetJoin, MpLobby,
    // mp-lobby-one-screen: the ONE-screen online lobby (both roles).
    MpOnlineLobby, Credits,
    // fe-audit: the intro run's pages (ids in PAGE_INTRO / PAGE_PARISENUM / PAGE_ESTHERO).
    Intro, ParisEnum, EstHero,
    // unlock-popups: the post-results pages (ids in PAGE_NF_BONUS / PAGE_WIN_GAME / PAGE_CHEAT_MEDAL).
    NfBonus, WinGame, CheatMedal }

impl Page {
    pub fn id(self) -> u32 {
        match self {
            Page::Start => PAGE_START, Page::Main => PAGE_MAIN, Page::Codename => PAGE_CODENAME,
            Page::Difficulty => PAGE_DIFFICULTY, Page::MissionSelect => PAGE_MISSION_SELECT,
            Page::Dossier => PAGE_DOSSIER, Page::Records => PAGE_RECORDS,
            Page::Rewards => PAGE_REWARDS, Page::Gadgets => PAGE_GADGETS, Page::Weapons => PAGE_WEAPONS,
            Page::Options => PAGE_OPTIONS, Page::Pause => PAGE_PAUSE, Page::Results => PAGE_RESULTS,
            Page::Stats => PAGE_STATS,
            Page::CnSelect => PAGE_CN_SELECT, Page::CnMenu => PAGE_CN_MENU, Page::CnControls => PAGE_CN_CONTROLS, Page::CnName => PAGE_CN_NAME, Page::CnAdvanced => PAGE_CN_ADVANCED,
            Page::CnMp => PAGE_CN_MP, Page::CnAv => PAGE_CN_AV, Page::ScreenAdjust => PAGE_SCREEN_ADJUST,
            Page::MpJoin => PAGE_MP_JOIN, Page::MpScenario => PAGE_MP_SCENARIO, Page::MpMap => PAGE_MP_MAP,
            Page::MpSetup => PAGE_MP_SETUP, Page::MpOptions => PAGE_MP_OPTIONS, Page::MpRules => PAGE_MP_RULES,
            Page::MpPlayerMods => PAGE_MP_PLAYERMODS, Page::MpEnviroMods => PAGE_MP_ENVIROMODS,
            Page::MpBots => PAGE_MP_BOTS, Page::MpBotChoose => PAGE_MP_BOTCHOOSE, Page::MpBotSetup => PAGE_MP_BOTSETUP,
            Page::MpConfirm => PAGE_MP_CONFIRM, Page::MpDebriefing => PAGE_MP_DEBRIEFING,
            Page::MpMode => PAGE_MP_MODE, Page::MpHost => PAGE_MP_HOST,
            Page::MpNetJoin => PAGE_MP_NETJOIN, Page::MpLobby => PAGE_MP_LOBBY,
            Page::MpOnlineLobby => PAGE_MP_ONLINE_LOBBY,
            Page::Credits => crate::credits::PAGE_CREDITS,
            Page::Intro => PAGE_INTRO, Page::ParisEnum => PAGE_PARISENUM, Page::EstHero => PAGE_ESTHERO,
            Page::NfBonus => PAGE_NF_BONUS, Page::WinGame => PAGE_WIN_GAME, Page::CheatMedal => PAGE_CHEAT_MEDAL,
        }
    }
    fn from_id(id: u32) -> Option<Page> {
        Some(match id {
            PAGE_START => Page::Start, PAGE_MAIN => Page::Main, PAGE_CODENAME => Page::Codename,
            PAGE_DIFFICULTY => Page::Difficulty, PAGE_MISSION_SELECT => Page::MissionSelect,
            PAGE_DOSSIER => Page::Dossier, PAGE_RECORDS => Page::Records,
            PAGE_REWARDS => Page::Rewards, PAGE_GADGETS => Page::Gadgets, PAGE_WEAPONS => Page::Weapons,
            PAGE_OPTIONS => Page::Options, PAGE_PAUSE => Page::Pause, PAGE_RESULTS => Page::Results,
            PAGE_STATS => Page::Stats,
            PAGE_CN_SELECT => Page::CnSelect, PAGE_CN_MENU => Page::CnMenu, PAGE_CN_CONTROLS => Page::CnControls, PAGE_CN_NAME => Page::CnName, PAGE_CN_ADVANCED => Page::CnAdvanced,
            PAGE_CN_MP => Page::CnMp, PAGE_CN_AV => Page::CnAv, PAGE_SCREEN_ADJUST => Page::ScreenAdjust,
            PAGE_MP_JOIN => Page::MpJoin, PAGE_MP_SCENARIO => Page::MpScenario, PAGE_MP_MAP => Page::MpMap,
            PAGE_MP_SETUP => Page::MpSetup, PAGE_MP_OPTIONS => Page::MpOptions, PAGE_MP_RULES => Page::MpRules,
            PAGE_MP_PLAYERMODS => Page::MpPlayerMods, PAGE_MP_ENVIROMODS => Page::MpEnviroMods,
            PAGE_MP_BOTS => Page::MpBots, PAGE_MP_BOTCHOOSE => Page::MpBotChoose, PAGE_MP_BOTSETUP => Page::MpBotSetup,
            PAGE_MP_CONFIRM => Page::MpConfirm, PAGE_MP_DEBRIEFING => Page::MpDebriefing,
            PAGE_MP_MODE => Page::MpMode, PAGE_MP_HOST => Page::MpHost,
            PAGE_MP_NETJOIN => Page::MpNetJoin, PAGE_MP_LOBBY => Page::MpLobby,
            PAGE_MP_ONLINE_LOBBY => Page::MpOnlineLobby,
            crate::credits::PAGE_CREDITS => Page::Credits,
            PAGE_INTRO => Page::Intro, PAGE_PARISENUM => Page::ParisEnum, PAGE_ESTHERO => Page::EstHero,
            PAGE_NF_BONUS => Page::NfBonus, PAGE_WIN_GAME => Page::WinGame, PAGE_CHEAT_MEDAL => Page::CheatMedal,
            _ => return None,
        })
    }
}

/// The menu's per-frame input, mapped from mouse + keyboard by the caller (lib.rs). The game's own
/// engine routes cursor moves and confirms through `Menu_InputAction` / action 0x22 [M 0x1f1f40,
/// 0x21c3d8] and skips movies through action 0x19 [M 0x1c98c8 case 6]. `Extra` is the pad's
/// ~Y/Triangle (the debriefing hint's "~A Continue  ~Y Replay" — C_MPDBG's msg 0x5d arm [M
/// 0x217860:12-16]); the PC stand-in key is Q [S docs/systems/input.md].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action { Up, Down, Confirm, Back, Side, Left, Right, Extra }

// ── menu-sfx: the front end's sounds ──────────────────────────────────────────────────────────
// The engine plays every menu sound through `Menu_PlaySound(MENU_SOUND)` 0x1f3278, which maps the
// enum to bank ids and gates four of them on `enabled_sound_flags` 0x30d184 [M 0x1f3278; L the
// boot value 0x0b — sounds 0/1/8 enabled, 2 disabled]:
//   0 → 0x1da (&1)   the ✕ select blip   [M Button_Update 0x1ef948:106, Label_Update 0x218cb8:236,
//                                             Checkbox_Update 0x1efef8:65, Combo_Update 0x1f0498:124,
//                                             Memo_Update 0x21e490:300, Scroll_Update 0x221b20:472]
//   1 → 0x1da (&2)   the □ side action    [M the 0x20-edge arms of the same widgets (msg 0x5d)]
//   2 → 0x1da (&4)   the ○ side action    [M the 0x21-edge arms (msg 0x5e)]
//   3 → 0x1d8        list/spinner up ◀ first step    [M Scroll_Update 0x221b20:204]
//   4 → 0x1d9        list/spinner down ▶ first step  [M Scroll_Update :188]
//   5 → 0x1d8        up, auto-repeat     [M Scroll_Update :228 — every 5th held frame, 2nd past 0x1fa]
//   6 → 0x1d9        down, auto-repeat   [M Scroll_Update :177]
//   7 → 0x1da        the cursor landed on a different control of the SAME page
//                                        [M Page_Update 0x21edc8:38-53]
//   8 → 0x1d9 (&8)   △ back with no 0x5b script on the focus: the buzz + the page-stack pop
//                                        [M MenuManager_Update 0x21c3d8:78-105 → msg 0x5f]
//   9 → silence      Scroll_Update's △ arm calls Menu_PlaySound(9), which falls into the switch
//                    default and starts nothing [M 0x1f3278 default → lVar2 = 0; 0x221b20:457]
// The twelve top-level page handlers play the open pair `SFXStart(0x1d7)` + `SFXStart(0x470)` on
// msg 0x4c, gated by the `menu_movie` static (set 1 after playing, reset by the intro/attract
// movie-end paths) [M P_START 0x20a408:12-22, P_MAIN 0x20a7b0:36-47, P_NFRESULTS 0x208e78:63-65,
// P_INTRO 0x209e88:23-58, and P_ESTHERO/P_ATTRACT/P_FMVPLAYER/P_NFMAP/P_MPDEBRIEFING/P_TRAILER/
// P_WINGAME/P_CREDITS]. The front end (07000048) loads bank hash 0xC or 0x38, flipping
// DAT_002e1b11 on every (re)load [M Sound_Ready 0x1dceb8:91-96]: SB_0.SFX (hash 12) carries
// {0x1d7, 0x1d8, 0x1d9, 0x1da, 0x1db} and SB_1.SFX (hash 56) carries {0x1d8, 0x1d9, 0x1da, 0x1db,
// 0x470} [D the disc's PS2/ENGLISH/SB_0/SB_{0,1}.SFX effect tables] — so exactly one half of the
// open pair sounds per visit, alternating. Mission banks duplicate 0x1d8/0x1d9/0x1da (not
// 0x1d7/0x470) [D SB_4.SFX/SB_5.SFX], which is why the pause page's blips play over a paused
// mission while the open pair cannot. A start whose id no loaded bank holds is a silent no-op
// [M the IOP lookup returns 1, docs/systems/sound.md §2].
/// The spinner/list ◀▲ step (MENU_SOUND 3/5) [D in the front-end and mission banks].
pub const SFX_MENU_VAL_DEC: u32 = 0x1d8;
/// The spinner/list ▶▼ step (MENU_SOUND 4/6) and the △ back buzz (MENU_SOUND 8) [D].
pub const SFX_MENU_VAL_INC: u32 = 0x1d9;
/// The select blip (MENU_SOUND 0/1/2) and the same-page cursor tick (MENU_SOUND 7) [D].
pub const SFX_MENU_TICK: u32 = 0x1da;
/// The page-open pair's bank-0xC half — only SB_0.SFX holds it [D].
pub const SFX_MENU_OPEN_MOVE: u32 = 0x1d7;
/// The page-open pair's bank-0x38 half — only SB_1.SFX holds it [D].
pub const SFX_MENU_OPEN_SELECT: u32 = 0x470;
/// The `menu_movie`-gated open pair's marker in [`MenuSfx::sound`] (not a MENU_SOUND enum value —
/// the pair goes through the handlers' own `SFXStart` calls, not `Menu_PlaySound`).
pub const MENU_SOUND_PAGE_OPEN: u8 = 0xff;
pub const MENU_SOUND_SELECT: u8 = 0;
pub const MENU_SOUND_SIDE_SQUARE: u8 = 1;
pub const MENU_SOUND_SIDE_CIRCLE: u8 = 2;
pub const MENU_SOUND_VAL_DEC: u8 = 3;
pub const MENU_SOUND_VAL_INC: u8 = 4;
pub const MENU_SOUND_FOCUS: u8 = 7;
pub const MENU_SOUND_BACK: u8 = 8;

/// G-048(2): `Menu_EnableSounds` 0x1f31f0 — the per-page `enabled_sound_flags` 0x30d184 value the
/// game sets when a page opens. `Manager_SendMessage` case 0x44 calls it with the new page's id
/// when that page is found in the manager's list [M 0x21c858:267-268], so every page open re-keys
/// the gates: MENU_SOUND 0 (✕ select) obeys bit 0, 1 (□ side) bit 1, 2 (○ side) bit 2 and 8 (△
/// back) bit 3 of the result [M 0x1f3278's case gates]. The switch [M 0x1f31f0]:
/// 0x40000002/0x40000009/0x40000015 → 1 (select only — the title and Main are silent for
/// □/○/△); 0x40000005/0x4000001c/0x40000025/0x4000004b → 0xb (select + both sides); 0x40000022 →
/// 0xd (select + ○ + △); 0x40000033 → 3; 0x40000036/0x40000038 → 7 (select + □ + △, no ○);
/// 0x40000037 and 0x4000003a-0x4000003e → 8 (the △ buzz only); every other page → 9 (select +
/// △ — the boot default, which is also what the port-only pages get [S: the game has no id for
/// them, so its own open would take the same default arm]).
pub fn menu_enable_sounds(page: u32) -> u8 {
    match page {
        0x4000_0002 | 0x4000_0009 | 0x4000_0015 => 1,
        0x4000_0005 | 0x4000_001c | 0x4000_0025 | 0x4000_004b => 0xb,
        0x4000_0022 => 0xd,
        0x4000_0033 => 3,
        0x4000_0036 | 0x4000_0038 => 7,
        0x4000_0037 | 0x4000_003a..=0x4000_003e => 8,
        _ => 9,
    }
}

// ── G-048(4): the boot card check ─────────────────────────────────────────────────────────────
// The card-status block this walk runs on is zeroed at boot by `InitaliseMemoryCard` 0x110f48
// (76 B, main 0x109080): `sceMcInit()`, zero MC_Info 0x316940..0x31694b, CardState 0x316950 and
// its retry byte 0x316951, StateStack 0x30d6dc = 0, then one `PS2PollMemoryCard` 0x110fa0 kick
// [M decomp]. The port's equivalent is this card-flow machine plus the profiles dir — there is
// no sceMcInit to call.
// P_PARISENUM ("Checking memory card…") opens the box and waits on the card flow: its 0x4c sets
// the message-box mode 4 (`DAT_002e1b09 = 4`) and runs `Menu_UpdateMessageBox(page, 0, 0)`
// [M 0x20a648:12-24], whose case 4 calls `Menu_EnumSaves(page, 1)` + `PS2_DoCardFlow`
// [M 0x1f7de8:53-58]; each 0x50 with `DAT_002e1b0a == 0` re-runs it [M 0x20a648:36-38]. The enum
// drives `HandlePS2CardState` 0x110b98 — the stack machine `PS2PollMemoryCard` pumps every menu
// tick on the front-end map [M 0x21c3d8:45-47] — and completes when `PS2_DoCardFlow`'s
// state>3 arm sets `*(MENU_LS+0x3a) = DAT_002e1b0a = 1` [M 0x217bd8:68]; P_PARISENUM's next 0x50
// sees it, clears it and sends the 0x44 to P_ESTHERO 0x40000043 lparam 1 [M 0x20a648:39-47].

/// `HandlePS2CardState`'s state ids for the boot check's walk [M 0x110b98's switch + the pushes].
pub const CARD_ST_SYNC: u8 = 1;
pub const CARD_ST_GET_CARD_STATUS: u8 = 10;
pub const CARD_ST_GET_SAVE_GAMES: u8 = 0xe;

/// The no-card walk of the boot card check, as far as P_PARISENUM needs it. One `tick` per menu
/// tick stands in for `HandlePS2CardState` 0x110b98's bounded loop (the game processes states
/// repeatedly within a 10-count RCNT1 budget per tick [M :15-21]; one pass per tick is what the
/// walk needs — every sceMc op it waits on is still a full tick). The sceMc ops (`sceMcGetInfo`
/// 0x10e798:12, `sceMcGetDir` 0x110188:40-43) complete on the tick after they start:
/// `MC_TICKS` = 1 — the IOP mcman server's completion latency is NOT pinned by any decompile or
/// disc byte [S unverified — a fresh-boot live measurement is owed; see the report's live checks].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParisCardCheck {
    /// The stack machine: `CardState[StateStack]` pairs with its sub-state byte
    /// (`&DAT_00316951[StateStack*2]`) [M 0x110b98:11, 0x110fe0:8-15].
    pub stack: [u8; 4],
    pub sub: [u8; 4],
    /// `StateStack` [M 0x110b98:11] — 0xff = the machine is idle (the boot state: CardState's
    /// stack is empty, state 0 returns at once [M :11-14]).
    pub sp: u8,
    /// `GettingSaveGames` [M 0x110fe0:11 = -1; 0x110188:49 = 0 on completion] — psiGetNextSave
    /// returns -1 while it holds -1 [M 0x111038:8-10], which keeps `Menu_EnumSaves` in enum_state 1.
    pub getting_saves: i32,
    /// `NumberSaveGamesGot` = the sceMcGetDir sync result [M 0x110188:48] — 0 with no card.
    pub saves_got: i32,
    /// `Menu_EnumSaves`'s `enum_state` [M 0x1f7b78:14-68]: 0 fresh, 1 enumerating, 7 done.
    pub enum_state: u8,
    /// `PS2_one_codename` [M 0x110fe0:12] — Menu_EnumSaves(page, 1) passes 1 on this path
    /// [M 0x1f7de8:53-56 case 4's uVar3 = 1], which skips the CHECK_FOR_CARD2 sub-arm.
    pub one_codename: bool,
    /// `DAT_002462d4` — the card-flow message state PS2_DoCardFlow renders [M 0x217bd8:76-153];
    /// 0 = no message, 0xb = the "Checking memory card (PS2) in slot 1" text (Txt 0x277)
    /// [M 0x110188:37 sets it for the GetDir step; 0x217bd8:119-121 case 0xb binds 0x277].
    pub flow_msg: u8,
    /// The completion flag `DAT_002e1b0a` [M 0x217bd8:68 `*(param_3 + 0x3a) = 1`] —
    /// P_PARISENUM's 0x50 waits on exactly this [M 0x20a648:36].
    pub done: bool,
    /// The sceMc op completion latency in ticks [S unverified — see the type doc].
    pub mc_ticks: u32,
    /// The running sceMc op's remaining ticks.
    mc_wait: u32,
}

impl Default for ParisCardCheck {
    fn default() -> Self {
        ParisCardCheck { stack: [0; 4], sub: [0; 4], sp: 0xff, getting_saves: 0, saves_got: 0,
            enum_state: 0, one_codename: false, flow_msg: 0, done: false, mc_ticks: 1, mc_wait: 0 }
    }
}

impl ParisCardCheck {
    /// `psiStartSaveEnum(param)` [M 0x110fe0]: push GET_SAVE_GAMES, `DAT_002462d4 = 0`,
    /// `GettingSaveGames = -1`, `PS2_one_codename = param`, the sub-byte 0, `SaveGamesReturned = 0`.
    pub fn start(&mut self, one_codename: bool) {
        self.sp = 0;
        self.stack[0] = CARD_ST_GET_SAVE_GAMES;
        self.sub[0] = 0;
        self.flow_msg = 0;
        self.getting_saves = -1;
        self.one_codename = one_codename;
        self.done = false;
        self.mc_wait = 0;
    }

    /// One `HandlePS2CardState` invocation [M 0x110b98]: the do-while runs state functions until
    /// the RCNT1 budget ends; the port's budget equivalent is "until an sceMc op pends" — each
    /// pass advances a sub-counter or pops, and the only thing that stops a pass early is a busy
    /// `sceMcSync`. Returns whether the machine did anything.
    pub fn tick(&mut self) -> bool {
        let mut did = false;
        loop {
            if self.sp == 0xff || self.sp as usize >= self.stack.len() { break; }
            // An sceMc op in flight: `sceMcSync(1, …)` returns 0 (busy) until it completes [M the
            // 0x110188:17-19 / 0x110b98:26-28 wait shape] — the pass (and the tick) waits it out.
            if self.mc_wait > 0 { self.mc_wait -= 1; break; }
            let s = self.sp as usize;
            match self.stack[s] {
                // GET_SAVE_GAMES [M 0x110188]: the sub-counter advances on every completed sync
                // (:22-24 — the increment is BEFORE the switch, so a no-op arm still moves on);
                // sub 1 pushes GET_CARD_STATUS (:27-29), sub 2 pushes CHECK_FOR_CARD2 unless
                // one-codename mode skips it (:31-34), sub 3 sets the 0xb message and starts the
                // GetDir (:37-43), sub 4 pops with the sync result (:46-49).
                CARD_ST_GET_SAVE_GAMES => {
                    self.flow_msg = 0; // [M :21]
                    self.sub[s] = self.sub[s].wrapping_add(1);
                    match self.sub[s] {
                        1 => self.push(CARD_ST_GET_CARD_STATUS),
                        2 => { if !self.one_codename { self.push(0x15); } }
                        3 => { self.flow_msg = 0xb; self.begin_mc(); }
                        4 => { self.saves_got = 0; self.getting_saves = 0; self.pop(); }
                        _ => self.pop(),
                    }
                }
                // GET_CARD_STATUS [M 0x10e798]: sub 0 → 1 + sceMcGetInfo + push the sync waiter
                // (:10-16); the next completed visit pops (:18-20).
                CARD_ST_GET_CARD_STATUS => {
                    self.sub[s] += 1;
                    if self.sub[s] == 1 { self.begin_mc(); self.push(CARD_ST_SYNC); }
                    else { self.pop(); }
                }
                // The sync waiter [M 0x110b98:25-30 case 1]: the op done → pop.
                CARD_ST_SYNC => { self.pop(); }
                _ => { self.pop(); }
            }
            did = true;
        }
        did
    }

    /// `psiGetNextSave` [M 0x111038]: -1 while the enum runs, 0 when the dir read landed with no
    /// (more) saves — `NumberSaveGamesGot <= SaveGamesReturned` on this path.
    pub fn next_save(&self) -> i32 {
        if self.getting_saves == -1 { return -1; }
        0 // [M :12-14 — saves_got (0, no card) <= SaveGamesReturned (0)]
    }

    /// `Menu_EnumSaves(page, 1)`'s state step [M 0x1f7b78]: state 0 arms the machine via
    /// psiStartSaveEnum and moves to 1; state 1 polls psiGetNextSave until it returns 0, then
    /// completes to 7 (the one-codename arm's early return [:44-48] is the same completion for
    /// the no-card walk — nothing to enumerate).
    pub fn enum_step(&mut self) -> u8 {
        match self.enum_state {
            0 | 4 => { self.start(true); self.enum_state = 1; }   // [M :58-68]
            1 => {
                if self.next_save() == -1 { return self.enum_state; }
                self.enum_state = 7;                               // [M :27, :44-47]
            }
            _ => {}
        }
        self.enum_state
    }

    /// Whether the whole flow is done: enum_state 7 is what `PS2_DoCardFlow`'s >3 arm receives
    /// [M 0x1f7b78 returns 7; 0x217bd8:26 `3 < param_2`], which sets DAT_002e1b0a [M :68].
    pub fn flow_done(&self) -> bool { self.enum_state == 7 }

    fn push(&mut self, st: u8) {
        if (self.sp as usize) + 1 < self.stack.len() {
            self.sp += 1;
            self.stack[self.sp as usize] = st;
            self.sub[self.sp as usize] = 0;
        }
    }
    fn pop(&mut self) {
        self.stack[self.sp as usize] = 0;
        self.sub[self.sp as usize] = 0;
        self.sp = if self.sp == 0 { 0xff } else { self.sp - 1 };
        if self.sp == 0xff { self.mc_wait = 0; }
    }
    fn begin_mc(&mut self) { self.mc_wait = self.mc_ticks.max(1); }
}

/// One menu sound the game's front end starts. `sound` is the MENU_SOUND value the game passed to
/// `Menu_PlaySound` [M 0x1f3278] (or [`MENU_SOUND_PAGE_OPEN`] for the handlers' `SFXStart` pair);
/// `id` is the bank SFX id the sound engine receives. The host plays the drained events through
/// nf-audio; tests assert the numbers only and never open a device.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MenuSfx {
    /// The MENU_SOUND enum value [M 0x1f3278].
    pub sound: u8,
    /// The bank SFX id [M the mapping above; D the SB_*.SFX tables].
    pub id: u32,
}

/// objective-hints: one OBJECTIVES-tab row — the game's OBJ_STATE as the pause populate
/// (C_GCPAUSE_Handler 0x204408:251-271) uses it: the row text (record+0x00), the ✕ hint box's
/// label (record+0x08; 0xffffffff = none, the view substitutes 0x31d [M 0x205bd0-0x205bdc]) and
/// the ~J (done, state 4) / ~I (pending) marker [M the strings .rodata 0x30d2e0/0x30d2e8].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PauseObjective {
    /// The row's text label (bank 4).
    pub text: u32,
    /// The hint box's label (record+0x08), 0xffffffff = none.
    pub hint: u32,
    /// state 4 → the ~J done marker [M the populate's `if (state == 4)`].
    pub done: bool,
}

/// One cell of the Secret Unlocks letter grid. The character cells carry their char; the three
/// control cells use the ids the game's keyboard sends [M C_KEYBOARD_Handler 0x213a98: id 1000
/// (0x3e8) deletes the last char, id 1001 (0x3e9) appends the space, id 0x3ea submits].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SecretKey { Char(char), Space, Delete, Submit }

/// The grid cells' rects (640-space), in `SECRET_GRID` order [D menu-def page 0x40000020, control
/// 0x10000074's 39 records: labels 1..0x24 = 0-9, A-Z on rows y 161/201/241 (x 120 + 40·col) and
/// the last six at y 281 from x 200; the three glyph cells d1 1000 ← (204,323,25×16), 1001 space
/// (290,323,60×16), 1002 ✓ (404,319,25×24)].
pub const CNNAME_CELLS: [(i16, i16, i16, i16); 39] = {
    let mut r = [(0i16, 0i16, 32i16, 32i16); 39];
    let mut i = 0;
    while i < 36 {
        r[i] = if i < 30 { (120 + 40 * (i as i16 % 10), 161 + 40 * (i as i16 / 10), 32, 32) } else { (200 + 40 * (i as i16 - 30), 281, 32, 32) };
        i += 1;
    }
    r[36] = (204, 323, 25, 16);
    r[37] = (290, 323, 60, 16);
    r[38] = (404, 319, 25, 24);
    r
};

/// The ← / space / ✓ glyph UV rects in TEX 0x03000075 [D the cells' msg-0x2d words: (u<<16|v,
/// (w-1)<<16|(h-1)) = (0x670033, 0x12000f) / (0x880033, 0x1f000f) / (0xb10039, 0x10000c)].
const CNNAME_GLYPH_UV: [Option<[f32; 4]>; 3] = [
    Some([103.0, 51.0, 19.0, 16.0]),
    Some([136.0, 51.0, 32.0, 16.0]),
    Some([177.0, 57.0, 17.0, 13.0]),
];

/// `Menu_FindControl` 0x1f16d8 over the name grid's cell rects — the game moves the focus between
/// the grid's cell controls by the direction scoring, not by a fixed column count. Returns the new
/// cell, or `cur` when no candidate lies that way.
pub fn cnname_move(cur: usize, dir: crate::menu_engine::FindDir) -> usize {
    use crate::menu_engine::{menu_find_control, MenuControl};
    let ctrls: Vec<MenuControl> = CNNAME_CELLS.iter().enumerate().map(|(i, &(x, y, w, h))| MenuControl {
        next: if i + 1 < CNNAME_CELLS.len() { Some(i + 1) } else { None },
        x, y, w, h, ctype: 1, ..Default::default()
    }).collect();
    menu_find_control(&ctrls, Some(0), cur.min(ctrls.len() - 1), dir).unwrap_or(cur)
}

/// `Menu_FindControl` 0x1f16d8 over the keypad page's ten digit buttons, the only controls on that
/// page with +0x7a clear (see `Keypad::focus`). `dir` is the game's direction byte. The rects go
/// through `FixupResolution` first, as `MenuManager_Create` puts them [M 0x21b908]. Returns `cur`
/// when no control lies that way, in either sense: the 0 key has nothing left or right of it.
pub fn keypad_step(cur: usize, dir: u8) -> usize {
    use crate::menu_engine::{menu_find_control, FindDir, MenuControl};
    let d = match dir { 1 => FindDir::Up, 2 => FindDir::Down, 4 => FindDir::Left, 8 => FindDir::Right, _ => return cur };
    let rects = nf_game::lock::KEYPAD_DIGIT_RECTS;
    let ctrls: Vec<MenuControl> = rects.iter().enumerate().map(|(i, &(x, y, w, h))| {
        let [x, y, w, h] = crate::fe_pages::fixup_resolution(x as i32, y as i32, w as i32, h as i32, false);
        MenuControl {
            next: if i + 1 < rects.len() { Some(i + 1) } else { None },
            x: x as i16, y: y as i16, w: w as i16, h: h as i16, ctype: 1, ..Default::default()
        }
    }).collect();
    menu_find_control(&ctrls, Some(0), cur.min(ctrls.len() - 1), d).unwrap_or(cur)
}

/// The grid's cells, digits then letters then the three control cells (0-9, A-Z, ← → ✓ [D the
/// page's cell set, in the page data's label order — `CNNAME_CELLS` holds their rects]).
pub static SECRET_GRID: [SecretKey; 39] = {
    let mut keys: [SecretKey; 39] = [SecretKey::Char('0'); 39];
    let mut i = 0;
    let mut c = b'0';
    while c <= b'9' { keys[i] = SecretKey::Char(c as char); i += 1; c += 1; }
    let mut c = b'A';
    while c <= b'Z' { keys[i] = SecretKey::Char(c as char); i += 1; c += 1; }
    keys[36] = SecretKey::Delete;
    keys[37] = SecretKey::Space;
    keys[38] = SecretKey::Submit;
    keys
};

/// The Secret Unlocks entry model: the grid cursor, the typed string (the game's buffer 0x34e028,
/// capped at 8 chars [M 0x213a98:29-31]), the feedback flag (the 0x100029d option box a valid code
/// opens [M 0x213a98:71-72]; an invalid one gives no feedback [M :68-70]) and the submit request
/// the host drains with [`FrontEnd::secret_submit`] (the action handler owns no Progress — the
/// same split as `results_enter`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SecretEntry {
    /// The grid cell the cursor stands on (into [`SECRET_GRID`]).
    pub cursor: usize,
    /// The typed string so far.
    pub typed: String,
    /// The valid-code option box (label 0x100029d) is up.
    pub accepted: bool,
    /// The Submit cell was pressed; the host must run [`FrontEnd::secret_submit`].
    pub pending_submit: bool,
}

/// One press of a volume slider: the game's scroll index moves by 1 and the page applies
/// index·5 [M Scroll_Update 0x221b20:186-208; P_CNAVOPTIONS_Handler 0x214818:72-75].
pub const SLIDER_STEP: i32 = 5;
/// One option row of the codename option pages: the row control, its label, its y (640 space), the value items
/// (label id — 0 for a literal — the literal, the value), and its kind.
pub struct OptRow { pub ctrl: u32, pub label: u32, pub y: f32, pub items: &'static [(u32, &'static str, i32)], pub kind: OptKind }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum OptKind { List, Slider, Action }

const ON_OFF: &[(u32, &str, i32)] = &[(0x1b7, "On", 1), (0x1b6, "Off", 0)];
const TOGGLE_HOLD: &[(u32, &str, i32)] = &[(0x2a2, "Toggle", 1), (0x2a3, "Hold", 0)];
/// Advanced Options [M P_CNOPTIONS_Handler 0x213f08:24-71 — each row's items (label, value) and the profile byte
/// (DAT_002a38d1/c9/d0/cc/cb/d2/d4/d3) it reads back with msg 0x35; L page 0x4000002d's controls for the y].
pub const ADV_ROWS: &[OptRow] = &[
    // Checkbox_SendMessage 0x1efd68 [M] / Checkbox_Init 0x1f0110 [M] — the front end's one ctype-2 control (page 0x4000002d, control 0x1000011a, this Vibration row); the port models it as this generic two-item option row.
    OptRow { ctrl: 0x1000_011a, label: 0x196, y: 104.0, items: ON_OFF, kind: OptKind::List },        // Vibration
    OptRow { ctrl: 0x1000_011b, label: 0x197, y: 136.0, items: ON_OFF, kind: OptKind::List },        // Auto Aim
    OptRow { ctrl: 0x1000_0124, label: 0x29c, y: 168.0, items: ON_OFF, kind: OptKind::List },        // Crosshairs
    OptRow { ctrl: 0x1000_0125, label: 0x032, y: 200.0, items: TOGGLE_HOLD, kind: OptKind::List },   // Crouch
    OptRow { ctrl: 0x1000_0126, label: 0x02a, y: 232.0, items: TOGGLE_HOLD, kind: OptKind::List },   // Manual Aim
    OptRow { ctrl: 0x1000_01cb, label: 0x399, y: 264.0, items: ON_OFF, kind: OptKind::List },        // Weapon Auto Switch
    OptRow { ctrl: 0x1000_0226, label: 0x5b7, y: 296.0, items: &[(0x1b7, "On", 2), (0x1b6, "Off", 0)], kind: OptKind::List },
    OptRow { ctrl: 0x1000_023b, label: 0x5bd, y: 328.0, items: &[(0x1b7, "On", 0), (0x1b6, "Off", 1)], kind: OptKind::List },
];
/// Multiplayer Options [M P_CNMPOPTIONS_Handler 0x2144d8:13-40 — Radar (MPSettings+0x40), Health Handicap
/// (MPSettings+0x44, the literals at 0x30d390..), Auto Aim (DAT_002a38ca); L page 0x4000002e].
pub const MP_ROWS: &[OptRow] = &[
    OptRow { ctrl: 0x1000_0128, label: 0x1b3, y: 175.0, items: ON_OFF, kind: OptKind::List },
    OptRow { ctrl: 0x1000_011c, label: 0x296, y: 207.0, items: &[(0, "-75", -75), (0, "-50", -50), (0, "-25", -25), (0, "0", 0), (0, "+25", 25), (0, "+50", 50), (0, "+75", 75), (0, "+100", 100)], kind: OptKind::List },
    OptRow { ctrl: 0x1000_0129, label: 0x197, y: 239.0, items: ON_OFF, kind: OptKind::List },
];
/// AV Options [M P_CNAVOPTIONS_Handler 0x214818:37-60, 130-134; L page 0x40000031]: the two volume sliders
/// (0..100, the controls' d3 0x64), Subtitles, Split Screen (0x2ba / 0x2b9), Speaker (0x393 / 0x394 / 0x395 =
/// 0 / 1 / 4), Widescreen, then four action rows.
pub const AV_ROWS: &[OptRow] = &[
    OptRow { ctrl: 0x1000_0135, label: 0x194, y: 86.0, items: &[], kind: OptKind::Slider },
    OptRow { ctrl: 0x1000_0134, label: 0x193, y: 114.0, items: &[], kind: OptKind::Slider },
    OptRow { ctrl: 0x1000_0136, label: 0x2b5, y: 142.0, items: ON_OFF, kind: OptKind::List },
    OptRow { ctrl: 0x1000_019a, label: 0x2b8, y: 170.0, items: &[(0x2ba, "Horizontal", 0), (0x2b9, "Vertical", 1)], kind: OptKind::List },
    OptRow { ctrl: 0x1000_0198, label: 0x195, y: 198.0, items: &[(0x393, "Mono", 0), (0x394, "Stereo", 1), (0x395, "Surround", 4)], kind: OptKind::List },   // 0x395 = "Surround" [D USATxt.dat]
    OptRow { ctrl: 0x1000_0223, label: 0x5b8, y: 227.0, items: ON_OFF, kind: OptKind::List },
    OptRow { ctrl: 0x1000_0137, label: 0x2b6, y: 256.0, items: &[], kind: OptKind::Action },
    OptRow { ctrl: 0x1000_01a3, label: 0x37e, y: 284.0, items: &[], kind: OptKind::Action },
    OptRow { ctrl: 0x1000_0138, label: 0x198, y: 312.0, items: &[], kind: OptKind::Action },
    OptRow { ctrl: 0x1000_0222, label: 0x550, y: 340.0, items: &[], kind: OptKind::Action },
];
/// Codename Controls [M P_CNCONTROLS_Handler 0x213cd0 + C_RBCONTROL_Handler 0x217908; L page
/// 0x40000022]: row 0 is the controller-style spinner — the list control 0x10000025 the open
/// handler fills with the 8 style names 0x82/0x91/0xa0/0xaf/0xbe/0xcd/0x100018b/0x100019a
/// [M 0x213cd0:12-27]; its value is the style byte PlayerSetting+0xE (0..7, the 8-way display
/// jump [M 0x1f3558]) committed by Menu_ChangeControllerStyle [M 0x217908:13-14]. Row 1 is the
/// Y-Axis (look inversion) toggle — the value control 0x100000c9 [L the dump, ctrl[48] at
/// (461,109), disc label 518 = 0x206], the label text 1170 [L ctrl[50] at (376,113)]; the staged
/// bit's labels are 0x3bd "Normal" / 0x206 "Inverted" [M 0x213cd0:31-38]. Defaults [M Input_Init
/// 0x17edd8: style 0, inversion 0]. The style items carry the game's own name ids; the English
/// fallbacks are empty here — the pause tab's PC-port draw documents only style 7 ("Classic
/// Bond" 0x100019a), the other seven names are the lang's USATxt rows [S unverified].
pub const CN_CONTROLS_ROWS: &[OptRow] = &[
    OptRow { ctrl: 0x1000_0025, label: 0x1f3, y: 109.0, items: &[(0x82, "", 0), (0x91, "", 1), (0xa0, "", 2), (0xaf, "", 3), (0xbe, "", 4), (0xcd, "", 5), (0x1000_018b, "", 6), (0x1000_019a, "", 7)], kind: OptKind::List },
    OptRow { ctrl: 0x1000_00c9, label: 0x492, y: 113.0, items: &[(0x3bd, "Normal", 0), (0x206, "Inverted", 1)], kind: OptKind::List },
];
/// The 8 controller-style name labels, in style order [M P_CNCONTROLS_Handler 0x213cd0:12-27 —
/// the list rows' Txt_BindLabel ids; the same ids P_PAUSE_Handler 0x203c28 binds].
pub const CN_CONTROLS_STYLES: [u32; 8] = [0x82, 0x91, 0xa0, 0xaf, 0xbe, 0xcd, 0x1000_018b, 0x1000_019a];

/// options-census: every value row's consumer status, one entry per row of ADV_ROWS / MP_ROWS /
/// AV_ROWS / CN_CONTROLS_ROWS (full evidence table in docs/systems/options-census.md). The
/// census test (nf-view/tests/options_census.rs) fails when a row is missing here, so a newly
/// added options row must land in this list with its reader — Wired = the port drains it to a
/// consumer (lib.rs `drain_options` and on), NoPortReader = the game's reader has no PC-port
/// counterpart, with the reason and the game address.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum OptCensus { Wired, NoPortReader(&'static str) }
pub const OPT_CENSUS: &[(u32, OptCensus)] = &[
    // Advanced — P_CNOPTIONS_Handler 0x213f08:13-21 (PlayerSetting[slot] bytes)
    (0x1000_011a, OptCensus::NoPortReader("Vibration: Input_RumbleStart 0x17f6b8 / Stop 0x17f748 gate the pad's psiInput_RumbleStart/Stop on the byte; the port has no haptics output (gamepad.rs maps pad input only)")),
    (0x1000_011b, OptCensus::Wired),   // sim.auto_aim, SP arm [M Player_AutoAim 0x1a7c98:40-44]
    (0x1000_0124, OptCensus::Wired),   // sim.drones.crosshair → the HUD crosshair draw [M HUD_UpdateCrossHair 0x19e6d0:96]
    (0x1000_0125, OptCensus::Wired),   // sim.drones.crouch_toggle → the stand branch [M Player_SSCrouch 0x1924c0:84-105]
    (0x1000_0126, OptCensus::NoPortReader("Manual aim toggle: Player_Weapon 0x1a24c8:45-63 reads aim action 0x13 (pad); the keyboard aims directly (D-002) and the pad arm is the gamepad feature")),
    (0x1000_01cb, OptCensus::Wired),   // sim.drones.auto_switch at the pickup take [M Player_EquipWeapon 0x1a8a58:76]
    (0x1000_0226, OptCensus::Wired),   // sim.drones.near_flash → the flash_mod gate [M View_SetupRenderModes_Tweak 0x1e5888:26]
    (0x1000_023b, OptCensus::Wired),   // sim.drones.decay_gate + pain_alpha [M Player_Update 0x193600:414-429]
    // Multiplayer — P_CNMPOPTIONS_Handler 0x2144d8:13-15
    (0x1000_0128, OptCensus::Wired),   // fe.mp_radar → the match settings → the radar draw [M HUD_RadarUpdate 0x19f6e8:102]
    (0x1000_011c, OptCensus::Wired),   // fe.mp_handicap → the match settings [M Player_Init 0x1910f8:128-131]
    (0x1000_0129, OptCensus::Wired),   // sim.auto_aim, MP arm [M Player_AutoAim 0x1a7c98:44]
    // AV — P_CNAVOPTIONS_Handler 0x214818:128-134
    (0x1000_0135, OptCensus::Wired),   // driver.music_master [M SFXMusicSetVolume 0x116cf8:14]
    (0x1000_0134, OptCensus::Wired),   // driver.master [M SFXSetVolume 0x116d98:14]
    (0x1000_0136, OptCensus::Wired),   // sim.subtitle_track.enabled [M Sound_DoSubtitle 0x1dde58:21]
    (0x1000_019a, OptCensus::NoPortReader("Split screen: Camera_CreateCameras 0x1bb2b8 lays out the 2-player viewports; the port has one camera and one window")),
    (0x1000_0198, OptCensus::NoPortReader("Speaker mode: SFXSetMode 0x117078 configures the IOP output path; nf-audio has no mono/surround downmix (the OS mixer owns it)")),
    (0x1000_0223, OptCensus::Wired),   // the menu draw aspect (aspect_for); the 3D projection gate is the draw side's
    // Codename Controls — P_CNCONTROLS_Handler 0x213cd0 / C_RBCONTROL_Handler 0x217908
    (0x1000_0025, OptCensus::NoPortReader("Controller style: psiInput_MapInputs 0x10cd80:61 switches the pad→action mapping per style; the gamepad backend ships one fixed mapping")),
    (0x1000_00c9, OptCensus::Wired),   // the host negates the look delta [M Input_Update 0x17ee88:50-52]
];
/// The census entry of a row control (the tests and the draw side read this).
pub fn opt_census(ctrl: u32) -> Option<OptCensus> {
    OPT_CENSUS.iter().find(|(c, _)| *c == ctrl).map(|(_, k)| *k)
}
const OPT_DESC: &[(u32, i32, u32)] = &[
    (0x1000_0002, i32::MIN, 0x100_0000), (0x1000_0003, i32::MIN, 0x100_0001), (0x1000_0004, i32::MIN, 0x100_0002), (0x1000_0008, 0, 0x100_002f),
    (0x1000_00f6, 0, 0x100_002f), (0x1000_0081, 1, 0x100_0021), (0x1000_0081, 0, 0x100_0022), (0x1000_0084, 0, 0x100_0023),
    (0x1000_0084, 1, 0x100_0024), (0x1000_0084, 2, 0x100_0025), (0x1000_0084, 3, 0x100_0026), (0x1000_0084, 4, 0x100_0027),
    (0x1000_0084, 5, 0x100_0028), (0x1000_0084, 6, 0x100_0200), (0x1000_0084, 7, 0x100_0201), (0x1000_0084, 8, 0x100_0202),
    (0x1000_0084, 9, 0x100_0203), (0x1000_0084, 10, 0x100_0327), (0x1000_0080, 1, 0x100_002a), (0x1000_0080, 0, 0x100_0029),
    (0x1000_008c, 1, 0x100_002c), (0x1000_008c, 0, 0x100_002b), (0x1000_008d, 1, 0x100_002d), (0x1000_008d, 0, 0x100_002e),
    (0x1000_00a2, 0, 0x100_002f), (0x1000_00a2, 1, 0x100_0030), (0x1000_00a2, 2, 0x100_0031), (0x1000_009f, 1, 0x100_0033),
    (0x1000_009f, 0, 0x100_0032), (0x1000_019b, 0, 0x100_0034), (0x1000_019b, 1, 0x100_0035), (0x1000_019b, 16, 0x100_0295),
    (0x1000_0227, 1, 0x100_0037), (0x1000_0227, 0, 0x100_0036), (0x1000_0228, 0, 0x100_01dd), (0x1000_0228, 1, 0x100_0325),
    (0x1000_0228, 2, 0x100_0326), (0x1000_0228, 3, 0x100_01dc), (0x1000_0008, i32::MIN, 0x100_030d), (0x1000_00f6, i32::MIN, 0x100_030e),
    (0x1000_0116, 1, 0x100_0079), (0x1000_0116, 0, 0x100_007a), (0x1000_0115, 1, 0x100_007b), (0x1000_0115, 0, 0x100_007c),
    (0x1000_018c, 0, 0x100_007d), (0x1000_018c, 1, 0x100_007e), (0x1000_018c, 2, 0x100_007f), (0x1000_0195, 0, 0x100_02da),
    (0x1000_0195, 4, 0x100_0083), (0x1000_0195, 1, 0x100_0080), (0x1000_0195, 2, 0x100_0081), (0x1000_0195, 3, 0x100_0082),
    (0x1000_0195, 5, 0x100_0084), (0x1000_0195, 6, 0x100_0085), (0x1000_0195, 7, 0x100_0087), (0x1000_0195, 8, 0x100_0086),
    (0x1000_0185, 2, 0x100_0088), (0x1000_0185, 3, 0x100_0089), (0x1000_0185, 4, 0x100_008a), (0x1000_0186, 8, 0x100_008b),
    (0x1000_0186, 5, 0x100_008c), (0x1000_0186, 3, 0x100_008d), (0x1000_0186, 1, 0x100_008e), (0x1000_0187, 50, 0x100_008f),
    (0x1000_0187, 75, 0x100_0090), (0x1000_0187, 100, 0x100_0091), (0x1000_0187, 125, 0x100_0092), (0x1000_0187, 150, 0x100_0093),
    (0x1000_0187, 175, 0x100_0094), (0x1000_0187, 200, 0x100_0095), (0x1000_0187, 250, 0x100_0328), (0x1000_0187, 300, 0x100_0329),
    (0x1000_0188, 50, 0x100_0096), (0x1000_0188, 75, 0x100_0097), (0x1000_0188, 100, 0x100_0098), (0x1000_0188, 125, 0x100_0099),
    (0x1000_0188, 150, 0x100_009a), (0x1000_0188, 175, 0x100_009b), (0x1000_0188, 200, 0x100_009c), (0x1000_018a, 50, 0x100_009d),
    (0x1000_018a, 75, 0x100_009e), (0x1000_018a, 100, 0x100_009f), (0x1000_018a, 125, 0x100_00a0), (0x1000_018a, 150, 0x100_00a1),
    (0x1000_018a, 175, 0x100_00a2), (0x1000_018a, 200, 0x100_00a3),
    (0x1000_011a, 1, 0x100_030f), (0x1000_011a, 0, 0x100_0310), (0x1000_011b, 1, 0x100_0057), (0x1000_011b, 0, 0x100_0058),
    (0x1000_0124, 1, 0x100_0059), (0x1000_0124, 0, 0x100_005a), (0x1000_0125, 0, 0x100_005b), (0x1000_0125, 1, 0x100_005c),
    (0x1000_0126, 0, 0x100_005d), (0x1000_0126, 1, 0x100_005e), (0x1000_01cb, 1, 0x100_0061), (0x1000_01cb, 0, 0x100_0062),
    (0x1000_0226, 2, 0x100_0302), (0x1000_0226, 0, 0x100_0303), (0x1000_023b, 0, 0x100_0304), (0x1000_023b, 1, 0x100_0305),
    (0x1000_0128, 1, 0x100_005f), (0x1000_0128, 0, 0x100_0060),
    (0x1000_011c, -75, 0x100_006a), (0x1000_011c, -50, 0x100_0069), (0x1000_011c, -25, 0x100_0068), (0x1000_011c, 0, 0x100_0063),
    (0x1000_011c, 25, 0x100_0064), (0x1000_011c, 50, 0x100_0065), (0x1000_011c, 75, 0x100_0066), (0x1000_011c, 100, 0x100_0067),
    (0x1000_0129, 1, 0x100_006b), (0x1000_0129, 0, 0x100_006c),
    (0x1000_0135, i32::MIN, 0x100_0306), (0x1000_0134, i32::MIN, 0x100_0307), (0x1000_0136, 1, 0x100_0071), (0x1000_0136, 0, 0x100_0072),
    (0x1000_0198, 0, 0x100_006d), (0x1000_0198, 1, 0x100_006e), (0x1000_0198, 2, 0x100_030b), (0x1000_0198, 4, 0x100_030b),
    (0x1000_0223, 1, 0x100_0309), (0x1000_0223, 0, 0x100_030a), (0x1000_0137, i32::MIN, 0x100_030c), (0x1000_019a, 0, 0x100_006f),
    (0x1000_019a, 1, 0x100_0070), (0x1000_01a3, i32::MIN, 0x100_0073), (0x1000_0138, i32::MIN, 0x100_0074), (0x1000_0222, i32::MIN, 0x100_0308),
];
/// The description label of `ctrl` at `value` [L table 0x2e4a18].
pub fn opt_desc(ctrl: u32, value: i32) -> Option<u32> {
    OPT_DESC.iter().find(|r| r.0 == ctrl && (r.1 == value || r.1 == i32::MIN)).map(|r| r.2)
}
/// The default option values — the PCSX2 Default profile's (2026-10-15 captures m32/m38/m40) [L].
/// The fresh profile's values. The music slider boots at 70 like the game's: both shipped
/// codename templates carry music 0x46 / sfx 0x64 [D def_codename 0x2e1b18 +0x10/+0x14, both
/// records], `Menu_MapDefaultCodename` 0x1f7fa8:73-74 applies them through SFXMusicSetVolume /
/// SFXSetVolume, and the AV page's own Defaults row writes slider 0xe = 70 [M 0x214818:97].
pub fn default_opts() -> std::collections::HashMap<u32, i32> {
    [(0x1000_011a, 1), (0x1000_011b, 1), (0x1000_0124, 1), (0x1000_0125, 1), (0x1000_0126, 0), (0x1000_01cb, 1), (0x1000_0226, 2),
     (0x1000_023b, 0), (0x1000_0128, 1), (0x1000_011c, 0), (0x1000_0129, 0), (0x1000_0135, 70), (0x1000_0134, 100), (0x1000_0136, 0),
     (0x1000_019a, 0), (0x1000_0198, 1), (0x1000_0223, 0),
     // cn-controls-page: the Controls page's two rows — Input_Init's fresh-boot values [M
     // 0x17edd8:8-27: the style byte +0xE = 0, the inversion bit +0x0 = 0 (the memset)].
     (0x1000_0025, 0), (0x1000_00c9, 0)].into_iter().collect()
}
/// The "Edit <name>" wheel's rows {preview, label, description} [L ee_snapshot table 0x2dfc28].
pub const CN_MENU: [(u32, u32, u32); 7] = [
    (0x0300_013b, 0x100_02d4, 0x100_02d7), (0x0300_0121, 0x1f3, 0x100_0051), (0x0300_0121, 0x27e, 0x100_0052),
    (0x0300_0124, 0x37a, 0x100_0053), (0x0300_0123, 0x199, 0x100_0054), (0x0300_011f, 0x2bb, 0x100_0055), (0x0300_0125, 0x1f4, 0x100_0056),
];

// ── mp-menu-flow: the multiplayer wheels' own tables ──────────────────────────────────────────
// The game's wheel tables share the campaign's 0x18-byte record {+0x00 preview texture, +0x04 name
// label, +0x08 description label, +0x0C id, +0x10 unlocked flag, +0x14 locked-description} [M
// Menu_UpdateWheel 0x1f8388:94-234]. All four MP tables were dumped from the disc's ACTION.ELF
// .data (vaddr = file offset + 0x106100, the single PT_LOAD) 2026-10-15 and pinned by
// mp_menu_lists_live.rs against the ISO.
/// `mp_scenario` @0x2df508 (file 0x1d9408), 13 × 0x18 — the Select Scenario wheel's rows [M
/// C_SBMPSCEN 0x20c600:33-36 walks it; symtab name/size pinned]. `+0x0C` is the scenario word
/// MPSettings+0x1A4 gets (0 = Quick Game, the special row — see `FrontEnd::mp_quick_start`);
/// +0x10 is the SHIPPED unlock byte — `Menu_UnlockMPSettings` 0x1ff698:53-104 zeroes rows
/// 4/6/7/9/10/12 and re-derives them from the campaign rewards (0x38 Assassination, 0x39 Uplink,
/// 0x3a Team KOTH, 0x3b Demolition, 0x3c Protection, 0x3d GoldenEye Strike), so the port carries
/// those as the reward ids in the last field (0 = always open). Locked rows show +0x14
/// (0x010000ab "This scenario is locked.") and refuse Confirm [M C_SBMPSCEN:40-42].
pub const MP_SCENARIO_ROWS: [(u32, u32, u32, u32, u32); 13] = [
    // (preview, name, desc, scenario word, reward that unlocks; the shipped +0x10 bytes match)
    (0x0300_013a, 0x100_02dd, 0x100_02de, 0x0000_0000, 0), // Quick Game
    (0x0300_0099, 0x1cb, 0x1cc, 0x0000_0001, 0),          // Arena (Deathmatch)
    (0x0300_009a, 0x1cd, 0x1ce, 0x2000_0002, 0),          // Team Arena
    (0x0300_009b, 0x1cf, 0x1d0, 0x2000_0004, 0),          // Capture The Flag
    (0x0300_00a4, 0x1d1, 0x1d2, 0x6000_0008, 0x39),       // Uplink
    (0x0300_009c, 0x1d3, 0x1d4, 0x0000_0010, 0),          // Top Agent (the death-limit FFA)
    (0x0300_009d, 0x1d7, 0x1d8, 0x2000_0040, 0x3b),       // Demolition
    (0x0300_009e, 0x1d9, 0x1da, 0x2000_0080, 0x3c),       // Protection
    (0x0300_009f, 0x1db, 0x1dc, 0x2000_0100, 0),          // Industrial Espionage (BluePrint)
    (0x0300_00a0, 0x1dd, 0x1de, 0x2000_0200, 0x3d),       // GoldenEye Strike
    (0x0300_00a1, 0x1df, 0x1e0, 0x0000_0400, 0x38),       // Assassination
    (0x0300_00a2, 0x1e1, 0x1e2, 0x4000_0800, 0),          // King of the Hill
    (0x0300_00a3, 0x1e3, 0x1e4, 0x6000_1000, 0x3a),       // Team King of the Hill
];
/// The locked row's description [L mp_scenario +0x14 = 0x010000ab on every row; USATxt "This
/// scenario is locked."].
pub const MP_LOCKED_SCENARIO_DESC: u32 = 0x0100_00ab;
/// P_MPRULES's Duration item values in list order: 1..10, 15..60 step 5, then −1 = Unlimited
/// (Txt 0x3ca) [M 0x20f790:21-42].
pub const MP_RULES_DURATIONS: [i32; 21] = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 15, 20, 25, 30, 35, 40, 45, 50, 55, 60, -1];
/// P_MPRULES's Points/Lives item values in list order: 1..10, then 15..120 step 5 [M 0x20f790:45-76].
pub const MP_RULES_POINTS: [i32; 32] = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 15, 20, 25, 30, 35, 40, 45, 50, 55, 60, 65, 70, 75, 80, 85, 90, 95, 100, 105, 110, 115, 120];
/// `mp_level` @0x2df400 (file 0x1d9300), 8 × 0x18 — the Select Map wheel [M C_SBMPMAP 0x217538:34-36;
/// symtab]. +0x0C is the arena's level code (MPSettings+0x1A8 gets it on Confirm [M disasm
/// 0x217654/0x21765c]); every shipped +0x10 flag is 1 and every +0x14 locked-desc is 0 — no map is
/// ever locked on retail [L the .data dump], the lock check is a no-op [M C_SBMPMAP:12-14].
/// The codes are exactly the on-foot ISO's arenas 0x07000023..0x29 + 0x0700004b (Ravine) [D
/// docs/atlas/multiplayer.md §1; 0x21/0x22/0x4c are absent from the table].
pub const MP_MAP_ROWS: [(u32, u32, u32, u32); 8] = [
    // (preview, name, desc, level code)
    (0x0300_0086, 0x0300_0024, 0x0300_0026, 0x0700_0024), // Skyrail
    (0x0300_008b, 0x0300_0025, 0x0300_0027, 0x0700_0027), // Fort Knox
    (0x0300_00ba, 0x0300_0028, 0x0300_0029, 0x0700_0029), // Snow Blind
    (0x0300_00b9, 0x0300_002a, 0x0300_002b, 0x0700_0026), // Phoenix Base
    (0x0300_00b8, 0x0300_002c, 0x0300_002d, 0x0700_0023), // Atlantis
    (0x0300_00b7, 0x0300_002e, 0x0300_002f, 0x0700_0028), // Missile Silo
    (0x0300_00b6, 0x0300_0030, 0x0300_0031, 0x0700_0025), // Sub Pen
    (0x0300_00b5, 0x0300_0032, 0x0300_0033, 0x0700_004b), // Ravine
];
/// `mp_options` @0x2dfbb0 (file 0x1d9ab0), 5 × 0x18 — the MP options hub's rows [M C_SBMPOPTIONS
/// 0x20e818:41-43; symtab]. +0x0C = the row index the confirm switches on. Row 1 (AI Bots)'s +0x10
/// byte is cleared at page open when the map is Ravine [M P_MPOPTIONS 0x217678:20-25 —
/// `MPSettings._424_4_ == 0x700004b → mp_options[0x28] = 0`], with locked-desc 0x010000ae "You
/// can't have bots play the Ravine map." [L].
pub const MP_OPTIONS_ROWS: [(u32, u32, u32, u32); 5] = [
    // (preview, name, desc, id)
    (0x0300_013a, 0x171, 0x0100_001c, 0), // Continue
    (0x0300_0136, 0x1ad, 0x0100_0020, 1), // AI Bots
    (0x0300_0139, 0x19b, 0x0100_001d, 2), // Game Rules
    (0x0300_0138, 0x19d, 0x0100_001e, 3), // Player Mods
    (0x0300_0137, 0x19e, 0x0100_001f, 4), // Enviro-Mods
];
/// `mp_bots` @0x2dfd30 (file 0x1d9c30), 5 × 0x18 — the AI Bots list's rows [M C_SBBOTS 0x210a08:61-62;
/// symtab; the .data names/descs; C_SBBOTS:40-59 rebuilds rows 1-4 at runtime with the "%s : %s"
/// Playing/Yes-No status (0x295/0x181/0x182) and the character's preview]. +0x0C is 0 (the rows are
/// addressed by index; Confirm row 0 = Continue/back, rows 1-4 pick the bot slot).
pub const MP_BOTS_ROWS: [(u32, u32, u32); 5] = [
    (0x0300_013a, 0x171, 0), // Continue
    (0x0300_0099, 0x284, 0), // Setup Bot 1
    (0x0300_0099, 0x285, 0), // Setup Bot 2
    (0x0300_0099, 0x286, 0), // Setup Bot 3
    (0x0300_0099, 0x287, 0), // Setup Bot 4
];
/// `mp_characters` @0x2df640 (file 0x1d9540), 29 × 0x18 — the bot/human character table [L the
/// .data dump 2026-10-15; symtab]. +0x0C == the row index == the `default_bot_stats` preset index
/// [M P_MPBOTCHOOSE's selection]. The reward column mirrors the shipped +0x10 bytes: rows 0-11
/// always open, 12-28 need the campaign reward id shown — `Menu_UnlockMPSkins` 0x1ff2f8's switch
/// on the kind-1 reward bit, read off its jump table (0x308510, 18 arms for ids 0x26..0x37; each
/// arm stores 1 at mp_characters+row·0x18+0x10) [M]: 0x26→26, 0x27→12, 0x28→20, 0x29→27,
/// 0x2a→17, 0x2b→24, 0x2d→25, 0x2e→21, 0x2f→15, 0x30→22, 0x31→23, 0x32→19, 0x33→18, 0x34→16,
/// 0x35→28, 0x36→13, 0x37→14; id 0x2c's arm stores nothing. The rows' preview textures match the
/// RewardsTable tier textures of the same bits [D 0x2bc920 +0x30..+0x3c] (the .data flags are 0
/// for all of them). Locked rows show
/// 0x010000ad "This character is locked." [L every row's +0x14].
pub const MP_CHARACTERS: [(u32, u32, u32, u32); 29] = [
    // (preview, name, desc, reward; 0 = always unlocked)
    (0x0300_010a, 0x21a, 0x0100_0038, 0),      // Bond
    (0x0300_010e, 0x21b, 0x0100_0039, 0),      // Drake
    (0x0300_0119, 0x21c, 0x0100_003a, 0),      // Rook
    (0x0300_0112, 0x21d, 0x0100_003b, 0),      // Kiko
    (0x0300_0107, 0x21e, 0x0100_003c, 0),      // Alura
    (0x0300_010d, 0x21f, 0x0100_003d, 0),      // Dominique
    (0x0300_011b, 0x220, 0x0100_003e, 0),      // Snow Guard
    (0x0300_0109, 0x221, 0x0100_003f, 0),      // Black Ops
    (0x0300_011e, 0x222, 0x0100_0040, 0),      // Yakuza
    (0x0300_010c, 0x223, 0x0100_0041, 0),      // Phoenix Commando
    (0x0300_016c, 0x224, 0x0100_0042, 0),      // Phoenix Soldier
    (0x0300_0115, 0x225, 0x0100_0043, 0),      // Ninja
    (0x0300_0147, 0x39f, 0x0100_01f2, 0x27),   // Bond (tuxedo)
    (0x0300_0148, 0x3a0, 0x0100_01f3, 0x36),   // Drake (suit)
    (0x0300_0194, 0x100_01ee, 0x0100_01f0, 0x37), // Bond (space suit)
    (0x0300_0110, 0x226, 0x0100_0044, 0x2f),   // Goldfinger
    (0x0300_0118, 0x227, 0x0100_004e, 0x34),   // Renard
    (0x0300_011a, 0x228, 0x0100_0046, 0x2a),   // Scaramanga
    (0x0300_0117, 0x229, 0x0100_0047, 0x33),   // Pussy Galore
    (0x0300_010b, 0x22a, 0x0100_004c, 0x32),   // Christmas Jones
    (0x0300_011c, 0x22b, 0x0100_01f4, 0x28),   // Wai Lin
    (0x0300_011d, 0x22c, 0x0100_0049, 0x2e),   // Xenia Onatopp
    (0x0300_0113, 0x22d, 0x0100_004a, 0x30),   // May Day
    (0x0300_010f, 0x22e, 0x0100_004b, 0x31),   // Elektra King
    (0x0300_0111, 0x22f, 0x0100_0048, 0x2b),   // Jaws
    (0x0300_0108, 0x230, 0x0100_004d, 0x2d),   // Baron Samedi
    (0x0300_0116, 0x231, 0x0100_0045, 0x26),   // Oddjob
    (0x0300_0114, 0x2ff, 0x0100_01f5, 0x29),   // Nick Nack
    (0x0300_0196, 0x100_01ef, 0x0100_01f1, 0x35), // Max Zorin
];
/// Each character's side, from `default_bot_stats` @0x26D2F0 (file 0x1671f0) byte +0x09 [M
/// `Menu_IsBotGood` 0x2027a8 = `BOT_getDefaultStats(id)[9] == 0`; the bot record's +0x0F team gets
/// 1 (MI6) for those and 0 (Phoenix) otherwise — C_SBMPBTCHOOSE 0x210f08:26-33]. Presets 15-28
/// (the reward characters) also have stats+0x0D = 0 — the Bot Setup page locks their stat rows
/// [M P_MPBOTSETUP 0x211270:23-48 `character >= 0x0F`].
pub const MP_CHARACTER_SIDE_MI6: [bool; 29] = [
    true, false, false, false, true, true, false, false, false, false, false, false,  // 0-11
    true, false, true, false, false, false, true, true, true, false, false, false,     // 12-23
    false, false, false, false, false,                                                 // 24-28
];
/// The weapon-set names, indexed by MPSettings+0x1B4 0..10 [M P_MPPLAYERMODS 0x2104d0:26-49's
/// label switch — the same list P_MPCONFIRM 0x20ec00's +0x1B4 switch binds].
pub const MP_WEAPON_SETS: [u32; 11] = [0x1a0, 0x1a2, 0x1a4, 0x1a6, 0x1a8, 0x24f, 0x3db, 0x3dc, 0x3dd, 0x3de, 0x1b2];

/// The Health Handicap list in the game's node order [M C_RBMPSETUP 0x20de58's state-3 confirm
/// (msg 0x4b, state 3): msg-0x10 adds 8 nodes with these values; the labels are the handler's own
/// .data strings 0x30d390..0x30d3c8 — [D] "-75","-50","-25","0","+25","+50","+75","+100"]. The
/// fresh roster's +0x2c = 0 re-selects the "0" node [M bootup_bootup's roster loop].
pub const MP_HANDICAPS: [(i32, &str); 8] =
    [(-75, "-75"), (-50, "-50"), (-25, "-25"), (0, "0"), (25, "+25"), (50, "+50"), (75, "+75"), (100, "+100")];

/// mp-screens: the Confirm page's Weapon Set row's per-value labels [M P_MPCONFIRM 0x20ec00's
/// switch at :248-270 — 0→0x1a0, 1→0x1a2, 2→0x1a4, 3→0x1a6, 4→0x1a8, 5→0x24f, 6→0x3db, 7→0x3dc,
/// 8→0x3dd, 9→0x3de, 10→0x1b2; the row's own title is 0x24d].
pub const MP_CONFIRM_WEAPON_LABELS: [u32; 11] =
    [0x1a0, 0x1a2, 0x1a4, 0x1a6, 0x1a8, 0x24f, 0x3db, 0x3dc, 0x3dd, 0x3de, 0x1b2];

/// mp-screens: one Setup-page panel's line for the draw code (see `mp_setup_panels`).
#[derive(Clone, Debug, PartialEq)]
pub struct MpSetupPanel {
    /// mpjoin+0 — the panel hides (msg 0x2b 1) when false [M 0x20d7a8:73-78].
    pub joined: bool,
    /// mp_stuff+0x360+p: 0 = unjoined (nothing drawn), 2 = team list, 3 = character list,
    /// 4 = handicap list, 5 = done [M 0x20d7a8's 0x4c + C_RBMPSETUP 0x20de58's 0x4b steps].
    pub state: u32,
    /// The 0x100001a2 prompt label: 0x37c team / 0x37d character [M 0x20d7a8:33,47].
    pub prompt_label: u32,
    /// The pick text: the bound team/character name, or the handicap's raw .data string
    /// [D 0x30d390..0x30d3c8].
    pub pick: String,
    /// MPSettings+p·0x30+0x2c — the page-enter default 1/3/2/0 [M 0x20d7a8:20-23].
    pub handicap: Option<i32>,
}

/// mp-screens: the Confirm page's content (see `mp_confirm_summary`).
#[derive(Clone, Debug, PartialEq)]
pub struct MpConfirmSummary {
    /// MPSettings+0x1A4 & 0x20000000 — the header/picture split [M 0x20ec00:160-172].
    pub team_game: bool,
    /// 0x1000023f's text: 0x295 free-for-all / 0x1c8 team [M :162-172].
    pub header_label: u32,
    /// The joined humans, blue = team 1 or a free-for-all [M :176-186].
    pub humans: Vec<MpConfirmAgent>,
    /// The bots' portrait columns' fill counts (0x10000233 blue / 0x10000234 red; a free-for-all
    /// fills blue only) [M :320-389].
    pub bots_blue: u32,
    pub bots_red: u32,
    /// The enabled bots' portrait textures per column, in record order (the columns' msg-0x24 icons
    /// [M :320-389]); the counts above are their lengths.
    pub bot_portraits_blue: Vec<u32>,
    pub bot_portraits_red: Vec<u32>,
    /// The six summary rows [M :275-318].
    pub rows: MpConfirmRows,
}

/// One joined human's panel line [M :176-215].
#[derive(Clone, Debug, PartialEq)]
pub struct MpConfirmAgent {
    /// Blue (0x10000237/0x10000235/0x10000238) or red (0x10000239/0x10000236/0x1000023a).
    pub blue: bool,
    /// The record's name [M :190-191 — msg 0x18 with the MPSettings name buffer].
    pub name: String,
    /// The handicap value (the line renders "%s%d" with 0x30d3e0, or 0x30d2d8 when negative
    /// [M :203-207]).
    pub handicap: i32,
    /// The portrait 0x10000235/0x10000236's msg-0x24 texture: `mp_characters_small` row +0x00 for the
    /// agent's character [M :193-200 — GetItemFromHash(0x2df8f8, char, 0x1d)]; 0 when no row matches.
    pub portrait: u32,
}

/// The `mp_characters_small` portrait texture for a character id (row +0x0C key → row +0x00), 0 if none.
pub fn mp_small_portrait(character: u32) -> u32 {
    MP_CHARACTERS_SMALL.iter().find(|r| r.3 == character).map_or(0, |r| r.0)
}

/// The six summary rows' ids and rendered values [M :275-318].
#[derive(Clone, Debug, PartialEq)]
pub struct MpConfirmRows {
    /// 0x1000022d "MAP" + the arena's mp_level name label (record+4 via GetItemFromHash type 8).
    pub map_label: u32,
    pub map_name_label: u32,
    /// 0x1000022e "SCENARIO" + the mp_scenario name label (record+4, type 13).
    pub scenario_label: u32,
    pub scenario_name_label: u32,
    /// 0x1000022f "WEAPON SET" (0x24d) + the per-value label.
    pub weapon_label: u32,
    /// 0x10000230 TIME (0x3d8) / LIVES (0x3d7, scenario 0x10); NONE (0x3ca) at −1 — the
    /// scenarios 0x40000800/0x60001000 bind 0x10001de instead.
    pub time_label: u32,
    /// 0x10000231 POINTS (0x3d6) / NONE (0x3ca).
    pub points_label: u32,
    /// 0x10000232 friendly fire (0x3da).
    pub friendly_fire_label: u32,
    /// The rendered "label: value" strings the game sprintf's into the row buffers.
    pub time_row: String,
    pub points_row: String,
    pub friendly_fire_row: String,
}
/// The P_MPSETUP per-agent prompt labels [M P_MPSETUP 0x20d7a8: state 2 (team) binds 0x37c, state
/// 3 (character) binds 0x37d; USATxt "Choose Team"/"Choose Character"].
pub const MP_SETUP_TEAM_PROMPT: u32 = 0x37c;
pub const MP_SETUP_CHAR_PROMPT: u32 = 0x37d;

/// `mp_characters_small` @0x2df8f8 — the 29 FFA-setup/debriefing portrait rows, (texture, name,
/// desc, key) with key = the character id the hash lookup matches (+0x0C) [L the .data dump
/// 2026-10-15, file offset 0x1d97f8; the debriefing's msg-0x24 portrait reads row+0x00 by the
/// skin id — P_MPDEBRIEFING 0x212198:159-166 via Menu_GetItemFromHash(0x2df8f8, ·, 0x1d)].
pub const MP_CHARACTERS_SMALL: [(u32, u32, u32, u32); 29] = [
    (0x0300_0154, 0x21a, 0x0100_0038, 0),  // Bond
    (0x0300_0159, 0x21b, 0x0100_0039, 1),  // Drake
    (0x0300_0165, 0x21c, 0x0100_003a, 2),  // Rook
    (0x0300_015e, 0x21d, 0x0100_003b, 3),  // Kiko
    (0x0300_016b, 0x21e, 0x0100_003c, 4),  // Alura
    (0x0300_0158, 0x21f, 0x0100_003d, 5),  // Dominique
    (0x0300_0167, 0x220, 0x0100_003e, 6),  // Snow Guard
    (0x0300_0153, 0x221, 0x0100_003f, 7),  // Black Ops
    (0x0300_016a, 0x222, 0x0100_0040, 8),  // Yakuza
    (0x0300_0157, 0x223, 0x0100_0041, 9),  // Phoenix Commando
    (0x0300_019e, 0x224, 0x0100_0042, 10), // Phoenix Soldier
    (0x0300_0162, 0x225, 0x0100_0043, 11), // Ninja
    (0x0300_0155, 0x39f, 0x0100_01f2, 12), // Bond (tuxedo)
    (0x0300_015a, 0x3a0, 0x0100_01f3, 13), // Drake (suit)
    (0x0300_0195, 0x0100_01ee, 0x0100_01f0, 14), // Bond (space suit)
    (0x0300_015c, 0x226, 0x0100_0044, 15), // Goldfinger
    (0x0300_019f, 0x227, 0x0100_004e, 16), // Renard
    (0x0300_0166, 0x228, 0x0100_0046, 17), // Scaramanga
    (0x0300_0164, 0x229, 0x0100_0047, 18), // Pussy Galore
    (0x0300_0156, 0x22a, 0x0100_004c, 19), // Christmas Jones
    (0x0300_0168, 0x22b, 0x0100_01f4, 20), // Wai Lin
    (0x0300_0169, 0x22c, 0x0100_0049, 21), // Xenia Onatopp
    (0x0300_0160, 0x22d, 0x0100_004a, 22), // May Day
    (0x0300_015b, 0x22e, 0x0100_004b, 23), // Elektra King
    (0x0300_015d, 0x22f, 0x0100_0048, 24), // Jaws
    (0x0300_0152, 0x230, 0x0100_004d, 25), // Baron Samedi
    (0x0300_0163, 0x231, 0x0100_0045, 26), // Oddjob
    (0x0300_0161, 0x2ff, 0x0100_01f5, 27), // Nick Nack
    (0x0300_0197, 0x0100_01ef, 0x0100_01f1, 28), // Max Zorin
];

/// The debriefing page's static texts [L the menu-def page 0x40000033 (mp-debriefing.md §4):
/// header (50,40) 0x151, hint (50,419) 0x2c1; the column titles x=52 at y 183/217/250/284/318].
pub const MP_DEBRIEFING_HEADER: u32 = 0x151; // "Debriefing"
pub const MP_DEBRIEFING_HINT: u32 = 0x2c1;   // "~A Continue  ~Y Replay"
pub const MP_DEBRIEFING_COLS: [u32; 5] = [0x14e, 0x24c, 0x686, 0x2be, 0x163]; // Agent/Points/Victories/Deaths/TOTAL
/// The debriefing widgets' control ids (the game's sends; the draw code binds by these).
pub const MP_DEBRIEFING_PANEL: u32 = 0x1000_015d;
pub const MP_DEBRIEFING_PORTRAIT: u32 = 0x1000_0157;
pub const MP_DEBRIEFING_RANK: u32 = 0x1000_0156;
pub const MP_DEBRIEFING_NAME: u32 = 0x1000_0158;
pub const MP_DEBRIEFING_POINTS: u32 = 0x1000_0159;
pub const MP_DEBRIEFING_VICTORIES: u32 = 0x1000_0240;
pub const MP_DEBRIEFING_DEATHS: u32 = 0x1000_015a;
pub const MP_DEBRIEFING_TOTAL: u32 = 0x1000_015c;
pub const MP_DEBRIEFING_RESULT: u32 = 0x1000_023d;
/// The Bot Setup page's row titles in its own y order [L the menu-def's msg-0x18 b fields on page
/// 0x4000002c — see the row_label comment].
pub const MP_BOT_SETUP_LABELS: [u32; 8] = [0x295, 0x247, 0x232, 0x246, 0x15e, 0x1c6, 0x23a, 0x249];
/// The pages' headers [L the menu-def's header control (50,40,376×17) msg-0x18 b field per page;
/// the confirm 0x40000049 and debriefing 0x40000033 pages bind no static header].
pub const MP_JOIN_HEADER: u32 = 0x29e;
pub const MP_SCENARIO_HEADER: u32 = 0x2c3;
pub const MP_MAP_HEADER: u32 = 0x158;
pub const MP_SETUP_HEADER: u32 = 0x29e;
pub const MP_OPTIONS_HEADER: u32 = 0x2c4;
pub const MP_BOTS_HEADER: u32 = 0x294;
pub const MP_RULES_HEADER: u32 = 0x19b;
pub const MP_PLAYERMODS_HEADER: u32 = 0x19d;
pub const MP_ENVIROMODS_HEADER: u32 = 0x19e;
pub const MP_BOTSETUP_HEADER: u32 = 0x294;

/// One Join-Game panel's state [M mpjoin 0x2dee68 entry (4 × 0x10: +0x00 joined, +0x01 ready,
/// +0x04 team, +0x08 skin) and mp_stuff+0x360+slot·4 — the game's state values, kept verbatim:
/// 0 = "Press ~A to join" (0x1e8), 1 = "Choose Codename" (0x37b), 5 = joined (the codename
/// chosen; C_RBMPSTART then binds 0x39c "Player Ready")]. `codename` is the name the page puts
/// in MPSettings+slot·0x30 [M C_RBMPCNAME 0x20d448: the template default is "Player N" — Txt
/// 0x1c3 + sprintf "%s %d" @0x30d388 with slot+1 — and a saved row's codename otherwise].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MpJoinAgent {
    /// mp_stuff+0x360+slot·4: 0 / 1 / 5 (then P_MPSETUP's 2/3/4 continue the same cells).
    pub state: u32,
    /// mpjoin+slot·0x10 +0x00.
    pub joined: bool,
    /// mpjoin+slot·0x10 +0x01 — the "ready" flag [M C_RBMPSTART 0x20d048's state-5 arm].
    pub ready: bool,
    /// mpjoin+slot·0x10 +0x04 (0 Phoenix / 1 MI6; the game fills it on the setup page).
    pub team: u32,
    /// mpjoin+slot·0x10 +0x08 — the chosen character (mp_characters_small id).
    pub skin: u32,
    /// The codename row the ◀ ▶ list is on (the game's list control 0x1000022b's selection).
    pub codename_row: usize,
    /// The chosen codename (the MPSettings+slot·0x30 name).
    pub codename: String,
}
impl Default for MpJoinAgent {
    fn default() -> Self { MpJoinAgent { state: 0, joined: false, ready: false, team: 0, skin: 0, codename_row: 0, codename: String::new() } }
}

// ── net-online-lobby: the online session surface (docs/systems/net-online-lobby.md §3) ─────────
// The PS2 game has no online mode — the menu-def holds no network page and the couch route joins
// through per-pad messages [D; M P_MPJOIN 0x20ca00 msg 0x6a] — so this surface is port-only [S].
// The front end needs exactly this from the transport: 051's deterministic UDP lockstep session
// (std::net::UdpSocket, no crate downloads) implements the trait; the tests run a fake.

/// The link state the join flow reads off the session [S §3].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MpNetLink { Idle, Listening, Dialing, Connected, Refused, TimedOut, Lost }

/// Why a listen / connect refused [S §3].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MpNetError { BadAddress, Busy, Denied }

/// The join side's page state — what PAGE_MP_NETJOIN and PAGE_MP_LOBBY draw [S §2.2].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MpNetState {
    Idle, Dialing, Refused, TimedOut, InLobby,
    /// mp-online-failures: the dial reached a match in progress — the late-join handover runs
    /// (the app replays the host's log and drops the player into the match) [S].
    Joining,
}

/// One lobby agent as the session reports it: slot 0 = this machine's agent, slots 1..3 = the
/// remote panels 2-4 [S §3].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MpNetAgent {
    /// The lobby slot (0 = this machine's agent).
    pub slot: usize,
    /// The agent's lobby codename.
    pub codename: String,
    /// The agent's ready flag (the mirror shows 0x39c "Player Ready" / 0x1e9 [M mpjoin+0x01]).
    pub ready: bool,
}

/// The host's lobby choices as published — the words the mirror page shows [S §3]. The names
/// ride the shared tables (MP_SCENARIO_ROWS / MP_MAP_ROWS / MP_WEAPON_SETS), so only the words
/// cross the wire.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct MpNetChoices {
    /// MPSettings+0x1A4 — the scenario word [M C_SBMPSCEN's confirm store].
    pub scenario: u32,
    /// MPSettings+0x1A8 — the arena's level code [M C_SBMPMAP's confirm store].
    pub level: u32,
    /// MPSettings+0x1B4 — the weapon set 0..10 [M P_MPPLAYERMODS 0x2104d0:13].
    pub weapon_set: u32,
    /// MPSettings+0x1C4 — radar [M P_MPPLAYERMODS 0x2104d0:16].
    pub radar: u32,
    /// MPSettings+0x198 — friendly fire [M P_MPPLAYERMODS 0x2104d0:12].
    pub friendly_fire: u32,
    /// MPSettings+0x19C — the frag/points/lives limit [M P_MPRULES 0x20f790:13].
    pub frag_limit: i32,
    /// MPSettings+0x1A0 — the time limit in minutes, -1 = Unlimited [M P_MPRULES 0x20f790:12].
    pub time_limit: i32,
    /// The Player-Mods toggles (+0x1BC, +0x1C8) [M P_MPPLAYERMODS 0x2104d0:14-15].
    pub player_mods: [u32; 2],
    /// The Enviro-Mods rows (+0x1C0, +0x1B8, +0x1D4, +0x1D0, +0x1CC) [M P_MPENVIROMODS 0x210030].
    pub envmods: [u32; 5],
}

/// The online session the online front end drives. The front end holds any `Box<dyn MpSession>`
/// in [`FrontEnd::mp_session`] and never touches a socket; the real transport (051's
/// deterministic lockstep over `std::net::UdpSocket`) implements this [S §3].
pub trait MpSession {
    /// Drive the transport once per menu tick (sockets, handshakes, keepalives).
    fn poll(&mut self);
    /// The link state the join flow reads.
    fn link(&self) -> MpNetLink;
    /// Host: bind the UDP port. `Err(Busy)` = the port could not be taken.
    fn listen(&mut self, port: u16) -> Result<(), MpNetError>;
    /// Client: begin the handshake to "host:port" — the poll turns it into
    /// Connected / Refused / TimedOut.
    fn connect(&mut self, addr: &str) -> Result<(), MpNetError>;
    /// The lobby's agents: slot 0 = this machine's agent, slots 1..3 = the remote panels.
    /// Owned — the lobby is at most four entries (the fake's RefCell cannot hand out a slice).
    fn agents(&self) -> Vec<MpNetAgent>;
    /// The host's last published choices (None until one arrives).
    fn host_choices(&self) -> Option<MpNetChoices>;
    /// Host: push the current choices (the mirror reads them through [`MpSession::host_choices`]).
    fn publish_choices(&mut self, c: &MpNetChoices);
    /// Host: start the match with these settings (clients see it through
    /// [`MpSession::match_started`]).
    fn start_match(&mut self, s: &nf_game::mp::MpSettings);
    /// The match-start settings once the host started (both roles read this).
    fn match_started(&self) -> Option<nf_game::mp::MpSettings>;
    /// Tell the session this machine's lobby codename.
    fn set_codename(&mut self, name: &str);
    /// This machine's lobby slot, host-relative: 0 = the host, 1..3 = the clients
    /// [mp-lobby-one-screen; the lobby model's own-row edits carry it]. Default 0 (the host).
    fn local_slot(&self) -> usize { 0 }
    /// mp-lobby-one-screen: the host's last published one-screen lobby snapshot (the client
    /// reads it; None until one arrives) [S docs/systems/net-online-lobby.md §6.4].
    fn lobby_state(&self) -> Option<nf_net::LobbyState> { None }
    /// mp-lobby-one-screen: the host pushes the whole snapshot on change (the publish-diff
    /// pattern the choices tunnel already rides) [S §6.4].
    fn publish_lobby(&mut self, _s: &nf_net::LobbyState) {}
    /// mp-lobby-one-screen: a client pushes one own-row edit to the host [S §6.4].
    fn push_row_edit(&mut self, _e: &nf_net::LobbyEdit) {}
    /// mp-lobby-one-screen: the host drains one arrived client edit (None when none) [S §6.4].
    fn take_row_edit(&mut self) -> Option<nf_net::LobbyEdit> { None }
    /// Close cleanly (Back / cancel / the match handover's end).
    fn close(&mut self);
    /// mp-online-failures: the dial reached a match already in progress — the host is serving
    /// the late-join handover (the join page shows "joining"; no lobby will come). Default false.
    fn joining_match(&self) -> bool { false }
    /// net-p2p: the internet reachability lines for the online pages (None: not probing — the
    /// fakes, LAN-only builds) [S docs/systems/net-p2p.md §4].
    fn reach(&self) -> Option<MpReach> { None }
    /// net-p2p: the host pasted a joiner's code — punch toward it. False when it did not decode.
    fn expect_peer(&mut self, _code: &str) -> bool { false }
    /// net-lobby-list: browse the LAN's open lobbies while the Join Online page is up (on) / stop.
    fn browse(&mut self, _on: bool) {}
    /// net-lobby-list: the listed lobbies now.
    fn browse_rows(&self) -> Vec<MpLobbyRow> { Vec::new() }
    /// net-lobby-list: what this host advertises (name, arena, scenario, joined players).
    fn set_lobby(&mut self, _name: &str, _level: u32, _scenario: u32, _players: u8) {}
    /// net-short-codes: the code the lobby shows — the server's 4-character one while it keeps
    /// answering, else the long self-contained code (what `MpReach.code` carries) [S
    /// docs/systems/net-short-codes.md]. Default None (the fakes show nothing).
    fn join_code_display(&self) -> Option<String> { None }
    /// net-short-codes: the joiner's short-code status line for the join page ("Looking up
    /// ABCD...", "Code ABCD was not found...", ...) — None when there is nothing to say [S].
    fn join_code_note(&self) -> Option<String> { None }
    /// net-cloud-lobby: the public-lobby list rows now (the page refreshes every 5 s while it is
    /// open through `browse`; empty when the service is off) [S docs/systems/net-cloud-lobby.md].
    fn cloud_lobbies(&self) -> Vec<MpCloudLobby> { Vec::new() }
    /// net-cloud-lobby: the host's public/private flag (public lists, private is code only;
    /// lobbies are public by default) [S].
    fn public_lobby(&self) -> bool { true }
    /// net-cloud-lobby: the host flips the public/private toggle [S].
    fn set_public_lobby(&mut self, _public: bool) {}
}

/// net-cloud-lobby: one row of the Join Online page's Public lobbies list (the cloud service's
/// live public lobbies; display fields only — the address comes from the code lookup) [S
/// docs/systems/net-cloud-lobby.md].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MpCloudLobby {
    /// The lobby's 4-character join code (choosing the row joins by it).
    pub code: String,
    pub name: String,
    /// The arena's level code (the draw maps it to the arena name).
    pub level: u32,
    pub scenario: u32,
    pub players: u8,
    pub max_players: u8,
}

/// net-lobby-list: one row of the Join Online page's lobby list [S docs/systems/net-lobby-list.md].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MpLobbyRow {
    pub name: String,
    pub host: String,
    pub level: u32,
    pub scenario: u32,
    pub players: u8,
    pub max_players: u8,
    pub in_progress: bool,
    pub ping_ms: u32,
    /// Same protocol + build (the HELLO gate would accept it).
    pub joinable: bool,
    /// "a.b.c.d:port" to dial.
    pub addr: String,
}

/// net-p2p: what the online pages show about internet play [S docs/systems/net-p2p.md §4].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MpReach {
    /// True on the host, false on a joiner.
    pub hosting: bool,
    /// One status line ("Internet: open (UPnP)", "Opening the port...", ...).
    pub state: String,
    /// Host: the join code friends type (Ctrl+C copies it).
    pub code: Option<String>,
    /// Joiner: this machine's own code, for a host that has to punch (Ctrl+C copies it).
    pub my_code: Option<String>,
    /// Small print (why mapping failed, what to do next).
    pub note: String,
}

/// The join timeout: 600 menu ticks = 10 s at the fixed 60 Hz [S §2.2].
pub const MP_NET_TIMEOUT_TICKS: u32 = 600;

/// net-short-codes: what the join box accepts, for its hint line — `mpnet::join_accepted_forms`
/// returns this [S docs/systems/net-short-codes.md].
pub const JOIN_ACCEPTED_FORMS: &str = "a 4-character code, IP:PORT, or a 16-symbol join code";

/// net-short-codes: the accepted-forms getter the draw code reads [S].
pub fn join_accepted_forms() -> &'static str {
    JOIN_ACCEPTED_FORMS
}

/// The address gate: "host:port" with host = 1-4 dot-separated digit parts each ≤ 255 and port =
/// 1..65535 [S §2.2 — the typed set is digits, dots, colon (the task's own list); no hostnames].
/// This PC's LAN address — the source address the OS would pick to reach the internet. A UDP
/// `connect` sends nothing; it only resolves the route. None when there is no network.
pub fn local_ip() -> Option<String> {
    let s = std::net::UdpSocket::bind("0.0.0.0:0").ok()?;
    s.connect("192.0.2.1:9").ok()?;
    let ip = s.local_addr().ok()?.ip();
    if ip.is_unspecified() { None } else { Some(ip.to_string()) }
}

pub fn mp_net_addr_ok(addr: &str) -> bool {
    let Some((host, port)) = addr.split_once(':') else { return false; };
    if host.is_empty() || port.is_empty() { return false; }
    let parts: Vec<&str> = host.split('.').collect();
    if parts.len() > 4 { return false; }
    parts.iter().all(|p| !p.is_empty() && p.len() <= 3 && p.chars().all(|c| c.is_ascii_digit())
        && p.parse::<u16>().map_or(false, |v| v <= 255))
        && port.chars().all(|c| c.is_ascii_digit())
        && port.parse::<u32>().map_or(false, |v| (1..=65535).contains(&v))
}

/// One bot's 0x12-byte config record — `mpbots` 0x2deea8's records at +2+slot·0x12 (= 0x2DEEAA in
/// the game) [M the record layout from mp-bots-data: +0x0E enabled, +0x0F team, +0x10 character,
/// +0x11 dirty; the stats the Bot Setup page edits are the record's +0x00..0xC view of
/// `default_bot_stats` 0x26D2F0]. Fresh records carry the game's msg-0x51 defaults (characters
/// 6/7/8/9 for slots 0-3 [M C_SBMPOPTIONS 0x20e818's init]) and enabled = 0.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MpBot {
    /// record+0x00: aggression ("Skill" — Poor→8 / Average→5 / Good→3 / Very Good→1 [M
    /// P_MPBOTSETUP 0x211270:49-59]).
    pub skill: i32,
    /// record+0x02 (u16): aim (Normal→2 / High→3 / Very High→4 [M :60-68]).
    pub aim: i32,
    /// record+0x04 (u16): hit points 50..300 [M :69-80].
    pub hit_points: i32,
    /// record+0x06: speed (Slow→0 / Normal→1 / Fast→2 [M :81-89]).
    pub speed: i32,
    /// record+0x07: recovery 1 (50..200) [M :117-126].
    pub recovery1: i32,
    /// record+0x08: recovery 2 (50..200) [M :127-135].
    pub recovery2: i32,
    /// record+0x0B: the trait (None→0; MI6: Collector 1/Guardian 2/Team Player 3/Judge 4; Phoenix:
    /// Berserker 5/Greedy 6/Vengeful 7/Assassin 8 [M :90-116]).
    pub trait_id: i32,
    /// record+0x0E: enabled.
    pub enabled: bool,
    /// record+0x0F: the team — `Menu_IsBotGood(char)` (the preset's +0x09 side byte == 0) [M
    /// C_SBMPBTCHOOSE 0x210f08:26-33].
    pub team_mi6: bool,
    /// record+0x10: the character (the mp_characters row id = the default_bot_stats preset).
    pub character: u32,
    /// record+0x11: dirty — the stats were hand-edited [M C_SBMPBTCHOOSE's nav resets them from
    /// the preset only when !dirty].
    pub dirty: bool,
}
impl MpBot {
    /// A fresh record: the game's defaults for `slot` — character 6/7/8/9, enabled = 0, stats from
    /// the character's preset [M the msg-0x51 init + BOT_getDefaultStats]. The team byte +0x0F is
    /// 0 = Phoenix: the init writes only the characters (+0x10) [M C_SBMPOPTIONS 0x20e818:26-31]
    /// and the records ship zeroed [D ACTION.ELF .data 0x2deeaa..0x2def01]; the start check reads
    /// +0x0F != 0 as MI6 [M :72-80]. This was `!side`, which put the four default Phoenix
    /// characters on MI6.
    pub fn fresh(slot: usize) -> Self {
        let character = 6 + slot as u32;   // [M DAT_002deeba=6, 0x2deecc=7, 0x2deede=8, 0x2deef0=9]
        let (skill, aim, hp, speed, r1, r2, trait_id) = Self::preset(character as usize);
        MpBot { skill, aim, hit_points: hp, speed, recovery1: r1, recovery2: r2, trait_id, enabled: false, team_mi6: false, character, dirty: false }
    }
    /// `default_bot_stats` @0x26D2F0's stats for a preset — (aggr, aim, HP, speed, rec1, rec2,
    /// trait) [L the table dump 2026-10-15, verified by mp_menu_lists_live.rs; weapon class +0x0A
    /// is preset-only — no menu edits it (P_MPBOTSETUP has no row for it)]. The port needs the
    /// presets the SETUP page can reset to; only the side (+0x09, in MP_CHARACTER_SIDE_MI6) and
    /// these seven come through the menu.
    pub fn preset(character: usize) -> (i32, i32, i32, i32, i32, i32, i32) {
        //        skill aim hp  spd r1  r2  trait
        const T: [(i32, i32, i32, i32, i32, i32, i32); 29] = [
            (1, 4, 150, 2, 150, 50, 0),   // Bond
            (5, 2, 100, 1, 100, 100, 6),  // Drake
            (3, 3, 150, 1, 100, 50, 7),   // Rook
            (3, 3, 100, 1, 150, 100, 0),  // Kiko
            (3, 3, 100, 1, 125, 100, 2),  // Alura
            (5, 2, 100, 1, 100, 100, 3),  // Dominique
            (8, 2, 100, 1, 100, 100, 0),  // Snow Guard
            (3, 3, 125, 1, 125, 75, 0),   // Black Ops
            (5, 2, 100, 1, 100, 100, 5),  // Yakuza
            (3, 3, 150, 1, 125, 75, 0),   // Phoenix Commando
            (3, 2, 100, 1, 100, 100, 0),  // Phoenix Soldier
            (3, 3, 200, 2, 150, 50, 8),   // Ninja
            (1, 4, 150, 2, 150, 50, 0),   // Bond Tux
            (5, 2, 100, 1, 100, 100, 6),  // Drake Suit
            (1, 4, 150, 2, 150, 50, 0),   // Bond Spacesuit
            (5, 3, 100, 1, 100, 100, 6),  // Goldfinger
            (3, 4, 250, 1, 100, 50, 7),   // Renard
            (1, 4, 150, 1, 150, 100, 8),  // Scaramanga
            (5, 2, 100, 1, 100, 100, 1),  // Pussy Galore
            (5, 2, 100, 1, 100, 100, 3),  // Christmas Jones
            (3, 3, 200, 2, 200, 50, 4),   // Wai Lin
            (3, 4, 200, 1, 125, 75, 0),   // Xenia Onatopp
            (3, 3, 150, 2, 200, 50, 8),   // May Day
            (5, 2, 100, 1, 100, 100, 0),  // Elektra King
            (8, 3, 300, 0, 50, 200, 0),   // Jaws
            (5, 2, 150, 2, 150, 100, 0),  // Baron Samedi
            (3, 3, 150, 1, 100, 150, 0),  // Oddjob
            (3, 3, 100, 2, 125, 75, 0),   // Nick Nack
            (3, 4, 150, 1, 125, 75, 6),   // Max Zorin
        ];
        T[character.min(T.len() - 1)]
    }
    /// The 0x12-byte `mpbots` record this menu row stands for — the bytes `MP_Start` 0x183a50 /
    /// `BOT_init` 0x1249e8 read [M the BotRecord layout]: the character's `default_bot_stats` row
    /// (the menu-less bytes: +0x09 side, +0x0A weapon class, +0x0C flags, +0x0D editable) with the
    /// seven menu stats over it, then +0x0E enabled, +0x0F team (1 = MI6), +0x10 character, +0x11
    /// dirty [M P_MPBOTSETUP 0x211270:17-135's stores; C_SBMPBTCHOOSE 0x210f08:26-43].
    pub fn record(&self) -> nf_game::mp::bots::BotRecord {
        let ch = (self.character as usize).min(nf_game::mp::bots::DEFAULT_BOT_STATS_COUNT - 1);
        let mut r = [0u8; nf_game::mp::bots::BOT_RECORD_SIZE];
        r[..0x0E].copy_from_slice(&nf_game::mp::bots::DEFAULT_BOT_STATS[ch].0);
        r[0x00] = self.skill.clamp(0, 255) as u8;
        r[0x02..0x04].copy_from_slice(&(self.aim.clamp(0, 0xffff) as u16).to_le_bytes());
        r[0x04..0x06].copy_from_slice(&(self.hit_points.clamp(0, 0xffff) as u16).to_le_bytes());
        r[0x06] = self.speed.clamp(0, 255) as u8;
        r[0x07] = self.recovery1.clamp(0, 255) as u8;
        r[0x08] = self.recovery2.clamp(0, 255) as u8;
        r[0x0B] = self.trait_id.clamp(0, 255) as u8;
        r[0x0E] = self.enabled as u8;
        r[0x0F] = self.team_mi6 as u8;
        r[0x10] = ch as u8;
        r[0x11] = self.dirty as u8;
        nf_game::mp::bots::BotRecord(r)
    }
    /// The presets' stats-editable flag (+0x0D = 1 for characters 0-14) [M P_MPBOTSETUP
    /// 0x211270:23-48 locks the stat rows for character >= 0x0F].
    pub fn stats_editable(character: u32) -> bool { character < 15 }
}


/// The end-of-mission outcome the results page shows [M P_NFRESULTS is reached with +0x1c = 0x40000036
/// from Mission_Update; P_ENDMISSION renders the stats pane 0x100001a4].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome { Complete, Failed }

/// Mission-end stats for the results screen [S — P_NFRESULTS 0x208e78 renders the stats; the fields
/// the port tracks are the player state's own counters].
#[derive(Clone, Debug, Default)]
pub struct Stats { pub shots_fired: u32, pub shots_hit: u32, pub accuracy_pct: u32, pub time_s: u32,
    /// bonus-007: the pause SCORE tab's live counters, synced by the host from the running Sim's
    /// progress layer — `PlrMissionStats` +0x20 (Bond moves), +0x0C (dispatched), +0x10 (subdued),
    /// +0x14 (surrendered), +0x24 (the 007 bonus pickups) [M docs/fields/player-stats.md].
    pub bond_moves: u32,
    pub dispatched: u32,
    pub subdued: u32,
    pub surrendered: u32,
    pub bonus_pickups: u32,
    /// `PlrMissionStats` +0x1C as the row-6 value (`fptoui`): the pause SCORE tab's Health
    /// Remaining current column [M C_GCPAUSE_Handler 0x204408 — row+0x80 → cell 0x80001].
    pub health: u32 }

/// The results page's fields, built on page enter from the live progress layer — P_NFRESULTS
/// 0x208e78 case 0x4c: `PlrStat_GetScore(0)` (the commit), the medal compare of the last score
/// (ScoringTable+0x34) against the thresholds (+0x4 bronze .. +0x10 platinum), `SeparateNumber`
/// for the two numbers, and `Menu_SetLevelBonus(GameState+0x48, medal, 0)` [M :77-169].
#[derive(Clone, Debug, Default)]
pub struct ResultsFields {
    /// The score line's number: ScoringTable+0x34 (the last score) [M :96].
    pub score: u32,
    /// The target line's number: the threshold ABOVE the score — the medal just missed's own
    /// threshold, platinum shows its own [M :104-136].
    pub target: u32,
    /// The target line's label [M :108/115/123/131/139 — 0x2cc platinum .. 0x2cf bronze].
    pub target_label: u32,
    /// The medal name label [M :138/130/122/114 — 0x2c7 platinum, 0x2c8 gold, 0x2c9 silver,
    /// 0x2ca bronze]; 0x10001fd composes the no-medal line [M :144-154].
    pub medal_label: u32,
    /// The medal plate's final text: the bound medal name, or the composed no-medal line.
    pub medal_text: String,
    /// The emblem texture the photo control shows [M :109/116/124/132/139 — msg 0x24 into
    /// 0x10000166: 0x300013d bronze, 0x300013e gold, 0x300013f platinum, 0x300019a none].
    pub emblem: u32,
    /// The awarded medal counter (1 bronze .. 4 platinum, 5 none) — Menu_SetLevelBonus's medal
    /// [M :169].
    pub medal: u32,
}

/// One tier's line of the 007 Bonus page: whether the tier's reward is EARNED (`Menu_HasMedal`
/// 0x202580 — the bonus bit [M 0x1ffe98:20-29]) and the label/texture the entry's data carries
/// ([L] REWARD_TEXT in nf-game::progress). Tier 1..4 = the RewardsTable descriptors 1..4.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RewardLine {
    /// The tier's reward bit stands (`Menu_HasMedal(level, tier, 0)`).
    pub has: bool,
    /// The tier's label id (entry +0x18+4·tier [L]; `Txt_BindLabel` id).
    pub label: u32,
    /// The tier's texture hash (entry +0x2c+4·tier [L]; a 0x03xxxxxx sprite hash, msg 0x24 into
    /// control 0x100001cf [M 0x209670:23]).
    pub texture: u32,
}

/// The 007 Bonus page's fields [M P_NFBONUS_Handler 0x209670 case 0x4c]: the four tier lines of
/// `Menu_GetLevelBonuses(GameState+0x48)` 0x1ffe98 and the page's composed text — line 1's label
/// first, then tiers 4, 3, 2 appended with the separator between each [M 0x209670:22-41].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BonusFields {
    /// The level the page reads (GameState+0x48 at the results [M 0x209670:14]).
    pub level: u32,
    /// The four tier lines, indexed `[tier - 1]` [M 0x1ffe98:20-29].
    pub lines: [RewardLine; 4],
    /// The page's own texture (tier 1's, sent to 0x100001cf when the tier-1 line stands [M
    /// 0x209670:22-26]).
    pub texture: Option<u32>,
    /// The composed text as label ids in send order: tier 1, then tiers 4, 3, 2 — only the tiers
    /// whose line stands [M 0x209670:22-41; the game concatenates the bound strings with the
    /// 0x34d048 separator]. Empty when no line stands (the game then sends no text [M :16-17]).
    pub text_labels: Vec<u32>,
    /// Whether the game sends the text at all — `DAT_002e1c2c` (the new-reward flag) gates it [M
    /// 0x209670:16-43].
    pub has_text: bool,
}

// ── memcard-save-flow: the card-flow machine (docs/systems/memcard-save-flow.md) ─────────────
// The game runs every save/delete/load through one message machine: page handlers set a mode
// and call Menu_UpdateMessageBox 0x1f7de8, whose LS_* ops drive HandlePS2CardState 0x110b98's
// MemCard_* states, whose message ids PS2_DoCardFlow 0x217bd8 renders as the dialog page's
// text + buttons. The port keeps the ids and the shape, narrowed to what a file save can mean
// (§4 of the doc: no card-hardware states — a directory of files has no "unformatted").
// Beneath those states the game's mcman SDK sync — `sceMcSync` 0x2285e8 (jal'd from the
// `MemCard_*` states at 0x10f4c4/0x11019c/0x110338/0x110650/0x110888/0x110c24 [M ELF jal scan])
// → `mcDelayThread` 0x2285a0 (jal at 0x228650, SetAlarm/sleep/wait) → `mcHearAlarm` 0x228578
// (the alarm callback, registered via the immediate at 0x2285ac [M]) — is IOP thread glue this
// flow machine replaces with plain polling of the save directory [M unported-misc-7].
// IOP wake glue this machine replaces (unported-misc-10): `iWakeupThread` 0x23c698 is jal'd by
// `mcHearAlarm` 0x228578 (the IOP mcman alarm the polling flow replaces — misc-7) and by
// `_request_call` 0x23e2c0 (SIF cmd 0xa handler, registered by `sceSifInitRpc` 0x23dcc8 —
// docs/systems/ps2-sdk-glue.md § boot); the port has no IOP threads to wake — the flow polls.

/// The card-flow messages — `DAT_002462d4` in PS2_DoCardFlow 0x217bd8's switch [M :76-152].
/// Only the ids the port's machine can reach are variants; `label`/`buttons` cover the table.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CardMsg {
    /// 4 — Txt 0x27d "This codename already exists. Would you like to overwrite it?"
    /// [M ASK_OVERWRITE 0x10ee38].
    AskOverwrite,
    /// 3 — Txt 0x26a "Insufficient space on memory card … NightFire requires %dKB of free
    /// space to save data." — the port shows it when the OS reports the write failed for lack
    /// of storage (`io::ErrorKind::StorageFull`), the file-save analogue of the game's free-
    /// space check [M CHECK_FREE_SPACE 0x10ef00; docs/systems/memcard-save-flow.md §4].
    CardFull,
    /// 5 — Txt 0x26d "Save failed! Check memory card (8MB)(for PlayStation®2) in MEMORY CARD
    /// slot %s and please try again." [M SAVEERROR 0x10f2d8].
    SaveFailed,
    /// 7 — Txt 0x273 "Load failed! Check memory card … and please try again." [M LOADERROR
    /// 0x10f138; the port surfaces it from the codename load's failures].
    LoadFailed,
    /// 9 — Txt 0x26c "Saving data. Do not remove memory card (8MB)(for PlayStation®2) in
    /// MEMORY CARD slot %s, reset, or switch off the console." [M CREATE_DIR 0x10f4a8 +
    /// SAVE_DATA's write phases 0x10fa08 sub-8..0xe].
    Saving,
    /// 0xc — Txt 0x3e6 "Deleting data. Do not remove memory card …" [M DELETE_DATA 0x110320
    /// sub-5..].
    Deleting,
    /// 0xd — Txt 0x3e5 "Are you sure you want to delete this codename?" [M ASK_DELETE
    /// 0x10ec98].
    AskDelete,
    /// 0xe — Txt 0x3e7 "Delete failed! Check memory card … and please try again." [M
    /// DELETE_ERROR 0x10f068].
    DeleteFailed,
}

impl CardMsg {
    /// The flow-state value (`DAT_002462d4`) [M 0x217bd8's case table].
    pub fn id(self) -> u32 {
        match self {
            CardMsg::AskOverwrite => 4,
            CardMsg::CardFull => 3,
            CardMsg::SaveFailed => 5,
            CardMsg::LoadFailed => 7,
            CardMsg::Saving => 9,
            CardMsg::Deleting => 0xc,
            CardMsg::AskDelete => 0xd,
            CardMsg::DeleteFailed => 0xe,
        }
    }
    /// The Txt label `PS2_DoCardFlow` binds for the id [M 0x217bd8:76-152; the strings are
    /// USATxt.dat [D], pinned by memcard_save_flow.rs against the disc].
    pub fn label(self) -> u32 {
        match self {
            CardMsg::AskOverwrite => 0x27d,
            CardMsg::CardFull => 0x26a,
            CardMsg::SaveFailed => 0x26d,
            CardMsg::LoadFailed => 0x273,
            CardMsg::Saving => 0x26c,
            CardMsg::Deleting => 0x3e6,
            CardMsg::AskDelete => 0x3e5,
            CardMsg::DeleteFailed => 0x3e7,
        }
    }
    /// The dialog buttons `PS2CardFlow` 0x2462d0 carries while the message stands — 0 for the
    /// progress messages (no buttons) [M the setting MemCard_* functions].
    pub fn buttons(self) -> u32 {
        match self {
            CardMsg::AskOverwrite => BTN_YES | BTN_CANCEL,       // 0x6 [M 0x10ee38]
            CardMsg::CardFull => BTN_OK,                          // 0x1 [M 0x10ef00 PS2CardFlow = 1]
            CardMsg::SaveFailed | CardMsg::LoadFailed => BTN_RETRY | BTN_CANCEL, // 0xc
            CardMsg::Saving | CardMsg::Deleting => 0,            // progress [M 0x10fa08 sub-8..]
            CardMsg::AskDelete => BTN_DELETE | BTN_CANCEL,       // 0x24 [M 0x10ec98]
            CardMsg::DeleteFailed => BTN_RETRY | BTN_CANCEL,     // 0xc [M 0x10f068]
        }
    }
}

/// The dialog buttons — `PS2CardFlow`'s bit mask; the pressed button's value IS its bit
/// (`DAT_002462da` == 1/2/4/8/0x10/0x20 across the MemCard_* states) [M 0x217bd8:178-207
/// binds the labels 0x3ce/0x3cf/0x3cd/0x3d0/0x3d1/0x3d2 onto the bits; the answer tests e.g.
/// 0x10ec98's `== 0x20`, 0x10ee38's `== 2`, 0x10e858's `== 8/4`].
pub const BTN_OK: u32 = 0x1;
pub const BTN_YES: u32 = 0x2;
pub const BTN_CANCEL: u32 = 0x4;
pub const BTN_RETRY: u32 = 0x8;
pub const BTN_FORMAT: u32 = 0x10;
pub const BTN_DELETE: u32 = 0x20;

/// The flow's phase — the port's narrowing of `Save_State`/`Load_State` 0x30cf16/0x30cf14 and
/// the MemCard_* sub-states [M 0x1ce0c0: 0 idle → 2 running → 7 success / 8 failure].
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CardState {
    /// No operation (DAT_002462d4 = 0, no message) [M 0x217bd8 case 0].
    Idle,
    /// A question is up: the overwrite or the delete confirm (the askers set DAT_002462d9 and
    /// wait for `card_answer`) [M ASK_OVERWRITE 0x10ee38 / ASK_DELETE 0x10ec98].
    Ask,
    /// The write/delete is running under its progress message (no buttons) [M SAVE_DATA's
    /// write phases / DELETE_DATA's walk].
    Run,
    /// The op failed and the error dialog is up with Retry+Cancel [M SAVEERROR 0x10f2d8 /
    /// DELETE_ERROR 0x10f068].
    Error,
}

/// The port's card flow. State + messages live on `FrontEnd.card`; the file IO stays in the
/// Profile API (the host's memory card — `fix-save-profile`), driven by [`FrontEnd::card_tick`]
/// the way `HandlePS2CardState` is driven per frame on PS2 [M 0x110b98].
#[derive(Clone, Debug)]
pub struct CardFlow {
    pub state: CardState,
    /// The message on the box — None while nothing shows [M DAT_002462d4 = 0].
    pub msg: Option<CardMsg>,
    /// The button mask while a dialog stands (0 = progress) [M PS2CardFlow].
    pub buttons: u32,
    /// A dialog is up and [`FrontEnd::card_answer`] is expected [M DAT_002462d9].
    pub awaiting: bool,
    /// The codename the op runs under (the name buffer 0x2e1ae8 [M 0x1f7de8:19/28]).
    pub name: String,
    /// MENU_LS+0x3b — the flow ended with an error [M 0x217bd8:45].
    pub failed: bool,
    /// The completed ops — the tests' "writes once" counter [M PS2SaveGameFine's per-op verify
    /// is the game's own once-check 0x10fa08 sub-0x10].
    pub ops_done: u32,
    /// MENU_LS+8: the page-change message the trigger queued, applied on completion [M
    /// 0x217bd8:62-64 sends `param_3[2]`; codename create queues 0x4000001d 0x213a98:58].
    pub pending_page: Option<u32>,
    /// The create payload awaiting the overwrite answer: (name, reserved) — P_CNNAME's box 4
    /// arms it [M 0x213790:62-76].
    pending_create: Option<(String, Vec<String>)>,
    /// The delete payload awaiting the confirm: (name, row) [M C_SBCNSELECT 0x212f58 case 0x5e].
    pending_delete: Option<(String, usize)>,
    /// The codename load awaiting the LOADERROR Retry: (row, edit-wheel mode) [M LOADERROR
    /// 0x10f138's `== 8` arm re-runs the load].
    pending_load: Option<(usize, bool)>,
}

impl Default for CardFlow {
    fn default() -> Self {
        CardFlow {
            state: CardState::Idle,
            msg: None,
            buttons: 0,
            awaiting: false,
            name: String::new(),
            failed: false,
            ops_done: 0,
            pending_page: None,
            pending_create: None,
            pending_delete: None,
            pending_load: None,
        }
    }
}

/// The front end: which page is up, the cursor, and the flow machine it drives.
/// Port convenience (every level unlocked): the window sets this at start
/// (on by default, `--locked` keeps the game's progression) and every `FrontEnd` it creates — the boot,
/// the pause, the quit, the MP debriefing — opens every mission. Tests never set it [S port choice].
pub static UNLOCK_ALL: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub struct FrontEnd {
    pub flow: GameFlow,
    pub page: Page,
    pub cursor: usize,
    pub mission: usize,
    pub difficulty: usize,
    /// The attract timer: the game counts input-less frames and switches to attract at 0xa8c = 2700
    /// [M 0x20a408/0x20a7b0 `Menu_GetNoInputCount() == 0xa8c`]. attract-mode: the timeout now fires
    /// — see [`Self::attract_open`] / [`Self::attract_movie_finished`] and
    /// docs/systems/attract-mode.md.
    pub no_input_frames: u32,
    pub press_start_on: bool,
    pub outcome: Outcome,
    pub stats: Stats,
    /// The level the front end wants the host to load next (set together with a MAPLOAD push).
    pub requested_level: Option<u32>,
    /// difficulty-effects: the difficulty page's confirm, as the game's 1-based difficulty
    /// value (`C_SBNFDFCTY` 0x216ca8:15 stores `difficulty[idx*0x18+0xc]` — 1/2/3 — into
    /// GameState+0x28 at pick time, kept across loads).
    pub requested_difficulty: Option<u32>,
    /// The pause page's quit confirm: the game swaps the row text and only quits on the second
    /// choose (`state_quit_166` [M C_GCPAUSE_Handler 0x204408:210-220]). RESTART confirms the same
    /// way (the same YES/NO list, text 0x1ff [M 0x204408's msg-0x4b d1=6 cases bind 0x1ff/0x200 and
    /// `state_quit_166` picks the arm]).
    pub confirming_quit: bool,
    /// The pause page's RESTART confirm (the same YES/NO box; text 0x1ff "RESTART: ARE YOU SURE?"
    /// [M 0x204408 msg 0x4b case 1]).
    pub confirming_restart: bool,
    /// The YES/NO list's row: starts on NO (the page data's initial selection m0x1d:1 [L page
    /// 0x4000004b control d1=0xd; the game re-sends msg 0x1d=1 on every open [M 0x204408:181/204]).
    pub confirm_sel: usize,
    /// The pause page's tab: 0 MISSION / 1 OBJECTIVES / 2 CONTROLS / 3 SCORE [L page 0x4000004b's
    /// four type-1 controls LBL 0x167/0x176/0x168/0x169].
    /// The codename page's "Play without saving" confirm box [M the page's plate control
    /// 0x100001f2 (50,301,540×113) and the CANCEL/CONFIRM pattern of the other pages' boxes].
    pub confirming_default_profile: bool,
    /// `menu_unlock_everything` 0x30d2a7 — the dev unlock [M 0x20b8d8:18]. The host sets it with
    /// `--unlock-all` so every page can be rendered.
    pub unlock_all: bool,
    /// fe-audit 1019: the manager's page stack, as far as the port's routes need it. A manager
    /// msg 0x44 whose b arg has bit 0 clear PUSHES {current page, current cursor} before the
    /// switch [M 0x21c858 case 0x44: `uStack_b0 = (b^1)&1` → `Stack_Push(manager+0xa8, …)`];
    /// b bit 0 set navigates without pushing (and b&4 clears the whole stack when the target is
    /// MAIN 0x40000002 [M 0x21c858's `if (param_3 == 0x40000002)` arm]). Back (0x5f) pops the
    /// top and reopens that page with its saved cursor [M 0x21c858:588-600]. The port records
    /// only the pushes its routes make — every other Back arm stays the hardcoded [S] it was.
    /// The stack dies with the manager: the mission pick deletes it [M C_SBNFMAP 0x20b8d8 0x4b's
    /// MenuManager_Delete] and every front-end reload recreates it [M 0x1d6360:160-163].
    pub back_stack: Vec<(Page, usize)>,
    /// sp_level[i]+0x10 — which campaign rows are unlocked [M 0x2df2e0 layout]. A fresh profile has
    /// row 0 only [S]; completing row *i* unlocks *i+1* [M Menu_SetLevelBonus 0x1ffa10:63-65].
    pub unlocked: [bool; 12],
    /// The pause page's resume choice: the host closes the menu when this is set.
    pub closed: bool,
    /// An intro run is up: the boot P_INTRO logos (`start_boot_intro`, until the title opens) or
    /// START's P_PARISENUM → P_ESTHERO run (until Main opens) [M 0x209e88, 0x20a648, 0x20a060].
    /// The page is the run's own page meanwhile, never Main. The overlay draws the movie
    /// fullscreen (the intro pages have no controls); Confirm is the skip, honoured only past
    /// P_ESTHERO's grace (`intro_skippable` / `intro_ticks`).
    pub intro_playing: bool,
    /// Which of [`INTRO_MOVIES`] is up [M 0x209e88's `movie_283` counter: 1 → 0x07370048,
    /// 2 → 0x07380048, then the page change].
    pub intro_index: usize,
    /// boot-flow: which movie list the run plays — [`INTRO_MOVIES`] at boot (P_INTRO) or the one-movie
    /// [`ESTHERO_MOVIE`] list after START (P_ESTHERO) — and the page the run's end lands on.
    pub intro_list: &'static [u32],
    pub intro_end: Page,
    /// Ticks since the current intro movie started — the grace DAT_002e1c4c = 0xb4 counts down
    /// per menu tick [M 0x20a060:17, Menu_UpdateMovieCounter 0x215970].
    pub intro_ticks: u32,
    /// fix-menu-movies2: the page's aux backdrop movie has a live frame on the ONE movie plane
    /// (fix-movie-playback's `movie_tex`) this frame — the overlay then draws no dark plate (the
    /// plane IS the backdrop, under these quads); without it the plate stands in (the pre-movies
    /// look, and every image without movie data). The host sets it per frame.
    pub backdrop_live: bool,
    /// The pause page's tab: 0 MISSION / 1 OBJECTIVES / 2 CONTROLS / 3 SCORE [L page 0x4000004b's
    /// four type-1 controls LBL 0x167/0x176/0x168/0x169].
    pub pause_tab: usize,
    /// objective-hints: one OBJECTIVES row — the game's OBJ_STATE as the populate uses it: the
    /// row text label (record+0x00), the ✕ hint box's label (record+0x08, 0xffffffff = none —
    /// the VIEW applies the 0x31d fallback [M C_GCPAUSE_Handler 0x204408 0x205bd0-0x205bdc]), and
    /// the ~J/~I marker (state 4 = done [M 0x204408:251-271; the strings .rodata 0x30d2e0/0x30d2e8]).
    pub pause_objectives: Vec<PauseObjective>,
    /// objective-hints: control 8's selected row — starts at the LAST row on every tab entry
    /// (the populate's msg 0x1d = numVis−1 [M 0x204408 0x204840-0x204850]) and moves with ~V.
    pub pause_objectives_sel: usize,
    /// Each OBJECTIVES row's line count as last drawn: the mouse needs the wrapped layout.
    pub pause_objective_lines: std::cell::Cell<[u8; OBJECTIVE_ROWS]>,
    /// The OBJECTIVES row first in view.
    pub pause_objective_top: std::cell::Cell<usize>,
    /// objective-hints: the ✕ hint box — Some(label) while the modal ok-only option box is up
    /// (label 0x31d already applied) [M 0x204408 case 1 → Menu_CreateOptionBox 0x202218 with
    /// box_id 10, ok_only 1; the box's OK row / a cancel pop it [M C_LBMSGOPTIONS 0x2022a0] and
    /// the page handler re-shows the list on msg 0x50 [M P_PAUSE_Handler 0x203c28:19-24 —
    /// `option_return != 0` → control 8 0x2b(0)] — the port just clears the field. The game's
    /// re-read of the box's result is `Menu_UpdateOptionBox` 0x202280 (returns + zeroes
    /// `option_return`, set by C_LBMSGOPTIONS's 0x4b/0x6d arms) — the port's modal state IS the
    /// option_return [docs/systems/menu-alpha-text-messages.md].
    pub pause_hint: Option<u32>,
    /// fix-save-profile: the port's memory card — the profiles dir next to the port's config,
    /// one file per codename [M Menu_UpdateMessageBox 0x1f7de8:19/28 passes the codename buffer
    /// 0x2e1ae8 to LS_Load/LS_Save as the file name]. The host points it at the dir; None keeps
    /// the headless behaviour (no card).
    pub profile_dir: Option<std::path::PathBuf>,
    /// fix-save-profile: the saved codenames in the game's row order — the two defaults, then
    /// the card's rows [M Menu_EnumSaves 0x1f7b78:24-38 copies each enumerated name after
    /// def_codename's two rows and appends it to the control].
    pub profiles: Vec<String>,
    /// fix-save-profile: the codename in play — None for "Play without saving" (the game maps a
    /// template onto the slot [M Menu_MapDefaultCodename 0x1f7fa8] but never writes a file).
    pub active_profile: Option<String>,
    /// fix-save-profile: the active profile's data. The Records page reads its progress (the
    /// level's best at ScoringTable+0x30 [M C_RBDSRECORDS 0x20bf00:26]); the host syncs the
    /// sim's tally in with `sync_profile_progress` before the results save.
    pub profile: Option<nf_game::profile::Profile>,
    /// The two default codenames' progress words — `def_codename` 0x2e1b18's templates (stride
    /// 0x38): +0x04 the nightfire status, +0x08 the bonus word, +0x19 the game-complete byte
    /// [M Menu_MapDefaultCodename 0x1f7fa8 mask 2 / the closing Menu_SetBonus reads them;
    /// Menu_UpdateDefaultCodename 0x1f8218 writes them back]. Both ship zeroed [D ACTION.ELF
    /// 0x2e1b18: status 0, bonus 0]; RAM only, never saved.
    pub default_templates: [DefaultTemplate; 2],
    /// The default slot in play — `DAT_002e1ae0` when it is 0 or 1 (`None` = a saved codename
    /// or the boot's 999 [M P_PARISENUM 0x20a648:15]).
    pub default_slot: Option<u8>,
    /// The codename option values by row control (crate::menu::ADV_ROWS / MP_ROWS / AV_ROWS) [M the profile bytes
    /// the option handlers write — P_CNOPTIONS 0x213f08, P_CNMPOPTIONS 0x2144d8, P_CNAVOPTIONS 0x214818].
    pub opts: std::collections::HashMap<u32, i32>,
    /// The values on entering an option page: Back restores them, Confirm keeps the edits (the hint's ~A Confirm /
    /// ~B Back) [S].
    pub opts_saved: Option<std::collections::HashMap<u32, i32>>,
    /// settings-persist: an option page (CnAdvanced / CnMp / CnAv) was left through Confirm or Back —
    /// the host must write the option file (crates/nf-view/src/settings.rs). The model stays pure;
    /// the host drains the flag in `menu_after` (the same split as `secret.pending_submit`).
    pub settings_save_pending: bool,
    /// net-desync-detail: the desync report line to show on the online fail box (the diagnosis +
    /// the report zip's path); set from `App::desync_report` when the exchange completes. The
    /// draw code reads [`FrontEnd::desync_report`].
    pub desync_report: Option<String>,
    /// The codename the "Edit <name>" wheel edits ("Default" for the default profile) [L PCSX2 m30 "Edit Default"].
    pub cn_name: String,
    /// The results page's fields, built by `results_enter` (P_NFRESULTS case 0x4c). None until
    /// the page enter runs against the live progress layer.
    pub results: Option<ResultsFields>,
    /// `just_completed` 0x30d344 — Menu_SetLevelBonus's return: the FINAL mission (0x0700001b)
    /// just finished and the results page routes to the win page [M 0x208e78:40-52, 0x1ffa10
    /// tail].
    pub just_completed: bool,
    /// `DAT_002e1c2c` — a new reward unlocked at this results page [M 0x208e78:169 → 0x1ffa10
    /// :74-79]: the page's Confirm routes to the bonus page 0x40000038 while it stands.
    pub new_reward: bool,
    // codename-entry (each field on its own line [WORKLOG lesson 4]).
    /// The name-entry page's typed buffer — the game's `buffer` at 0x34e028, shown by the draw
    /// code through `cn_typed_name` [M C_KEYBOARD_Handler 0x213a98 appends/erases it].
    pub cn_typed: String,
    /// The focused grid cell id — the game opens on the ✓ 1002 [M P_CNNAME_Handler 0x213790:47].
    pub cn_cell: u32,
    /// The page the name entry opened FROM — the 0x4c init's param_6 [M Manager_SendMessage
    /// 0x21c858:344-345]; 0x4000001d (the wheel) is the cheat-codename entry [M 0x213790:33].
    pub cn_from: u32,
    /// `del_when_keypressed` — the first press after open (or after a refused name) clears the
    /// proposal first, and the SPACE key's press is swallowed [M C_KEYBOARD 0x213a98:18-27].
    pub cn_clear_on_key: bool,
    /// The option box awaiting dismissal as `(box id, label id)`: (6, 0x2c0) reserved / (6, 0x3bc)
    /// empty are the validator's refusals [M C_KEYBOARD 0x213a98:47-51], (4, 0) the overwrite
    /// question the card flow asks on P_CNNAME's tick [M P_CNNAME 0x213790:62-76].
    pub cn_box: Option<(u32, u32)>,
    /// The Edit Codename list row awaiting its delete confirm — the game's ~X asks through the
    /// card flow, then mode 3 runs psiDeleteData [M C_SBCNSELECT 0x212f58 case 0x5e].
    pub cn_delete_row: Option<usize>,
    /// The reserved codenames the validator strstr's against — the def_codename labels 0x29b /
    /// 0x211 resolved through the language bank [M Menu_IsValidCodename 0x1f9930:63-76]. The host
    /// fills them (headless they are empty, so nothing is reserved).
    pub cn_reserved: Vec<String>,
    /// The page id the game changes to after an accepted name — DAT_002e1ad8 = 0x4000001d [M
    /// C_KEYBOARD 0x213a98:58]; the wheel's own init then forwards to Controls 0x40000022 [M
    /// P_CNMENU 0x213288:38-40, not ported].
    pub cn_exit: Option<u32>,
    /// The cheat entry's ✓ ran the special-codename check — Menu_SpecialCodenameCheck 0x200238
    /// (52 names at 0x308578, strcmp, unlock masks into sp_level+0x10) is not ported;
    /// the port records that the check ran and creates nothing [M C_KEYBOARD 0x213a98:67-73].
    pub cn_cheat_checked: bool,
    /// The page's PROFILE-name mode — cn_open(from != 0x4000001d) runs the validator/create
    /// flow; the wheel's entry is the cheat grid (SecretEntry) [M 0x213790:33].
    pub cn_profile_mode: bool,
    /// nfstats-model: the Mission Stats page's rows (P_NFSTATS_Handler 0x209938's table), built
    /// by [`FrontEnd::stats_enter`] when the page opens; None until then (the game's
    /// `score_table == 0` arm draws nothing [M 0x209938:38-40]).
    pub mission_stats: Option<Vec<nf_game::stats::StatsRow>>,
    /// secret-codes: the Secret Unlocks letter-grid model (page 0x40000020 in cheat mode). The
    /// grid cursor + typed string + the valid-code box flag [M C_KEYBOARD_Handler 0x213a98].
    pub secret: SecretEntry,
    /// The picture offset — `PS2ScreenXPos` 0x30c75c / `PS2ScreenYPos` 0x30c760 [M symtab], edited
    /// by the Screen Adjust page and saved in the global settings blob [M LS_MakeGlobalSettings
    /// 0x1cd9d0; docs/systems/screen-adjust.md §3/§5]. (Each field on its own line [WORKLOG lesson 4].)
    pub screen_x: i32,
    /// frontend-music: the menus' audio state — the jingle pair, the credits track, the bank
    /// alternation (docs/systems/frontend-music.md; each field on its own line [WORKLOG lesson 4]).
    pub music: crate::menu_music::MenuMusic,
    pub screen_y: i32,
    /// The Screen Adjust page's enter snapshot — `PS2OldX`/`PS2OldY` 0x30d578/0x30d57c, taken by
    /// msg 0x4c and restored by the msg 0x6b close [M P_SCREENADJUST 0x217a58].
    pub screen_saved_x: i32,
    pub screen_saved_y: i32,
    /// The AV page's own snapshot — `screen_adjust_x/y` 0x30d8e8/0x30d8ec [M P_CNAVOPTIONS
    /// 0x214818:29/135], restored by the page's Back (msg 0x4d) [M :79-85].
    pub screen_av_saved_x: i32,
    pub screen_av_saved_y: i32,
    /// The Screen Adjust bars' held-direction words (each scroll's +0x142: 0 none, 0x40 ◀/▲,
    /// 0x80 ▶/▼ [M Scroll_Update 0x221b20:74-77, :116-118]) — [0] the horizontal, [1] the
    /// vertical. The port's menu input is press edges, so a press lights its arrow for
    /// [`SCREEN_ADJUST_HELD_TICKS`] page ticks [S — the game keeps it while the pad holds].
    pub screen_adjust_held: [u16; 2],
    /// Page ticks left on `screen_adjust_held`.
    pub screen_adjust_held_ticks: u8,
    /// P_PARISENUM's card box page 0x4000002a stands: PS2_DoCardFlow opens it on the first
    /// frame a flow message stands (`dialog_open_124` [M 0x217bd8:150-158]) and closes it with
    /// the flow's end (msg 0x5f [M :42-45]).
    pub paris_dialog: bool,
    /// The frames a card-flow message has stood on P_PARISENUM (the memo's line count feeds the
    /// box height from the second such frame on [M 0x217bd8:186-202]).
    pub paris_msg_ticks: u32,
    /// The cheat-medal list's row values (`LIST_ROW+0x2c4`, what msg 0x35 returns for the
    /// selected row [M List_SendMessage 0x2196e8:463-470]). The page's 0x4c resets the list
    /// (msg 0x17 [M P_CHEATMEDAL 0x2086b0:14-16]) and nothing adds a row, so it stays empty.
    pub cheat_medal_rows: Vec<u32>,
    /// The channel P_CHEATMEDAL's ✕ raised: 99 (`switch_channels[99]`, the fail arm) or 100
    /// (`switch_channels[100]`, the grant arms) [M 0x2086b0:22-44]; 0 before any ✕.
    pub cheat_medal_channel: u8,
    /// unlock-popups: the level the results page scored (`base_map` from [`FrontEnd::results_enter`]
    /// — the game re-reads GameState+0x48 inside the bonus page's handler [M 0x209670:14]).
    pub results_level: u32,
    // ── unlock-popups: the post-results pages (each new field on its own line [WORKLOG lesson 4]) ──
    /// The 007 Bonus page's fields, built by [`FrontEnd::bonus_enter`] (P_NFBONUS case 0x4c from
    /// `Menu_GetLevelBonuses` 0x1ffe98). None until the page enters.
    pub bonus: Option<BonusFields>,
    /// The win page's movie state: true from [`FrontEnd::win_enter`] (P_WINGAME case 0x4c starts
    /// the background movie 0x073f0048 [M 0x215100:12-21]) until the host reports the movie's end
    /// through [`FrontEnd::win_movie_finished`] (case 0x50's `psiMovieFinished` arm [M :23-49]).
    pub win_movie: bool,
    /// The cheat-medal page's list cursor (control 0x1000021c's selection, rows 0..5 [M
    /// 0x2086b0:19-40 — row 0 the fail-channel arm, rows 1..5 the medal grants]).
    pub cheat_medal_sel: usize,
    /// `medal_from_cheat` 0x30cc74 — the medal the cheat-medal page grants [M 0x2086b0:27-39:
    /// rows 1..5 → 999/1/2/3/4; 999 = the none-grant]. Write-only in ACTION.ELF [M the
    /// whole-decompile grep: the only reference is the handler's own store].
    pub medal_from_cheat: i32,
    /// P_WINGAME's captured `SFXGetVolume()` [M 0x215100:19-20], reused at the credits open
    /// [M :48 → open_credits's volume].
    pub win_movie_vol: i32,
    /// The host's last psiMovieFinished poll of the win movie, as a `flow.ticks` value (one poll
    /// per page tick).
    pub win_movie_polled: u32,
    // ── mp-menu-flow: the multiplayer front end (each new field on its own line [WORKLOG lesson 4]) ──
    /// The four Join-Game panels [M mpjoin 0x2dee68 (4 × 0x10: +0x00 joined, +0x01 ready,
    /// +0x04 team, +0x08 skin) and mp_stuff+0x360+slot·4 (the per-slot state: 0 = press ✕ to
    /// join, 1 = choose codename, 5 = joined) — the port keeps the game's own values]. Agents
    /// 2-4 stay unjoined: the game joins them through their own pads (msg 0x6a) [M P_MPJOIN
    /// 0x20ca00], and the port has no pads (keyboard only, agent 1 — the task's scope).
    pub mp_join: [MpJoinAgent; 4],
    /// MPSettings+0x1A4 — the selected scenario word [M C_SBMPSCEN's confirm store]; boot sets it
    /// to 1 (Deathmatch) [M bootup_bootup 0x1c7e78:30 `MPSettings._420_4_ = 1`, decimal 420 = 0x1a4].
    pub mp_scenario: u32,
    /// MPSettings+0x1A8 — the selected arena's level code [M C_SBMPMAP's confirm store].
    pub mp_level: u32,
    /// The scenario wheel's cursor [M C_SBMPSCEN 0x20c600's msg-0x40 selection over mp_scenario].
    pub mp_scenario_row: usize,
    /// menu-mouse-parity: the wheel row the pointer last hovered (the wheel pages' mouse_move).
    /// The wheel re-centres on a hover, which moves the rows under a stationary pointer — the
    /// click reads this to confirm the row the player aimed at. Cleared on every action, page
    /// change and hover-off-rows.
    wheel_hover: Option<usize>,
    /// The map wheel's cursor [M C_SBMPMAP 0x217538's selection over mp_level].
    pub mp_map_row: usize,
    /// The options hub's cursor [M C_SBMPOPTIONS 0x20e818's selection over mp_options].
    pub mp_options_row: usize,
    /// The AI Bots list's cursor [M C_SBBOTS 0x210a08's selection over mp_bots; opens on
    /// mp_stuff[0x37a]+1].
    pub mp_bots_row: usize,
    /// mp_stuff[0x37a] (byte @0x2df2da) — the bot slot (0..3) the Bots pages configure [M
    /// C_SBBOTS 0x210a08:20 `mp_stuff[0x37a] = sel-1`].
    pub mp_bot_slot: usize,
    /// The bot-choose wheel's cursor — the slot's current character on open [M P_MPBOTCHOOSE
    /// 0x210cd8: the selection = record+0x10].
    pub mp_bot_char: usize,
    /// The four bots' 0x12-byte config records [M mpbots 0x2deea8: [+1] = the count, the records
    /// at +2+slot·0x12 (0x2DEEAA in the game); the fields' game offsets are in MpBot]. Fresh
    /// records have the game's default characters 6/7/8/9 [M C_SBMPOPTIONS 0x20e818's msg-0x51
    /// init writes DAT_002deeba=6, 0x2deecc=7, 0x2deede=8, 0x2deef0=9] and enabled = 0.
    pub mp_bots: [MpBot; nf_net::lobby::BOTS],
    /// P_MPSETUP's per-agent state for agent 1: 2 = Choose Team (team games), 3 = Choose
    /// Character (FFA), 4 = Health Handicap, 5 = chosen [M P_MPSETUP 0x20d7a8 sets
    /// mp_stuff+0x360 to 2/3 from the scenario's 0x20000000 bit; C_RBMPSETUP 0x20de58's 0x4b
    /// steps 2 → 3 → 4 → 5 — state 4 builds the handicap list (−75..+100), stores the pick in
    /// MPSettings+slot·0x30+0x2c, sets mpjoin+1 and the state 5].
    pub mp_setup_state: u32,
    /// The setup page's agent-1 list selection: the team (0 Phoenix / 1 MI6), the character id or
    /// the MP_HANDICAPS index [M C_RBMPSETUP 0x20de58's msg-0x35 reads; the team list's items are
    /// Phoenix(0x1c7)/MI6(0x1c8), the handicap nodes are −75..+100 [D 0x30d390..0x30d3c8]].
    pub mp_setup_sel: usize,
    /// MPSettings+0x1A0 — the time limit in minutes, −1 = Unlimited [M P_MPRULES 0x20f790:12; the
    /// game's confirm multiplies by 60 before handing the match over].
    pub mp_time_limit: i32,
    /// MPSettings+0x19C — the frag/points/lives limit [M P_MPRULES 0x20f790:13].
    pub mp_frag_limit: i32,
    /// MPSettings+0x198 — friendly fire [M P_MPPLAYERMODS 0x2104d0:12].
    pub mp_friendly_fire: u32,
    /// MPSettings+0x1B4 — the weapon set 0..10 [M P_MPPLAYERMODS 0x2104d0:13,26-49].
    pub mp_weapon_set: u32,
    /// MPSettings+0x1C4 — radar [M P_MPPLAYERMODS 0x2104d0:16].
    pub mp_radar: u32,
    /// MPSettings+slot·0x30+0x28 — the codename's own radar option, control 0x10000128
    /// [M P_CNMPOPTIONS_Handler 0x2144d8:13]; the radar draw reads it per viewer
    /// [M HUD_RadarUpdate 0x19f6e8:102]. A different game setting from +0x1C4 (daily audit
    /// 2026-10-22: the port had merged the two into `mp_radar`).
    pub mp_player_radar: u32,
    /// The Player-Mods toggles beyond ff/weapon set/radar, in page order (+0x1BC, +0x1C8) [M
    /// P_MPPLAYERMODS 0x2104d0:14-15].
    pub mp_player_mods: [u32; 2],
    /// The Enviro-Mods rows in page order (+0x1C0 view distance, +0x1B8, +0x1D4, +0x1D0, +0x1CC)
    /// [M P_MPENVIROMODS 0x210030:12-16, 20-27, 35-61].
    pub mp_envmods: [u32; 5],
    /// mp-setup: agent 1's Health Handicap — MPSettings+slot·0x30+0x2c [M bootup_bootup 0x1c7e78
    /// zeroes the roster (fresh +0x2c = 0); C_RBMPSETUP 0x20de58's state-4 confirm stores the
    /// picked list value (−75..+100)].
    pub mp_handicap: i32,
    /// The OR of the profile's four bonus words (bonus[0..3] @0x2e1b88, u64 each) [M
    /// Menu_UnlockMPSettings 0x1ff698's mask]. A fresh profile holds 0 — no reward bits set.
    /// Nothing sets bits yet; the field exists so the Explosive-Scenery gate is a function of the
    /// state, not a constant (see mp_explosive_unlocked).
    pub mp_bonus_mask: u64,
    /// The start checks' error-box label id, 0 = none [M C_SBMPOPTIONS 0x20e818:84-114 — 0x1000311
    /// (FFA with more than one "good" side), 0x389 (an empty team), 0x39e (one player total)].
    pub mp_error: u32,
    /// The match config the confirm page hands the host — the port's `MpSettings` mirror of
    /// P_MPCONFIRM 0x20ec00:53-94's writes. None until the confirm's Confirm runs.
    pub mp_match_settings: Option<nf_game::mp::MpSettings>,
    /// The debriefing board (mp-debriefing-data2) — `open_mp_debriefing` fills it from the
    /// finished match; None until then. The draw code reads it through the `mp_debriefing_*`
    /// getters [M P_MPDEBRIEFING 0x212198 msg 0x4c].
    pub mp_debriefing: Option<nf_game::mp::debrief::MpDebriefing>,
    /// credits-data: the credits roll's state (crate::credits::CreditsRoll — the handler's own
    /// statics frame_518/name_520/index_519/fading_517/page_from_523/music_vol_524) [M
    /// P_CREDITS_Handler 0x2152b0]. The draw side draws `self.credits.visible()`.
    pub credits: crate::credits::CreditsRoll,
    /// credits-data: the page the credits were opened from, as a Page when it is a ported one
    /// (AV Options; the win page 0x40000053 is not ported and stays None) [M page_from_523].
    pub credits_from: Option<Page>,
    /// net-match-host: the online session's message box (a desync, a lost peer, a refused join) —
    /// the game's Menu_CreateOptionBox error box with a port-only string (no label id exists for
    /// it [S]); the page under it returns to the MP lobby (MpJoin). None = no notice.
    pub net_notice: Option<String>,
    /// The port's message box over any page (a port-only string, the game's option-box look): set
    /// for things the port can't do yet (a driving mission) and for the online session's failures.
    /// Confirm or Back dismisses it; every other action is swallowed while it stands.
    pub notice: Option<String>,
    /// The level the last mission ended on (`mission_ended`) — the fail page's REPLAY target.
    pub ended_level: Option<u32>,

    // menu-sfx (each new field on its own line [WORKLOG lesson 4]).
    /// The sounds this frame's input/page changes started — the host drains (`drain_sfx`) and
    /// plays them through nf-audio; the FrontEnd never touches the audio stack itself (tests
    /// stay silent). docs/systems/menu-sfx.md §3.
    pub sfx_out: Vec<MenuSfx>,
    /// The `SFXRemove(0, id)` events this frame's page changes emitted — the host drains and
    /// carries them through `Driver::remove` BEFORE the same frame's starts (the handlers' 0x4c
    /// removes the menu-music pair before restarting it [M 0x20a408:17-22; menu-audio-leaks]).
    pub sfx_remove_out: Vec<u32>,
    /// `enabled_sound_flags` 0x30d184 — gates MENU_SOUND 0/1/2/8 [M 0x1f3278's case gates]; the
    /// boot value 0x0b leaves sound 2 (○) disabled [L ee_start @0x30d184 = 0x0b].
    pub enabled_sound_flags: u8,
    /// The handlers' `menu_movie` static: set once the page-open pair has played, cleared by the
    /// intro/attract movie ends [M P_START 0x20a408:22; P_INTRO 0x209e88:44,58].
    pub menu_movie: bool,

    // ── net-online-lobby: the online Host / Join flow (each field on its own line [WORKLOG
    // lesson 4]; docs/systems/net-online-lobby.md) ──
    /// The host page's UDP port — the default is the plan's 27420 [S §2.1; ◀ ▶ steps it on
    /// PAGE_MP_HOST, clamped 1024..65535].
    pub mp_net_port: u32,
    /// Host mode is armed: Start Listening ran and the game's Join Game page doubles as the host
    /// lobby (the host's own panel 0 joined, remote agents in panels 2-4) [S §2.1].
    pub mp_hosting: bool,
    /// The join page's typed address [S §2.2 — digits, dots, colon; the 22-char cap fits
    /// "255.255.255.255:65535"].
    pub mp_net_addr: String,
    /// net-lobby-list: the Join Online page's lobby rows (cursor 0 = the typed address, k = row k-1).
    pub mp_lobby_rows: Vec<MpLobbyRow>,
    /// The address page's own clipboard — Ctrl+C copies, Ctrl+V pastes [S §2.2; the system
    /// clipboard needs a crate, see the report].
    pub mp_net_clip: String,
    /// The join side's page state [S §2.2].
    pub mp_net_state: MpNetState,
    /// The last listen/connect error the status line reports (None = nothing to say) [S].
    pub mp_net_error: Option<MpNetError>,
    /// The Dialing countdown in menu ticks; 0 → TimedOut [S §2.2 — MP_NET_TIMEOUT_TICKS = 10 s].
    pub mp_net_timeout: u32,
    /// The window's height in pixels (the app sets it each frame): the online lobby keeps its text
    /// a constant on-screen size, so a taller window shows more rows and a short one scrolls [S].
    pub view_h: f32,
    /// Online rematch: the finished online match's way back (the app sets it when the debriefing
    /// opens): (this machine hosted, the host's port / the address it dialed).
    pub mp_online_rejoin: Option<(bool, String)>,
    /// The rejoin in progress after the debriefing's Continue: (host, port/address, tries left,
    /// cooldown ticks) — the host re-listens, the client re-dials until the host is up [S].
    pub mp_auto_rejoin: Option<(bool, String, u32, u32)>,
    /// The online session behind the flow — None = offline (the host wires 051's real session,
    /// the tests a fake) [S §3].
    pub mp_session: Option<Box<dyn MpSession>>,
    /// The client's mirror of the host's published choices (None until the first publish) [S §2.2].
    pub mp_lobby_choices: Option<MpNetChoices>,
    /// The host's last published choices — the publish diff rides on it [S §2.1].
    pub mp_host_published: Option<MpNetChoices>,
    /// mp-lobby-one-screen: the ONE-screen online lobby's model (each field on its own line
    /// [WORKLOG lesson 4]; docs/systems/net-online-lobby.md §6). Present on every front end;
    /// only the online path reads it.
    pub mp_one: crate::mp_lobby::MpLobby,
    /// The host's last published lobby snapshot — the publish diff rides on it [S §6.4].
    pub mp_one_published: Option<nf_net::LobbyState>,
    /// The client's last sent own-row edits (character, team, ready) — the push diff [S §6.4].
    pub mp_one_sent: Option<(u32, u32, u32)>,

    // ── attract-mode (each new field on its own line [WORKLOG lesson 4]) ──
    /// The attract sequence is up — the game's attract page 0x40000035 opened over the opener
    /// [M the timeout's `Manager_SendMessage(…, 0x44, 0x40000035, 0)` 0x20a408/0x20a7b0]. While
    /// it stands the draw code shows `attract_movie` fullscreen (the page has no controls) and
    /// the input gate in [`FrontEnd::action`] swallows everything but the skip.
    pub attract_playing: bool,
    /// The background movie code this run plays — [`ATTRACT_MOVIE_A`] or [`ATTRACT_MOVIE_B`]
    /// [M `P_ATTRACT_Handler` 0x20a1f0's 0x4c]. 0 while the attract is down.
    pub attract_movie: u32,
    /// The game's `movie.291` 0x30d368 — toggled on every attract open [M 0x20a1f0's 0x4c], it
    /// alternates the main-menu timeouts between the two codes (the title's always take A:
    /// the opener id != 0x40000002 short-circuits the pick).
    pub attract_toggle: bool,
    /// The page the attract opened over — the game's stacked page, which msg 0x5f re-opens on
    /// the movie's end [M `Manager_SendMessage` 0x21c858 case 0x44 pushes the opener; case 0x5f
    /// re-opens it]. Only the title and the main menu time out [M the only `Menu_GetNoInputCount`
    /// callers], so this is always `Page::Start` or `Page::Main`.
    pub attract_opener: Page,

    // memcard-save-flow (each field on its own line [WORKLOG lesson 4]).
    /// The card-flow machine — docs/systems/memcard-save-flow.md. The draw code reads
    /// `card_message`/`card_buttons`; the host pumps [`FrontEnd::card_tick`] per frame.
    pub card: CardFlow,
    /// The results page's "Do you want to save your progress?" box (box 0xb, Txt 0x1000206
    /// [D]) — P_NFRESULTS 0x208e78:24-32 opens it on the page's Confirm when the commit
    /// improved and a SAVED codename is in play. Confirm answers Yes, Back answers No
    /// [M the msg-0x50 arm :174-189].
    pub results_box: bool,
    /// `PlrStats_DoneBetter` 0x199ac0 at the results enter — the port's `Scored::done_better`
    /// [M 0x1984b0:301-308]. Gates the save prompt with `saved_codename_in_play`.
    pub results_improved: bool,
    /// The save prompt's answer was No — the game re-asks only when it wasn't [M 0x208e78:196].
    pub results_save_answer_no: bool,
    /// death-loop-07: the results page's REPLAY row carries the `Player_RamLoad(Bond, 1)` half
    /// [M P_ENDMISSION_Handler 0x216618:19-21 — row 0 = `ResetMap_LevelToLoad(GameState._12_4_,
    /// 1, 1)` AND `Player_RamLoad`]: the host must serve the ENTRY checkpoint (the restart arm,
    /// whose channels predate the fail), not the dying sim's live capture — the carried fail
    /// channel re-failed the mission the tick it came back, the 07000007 replay loop. The host consumes it with the level request.
    pub requested_restart: bool,
    // fe-audit (each new field on its own line [WORKLOG lesson 4]).
    /// The page that opened the MP summary — its Back is the manager's 0x5f pop [M P_MPCONFIRM
    /// 0x20ec00 has no back arm; the Quick Game open pushes the scenario page (Menu_ChangePageCloseIris
    /// 0x202190:8-9 with DAT_002e1adc = 0 → 0x21c858 case 0x44's push)].
    pub mp_confirm_from: Page,
    /// A delayed page change in flight: (ticks left, page, cursor on arrival) — the 0x44 that
    /// C_GONIGHTFIRE 0x2169b8:36-37 / C_GOCODENAMES 0x216b38:36-37 queue 0x13 ticks out
    /// (`__Menu_SendDelayedMessage`, run by `Menu_ProcessDelayedMessages` every menu tick).
    pub delayed_page: Option<(u32, Page, usize)>,
    /// G-048(1): the in-flight delayed page is a `Menu_ChangePageCloseIris` one [M 0x202190] — its
    /// arrival lifts the input block itself (the 0x44's own 0x68/0 [M 0x21c858:315]) instead of
    /// taking the destinations' from-Main 0x4c block.
    pub delayed_iris: bool,
    /// G-048(1): ticks until the CloseIris's delayed 0x68/1 lands [M 0x202190:7 —
    /// `__Menu_SendDelayedMessage(1, …, 0x68, 1, 0)`]; the block starts the tick AFTER the call,
    /// not on it.
    pub delayed_block: Option<u32>,
    /// G-048(3): the manager's page-up flag — the game's `manager+0x1bc != 0` [M 0x21c858 case
    /// 0x44's walk]. Between the mission end and the front-end load's `MenuManager_Create`
    /// [M 0x1d6360:160-163] the game has NO page up (Mission_Update case 4 only queues
    /// GameState+0x1c); the port models it with this flag so the draw code can show nothing
    /// there (`up_page()`).
    pub page_open: bool,
    /// G-048(4): the boot card check's state machine ([`ParisCardCheck`]) — P_PARISENUM's
    /// 0x4c starts it [M 0x20a648:12-24] and its 0x50s wait on it [M :36-47].
    pub paris_card: ParisCardCheck,
    /// The manager's input block (manager+0x1d4, msg 0x68 [M 0x21c858:612-613]; the 0x22
    /// dispatcher skips while it is set [M 0x21c3d8:70]): ticks left until the delayed 0x68/0.
    /// `u32::MAX` = held until a page lifts it.
    pub input_block_ticks: u32,
    /// boot-flow: the intro page's own 0x50 counter — P_INTRO's `movie_283` [M 0x209e88:13-37] /
    /// P_ESTHERO's `frame_count_287` [M 0x20a060:12-27]; reset by the page's 0x4c.
    pub intro_step: u32,
    /// A movie of the intro run is on screen now (started by the page's 0x50 and not yet
    /// finished or stopped) — `psiMovieFinished` 0x1082e8 is `!intro_movie`.
    pub intro_movie: bool,
    /// The headless countdown for the current intro movie (its picture count × 2 ticks); it only
    /// runs while no real player decodes (`intro_live`).
    pub intro_frames: u32,
    /// The host's player is decoding the current intro movie (BGFMVPlaying [M 0x1082e8]).
    pub intro_live: bool,
    /// `DAT_002e1c49`: the playing movie accepts the skip [M Menu_StopMovie 0x215a50:6]. P_INTRO
    /// clears it (0x209e88:41, 55 — the boot logos are unskippable), P_ESTHERO sets it (0x20a060:18).
    pub intro_skippable: bool,
    /// reward-after-outro: the completed mission's results page sits QUEUED in GameState+0x28
    /// (0x40000036 [M Mission_Update 0x182c60:72]) while `MenuManager_Create` has NOT run — the
    /// manager opens at the load's tail [M ResetMap_Load 0x1d6360:160-163], after the outro
    /// movie for the 0x7300xx endings (the GameFlow state-6 gate holds until `psiMovieFinished`
    /// [M 0x1c98c8 case 6]; phase 2 resolves the code to the map [M 0x1d3560; 0x1d6360:173-177]).
    /// While it stands no menu page draws or takes input (the game has no manager up), and
    /// P_START/P_MAIN's no-input counter is not live. [`Self::reopen_queued_page`] — the load
    /// tail's stand-in — clears it.
    pub results_queued: bool,
    /// The focus alpha pulse's phase, `Menu_AlphaUpdate` 0x1f3170's `counter` 0x30d180
    /// ([`Self::menu_alpha_tick`]; `Menu_AlphaReset` 0x1f31e0 zeroes it).
    pub alpha_phase: f32,
    /// The alpha pulse value, `alpha` 0x30d17c — `(s16)(sin(counter) * 64.0)` [M 0x1f3170]; the
    /// draw side adds it byte-wise into focused-row colours [M Menu_AlphaGet's four sites].
    pub alpha: i16,
    /// `Menu_UpdateTextFmt` 0x1f3328's phase `count` 0x30d18c.
    pub text_fmt_count: f32,
    /// `Menu_UpdateTextFmt` 0x1f3328's `throb` 0x30d188 — WRITE-ONLY in retail: it has no reader
    /// in the whole binary (the label scales come from `Menu_GetNormalTextFmt`'s 1.0 constants),
    /// kept here for parity only.
    pub text_throb: f32,
    /// calltree-main-26 — the cheat page's toggle states, the port side of the C_CHCH* handlers
    /// the shipped data actually reaches (page 0x40000007 on every per-level def, [D
    /// calltree_census.rs]). Each mirrors its handler's 0x4b read into the game's global:
    /// `hud_state` [M C_CHCHHUD 0x215f48], the coords global [M C_CHCHCOORDS 0x216100], the
    /// debug global [M C_CHCHDEBUG 0x216098] and `debug_scanmode` [M C_CHCHFLY 0x215c70]. The
    /// drawing the states drive stays on the draw side.
    pub cheat_hud: bool,
    /// See `cheat_hud`.
    pub cheat_coords: bool,
    /// See `cheat_hud`.
    pub cheat_debug: bool,
    /// `debug_scanmode` [M C_CHCHFLY 0x215c70: the 0x4b read; `debug_clipmode =
    /// debug_scanmode`; `Player_ChangeSubState(glb_players, scanmode ? 5 : 0)`]. [`Self::
    /// cheat_toggle_fly_substate`] is the substate argument.
    pub cheat_fly: bool,
    /// The cheat page's remaining toggle states, in [`FrontEnd::cheat_toggle_confirm`]'s order:
    /// WEAPONS 0x100000e7, HEALTH 0x100000e8, DUMMY 0x100000bd, ALLOWFREEZE 0x100000c7,
    /// DRAWALL 0x10000101, LOCKUP 0x10000169, BRIGHT 0x100001f7, UNLOCK 0x10000216,
    /// CONTROLS 0x1000021d. All ship on page 0x40000007 of every per-level def [D
    /// calltree_census.rs]; the drawing/application wiring stays on the draw side.
    pub cheat_misc: [bool; 9],
    // ── mission-stats-rows: the session's scoring-table layer (each new field on its own line
    // [WORKLOG lesson 4]) ──
    /// The session's `ScoringTable`/bonus state for the Dossier Records page — the game's BSS
    /// globals the page reads through `PlrStats_GetLevelTotals`/`Menu_GetLevelBonuses` [M
    /// C_RBDSRECORDS 0x20bf00:19-26, 34-44]. The game has ONE table: the codename load restores
    /// the save into it ([M `PlrStats_SetupScoreTable` 0x1990e0] — the LS_Load side) and the
    /// results page's `GetScore(0)` commit updates it in place [M 0x1984b0:301-315], so the
    /// Records page shows the finished mission's values even with no save in play. The port
    /// mirrors that with this field: the host fills it from the sim's progress at the mission
    /// end (the same clone `results_progress` takes) and `record_row`/`record_medal` read the
    /// active profile's progress first (the save), falling back to this session layer.
    pub session_progress: Option<nf_game::progress::Progress>,
}

/// The Enviro-Mods rows' value label for a settings word set — P_MPENVIROMODS 0x210030's
/// msg-0x10 node binds [M; the list behind `FrontEnd::mp_enviro_value_label`]. Shared by every
/// page that echoes the rows (mp-enviro-mods-proof: the couch Enviro-Mods page and the online
/// one-screen lobby draw the one decompile-derived list): row 0 view distance
/// 0x1b0/0x1b1/0x1b2 at 0/1/2, row 1 (+0x1B8) and row 3 (+0x1D0) On(0x1b7)/Off(0x1b6), row 2
/// (+0x1D4) the locked branch's single 0x1000076 "Locked" node vs unlocked On/Off [M
/// 0x210030:35-44 — the lock binds by the unlock flag, not the stored value], row 4 (+0x1CC)
/// vehicles 0x1b6/0x10002d8/0x10002d9/0x1b2.
pub fn mp_enviro_row_label(envmods: &[u32; 5], explosive_unlocked: bool, row: usize) -> u32 {
    let v = |i: usize| envmods[i.min(4)];
    match row.min(4) {
        0 => [0x1b0, 0x1b1, 0x1b2][v(0).min(2) as usize],
        1 => if v(1) != 0 { 0x1b7 } else { 0x1b6 },
        2 => if !explosive_unlocked { 0x0100_0076 }
             else if v(2) == 0 { 0x1b6 } else { 0x1b7 },
        3 => if v(3) != 0 { 0x1b7 } else { 0x1b6 },
        _ => [0x1b6, 0x0100_02d8, 0x0100_02d9, 0x1b2][v(4).min(3) as usize],
    }
}

impl FrontEnd {
    /// The cheat page's confirm flow (`Handler_HandleMessage` 0x2029e0 → each `C_CHCH*_Handler`'s
    /// 0x4b arm). The shipped cheat page is 0x40000007 on EVERY per-level def [D calltree_census.rs:
    /// the toggle ids 0x10000010..0x1000001c all live there] — the rows the game reaches through
    /// the in-game pause. The port's rows:
    /// - MUSIC 0x1000001b → `MenuMusic::cheat_music_toggle` [M C_CHCHMUSIC 0x215bf0] (ported there);
    /// - WS 0x10000012 → the widescreen switch [M C_CHCHWS 0x216168; profile.rs];
    /// - ZEROG 0x10000018 → substate 9 [M C_CHCHZEROG 0x216388; player.rs];
    /// - BLIND 0x10000016 → the guard-blind switch [M C_CHCHBLIND 0x215d60; drone.rs];
    /// - DRONES 0x10000015 → `switch_NO_DRONES` [M C_CHCHDRONES 0x215cf0; body_glow.rs];
    /// - the four below are this task's port (each handler's 0x51 arm re-sends its stored value
    ///   with msg 0x2e — the checkbox reflection the page-open rebuild does [M per handler]).
    pub fn cheat_toggle_confirm(&mut self, ctrl: u32, checked: bool) {
        match ctrl {
            // C_CHCHHUD 0x215f48: `hud_state = <msg 0x40 result>`; then per player slot
            // `HUD_Enable(hudinfo, pane, hud_state, 0)` for panes 0..=0x15 [M :8-30].
            0x1000_001c => self.cheat_hud = checked,
            // C_CHCHCOORDS 0x216100 / C_CHCHDEBUG 0x216098: the same read-into-global shape
            // (the coords display and the debug-overlay globals [M each]).
            0x1000_001a => self.cheat_coords = checked,
            0x1000_0019 | 0x1000_0017 => self.cheat_debug = checked,
            // C_CHCHFLY 0x215c70: `debug_scanmode = <0x40 result>; debug_clipmode =
            // debug_scanmode; Player_ChangeSubState(glb_players, scanmode ? 5 : 0)` [M :8-16].
            0x1000_0010 | 0x1000_0011 => self.cheat_fly = checked,
            // The remaining cheat-page rows (every one ships on page 0x40000007 of all 33
            // per-level defs [D calltree_census.rs]); each handler is the same 0x4b read into
            // its named global, the 0x51 arm writes it back [M each]:
            // - C_CHCHWEAP 0x215dc8: on the CHECKED 0x4b it also grants the arsenal —
            //   `Player_EquipWeapon(glb_blokes, w, 999)` for w = 1..=0x47 and 0x4a..=0x5e,
            //   `glb_blokes+0x8b0 = 50.0` (0x42480000), `Player_CheckWeaponsLoaded` [M :14-30].
            // - C_CHCHHEALTH 0x215ee0 → `CheatInfo`; C_CHCHDUMMY 0x2162b8 →
            //   `Drone_DummyPlayer`; C_CHCHALLOWFREEZE 0x216258; C_CHCHDRAWALL 0x216320;
            //   C_CHCHLOCKUP 0x216400; C_CHCHBRIGHT 0x216460; C_CHCHUNLOCK 0x2164c0 →
            //   `menu_unlock_everything`; C_CHCHCONTROLS 0x216520 [M each].
            0x1000_00e7 | 0x1000_00e8 | 0x1000_00bd | 0x1000_00c7 | 0x1000_0101 | 0x1000_0169
            | 0x1000_01f7 | 0x1000_0216 | 0x1000_021d => {
                const IDS: [u32; 9] = [0x1000_00e7, 0x1000_00e8, 0x1000_00bd, 0x1000_00c7, 0x1000_0101, 0x1000_0169, 0x1000_01f7, 0x1000_0216, 0x1000_021d];
                if let Some(i) = IDS.iter().position(|&id| id == ctrl) { self.cheat_misc[i] = checked; }
            }
            // Any other control is not a cheat-page toggle: ignore it (the fly flag is only
            // C_CHCHFLY's 0x10000010/0x10000011 rows above).
            _ => {}
        }
    }

    /// `C_CHCHFLY` 0x215c70:14-18's substate argument — 5 with the fly cheat on, 0 off.
    pub fn cheat_toggle_fly_substate(&self) -> i32 { if self.cheat_fly { 5 } else { 0 } }
}

/// calltree-main-26 — the 26 reachable-from-main functions the port never mentioned, and where
/// each now lives. Evidence: [M] the dispatch `Handler_HandleMessage` 0x2029e0 (its compare
/// arms hold every control id below), [D] crates/nf-formats/tests/calltree_census.rs (the
/// shipped menu-def data), [M] the level gates in the cited functions.
///
/// SHIPPED + PORTED here as data + flow (the cheat page 0x40000007's rows — the page ships on
/// EVERY per-level def and carries the whole toggle family [D calltree_census.rs]):
/// - `C_CHCHFLY_Handler` 0x215c70, `C_CHCHHUD_Handler` 0x215f48, `C_CHCHCOORDS_Handler`
///   0x216100, `C_CHCHDEBUG_Handler` 0x216098, `C_CHCHWEAP_Handler` 0x215dc8,
///   `C_CHCHHEALTH_Handler` 0x215ee0, `C_CHCHALLOWFREEZE_Handler` 0x216258,
///   `C_CHCHDUMMY_Handler` 0x2162b8, `C_CHCHDRAWALL_Handler` 0x216320, `C_CHCHLOCKUP_Handler`
///   0x216400, `C_CHCHBRIGHT_Handler` 0x216460, `C_CHCHUNLOCK_Handler` 0x2164c0,
///   `C_CHCHCONTROLS_Handler` 0x216520 → [`FrontEnd::cheat_toggle_confirm`] + the four named
///   `cheat_*` fields (the music/ws/zerog/blind/drones rows were already ported at their
///   systems — see the confirm's doc).
///
/// SHIPPED + PORTED elsewhere (already had a home; cited there):
/// - `Memo_Init` 0x21df38 / `Memo_SendMessage` 0x21e108 — the MEMOBOX class (control byte
///   200) ships 67 controls across all 34 defs [D census]; the port's message-box queue is
///   `menudef.rs`'s control scripting + `menu.rs`'s confirm boxes.
/// - `Process_Init` 0x21f780 / `Process_Destroy` 0x21f860 — the menu scripting runtime's
///   process-list bookends, cited at `menudef.rs`'s `Script_PrepareScripting` / process sites.
///
/// SHIPS IN THE DATA BUT NOTHING OPENS IT (orphan pages / unshipped toggles) — unreachable
/// through the shipped front end, cited here at the nearest ported caller:
/// - `P_TWEAKS_Handler` 0x2067c8 (page 0x40000044), `P_TWEAKS2_Handler` 0x207950
///   (0x40000046), `P_FMVTEST_Handler` 0x20a968 (0x4000004f), the FMV play page 0x40000050:
///   the pages exist in some defs [D census] but NO message in ANY def targets them — the
///   dispatch arm only runs if a shipped control sends 0x44 at them, and none does [D census].
///   They are the dev tuning/FMV pages (DroneDamage/Plr_DMod sliders, the movie-hash listbox).
/// - `P_FMV_Handler` 0x2169b0 (0x4000004d): the page ships in the FRONT end and is targeted
///   by no message — an 8-byte `return 1` stub [M].
/// - `Spin_Update` 0x222948: no shipped control carries the SPIN class byte 0xb [D census;
///   M `Menu_Update` 0x1f1dc0:33 dispatches class 0xb here].
///
/// THE `__Menu_Send` TRIPLE (the tool's `__`-prefixed names resolve to empty base names, so
/// these are cited by address):
/// - `__Menu_SendDelayedMessage__FUiP9M_CONTROLUiii` 0x1f33c0 — the delayed message queue's
///   enqueue (0x14-byte slots, 0x80 deep, `menu_delay_msg`/`menu_delay_frame`); cited at
///   [`DELAYED_PAGE_TICKS`] below and credits.rs.
/// - `__Menu_SendDelayed__FUiUcUiUiii` 0x1f24e0 — the by-control-id delayed send
///   (`Menu_UpdateWheel` 0x1f8388 / `Menu_UpdateCodenameWheel` 0x1f89f0 / `P_START` 0x20a408
///   [M their call sites]); the port's wheel rows and P_START flow model the sends.
/// - `__Menu_SendEx__FUcUiUiUiii` 0x1f2b10 — the two-list resolve send (`Menu_UpdateWheel`,
///   `Menu_UpdateMPControllers` 0x1f8d90, `Menu_GetMPSkins` 0x1ffc98, `P_PAUSE` 0x203c28,
///   `C_GCPAUSE` 0x204408, `P_LANGUAGE` 0x208830 [M their call sites]); the port's
///   wheel/MP-controller flows model the resolutions.
///
/// NOT SHIPPED-REACHABLE AT ALL (levels the shipped lists never load):
/// - `AnimObjectInitialPose` 0x1c64e0 ← `AnimDebugCreate` 0x1bcfa8 ← `Player_Init` 0x1910f8:117:
///   AnimDebugCreate's body returns unless GameState is 0x7000043/0x7000049 (the anim ring arm
///   [M 0x1bcfa8:66-115]) or 0x7000041 (the briefing display-model arm [M :116-155] — no
///   InitialPose there). 0x7000043/0x7000049 appear in NO loader and in NO shipped level list
///   (the campaign `mission::LEVELS`, the MP arenas 0x07000023..0x29 + 0x0700004b [D
///   docs/atlas/multiplayer.md §1]) — the only binary references to those GameState values are
///   AnimDebugCreate and `Env_Tree_Create` 0x17c200's per-level branch [M the decompile-wide
///   grep]. Cited at body_glow.rs beside its Player_Init/BodyGlow_Create home.

/// `C_LANGUAGE_Handler` 0x208c68's `LanguageToLoad` 0x30d2ac table, indexed by the flag
/// control's value 0..6 [M 0x208c68's 0x4e/0x4b arms; tLANGUAGE 0=EN 1=FR 2=DE 3=ES 4=IT 5=NL
/// 8=SV]. The control ships as 7 flag slots on the boot page 0x40000034 (textures
/// 0x030000c9-cf [L frontend.md]); `bDisplayLangMenu` 0x30d2a8 boots 1, so a normal boot shows
/// the page and accepts land here.
pub static LANGUAGE_TO_LOAD: [u32; 7] = [0, 2, 1, 4, 5, 3, 8];

/// The flag slot's tLANGUAGE value [M `C_LANGUAGE_Handler` 0x208c68 msg 0x4e: reads the
/// control's value (+0x20) and indexes the 0x30d2ac table]. Out-of-range stays EN ([S] the
/// game reads only slots 0..6 — P_LANGUAGE_Handler 0x208830 creates exactly 7).
pub fn language_flag_to_load(value: usize) -> u32 {
    LANGUAGE_TO_LOAD.get(value).copied().unwrap_or(0)
}

/// `SFXSetLanguage`'s VO mapping in the accept arm [M 0x208c68 msg 0x4b: VO 2=DE, 1=FR, 3=ES,
/// else 0=EN].
pub fn language_sfx_vo(tlanguage: u32) -> u32 {
    match tlanguage { 1 => 1, 2 => 2, 3 => 3, _ => 0 }
}

/// The accept arm's page change: `Manager_SendMessage(mgr, 0x44, 0x40000048, 1)` — straight to
/// the memcard-init page [M 0x208c68 msg 0x4b; frontend.md's boot chain].
pub const LANGUAGE_ACCEPT_NEXT_PAGE: u32 = 0x40000048;

/// The per-language "~A to select" prompt strings the focus arm binds [M 0x208c68 msg 0x4e —
/// 0x308f38/0x308f48/0x308f60/0x308f78/0x308f90/0x308fa0/0x308fb8, in EN/DE/FR/IT/NL/ES/SV
/// order]. Draw-side; kept as the data the draw pass binds.
pub static LANGUAGE_PROMPT_STRINGS: [u32; 7] =
    [0x308f38, 0x308f48, 0x308f60, 0x308f78, 0x308f90, 0x308fa0, 0x308fb8];

/// The codename session the window carries across front-end creates
/// (docs/systems/profile-session.md): the game keeps it in plain globals OUTSIDE every menu
/// manager — the save slot `DAT_002e1ae0` and the working codename buffer `DAT_002e1ae8`,
/// written by the ✓ [M C_KEYBOARD 0x213a98:53-57] and read by the results' save gate
/// `1 < DAT_002e1ae0` and the medal line's sprintf [M P_NFRESULTS 0x208e78:30/145-152/194] —
/// plus the card the port stores them on (the `.profile` files' directory, the port's
/// memory-card stand-in [S settings::config_dir; the task's %APPDATA%\NightfirePort]). The
/// port models one manager as a `FrontEnd`, so the session rides the window across every
/// create/drop (boot, the gameplay pause's `get_or_insert_with`, the results/debriefing
/// handovers) the same way the music statics do (menu-audio-state).
#[derive(Clone, Default)]
pub struct ProfileSession {
    /// The card's directory (the enumeration source; `None` = no card wired).
    pub dir: Option<std::path::PathBuf>,
    /// The codename in play — the game's `DAT_002e1ae8` (`None` = the boot state).
    pub name: Option<String>,
    /// The loaded chain the save writes — the game's `InBufData` blocks around the session
    /// [M LS_Load 0x1cdfc0 / LS_Save 0x1cd698's buffers].
    pub profile: Option<nf_game::profile::Profile>,
    /// mission-stats-rows: the session's scoring-table layer (see
    /// `FrontEnd::session_progress`) — the game's BSS globals outlive every manager
    /// [M C_RBDSRECORDS 0x20bf00:19-26 reads them after a fresh manager built].
    pub session_progress: Option<nf_game::progress::Progress>,
    /// The mission unlock flags — the game's ONE `sp_level[i]+0x10` global (12 bytes, 0x18
    /// stride [M Menu_SetNightfireStatus 0x2023a0 / Menu_GetNightfireStatus 0x202360]): no
    /// manager create or delete touches it, so every fresh front end (the pause, the results
    /// handover) must start from the standing flags. `None` = the boot rows 0-1
    /// [D sp_level .data]. Without it a pause quit reopened the list on the boot rows and the
    /// next save wrote that mask over the codename.
    pub unlocked: Option<[bool; 12]>,
    /// The default codenames' templates and the slot in play (see the `FrontEnd` fields) —
    /// statics, so they outlive every manager.
    pub default_templates: [DefaultTemplate; 2],
    pub default_slot: Option<u8>,
}

/// One default codename's progress words [M def_codename 0x2e1b18 +0x04/+0x08/+0x19].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DefaultTemplate {
    /// +0x04 — the packed unlock flags (0 maps to rows 0-1 [M Menu_SetNightfireStatus 0x2023a0]).
    pub status: u32,
    /// +0x08 — the bonus word (medals) [M Menu_SetBonus 0x1ff898].
    pub bonus: u64,
    /// +0x19 — GameState[0x52], the game-complete byte [M 0x1f7fa8 mask 2].
    pub game_complete: bool,
}

impl ProfileSession {
    /// The session's progress store while no front end is up — `FrontEnd::saved_progress` over the stash.
    pub fn saved_progress(&self) -> Option<&nf_game::progress::Progress> {
        self.profile.as_ref().map(|p| &p.progress).or(self.session_progress.as_ref())
    }

    /// The `bonus[0]` word while no front end is up — `FrontEnd::bonus_bits` over the stash.
    pub fn bonus_bits(&self) -> u64 { self.saved_progress().map_or(0, |p| p.bonus[0]) }

    /// The stash side — the manager delete: the session the window carries while this front
    /// end is dropped [M the globals stand; P_NFRESULTS reads them after the handover built
    /// a fresh manager].
    pub fn from_fe(fe: &FrontEnd) -> Self {
        Self {
            dir: fe.profile_dir.clone(),
            name: fe.active_profile.clone(),
            profile: fe.profile.clone(),
            session_progress: fe.session_progress.clone(),
            unlocked: Some(fe.unlocked),
            default_templates: fe.default_templates,
            default_slot: fe.default_slot,
        }
    }

    /// The create side — seeds a front end: the card dir + its enumeration (the boot's and
    /// the card flows' Menu_EnumSaves 0x1f7b78 walk [M]), then the codename in play.
    pub fn apply_to(&self, fe: &mut FrontEnd) {
        if let Some(dir) = self.dir.clone() {
            fe.set_profile_dir(dir);
        }
        fe.active_profile = self.name.clone();
        fe.profile = self.profile.clone();
        fe.session_progress = self.session_progress.clone();
        if let Some(u) = self.unlocked { fe.unlocked = u; }
        fe.default_templates = self.default_templates;
        fe.default_slot = self.default_slot;
    }
}

impl FrontEnd {
    /// net-desync-detail: the fail box's desync line (the diagnosis + the report zip's path) —
    /// set from `App::desync_report` when the exchange completes; the draw code reads it back.
    pub fn set_desync_report(&mut self, line: String) {
        self.desync_report = Some(line);
    }

    /// net-desync-detail: the desync report line this machine shows on the online fail box.
    pub fn desync_report(&self) -> Option<&str> {
        self.desync_report.as_deref()
    }

    pub fn new() -> Self {
        let flow = GameFlow::boot();
        let page = Page::from_id(flow.page).unwrap_or(Page::Start);
        let mut unlocked = [false; 12];
        // A fresh profile has rows 0 AND 1 unlocked [D sp_level's boot state in ACTION.ELF .data (file
        // offset 0x1d91e0): rows 0-1 hold +0x10 = 1, rows 2-11 hold 0; the ee_start snapshots captured a
        // post-unlock session and read 1 everywhere].
        unlocked[0] = true;
        unlocked[1] = true;
        let mut fe = FrontEnd { flow, page, cursor: 0, mission: 0, difficulty: 0, no_input_frames: 0, press_start_on: true, outcome: Outcome::Failed, stats: Stats::default(), requested_level: None, requested_difficulty: None, confirming_quit: false, confirming_default_profile: false, unlock_all: UNLOCK_ALL.load(std::sync::atomic::Ordering::Relaxed), unlocked, closed: false, intro_playing: false, intro_index: 0, intro_list: &INTRO_MOVIES, intro_end: Page::Start, intro_ticks: 0,
            // fe-audit 1019 (each new field on its own line [WORKLOG lesson 4]).
            back_stack: Vec::new(),
            backdrop_live: false,
            // fix-pause-menu: the pause page's own state (each on its line [WORKLOG lesson 4]).
            confirming_restart: false,
            confirm_sel: 1,
            pause_tab: 0,
            // fix-pause-menu2 (each new field on its own line [WORKLOG lesson 4]).
            pause_objectives: Vec::new(),
            // objective-hints (each new field on its own line [WORKLOG lesson 4]).
            pause_objectives_sel: 0,
            pause_objective_lines: std::cell::Cell::new([1; OBJECTIVE_ROWS]),
            pause_objective_top: std::cell::Cell::new(0),
            pause_hint: None,
            // pause-hint (each new field on its own line [WORKLOG lesson 4]).
            // fix-save-profile (each new field on its own line [WORKLOG lesson 4]).
            profile_dir: None,
            profiles: Vec::new(),
            active_profile: None,
            profile: None,
            opts: default_opts(),
            opts_saved: None,
            settings_save_pending: false,
            desync_report: None,
            cn_name: String::new(),
            // codename-entry (each on its own line [WORKLOG lesson 4]).
            cn_typed: String::new(),
            cn_cell: 0,
            cn_from: 0,
            cn_clear_on_key: false,
            cn_box: None,
            cn_delete_row: None,
            cn_reserved: Vec::new(),
            cn_exit: None,
            cn_cheat_checked: false,
            cn_profile_mode: false,
            // nfstats-model (each new field on its own line [WORKLOG lesson 4]).
            mission_stats: None,
            // secret-codes: the letter-grid model starts empty (the game's buffer 0x34e028 begins
            // empty on every page enter [M P_CNNAME 0x213790:46 re-binds the empty buffer]).
            secret: SecretEntry::default(),
            // screen-adjust-model (each new field on its own line [WORKLOG lesson 4]): the game
            // boots the offset at 0/0 (.sbss) [M psiRestoreScreenPos 0x10b940's reset value].
            screen_x: 0,
            // frontend-music: the menus' audio state (own line [WORKLOG lesson 4]).
            music: crate::menu_music::MenuMusic::new(),
            screen_y: 0,
            screen_saved_x: 0,
            screen_saved_y: 0,
            screen_av_saved_x: 0,
            screen_av_saved_y: 0,
            screen_adjust_held: [0; 2],
            screen_adjust_held_ticks: 0,
            paris_dialog: false,
            paris_msg_ticks: 0,
            cheat_medal_rows: Vec::new(),
            cheat_medal_channel: 0,
            // front-end-chain (each new field on its own line [WORKLOG lesson 4]).
            results: None,
            just_completed: false,
            new_reward: false,
            // unlock-popups (each new field on its own line [WORKLOG lesson 4]).
            results_level: 0,
            bonus: None,
            win_movie: false,
            cheat_medal_sel: 0,
            medal_from_cheat: 0,
            win_movie_vol: 0,
            win_movie_polled: 0,
            // mp-menu-flow (each new field on its own line [WORKLOG lesson 4]).
            mp_join: std::array::from_fn(|_| MpJoinAgent::default()),
            mp_scenario: 1,
            mp_level: 0,
            mp_scenario_row: 0,
            // menu-mouse-parity (each new field on its own line [WORKLOG lesson 4]).
            wheel_hover: None,
            mp_map_row: 0,
            mp_options_row: 0,
            mp_bots_row: 1,
            mp_bot_slot: 0,
            mp_bot_char: 0,
            mp_bots: std::array::from_fn(|slot| MpBot::fresh(slot)),
            mp_setup_state: 2,
            mp_setup_sel: 0,
            // mp-setup (each new field on its own line [WORKLOG lesson 4]): the handicap starts 0
            // [M bootup_bootup's roster +0x2c = 0] and the profile bonus mask is empty [L the EE
            // snapshots read bonus words 0 / mp_stuff[0x370] = 0].
            mp_handicap: 0,
            mp_bonus_mask: 0,
            mp_time_limit: 10,
            mp_frag_limit: 10,
            mp_friendly_fire: 0,
            mp_weapon_set: 0,
            mp_radar: 1,
            mp_player_radar: 1,
            // mp-defaults: the boot values [M bootup_bootup 0x1c7e78 — +0x1BC=0 @0x1c7ffc,
            // +0x1C8=1 @0x1c7ff8 (Location Damage On); +0x1C0=2 @0x1c7fac (row 1 = Random), the
            // other enviro rows 0; the EE snapshots read the same [L]]
            mp_player_mods: [0, 1],
            mp_envmods: [2, 0, 0, 0, 0],
            mp_error: 0,
            mp_match_settings: None,
            mp_debriefing: None,
            // credits-data (each new field on its own line [WORKLOG lesson 4]): the credits roll's
            // state (crate::credits::CreditsRoll = the handler's own statics) and the opener.
            credits: crate::credits::CreditsRoll::new(crate::credits::PAGE_CN_AV, 100, false),
            credits_from: None,
            // memcard-save-flow.
            card: CardFlow::default(),
            results_box: false,
            results_improved: false,
            results_save_answer_no: false,

            // menu-sfx (each new field on its own line [WORKLOG lesson 4]).
            /// The sounds this frame's input/page changes started — the host drains and plays them
            /// through nf-audio (never from inside the FrontEnd: tests stay silent).
            sfx_out: Vec::new(),
            // menu-audio-leaks (each new field on its own line [WORKLOG lesson 4]).
            sfx_remove_out: Vec::new(),
            /// `enabled_sound_flags` 0x30d184 — G-048(2): every page open re-keys it [M
            /// 0x21c858:268]; the boot value is the game's FIRST page open — P_LANGUAGE
            /// 0x40000034 rides the manager-create 0x43's direct 0x44 [M 0x21c858:252] and takes
            /// Menu_EnableSounds' default arm → 9 [M 0x1f31f0]. (The ee_start snapshots' 0x0b
            /// [L ee_start 0x30d184] is the value a MISSION inherits from the mission list
            /// 0x4000001c — [M 0x1f31f0 case 0x4000001c] — not a boot value.)
            enabled_sound_flags: menu_enable_sounds(PAGE_LANGUAGE),
            /// The handlers' `menu_movie` static: set once the open pair has played, reset by the
            /// intro/attract movie ends [M P_START 0x20a408:22; P_INTRO 0x209e88:44,58].
            net_notice: None,
            notice: None,
            ended_level: None,
            menu_movie: false,
            // net-online-lobby (each new field on its own line [WORKLOG lesson 4]).
            mp_net_port: 27420,
            mp_hosting: false,
            mp_net_addr: String::new(),
            mp_lobby_rows: Vec::new(),
            mp_net_clip: String::new(),
            mp_net_state: MpNetState::Idle,
            mp_net_error: None,
            mp_net_timeout: 0,
            view_h: 720.0,
            mp_online_rejoin: None,
            mp_auto_rejoin: None,
            mp_session: None,
            // mp-lobby-one-screen: the couch boot words [M the same defaults above; the map
            // starts on MP_MAP_ROWS row 0 — the boot +0x1A8 = 0 is "no map", which the one
            // screen cannot sit on [S]].
            mp_one: crate::mp_lobby::MpLobby::new_host(1, 0x0700_0024, 0, 1, 0, 10, 10, [0, 1], [2, 0, 0, 0, 0],
                std::array::from_fn(MpBot::fresh), "Player 1", false, 0),
            mp_one_published: None,
            mp_one_sent: None,
            mp_lobby_choices: None,
            mp_host_published: None,
            // attract-mode (each new field on its own line [WORKLOG lesson 4]).
            attract_playing: false,
            attract_movie: 0,
            attract_toggle: false,
            attract_opener: Page::Start,
            // death-loop-07 (each new field on its own line [WORKLOG lesson 4]).
            requested_restart: false,
            // fe-audit (each new field on its own line [WORKLOG lesson 4]).
            mp_confirm_from: Page::MpOptions,
            delayed_page: None,
            // G-048(1)/(3)/(4) (each new field on its own line [WORKLOG lesson 4]).
            delayed_iris: false,
            delayed_block: None,
            // The boot manager's page is up from the first 0x43→0x44 [M 0x21c858:252].
            page_open: true,
            paris_card: ParisCardCheck::default(),
            input_block_ticks: 0,
            intro_step: 0,
            intro_movie: false,
            intro_frames: 0,
            intro_live: false,
            intro_skippable: false,
            // menu-alpha-text: Menu_AlphaReset 0x1f31e0's zero state (counter/alpha boot at 0 —
            // .sbss) and Menu_UpdateTextFmt 0x1f3328's phase; MenuManager_Create 0x21b988 also
            // runs the Menu_StringInit 0x1f3540 stub.
            alpha_phase: 0.0,
            alpha: 0,
            text_fmt_count: 0.0,
            text_throb: 0.0,
            cheat_hud: false,
            cheat_coords: false,
            cheat_debug: false,
            cheat_fly: false,
            cheat_misc: [false; 9],
            // reward-after-outro (new field on its own line [WORKLOG lesson 4]).
            results_queued: false,
            // mission-stats-rows (new field on its own line [WORKLOG lesson 4]).
            session_progress: None,
            default_templates: [DefaultTemplate::default(); 2],
            default_slot: None,
        };
        // The boot opens P_START: the pair plays with `menu_movie` clear [M P_START 0x20a408:12-22;
        // the game's boot path P_INTRO → P_START replays it the same way — the intro movie end
        // clears the static [M 0x209e88:44,58]].
        fe.open_pair_sfx();
        fe
    }

    /// The page-open sound pair [M the twelve handlers' msg-0x4c case — SFXRemove(0, 0x1d7/0x470)
    /// then SFXStart(0x1d7), SFXStart(0x470)], gated by `menu_movie`. The pair is emitted as two
    /// events; which one actually sounds depends on which front-end bank the game loaded
    /// ([D SB_0 vs SB_1], the alternation [M Sound_Ready 0x1dceb8:91-96] — the port's front-end
    /// bank state is the host's, so both events go out and the driver's lookup decides).
    fn open_pair_sfx(&mut self) {
        if self.menu_movie { return; }
        // The 0x4c arm removes the pair before restarting it [M 0x20a408:17-22] — without the
        // remove every restart stacked another looping item (several songs at once).
        self.remove_pair();
        self.sfx_out.push(MenuSfx { sound: MENU_SOUND_PAGE_OPEN, id: SFX_MENU_OPEN_MOVE });
        self.sfx_out.push(MenuSfx { sound: MENU_SOUND_PAGE_OPEN, id: SFX_MENU_OPEN_SELECT });
        self.menu_movie = true;
        // frontend-music: the restart also lands on the music channel — the bank-resolved id
        // (0x1d7/0x470 by the resident front-end bank [M 0x1dceb8 case 0x7000048]) applied at the
        // NEXT REDRAW, not at the next input: the sfx channel drains only in `menu_after`, so a
        // restart queued by `tick` (the intro/attract ends, a skipped intro) stayed silent until
        // a key was pressed. `movie_finished` IS the game's restart arm gated by the music
        // state's own `menu_movie` mirror (`jingles_up`), so the two channels never stack: the
        // sfx batch's leading removes kill whichever instance sounds first [M the 0x4c order].
        self.music.movie_finished();
    }

    /// Every front-end page change funnels through here so the open pair rides the transitions
    /// into the pair-playing pages (Start/Main/MissionSelect/Results/MpDebriefing — the port's
    /// stand-ins for the game's restart handlers [M the SFXStart(0x1d7) caller list]; the credits
    /// is the swap, handled below and in `MenuMusic::page_enter`).
    /// [`Self::enter_page`] for the tests and render aids: a page change with the page's own 0x4c
    /// enter work (the cheat-medal list reset, the Screen Adjust held words, the card box state).
    pub fn enter_page_for_test(&mut self, p: Page) {
        self.enter_page(p);
    }

    fn enter_page(&mut self, p: Page) {
        self.page = p;
        self.page_open = true; // [M 0x21c858 case 0x44 — manager+0x1bc = the new page]
        // G-048(2): every page open re-keys the sound flags [M 0x21c858:268 Menu_EnableSounds].
        self.enabled_sound_flags = menu_enable_sounds(p.id());
        self.wheel_hover = None;   // menu-mouse-parity: the hover named a row of the old page.
        if matches!(p, Page::Start | Page::Main | Page::MissionSelect | Page::Results
                    | Page::MpDebriefing) {
            self.open_pair_sfx();
        }
        if p == Page::Credits {
            // The credits' 0x4c is the SWAP, not a pair restart: SFXRemove both, menu_movie = 0,
            // SFXStartMusic(0x27, 0) [M 0x2152b0:89-94] — the music channel's page_enter(Credits)
            // runs it; here only the static clears (a jingle start here died under the same
            // frame's StopJingles and played for under a frame — menu-audio-state).
            self.menu_movie = false;
        }
        if p == Page::MpScenario {
            // [M P_MPSCENARIO_Handler 0x217348:23 — the page's 0x4c open runs
            // Menu_UnlockMPSettings 0x1ff698, re-deriving the reward gates from the bonus words.]
            self.unlock_mp_settings();
            // fe-audit: the same 0x4c selects the row whose +0xc word is MPSettings+0x1A4
            // [M 0x217348:24-25 Menu_SelectItemInControl(…, 0x2df508, 0xd, MPSettings._420_4_)] —
            // boot's 1 and Quick Game's 1 both land on Arena (row 1).
            if let Some(r) = MP_SCENARIO_ROWS.iter().position(|row| row.3 == self.mp_scenario) { self.mp_scenario_row = r; }
        }
        if p == Page::ScreenAdjust {
            self.screen_adjust_held = [0; 2];
            self.screen_adjust_held_ticks = 0;
        }
        if p == Page::CheatMedal {
            // P_CHEATMEDAL's 0x4c: msg 0x39 fetches the list, msg 0x17 resets it — no rows, no
            // selected row [M 0x2086b0:14-16; List_SendMessage 0x2196e8:169-240 zeroes +0x560].
            self.cheat_medal_rows.clear();
            self.cheat_medal_sel = 0;
        }
        if p == Page::ParisEnum {
            self.paris_dialog = false;
            self.paris_msg_ticks = 0;
        }
        if matches!(p, Page::Codename | Page::CnSelect) {
            // The 0x4c open runs Menu_SelectCodenameInControl 0x2028d8 against the codename list
            // control 0x100000eb — the page opens with the active profile's row highlighted
            // [M P_NFSELECT_Handler 0x20aec0:44 + P_CNSELECT_Handler 0x212ad0:42].
            self.select_codename_in_control();
        }
    }

    /// `SFXRemove(0, 0x1d7)` + `SFXRemove(0, 0x470)` [M the twelve handlers' 0x4c arm removes
    /// the pair before restarting it (0x20a408:17-18); P_INTRO's movie arms 0x209e88:38-39,53-54;
    /// P_ATTRACT 0x20a1f0:45-46; Menu_PlayMovie 0x215990]. The events ride `sfx_remove_out`; the
    /// host carries them through `Driver::remove` — all instances of the id, the IOP's KillSFX
    /// walks every matching item [M IRX 0x1f88 → KillSFX 0x1ea4].
    fn remove_pair(&mut self) {
        self.sfx_remove_out.push(SFX_MENU_OPEN_MOVE);
        self.sfx_remove_out.push(SFX_MENU_OPEN_SELECT);
        // frontend-music: the music state's `menu_movie` mirror (`jingles_up`) follows the game's
        // static — Menu_PlayMovie's rm leaves `menu_movie` 0 [M 0x215990:14-19], so a later
        // page-enter/movie-finish restart is not double-gated off.
        self.music.movie_started();
    }

    /// `Menu_PlaySound` [M 0x1f3278]: the gated sounds (0/1/2/8) drop when their
    /// `enabled_sound_flags` bit is clear; 3-7 play ungated; 9 (the switch default) starts nothing.
    fn sfx(&mut self, sound: u8, id: u32) {
        let bit = match sound { 0 => 1, 1 => 2, 2 => 4, 8 => 8, _ => 0 };
        if bit != 0 && self.enabled_sound_flags & bit == 0 { return; }
        self.sfx_out.push(MenuSfx { sound, id });
    }

    /// The cursor landed on a different control of the same page: MENU_SOUND 7 [M Page_Update
    /// 0x21edc8:38-53]. Returns true so the move arms stay one-liners.
    fn focus_moved(&mut self) -> bool {
        self.sfx(MENU_SOUND_FOCUS, SFX_MENU_TICK);
        // Page_Update 0x21edc8 (jal 0x21ee58) runs Menu_AlphaReset 0x1f31e0 when the page's
        // focused control changes (mgr+0x1d2 set) — the per-row-move flash restart.
        self.menu_alpha_reset();
        true
    }

    /// `Menu_AlphaReset` 0x1f31e0 (8 B): `counter = 0.0f` — nothing else (the alpha itself is not
    /// written; the next [`Self::menu_alpha_tick`] lands on sin(0)·64 = 0) [M disasm 0x1f31e0:
    /// `sw zero` 0x1f31e4]. Callers: Page_Update 0x21ee58 on a focus change (wired in
    /// [`Self::focus_moved`]) + Component_SetupInstance 0x1f0e1c under setup flags 0xc0.
    pub fn menu_alpha_reset(&mut self) {
        self.alpha_phase = 0.0;
    }

    /// `Menu_AlphaUpdate` 0x1f3170: `counter += 0.2`, wrap at 6.2831855, `alpha = (s16)(sin
    /// (counter) * 64.0)` [M 0x1f3170's lwc1/swc1 run; the only writer of alpha 0x30d17c].
    /// `MenuManager_Update` 0x21c3d8:35/54 runs it per frame (twice at PS2FramesToSkip == 2).
    pub fn menu_alpha_tick(&mut self) {
        self.alpha_phase += 0.2;
        // The wrap RESETS to 0.0 and the sine is PS2Sinf [M 0x1f3170] (review 2026-10-21).
        if self.alpha_phase >= 6.283_185_5 { self.alpha_phase = 0.0; }
        self.alpha = (nf_game::trig::sinf(self.alpha_phase) * 64.0) as i16;
    }

    /// `Menu_AlphaGet` 0x1f31e8 (8 B): `return alpha` (s16, 0x30d17c) [M disasm `lh` 0x1f31ec].
    /// The game's four readers add it byte-wise into a colour word (Component_SetupInstance
    /// 0x1f0dc4, Label_Update 0x218e68, List_Update 0x21b06c, MenuManager_Update 0x21c64c —
    /// `0x201f3400 | (alpha + 0x7f)`); the draw layer consumes this getter.
    pub fn menu_alpha_get(&self) -> i16 {
        self.alpha
    }

    /// `Menu_UpdateTextFmt` 0x1f3328 (108 B): `count += 0.1` (wrap 2π), `throb = sin(count) ·
    /// 0.03125 + 1.0` [M 0x1f3328 + `swc1` 0x1f3388]. `throb` has NO reader in the binary (the
    /// labels scale 1.0 — [`Self::menu_get_normal_text_fmt`]), so the pulse is a dead retail
    /// effect; the phase still runs from MenuManager_Update 0x21c444/0x21c4e0.
    pub fn menu_update_text_fmt(&mut self) {
        self.text_fmt_count += 0.1;
        // Wrap to 0.0, PS2Sinf [M 0x1f3328] (review 2026-10-21).
        if self.text_fmt_count >= 6.283_185_5 { self.text_fmt_count = 0.0; }
        self.text_throb = nf_game::trig::sinf(self.text_fmt_count) * 0.031_25 + 1.0;
    }

    /// `Menu_GetNormalTextFmt` 0x1f3398 (36 B): `if (sprite) { sprite+0x40 = 1.0f; sprite+0x3c
    /// = 1.0f; }` — the M_LABEL text sprite's (x, y) scales [M sprite = label+0xa4]. Callers:
    /// Label_Update 0x218e48 (focus path) / 0x218f30 (un-focus path).
    pub fn menu_get_normal_text_fmt(&self) -> (f32, f32) {
        (1.0, 1.0)
    }

    /// `Menu_ClearDelayedMessages` 0x1f3508 (52 B): zeroes only the `when` (+4) of all 128
    /// `menu_delay_msg` 0x2ddb00 slots — zeroed `when`s never re-fire (the clock 0x30d190 only
    /// ever increments [M Menu_ProcessDelayedMessages 0x1f3490]), so every pending delayed
    /// message is dropped. Callers: Manager_SendMessage 0x21c858 case 0x44 (page change, skipped
    /// on the keep-page variant) and PS2_DoCardFlow 0x217bd8 state 8 (card-dialog teardown).
    /// The port's queue analog is [`Self::delayed_page`] + [`Self::delayed_block`].
    pub fn menu_clear_delayed_messages(&mut self) {
        self.delayed_page = None;
        self.delayed_block = None;
    }

    /// `Menu_StringInit` 0x1f3540 — literally `jr ra; nop` [M disasm]: a retail stub (the `int`
    /// arg is ignored; MenuManager_Create 0x21b988 passes 32000). Kept as a no-op so the flow
    /// shape matches; its companion globals (string_count.453 0x30d524, menu_counter 0x30d178)
    /// have zero references.
    pub fn menu_string_init(&self) {}

    /// `Menu_StringKill` 0x1f3548 — literally `jr ra; nop` [M disasm]: a retail stub, the Delete
    /// side of [`Self::menu_string_init`] (MenuManager_Delete 0x21c3a4).
    pub fn menu_string_kill(&self) {}

    /// `Menu_SelectCodenameInControl` 0x2028d8 (260 B): strcmp the active codename name
    /// (0x2e1ae8) against `codename_buf` 0x2e1c58 (32-byte rows — 2 defaults then the saved
    /// profiles, count 0x2e1ad4) and highlight the match with msg 0x2e: index = the match,
    /// `count` (no row) on a miss, 0 when the name is empty or the count is 0 [M disasm].
    /// P_NFSELECT_Handler 0x20aec0:44 and P_CNSELECT_Handler 0x212ad0:42 run it on every
    /// page-open (msg 0x4c) against control 0x100000eb, so the codename pages open with the
    /// active profile's row highlighted.
    pub fn select_codename_in_control(&mut self) {
        if !matches!(self.page, Page::Codename | Page::CnSelect) { return; }
        if self.cn_name.is_empty() { self.cursor = 0; return; }
        self.cursor = self
            .profiles
            .iter()
            .position(|p| *p == self.cn_name)
            .map_or(0, |i| 2 + i); // a miss highlights row 0 [disasm 0x2029a0-0x2029b0: a3 = 0] (review 2026-10-21)
    }

    /// Whether the cursor sits on a control the widget layer would blip for ✕/○: the rowed pages'
    /// row, the letter grids' cell. The Screen Adjust bars blip: a focused scroll's ✕ plays
    /// MENU_SOUND 0 and sends 0x4b to the page [M Scroll_Update 0x221b20:400-405] (both bars
    /// share the focused id; the port plays the one blip [S — whether the second bar's update
    /// still runs after the first's 0x4b closed the page is not pinned]).
    fn sfx_selectable(&self) -> bool {
        match self.page {
            Page::CnName => true,
            Page::ScreenAdjust => true,
            _ => self.cursor < self.rows(),
        }
    }

    /// The host's drain: everything the front end started since the last drain, in play order.
    /// The host plays each `id` through nf-audio's driver 2-D start; the events carry the game's
    /// own ids so the bank lookup decides audibility, exactly as the game's `SFXStart` /
    /// `Sound_Play` do [M 0x115a68, 0x1f3278].
    pub fn drain_sfx(&mut self) -> std::vec::Drain<'_, MenuSfx> {
        self.sfx_out.drain(..)
    }

    /// The frame's `SFXRemove(0, id)` events — the host applies them BEFORE the same frame's
    /// starts (the handlers' 0x4c order [M 0x20a408:17-22; menu-audio-leaks]).
    pub fn drain_sfx_removes(&mut self) -> std::vec::Drain<'_, u32> {
        self.sfx_remove_out.drain(..)
    }

    /// credits-data: opens the credits page 0x40000030 — the AV Options Credits row's page change
    /// and the win path's (P_WINGAME 0x215100:48 sends msg 0x44 with 0x40000030 after the
    /// 0x073f0048 movie). `from_page` = the opener's id (the game's page_from 0x523 param),
    /// `music_vol` = `SFXMusicGetVolume()` at enter, `bonus_flag` = GameState[0x52] [M the 0x4c
    /// case 0x2152b0:72-94]. Returns false when credits are already up.
    pub fn open_credits(&mut self, from_page: u32, music_vol: i32, bonus_flag: bool) -> bool {
        if self.page == Page::Credits { return false; }
        self.credits_from = Page::from_id(from_page);
        self.credits = crate::credits::CreditsRoll::new(from_page, music_vol, bonus_flag);
        self.enter_page(Page::Credits);
        self.cursor = 0;
        true
    }

    pub fn rows(&self) -> usize {
        match self.page {
            Page::Start => 1,
            Page::Main => MAIN_ITEMS.len(),
            // fix-menus-real: the game's own rows — Menu_EnumSaves 0x1f7b78:58-66 fills slot 0 from
            // def_codename[0] = Txt 0x29b "New Codename" and slot 1 from def_codename[1], and
            // Menu_PutCodenamesIntoControl 0x1f79c0:15-23 overwrites slot 1 with Txt 0x10002ff "Play
            // without saving" on this page; fix-save-profile: the card's rows follow (one per
            // saved codename [M Menu_EnumSaves 0x1f7b78:24-38 appends each enumerated name]).
            Page::Codename => 2 + self.profiles.len(),
            Page::Difficulty => DIFFICULTIES.len(),
            Page::MissionSelect => CAMPAIGN.len(),
            Page::Records => CAMPAIGN.len(),        // the Records list walks the campaign [M 0x217248:11-13]
            // The Rewards list is the same 12 sp_level records [M P_DSREWARDS 0x2172c8:11-13
            // Menu_AddItemsToControl(…, 0xc, …)]. The wheels' ranges are their own init messages
            // [M C_SBDSGTSCROLL 0x20bcc0:64-67 msg 0x27 (0, 0xd); C_SBDSWPSCROLL 0x20bab0:64-68
            // msg 0x27 (0, 0x1a)] = the tables' row counts.
            // fix-menus-real: the dossier wheel's four rows from the game's own table 0x2dfcd0
            // [L ACTION.ELF .data dump: {0x300019b, 0x280 Records}, {0x300019c, 0x281 Rewards},
            // {0x30000c4, 0x282 Gadgets}, {0x30000ee, 0x19c Weapons}; C_SBDOSSIER 0x216eb0:48-49
            // walks it].
            Page::Dossier => 4,
            Page::Rewards => CAMPAIGN.len(),
            Page::Gadgets => GADGETS_TABLE.len(),
            Page::Weapons => WEAPONS_TABLE.len(),
            Page::Options => 3,                    // the options page stubs three rows [S]
            Page::CnSelect => 2 + self.profiles.len(),
            Page::CnMenu => CN_MENU.len(),
            Page::CnName => 1, // the grid is not a row list; its cursor lives in `secret.cursor`
            Page::CnAdvanced => ADV_ROWS.len(),
            Page::CnMp => MP_ROWS.len(),
            Page::CnAv => AV_ROWS.len(),
            Page::CnControls => CN_CONTROLS_ROWS.len(),
            // credits-data: the credits page has no wheel rows (the two list controls are the
            // roll itself) [M P_CREDITS_Handler 0x2152b0 has no cursor code].
            Page::Credits => 0,
            Page::Intro | Page::ParisEnum | Page::EstHero => 0,
            // unlock-popups: the bonus/win pages have no wheel [M P_NFBONUS 0x209670 /
            // P_WINGAME 0x215100 have no cursor code]; the cheat-medal list has 6 rows
            // [M 0x2086b0's switch over the selection 0..5].
            Page::NfBonus | Page::WinGame => 0,
            // The cheat-medal list's rows — none: the 0x4c resets the list and nothing adds one
            // [M P_CHEATMEDAL 0x2086b0:14-16].
            Page::CheatMedal => self.cheat_medal_rows.len(),
            // The Screen Adjust page has no cursor to walk: its two scrolls share the focused id
            // 0x100001eb [D page 0x40000047], so both take their own axis at once [M
            // Scroll_Update 0x221b20:42-43's id test].
            Page::ScreenAdjust => 0,
            // The MISSION tab's rows [L page 0x4000004b's d1=6 list (153,183,334×120) binds labels
            // 0x16a CONTINUE / 0x16b RESTART / 0x16c QUIT via its m0x11 messages].
            Page::Pause => 3,
            // The FAILED results page is P_ENDMISSION's three rows [M 0x216618:19-27]; the
            // COMPLETED results page (P_NFRESULTS 0x208e78) has NO row list — the page's own
            // action is the hint's ~A Continue (Confirm anywhere).
            Page::Results => if self.outcome == Outcome::Complete { 1 } else { 2 },
            // P_NFSTATS adds no row list — the page sends its table with msg 0x19/0xf cells
            // [M 0x209938:44-123]; the port's rows come from `mission_stats`.
            Page::Stats => 0,
            // ── mp-menu-flow ──
            // The four Join panels — the cursor walks the agents; agents 2-4 stay unjoined (no
            // pads in the port; the game joins them through their own controllers [M msg 0x6a]).
            Page::MpJoin => 4,
            // net-online-lobby: the mode choice's three rows; the host page's Port + Start
            // Listening; the join page's one address row; the lobby mirror has no wheel rows
            // (the lines draw through mp_lobby_lines) [S §2].
            Page::MpMode => 3,
            Page::MpHost => 2,
            Page::MpNetJoin => 1,
            Page::MpLobby => 1,
            // mp-lobby-one-screen: the one screen's row count (the model's own) [S §6.3].
            Page::MpOnlineLobby => self.mp_one.row_count(),
            Page::MpScenario => MP_SCENARIO_ROWS.len(),
            Page::MpMap => MP_MAP_ROWS.len(),
            // The setup page drives agent 1's single pick row (the game's per-agent lists live on
            // the four panel controls; keyboard = agent 1).
            Page::MpSetup => 1,
            Page::MpOptions => MP_OPTIONS_ROWS.len(),
            // Duration + Points/Lives [M P_MPRULES 0x20f790's two list controls 0x10000008/0x100000f6].
            Page::MpRules => 2,
            // Friendly fire, Weapon Set, +0x1BC, +0x1C8, Radar [M P_MPPLAYERMODS 0x2104d0:12-16].
            Page::MpPlayerMods => 5,
            // View distance, +0x1B8, +0x1D4, +0x1D0, vehicles [M P_MPENVIROMODS 0x210030:12-16].
            Page::MpEnviroMods => 5,
            Page::MpBots => MP_BOTS_ROWS.len(),
            Page::MpBotChoose => MP_CHARACTERS.len(),
            // Enabled, Skill, Aim, Hit points, Speed, Trait, Recovery 1, Recovery 2 [M P_MPBOTSETUP
            // 0x211270's eight list controls].
            Page::MpBotSetup => 8,
            Page::MpConfirm => 1,        // the summary page's own Confirm (the hint's ~A Start)
            Page::MpDebriefing => 1,
        }
    }

    /// `Page_SetHelpText` 0x21f2b8's port side: the game binds the FOCUSED row's description
    /// through help_table rows {control id, wildcard 0xf0f0f0f0, Txt label} to the page's help
    /// control 0x10000225 (shipped on 8 pages [D front_end_menus_census.rs]; `Page_Update`
    /// 0x21edc8:59-67 re-runs the walk + the bind every frame, jal 0x21eed0/0x21eee0/0x21eee8)
    /// — this getter is what the draw code calls per focused row instead [S fold: one bind per
    /// draw rather than per frame].
    pub fn row_label<'a>(&self, lang: Option<&'a Lang>, row: usize) -> String {
        let bind = |id: u32| lang.and_then(|l| l.bind(id)).map(str::to_string).unwrap_or_else(|| format!("<{id:#x}>"));
        match self.page {
            Page::Start => bind(0x100_01eb),       // "Press the START button" [M 0x20a408]
            Page::Main => bind(MAIN_ITEMS[row.min(2)]),
            // (CAMPAIGN's name label is +0x04 [M Menu_UpdateWheel 0x1f8388 fills the wheel rows from it].)
            // Row 0 = "New Codename" (Txt 0x29b [M Menu_EnumSaves 0x1f7b78:58-66]), row 1 = "Play
            // without saving" (Txt 0x10002ff [M Menu_PutCodenamesIntoControl 0x1f79c0:15-23]).
            // fix-save-profile: rows 2+ are the card's codenames themselves [M the enumerated
            // rows ARE the names — Menu_EnumSaves copies them straight into the control].
            Page::Codename if row >= 2 => self.profiles.get(row - 2).cloned().unwrap_or_default(),
            Page::Codename => bind([0x29b, 0x100_02ff][row.min(1)]),
            Page::Difficulty => bind(DIFFICULTIES[row.min(2)]),
            Page::MissionSelect => bind(CAMPAIGN.get(row).map_or(0, |c| c.1)),   // +0x04 name [M 0x1f8388]
            Page::Records => bind(CAMPAIGN.get(row).map_or(0, |c| c.1)),          // the list is sp_level's names [M 0x217248:11-13]
            // The Rewards list is sp_level's names [M 0x2172c8:11-13]; the wheels' five visible rows
            // bind the table's +0x04 labels [M Menu_UpdateWheel 0x1f8388:174-203].
            Page::Rewards => bind(CAMPAIGN.get(row).map_or(0, |c| c.1)),
            Page::Gadgets => bind(GADGETS_TABLE.get(row).map_or(0, |g| g.1)),
            Page::Weapons => bind(WEAPONS_TABLE.get(row).map_or(0, |w| w.1)),
            // The dossier wheel's own name labels [L table 0x2dfcd0; C_SBDOSSIER 0x216eb0:48-49].
            Page::Dossier => bind([0x280, 0x281, 0x282, 0x19c][row.min(3)]),
            Page::Options => ["Screen adjust", "Controls", "Back"][row.min(2)].into(),
            // Edit Codename: New Codename, Default, then the card's codenames [L PCSX2 m29].
            Page::CnSelect if row >= 2 => self.profiles.get(row - 2).cloned().unwrap_or_default(),
            Page::CnSelect => bind([0x29b, 0x211][row.min(1)]),   // def_codename 0x2e1b18 [L]
            Page::CnMenu => bind(CN_MENU[row.min(CN_MENU.len() - 1)].1),
            Page::CnName => String::new(), // the grid has no row labels (the model draws its own)
            Page::CnAdvanced | Page::CnMp | Page::CnAv | Page::CnControls => self.opt_rows().get(row).map_or(String::new(), |r| bind(r.label)),
            // credits-data: no rows — the roll's text lives in fe.credits.visible() [M].
            Page::Credits => String::new(),
            Page::Intro | Page::ParisEnum | Page::EstHero => String::new(),
            // unlock-popups: the bonus page's text is `bonus.text_labels` (the composed chain,
            // not a wheel row); the win page has no rows [L its PAGE record]; the cheat-medal
            // list is not in the menu-def (no labels — the handler only reads the selection [M
            // 0x2086b0:19]).
            Page::NfBonus | Page::WinGame | Page::CheatMedal => String::new(),
            // The pause rows are the page data's own labels [L page 0x4000004b's d1=6 list m0x11:
            // 0x16a/0x16b/0x16c — the game's letter-spaced strings]. The ACTIONS are the handler's
            // [M C_GCPAUSE_Handler 0x204408: d1=6 case 0 → MenuManager_Delete (resume), case 1 → the
            // RESTART confirm then ResetMap_LevelToLoad(BaseMap, 0, 1), case 2 → the QUIT confirm
            // (state_quit_166) then 0x7000048].
            Page::Pause => bind([0x16a, 0x16b, 0x16c][row.min(2)]),
            // The FAILED page's three rows in the game's arm order [M P_ENDMISSION_Handler
            // 0x216618:19-27 — `__Menu_Send`'s return IS the row index, so row 0 is the arm-0
            // behaviour]: row 0 = Restart level (the CURRENT level, warm, on the entry checkpoint —
            // fix-restart-target); row 1 = Restart mission (Mission_BaseMapHCode(), cold); row 2 =
            // Quit (0x7000048). The labels are [S — the disc page data holds the originals.]
            Page::Results if self.outcome == Outcome::Failed =>
                ["Restart level", "Restart mission", "Quit to menu"][row.min(2)].into(),
            // The COMPLETED page draws no rows (P_NFRESULTS has none [L page 0x40000036's
            // controls]); rows() is 1 for the wheel arithmetic only.
            Page::Results => String::new(),
            Page::Stats => String::new(),
            // The Screen Adjust page's bars carry no text — the game's page data has no label
            // controls on it, only the two slider bars, the picture and the hint [L page 0x40000047].
            Page::ScreenAdjust => String::new(),
            // ── mp-menu-flow: the wheels' own labels (the tables above) ──
            // The join panels: agent 1's states bind 0x1e8/0x37b/0x1e9 [M C_RBMPSTART 0x20d048's
            // 0x5c/0x4b arms — 0x1e8 "Press ~A to join", 0x37b "Choose Codename", 0x1e9 "Press ~A
            // when ready", 0x39c "Player Ready"]; agents 2-4 show the same 0x1e8 prompt (the
            // port's stand-in — the game's insert-controller text needs a pad [M
            // Menu_UpdateMPControllers 0x1f8d90]).
            Page::MpJoin => match self.mp_join.get(row).map_or(0, |a| a.state) {
                0 => bind(0x1e8),
                1 => bind(0x37b),
                5 => if self.mp_join[row.min(3)].ready { bind(0x39c) } else { bind(0x1e9) },
                _ => bind(0x1e8),
            },
            // net-online-lobby: the port-only pages' own literals [S §2 — the game has no labels
            // for pages it never had; the draw code composes them with the status line].
            Page::MpMode => ["Local", "Host Online", "Join Online"][row.min(2)].into(),
            Page::MpHost => ["Port", "Start Listening"][row.min(1)].into(),
            Page::MpNetJoin => String::new(),   // the address row draws its own text (mp_net_addr)
            Page::MpLobby => String::new(),     // the mirror draws through mp_lobby_lines
            Page::MpOnlineLobby => String::new(), // the one screen draws through mp_lobby_rows [S §6.3]
            Page::MpScenario => {
                let r = row.min(MP_SCENARIO_ROWS.len() - 1);
                if self.mp_scenario_locked(r) { bind(MP_LOCKED_SCENARIO_DESC) } else { bind(MP_SCENARIO_ROWS[r].1) }
            }
            Page::MpMap => bind(MP_MAP_ROWS.get(row).map_or(0, |r| r.1)),
            // The setup page's one row is agent 1's pick: the team (the game's list items are
            // Phoenix 0x1c7 / MI6 0x1c8 [M P_MPSETUP 0x20d7a8]), the character name, or the
            // handicap's own .data string [D 0x30d390..0x30d3c8 — C_RBMPSETUP adds them as raw
            // strings, not Txt labels].
            Page::MpSetup => {
                match self.mp_setup_state {
                    2 => bind([0x1c7, 0x1c8][self.mp_setup_sel.min(1)]),
                    4 => MP_HANDICAPS[self.mp_setup_sel.min(MP_HANDICAPS.len() - 1)].1.into(),
                    _ => bind(MP_CHARACTERS[self.mp_setup_sel.min(MP_CHARACTERS.len() - 1)].1),
                }
            }
            Page::MpOptions => bind(MP_OPTIONS_ROWS.get(row).map_or(0, |r| r.1)),
            // The two list rows' static titles [L the menu-def's msg-0x18 b fields on page
            // 0x40000014: Duration 0x156, Points 0x24c]; the handler re-binds row 1 to 0x3d3
            // "Lives" for the death-limit scenario 0x10 [M P_MPRULES 0x20f790:78-95].
            Page::MpRules => bind([0x156, if self.mp_rules_lives() { 0x3d3 } else { 0x24c }][row.min(1)]),
            // The rows' static titles in page order [L the menu-def msg-0x18 b fields on page
            // 0x40000017: 0x1ae (Friendly Fire, +0x198), 0x24d (Weapon Set, +0x1B4), 0x1ac (+0x1BC),
            // 0x24e (+0x1C8), 0x1e5 (Radar, +0x1C4)].
            Page::MpPlayerMods => bind([0x1ae, 0x24d, 0x1ac, 0x24e, 0x1e5][row.min(4)]),
            // [L page 0x40000028's msg-0x18 b fields: 0x1af (View Distance, +0x1C0), 0x1ab (+0x1B8),
            // 0x1aa (+0x1D4 — the reward-locked row), 0x328 (+0x1D0), 0x5b9 (vehicles, +0x1CC)].
            Page::MpEnviroMods => bind([0x1af, 0x1ab, 0x1aa, 0x328, 0x5b9][row.min(4)]),
            Page::MpBots => {
                let r = row.min(MP_BOTS_ROWS.len() - 1);
                if r == 0 { bind(0x171) }
                else {
                    // The runtime row: "Setup Bot N : Playing Yes/No" — the game sprintf's it per
                    // scroll [M C_SBBOTS 0x210a08:40-59]; the port composes the same labels.
                    let b = &self.mp_bots[r - 1];
                    format!("{} : {} {}", bind(MP_BOTS_ROWS[r].1), bind(0x295), bind(if b.enabled { 0x181 } else { 0x182 }))
                }
            }
            Page::MpBotChoose => bind(MP_CHARACTERS.get(row).map_or(0, |r| r.1)),
            // The Bot Setup page's row titles in its own y order (85..309) [L the menu-def's
            // msg-0x18 b fields on page 0x4000002c: 0x295 (Enabled), 0x247 (Speed), 0x232 (Trait),
            // 0x246 (Aim), 0x15e (Skill), 0x1c6 (Hit points), 0x23a (Recovery 1), 0x249 (Recovery 2)].
            Page::MpBotSetup => bind(MP_BOT_SETUP_LABELS[row.min(7)]),
            Page::MpConfirm | Page::MpDebriefing => String::new(),
        }
    }

    // ── PC mouse support for menu navigation ──
    // Every page keeps the keyboard's actions; the mouse maps onto them: hovering a list row selects it, a left click
    // on the selected row (or anywhere on single-action pages) is Confirm, a click on a wheel's neighbour row scrolls
    // the wheel to it, the ◀ ▶ columns of a value row are Left / Right, right click is Back and the wheel scrolls
    // (Up / Down). Coordinates are the menu's 640×480 space.

    /// The row cursor of the current page (the MP wheels keep their own counters). The tests
    /// read it for the cursor-in-range invariant.
    pub fn page_row(&self) -> usize {
        match self.page {
            Page::MpScenario => self.mp_scenario_row, Page::MpMap => self.mp_map_row, Page::MpOptions => self.mp_options_row,
            Page::MpBots => self.mp_bots_row, Page::MpBotChoose => self.mp_bot_char, _ => self.cursor,
        }
    }
    fn set_page_row(&mut self, r: usize) {
        match self.page {
            Page::MpScenario => self.mp_scenario_row = r, Page::MpMap => self.mp_map_row = r, Page::MpOptions => self.mp_options_row = r,
            Page::MpBots => self.mp_bots_row = r, Page::MpBotChoose => self.mp_bot_char = r, _ => self.cursor = r,
        }
    }
    /// The value-list rows' y (640 space) on the list pages, or None off them. The numbers are the
    /// draw code's own row positions: the option pages draw from `opt_rows()`'s y's and the MP
    /// value pages from the same literals in `menu_overlay`, so they cannot drift. The page_rows
    /// pages (Options, MpMode, MpHost, MpNetJoin) draw their rows centred at y 140+26k
    /// (`page_rows_no_head`), whose ink middle sits ~6 under the pen [M label()'s measured
    /// pen-to-middle offset] — the bands (y0−6, y0+22) centre on y0+8, so y0 = 138+26k. The
    /// MpNetJoin address line is the page's one drawn row: the value label at (200,250,240×18)
    /// puts its middle at 259, so y0 = 251.
    fn list_rows_y(&self) -> Option<Vec<f32>> {
        Some(match self.page {
            Page::CnAdvanced | Page::CnMp | Page::CnAv | Page::CnControls => self.opt_rows().iter().map(|r| r.y).collect(),
            Page::MpRules => vec![191.0, 223.0],
            Page::MpPlayerMods => vec![143.0, 175.0, 207.0, 239.0, 271.0],
            Page::MpEnviroMods => vec![143.0, 177.0, 209.0, 241.0, 273.0],
            Page::MpBotSetup => (0..8).map(|i| 85.0 + 32.0 * i as f32).collect(),
            // The page_rows pages' drawn rows (140/166/192 …): Options [S three stub rows] and
            // the port-only online pages (the y's live here AND in
            // docs/systems/net-online-lobby.md §4, so the draw code and the mouse cannot drift).
            Page::Options | Page::MpMode => vec![138.0, 164.0, 190.0],
            Page::MpHost => vec![138.0, 164.0],
            Page::MpNetJoin => vec![251.0],
            _ => return None,
        })
    }
    // The wheel pages draw the five WHEEL_Y slots (Gadgets/Weapons too — the dossier's own
    // wheels [M menu_overlay's wheel() arms]); Records is a one-row spinner with drawn ◀ ▶, not
    // a wheel, and Pause/ScreenAdjust carry their own geometry. The tests read it.
    pub fn is_wheel_page(&self) -> bool {
        matches!(self.page, Page::Codename | Page::Difficulty | Page::MissionSelect | Page::Dossier | Page::CnSelect | Page::CnMenu
            | Page::Gadgets | Page::Weapons
            | Page::MpScenario | Page::MpMap | Page::MpOptions | Page::MpBots | Page::MpBotChoose)
    }

    /// The wheel slot under (x, y): the drawn rows' bands (WHEEL_Y[slot]−6 … +23, the slots'
    /// 17-tall controls padded to the click shape) across the wheel column (the slots' controls
    /// start at x 304; the band's 290 keeps clear of the emblem). None off them.
    fn wheel_slot_at(&self, x: f32, y: f32) -> Option<usize> {
        if x < 290.0 { return None; }
        WHEEL_Y.iter().position(|&wy| y >= wy - 6.0 && y < wy + 23.0)
    }

    /// The modals and the movie states block the page input the way the keyboard is blocked: the
    /// game's option box clears the queued actions and gates the 0x22 dispatcher [M 0x21c858 case
    /// 0x68 `Input_ClearAllActions`; 0x21c3d8:70], the hint boxes ride the same manager, and the
    /// movies own the screen (P_INTRO's page has no controls [M 0x209e88]). Public: the host and
    /// the tests gate the mouse paths on it.
    pub fn input_blocked(&self) -> bool {
        self.notice.is_some() || self.net_notice.is_some() || self.mp_error != 0
            || self.pause_hint.is_some() || self.intro_playing || self.attract_playing
    }

    /// The pointer moved to (x, y): hovering a drawn row selects it — the same cursor the arrows
    /// would set. Returns whether the selection changed.
    pub fn mouse_move(&mut self, x: f32, y: f32) -> bool {
        if self.input_blocked() { return false; }
        let pick = |rows: &[(f32, f32)], x0: f32, x1: f32| rows.iter().position(|&(a, b)| y >= a && y < b && x >= x0 && x < x1);
        let before = (self.page_row(), self.confirm_sel, self.pause_tab, self.pause_objectives_sel);
        match self.page {
            Page::Main => if let Some(i) = pick(&(0..3).map(|i| (262.0 + 32.0 * i as f32, 290.0 + 32.0 * i as f32)).collect::<Vec<_>>(), 167.0, 473.0) { self.cursor = i; },
            Page::Pause if self.confirming_restart || self.confirming_quit => {
                if let Some(i) = pick(&[(220.0, 254.0), (254.0, 288.0)], 238.0, 403.0) { self.confirm_sel = i; }
            }
            // The tab strip [L the page's four type-1 controls (84/199/339/465,120,·×16)]: hovering
            // a tab shows it — the tab the ◀ ▶ cycle would land on. Only while the MISSION rows are
            // the input (the YES/NO confirm is modal, like the keyboard's).
            Page::Pause if !(self.confirming_restart || self.confirming_quit) && (110.0..140.0).contains(&y) => {
                let tabs = [(84.0, 191.0), (199.0, 331.0), (339.0, 457.0), (465.0, 555.0)];
                if let Some(t) = tabs.iter().position(|&(a, b)| x >= a && x < b) {
                    if t != self.pause_tab {
                        self.pause_tab = t;
                        if t == 1 { self.pause_objectives_sel = self.pause_objectives.len().saturating_sub(1); }
                    }
                }
            }
            Page::Pause if self.pause_tab == 0 => {
                if let Some(i) = pick(&(0..3).map(|i| (192.0 + 33.5 * i as f32, 225.5 + 33.5 * i as f32)).collect::<Vec<_>>(), 153.0, 487.0) { self.cursor = i; }
            }
            // The OBJECTIVES tab's rows [M pause_page's tab-1 arm: rows at y 159+22i from the
            // list's top, the list (98,147,445×190)]: hovering a row scrolls the tab's selection
            // to it — the keyboard's ~V.
            Page::Pause if self.pause_tab == 1 => {
                let n = self.pause_objectives.len().min(OBJECTIVE_ROWS);
                if let Some(i) = self.pause_objective_at(x, y, n) { self.pause_objectives_sel = i; }
            }
            Page::Pause => {}
            // The two scroll bars share the focused id [D page 0x40000047]: there is no bar to
            // pick, so a hover changes nothing.
            Page::ScreenAdjust => {}
            Page::Results if self.outcome == Outcome::Failed => {
                if let Some(i) = pick(&[(200.0, 235.0), (235.0, 273.0)], 197.0, 443.0) { self.cursor = i; }
            }
            // The Join Game panels [L page 0x40000019: (50/328, 103/253, 262×134)]: hovering a
            // panel walks the panel cursor — the keyboard's ~V.
            Page::MpJoin => {
                let panels = [(50.0f32, 103.0f32), (328.0, 103.0), (50.0, 253.0), (328.0, 253.0)];
                if let Some(i) = panels.iter().position(|&(px, py)| x >= px && x < px + 262.0 && y >= py && y < py + 134.0) { self.cursor = i; }
            }
            _ => {
                if self.is_wheel_page() {
                    // The wheel's drawn slots: hovering a row selects it — the wheel re-centres on
                    // it, the row the arrows step to. The row the pointer aimed at rides
                    // wheel_hover so the click confirms it (the re-centre moves the rows under a
                    // stationary pointer; an empty slot — a row out of range — hovers nothing).
                    self.wheel_hover = None;
                    if let Some(slot) = self.wheel_slot_at(x, y) {
                        let r = self.page_row() as i32 + slot as i32 - 2;
                        if r >= 0 && (r as usize) < self.rows() {
                            let r = r as usize;
                            self.wheel_hover = Some(r);
                            if r != self.page_row() { self.set_page_row(r); }
                        }
                    }
                } else if let Some(ys) = self.list_rows_y() {
                    let rows: Vec<(f32, f32)> = ys.iter().map(|&y0| (y0 - 6.0, y0 + 22.0)).collect();
                    if let Some(i) = pick(&rows, 40.0, 600.0) { self.cursor = i; }
                }
            }
        }
        let changed = (self.page_row(), self.confirm_sel, self.pause_tab, self.pause_objectives_sel) != before;
        if changed {
            // The pointer landing on a different control is the game's cursor-over-focus change:
            // MENU_SOUND 7 [M Page_Update 0x21edc8:38-53 — Menu_GetControl picks the control under
            // the cursor sprite, and the focus change plays when both controls sit on one page].
            self.focus_moved();
        }
        changed
    }

    /// A left click at (x, y), as the keyboard action it stands for. Returns whether anything happened.
    pub fn mouse_click(&mut self, x: f32, y: f32) -> bool {
        // The modals and the movie states take the ✕ only — the keyboard's Enter dismisses the
        // box / skips the movie and the page under it takes nothing [M action()'s gates; 0x21c858
        // case 0x68].
        if self.input_blocked() { return self.action(Action::Confirm); }
        // Wheels first: the click acts on the row the pointer hovered, and the hover must not run
        // inside the click (a re-centre would chase the pointer's row one slot further — see
        // wheel_click).
        if self.is_wheel_page() { return self.wheel_click(x, y); }
        // Hover first, so a click lands on the row under the pointer.
        self.mouse_move(x, y);
        // The pause tabs [L page 0x4000004b's four type-1 controls at y 120].
        if self.page == Page::Pause && !(self.confirming_restart || self.confirming_quit) && (110.0..140.0).contains(&y) {
            let tabs = [(84.0, 191.0), (199.0, 331.0), (339.0, 457.0), (465.0, 555.0)];
            if let Some(t) = tabs.iter().position(|&(a, b)| x >= a && x < b) {
                if t != self.pause_tab {
                    self.pause_tab = t;
                    if t == 1 { self.pause_objectives_sel = self.pause_objectives.len().saturating_sub(1); }
                }
                return true;
            }
        }
        // The Records spinner [L page 0x4000003a: the mission spinner 0x10000174 (132,124,376×16)
        // with drawn ◀ ▶ at x 144 / 497, mid y 133]: a click on an arrow walks the campaign — the
        // keyboard's ~V; a click on the row itself is ✕ (back to the Dossier, Enter's action
        // [M action()'s Records arm]); the score rows below are readouts.
        if self.page == Page::Records {
            if (125.0..141.0).contains(&y) {
                if (136.0..152.0).contains(&x) { return self.action(Action::Up); }
                if (489.0..505.0).contains(&x) { return self.action(Action::Down); }
            }
            if (132.0..508.0).contains(&x) && (124.0..140.0).contains(&y) { return self.action(Action::Confirm); }
            return false;
        }
        // The Screen Adjust bars [L page 0x40000047: (304,176,32×128) d1 0, (256,224,128×32) d1 1]:
        // a click on a bar is ✕ — Enter keeps the offset and leaves; a click off the bars does
        // nothing (the page's only controls are the bars, the picture and the hint).
        if self.page == Page::ScreenAdjust {
            let on_v = (304.0..336.0).contains(&x) && (176.0..304.0).contains(&y);
            let on_h = (256.0..384.0).contains(&x) && (224.0..256.0).contains(&y);
            if on_v || on_h { return self.action(Action::Confirm); }
            return false;
        }
        // Value rows: the ◀ / ▶ columns step the value; the rest of an action row confirms.
        if let Some(ys) = self.list_rows_y() {
            if !ys.iter().any(|&y0| y >= y0 - 6.0 && y < y0 + 22.0) { return false; }
            let is_action = match self.page {
                Page::CnAdvanced | Page::CnMp | Page::CnAv | Page::CnControls => self.opt_rows().get(self.cursor).is_some_and(|r| r.kind == OptKind::Action),
                // The mode page's rows, the host Start row and the join address row are actions (a
                // click confirms); the host's port row keeps the value columns [S §4]. The Options
                // page's three rows are actions too — the stubs' ✕ is the keyboard's no-op [M
                // action()'s Options arm], the Back row's ✕ leaves.
                Page::MpMode | Page::MpNetJoin | Page::MpHost | Page::Options => true,
                _ => false,
            };
            if is_action { return self.action(Action::Confirm); }
            if (340.0..400.0).contains(&x) { return self.action(Action::Left); }
            if (400.0..600.0).contains(&x) { return self.action(Action::Right); }
            // A click on the row outside the value columns: the game's ✕ over the row's control
            // blips before the handler decides [M Button_Update 0x1ef948:106].
            self.sfx(MENU_SOUND_SELECT, SFX_MENU_TICK);
            return true;
        }
        match self.page {
            // Pages whose rows are hovered: only a click ON a row confirms.
            // The three rows' controls (167, 262/294/326, 306×28) [L menu-def page 0x40000002]: the
            // last row ends at 326 + 28 = 354.
            Page::Main => if (167.0..473.0).contains(&x) && (262.0..354.0).contains(&y) { return self.action(Action::Confirm); },
            Page::Pause if self.confirming_restart || self.confirming_quit => if (238.0..403.0).contains(&x) && (220.0..288.0).contains(&y) { return self.action(Action::Confirm); },
            Page::Pause if self.pause_tab == 0 => if (153.0..487.0).contains(&x) && (192.0..293.0).contains(&y) { return self.action(Action::Confirm); },
            // The OBJECTIVES tab's rows: a click shows the hovered row's hint — the row's ✕ [M
            // 0x204408's control-1 0x4b activation]. The CONTROLS/SCORE tabs draw no selectable
            // rows; a click does nothing.
            Page::Pause if self.pause_tab == 1 => {
                let n = self.pause_objectives.len().min(OBJECTIVE_ROWS);
                if self.pause_objective_at(x, y, n).is_some() { return self.action(Action::Confirm); }
                return false;
            }
            Page::Pause => {}
            Page::Results if self.outcome == Outcome::Failed => if (197.0..443.0).contains(&x) && (200.0..273.0).contains(&y) { return self.action(Action::Confirm); },
            // The Join panels: a click on a panel is that panel's ✕ (the hover picked it); outside
            // the four panels a click does nothing — the keyboard's Confirm acts on agent 1 only
            // [M action()'s can_join gate].
            Page::MpJoin => {
                let panels = [(50.0f32, 103.0f32), (328.0, 103.0), (50.0, 253.0), (328.0, 253.0)];
                if panels.iter().any(|&(px, py)| x >= px && x < px + 262.0 && y >= py && y < py + 134.0) {
                    return self.action(Action::Confirm);
                }
                return false;
            }
            // The letter grid and the MP setup panels keep the keyboard (typing / the per-agent steps).
            Page::CnName | Page::MpSetup => {}
            // The cheat-medal list is empty on the shipped page (the 0x4c resets it [M 0x2086b0:
            // 14-16]): no drawn row to hit, so a click does nothing; the keyboard's ✕ stays the
            // only press (the empty list's value 0 → the fail arm).
            Page::CheatMedal => {}
            // Single-action pages (the title, the results page, the credits, the summary): a click is ✕.
            _ => return self.action(Action::Confirm),
        }
        false
    }

    /// A left click on a wheel page: the row the pointer hovered (mouse_move's wheel_hover — the
    /// wheel re-centred on it, so it IS the selection) takes the click as its ✕, exactly what
    /// Enter does on it. A direct click with no hover behind it falls back to the slot under the
    /// pointer: the centre row confirms, a neighbour row scrolls the wheel to it, an empty slot
    /// (a row out of range) and anything off the wheel column do nothing.
    fn wheel_click(&mut self, x: f32, y: f32) -> bool {
        let Some(slot) = self.wheel_slot_at(x, y) else { return false; };
        if self.wheel_hover == Some(self.page_row()) { return self.action(Action::Confirm); }
        let d = slot as i32 - 2;
        let r = self.page_row() as i32 + d;
        if r < 0 || r as usize >= self.rows() { return false; }
        if d == 0 { return self.action(Action::Confirm); }
        self.set_page_row(r as usize);
        self.focus_moved()
    }

    /// The option page's rows (empty off the option pages).
    pub fn opt_rows(&self) -> &'static [OptRow] {
        match self.page { Page::CnAdvanced => ADV_ROWS, Page::CnMp => MP_ROWS, Page::CnAv => AV_ROWS, Page::CnControls => CN_CONTROLS_ROWS, _ => &[] }
    }

    /// The committed codename-player settings the Controls page edits: (controller style 0..7,
    /// look inversion) [M PlayerSetting+0xE / +0x0 — Input_ChangeControllerStyle 0x17f5f0,
    /// Input_Update 0x17ee88:50-53]. The committed map is what the pad consumes; the page's own
    /// edits while it is open are the ordinary opts entries behind the enter snapshot.
    pub fn cn_player_settings(opts: &std::collections::HashMap<u32, i32>) -> (u16, bool) {
        let style = opts.get(&0x1000_0025).copied().unwrap_or(0).clamp(0, 7) as u16;
        let invert = opts.get(&0x1000_00c9).copied().unwrap_or(0) != 0;
        (style, invert)
    }

    /// Writes the committed Controls-page values onto the pad config the driver maps with
    /// (`PadConfig.style` / `invert_look` — the game's PlayerSetting+0xE/+0x0 reach the input
    /// pass the same way [M 0x17f5f0, 0x17ee88:50-53]). The windowed host calls this beside the
    /// AV volumes' boot apply; `PadDriver.cfg` is public.
    pub fn apply_cn_pad(cfg: &mut nf_game::input::PadConfig, opts: &std::collections::HashMap<u32, i32>) {
        let (style, invert) = Self::cn_player_settings(opts);
        cfg.style = style;
        cfg.invert_look = invert;
    }

    // --- The picture offset (AV Options → Screen Adjust) [M docs/systems/screen-adjust.md §3] ---

    /// `psiAdjustScreenPos(dx, dy)` 0x10b890: X += dx·12 clamped ±0x1b0 (±432), Y += dy·4 clamped
    /// ±0x30 (±48). `dx`/`dy` are the slider's −1..1 steps (C_SBSCREEN 0x217b08 msg 0x49 passes the
    /// slider value; d1 0 = vertical/Y, d1 1 = horizontal/X).
    pub fn screen_adjust(&mut self, dx: i32, dy: i32) {
        self.screen_y = (self.screen_y + dy * 4).clamp(-0x30, 0x30);
        self.screen_x = (self.screen_x + dx * 12).clamp(-0x1b0, 0x1b0);
    }

    /// P_SCREENADJUST's msg 0x4c (page enter): `psiGetScreenPos(&PS2OldX, &PS2OldY)` 0x217a58:8-10 —
    /// the offset the Cancel path restores [M; Cancel rides the manager's msg 0x6b close
    /// notification, which the ✕ path's 0x5f(1) skips — §2 of the doc].
    pub fn screen_adjust_open(&mut self) {
        self.screen_saved_x = self.screen_x;
        self.screen_saved_y = self.screen_y;
    }

    /// P_SCREENADJUST's msg 0x6b (closed without Confirm): `psiSetScreenPos(PS2OldX, PS2OldY)`
    /// 0x217a58:16-18 [M].
    pub fn screen_adjust_cancel(&mut self) {
        self.screen_x = self.screen_saved_x;
        self.screen_y = self.screen_saved_y;
    }

    /// `psiRestoreScreenPos` 0x10b940 — the Restore Defaults row's offset reset [M 0x214818:107].
    pub fn screen_restore_defaults(&mut self) {
        self.screen_x = 0;
        self.screen_y = 0;
    }

    /// P_CNAVOPTIONS' screen snapshot (`screen_adjust_x/y` 0x30d8e8/ec): taken at page enter and
    /// RE-taken on every re-enter (0x214818:29, 135) — so returning from Screen Adjust updates the
    /// baseline the page's Back restores [M].
    pub fn av_screen_snapshot(&mut self) {
        self.screen_av_saved_x = self.screen_x;
        self.screen_av_saved_y = self.screen_y;
    }

    /// P_CNAVOPTIONS' msg 0x4d Back: `psiSetScreenPos(screen_adjust_x, screen_adjust_y)` 0x214818:82 [M].
    pub fn av_screen_restore(&mut self) {
        self.screen_x = self.screen_av_saved_x;
        self.screen_y = self.screen_av_saved_y;
    }

    /// The picture offset in the menu's 640×480 authoring space: the visible line is 2560 X-units
    /// (MAGH 5 × 512) so 640-space x = X/4; 448 field lines make 480-space y = Y·480/448 = Y·15/14
    /// [M VBlankInt 0x124088 + sceGsSetDefDispEnv 0x226370; the derivation is §3 of the doc].
    pub fn screen_offset_640(&self) -> (f32, f32) {
        (self.screen_x as f32 / 4.0, self.screen_y as f32 * 15.0 / 14.0)
    }

    /// The picture offset as fractions of the visible picture: (X/2560, Y/448) [M §3]. The renderer
    /// (`gpu::screen_adjust_viewport`) moves the whole frame by it: + X right, + Y down — DISPLAY2's
    /// DX/DY place the display area on the monitor, and the page's ◀ / ▲ lower them [M Scroll_Update
    /// 0x221b20 + C_SBSCREEN 0x217b08; S GS manual for the DX/DY meaning].
    pub fn screen_offset_frac(&self) -> (f32, f32) {
        (self.screen_x as f32 / 2560.0, self.screen_y as f32 / 448.0)
    }

    /// The option map with the picture offset folded in: the game saves `psiGetScreenPos`'s X/Y in
    /// the global settings blob next to the AV values [M LS_MakeGlobalSettings 0x1cd9d0], so the
    /// port's option file carries them under [`OPT_SCREEN_X`] / [`OPT_SCREEN_Y`] (settings.rs).
    pub fn opts_with_screen(&self) -> std::collections::HashMap<u32, i32> {
        let mut o = self.opts.clone();
        o.insert(OPT_SCREEN_X, self.screen_x);
        o.insert(OPT_SCREEN_Y, self.screen_y);
        o
    }

    /// Takes a loaded option map: the rows' values, and the picture offset the load restores —
    /// `LS_LoadGlobalSettings` 0x1cdbc8 pulls X/Y and calls `psiSetScreenPos(x, y)` [M], clamped to
    /// psiAdjustScreenPos' limits (±0x1b0, ±0x30 [M 0x10b890]) since the file is hand-editable.
    pub fn set_opts(&mut self, opts: std::collections::HashMap<u32, i32>) {
        self.screen_x = opts.get(&OPT_SCREEN_X).copied().unwrap_or(0).clamp(-0x1b0, 0x1b0);
        self.screen_y = opts.get(&OPT_SCREEN_Y).copied().unwrap_or(0).clamp(-0x30, 0x30);
        self.opts = opts;
    }

    /// The view aspect the game's camera writes at viewer+0x114: 16/9 (0x3fe38e39) with the
    /// widescreen option set, 4/3 (0x3faaaaab) otherwise [M Camera_CalcViewAngles 0x1baf70:28-32].
    /// Split-screen's ×0.5 / ×2 (two viewers) is not modelled — no split-screen view.
    pub fn view_aspect(&self) -> f32 {
        if self.opt_value(0x1000_0223) == 1 { 16.0 / 9.0 } else { 4.0 / 3.0 }
    }

    /// The current value of an option row.
    pub fn opt_value(&self, ctrl: u32) -> i32 { self.opts.get(&ctrl).copied().unwrap_or(0) }

    /// Steps a List row to its next (or previous) item, or moves a slider by 5 within 0..=100 [M the list
    /// controls' f2 3 cycle; the volume sliders are scrolls ranged 0..0x14 (`Scroll_SendMessage` 0x221810
    /// msg 0x27 from P_CNAVOPTIONS_Handler 0x214818:25/28, no wrap via msg 0x69) that `Scroll_Update`
    /// 0x221b20:186-208 moves by 1 per press, and the page applies index·5 (0x214818:72-75) — 21 steps of 5].
    /// The game's single-select ◀▶ option row is the M_RADIO widget, class 9: `Radio_Init`
    /// (0x21f8e0) builds it from the page def, `Radio_SendMessage` (0x21fa50) pumps it
    /// (0x10 add option, 0x1d/0x1e/0x49 select+notify), `Radio_GetIndex` (0x220130) /
    /// `Radio_SetIndex` (0x220180) are the list-index helpers; the port hand-rolls the
    /// behaviour per page [S — same behaviour, no widget layer]. Its per-tick layout member
    /// `Radio_Update` 0x21ff80 (`Menu_Update` 0x1f1dc0 walks each page's controls every tick)
    /// resizes the M_LABEL child (+0x94) into the radio box (+0x70..+0x76 minus the scroll
    /// arrows), hides the widget when +0x7a flags say so and re-runs `Scroll_Update` +
    /// `Label_Update` — pure draw-time layout the port has no counterpart for (the ◀▶ step
    /// here + the draw side's own geometry cover the job) [M 0021ff80 decomp].
    pub fn opt_step(&mut self, row: &OptRow, dir: i32) {
        let v = self.opt_value(row.ctrl);
        let nv = match row.kind {
            OptKind::Slider => (v + SLIDER_STEP * dir).clamp(0, 100),
            OptKind::List if !row.items.is_empty() => {
                let i = row.items.iter().position(|it| it.2 == v).unwrap_or(0) as i32;
                let n = row.items.len() as i32;
                row.items[(i + dir).rem_euclid(n) as usize].2
            }
            _ => return,
        };
        self.opts.insert(row.ctrl, nv);
        // options-census: the MP options rows ARE MPSettings — the game's page writes +0x28/+0x2c
        // [M P_CNMPOPTIONS_Handler 0x2144d8:13-14] and the lobby edits the same record, so the
        // port's FrontEnd fields move with the rows.
        if row.ctrl == 0x1000_0128 { self.mp_player_radar = nv as u32; }
        if row.ctrl == 0x1000_011c { self.mp_handicap = nv; }
        if nv != v {
            // menu-sfx: the spinner's ◀/▶ step, first press — MENU_SOUND 3 (0x1d8) down-count,
            // 4 (0x1d9) up-count; no sound when the value didn't move [M Scroll_Update
            // 0x221b20:186-208 — the min/max guards skip the play; the game's wrap replays the
            // same first-step ids]. The held-repeat ids (5/6) are the host key-repeat's concern.
            self.sfx(if dir < 0 { MENU_SOUND_VAL_DEC } else { MENU_SOUND_VAL_INC },
                     if dir < 0 { SFX_MENU_VAL_DEC } else { SFX_MENU_VAL_INC });
        }
    }

    /// The wheel's visible slots: the game's list pages show five rows (y = 123/152/182/211/241 [M
    /// menu-def rows 0x100000e3/0x100000e4/0x100000e6 on pages 0x4000001c/0x40000025/0x40000023]) with
    /// the selected row centred. Returns (row index, distance from the cursor) pairs.
    pub fn wheel(&self) -> Vec<(usize, i32)> {
        let n = self.rows();
        (-2i32..=2).filter_map(|d| {
            let r = self.cursor as i32 + d;
            (r >= 0 && r < n as i32).then_some((r as usize, d))
        }).collect()
    }

    /// The load's own `MenuManager_Create` re-opens the queued page [M ResetMap_Load 0x1d6360:160-163
    /// — `MenuManager_Create(GameState._32_4_, GameState._28_4_, …)` runs at the load's tail]: the
    /// host calls this when a front-end-map load finishes (the quit arms' 0x4000001c lands on the
    /// mission list, not the placeholder page it left up during the load). Returns whether the page
    /// changed. pause-results-flows.
    pub fn reopen_queued_page(&mut self) -> bool {
        match Page::from_id(self.flow.page) {
            Some(p) if self.page != p => {
                // The load tail's MenuManager_Create is a FRESH manager — the page stack died
                // with the old one [M 0x1d6360:160-163; MenuManager_Create 0x21b908 builds the
                // manager anew].
                self.back_stack.clear();
                self.enter_page(p);
                // reward-after-outro: the queued results page is now up — the load tail's
                // MenuManager_Create ran [M 0x1d6360:160-163]. (The fail menu never queues.)
                self.results_queued = false;
                // The page's own 0x4c row: the mission list opens on the highest unlocked row
                // [M P_NFMAP 0x20b608:58-64]; the others on row 0.
                self.cursor = if p == Page::MissionSelect { self.highest_unlocked() } else { 0 };
                true
            }
            _ => false,
        }
    }

    /// One menu tick: advance the flow machine, run the page's own timers [M the 0x4c/0x50 messages].
    pub fn tick(&mut self) {
        self.flow.main_tick();
        if !self.flow.load_tick() { return; }
        // The Screen Adjust press's lit arrow runs out (see SCREEN_ADJUST_HELD_TICKS).
        if self.screen_adjust_held_ticks > 0 {
            self.screen_adjust_held_ticks -= 1;
            if self.screen_adjust_held_ticks == 0 { self.screen_adjust_held = [0; 2]; }
        }
        // memcard-save-flow: the card flow pumps per frame, the way HandlePS2CardState 0x110b98
        // runs from the game's page handlers [M P_CNMENU 0x213288:14-16's 0x50 pump].
        self.card_tick();
        // fe-audit: the manager's delayed messages [M MenuManager_Update 0x21c3d8:36 →
        // Menu_ProcessDelayedMessages; the 0x13/0xf delays count these 60 Hz ticks (the call runs
        // twice per loop at PS2FramesToSkip == 2, 0x21c3d8:48-56)].
        self.delayed_tick();
        // The same update's alpha pulse + text-format phase [M MenuManager_Update 0x21c3d8:35 —
        // Menu_AlphaUpdate + Menu_UpdateTextFmt run per frame, twice at PS2FramesToSkip == 2].
        self.menu_alpha_tick();
        self.menu_update_text_fmt();
        self.intro_tick();
        // credits-data: the credits page's 0x50 tick; the delayed 0x44/0x5f exit routes the page
        // [M P_CREDITS_Handler 0x2152b0:103-195 — ToMain = msg 0x44/0x40000002 after the win path,
        // PopBack = msg 0x5f back to the opener].
        if self.page == Page::Credits {
            if let Some(exit) = self.credits.tick() {
                match exit {
                    crate::credits::CreditsExit::ToMain => {
                        self.enter_page(Page::Main); self.cursor = 0;
                        // attract-mode: the re-opened page's 0x4c resets the count [M the 0x44
                        // open runs P_MAIN's 0x4c — 0x20a7b0:37 Menu_ResetNoInputCount].
                        self.no_input_frames = 0;
                    }
                    crate::credits::CreditsExit::PopBack(from) => {
                        self.page = Page::from_id(from).unwrap_or(Page::Main);
                        self.cursor = 0;
                        // [M the 0x5f re-open rides 0x44 lparam 5 → the opener's 0x4c reset]
                        self.no_input_frames = 0;
                    }
                }
            }
        }
        // The title/main 240-frame flash [M 0x20a408's delayed 0x100000fa toggle at 0xf0 frames].
        if matches!(self.page, Page::Start | Page::Main) {
            self.press_start_on = self.flow.ticks % 240 < 120;
        }
        // net-online-lobby: drive the online session once per menu tick — the host publishes its
        // choices when they change, the join side walks Connecting → lobby → match start [S
        // docs/systems/net-online-lobby.md §2-3].
        self.mp_net_poll();
        // (the `!self.intro_playing` fire guard below: the intro pages never check the count [M
        // only P_START/P_MAIN call Menu_GetNoInputCount]; Main's 0x4c reset lands in intro_tick.)
        // reward-after-outro: while the results page is queued no manager runs — P_START/P_MAIN's
        // no-input counter is not live [M 0x1d6360:160-163], so a long outro cannot attract-open.
        self.no_input_frames = if self.results_queued { 0 } else { self.no_input_frames.saturating_add(1) };
        // attract-mode: the title's and main menu's no-input timeout fires on the tick the count
        // reaches 0xa8c [M P_START 0x20a408 / P_MAIN 0x20a7b0 — `Menu_GetNoInputCount() == 0xa8c`
        // sends 0x44/0x40000035; `Menu_AlphaUpdate` 0x1f3170 increments `frame_counter` before the
        // pages' 0x50 run, so the fire tick reads exactly 0xa8c]. Only these two pages check
        // [M the only `Menu_GetNoInputCount` callers], and the attract page itself never re-fires.
        if !self.attract_playing
            && !self.intro_playing
            && matches!(self.page, Page::Start | Page::Main)
            && self.no_input_frames == ATTRACT_FRAMES
        {
            self.attract_open();
        }
    }

    /// fe-audit: the delayed 0x44 / 0x68 pair C_GONIGHTFIRE / C_GOCODENAMES queue, and the
    /// destination page's own 0x4c block (P_NFSELECT 0x20aec0:75-76 / P_CNSELECT 0x212ad0:73-74:
    /// opened from 0x40000002 they send 0x68/1 and a delayed 0x68/0 at 0xf).
    fn delayed_tick(&mut self) {
        if self.input_block_ticks > 0 && self.input_block_ticks != u32::MAX { self.input_block_ticks -= 1; }
        // G-048(1): the CloseIris's delayed 0x68/1 lands one tick after the call [M 0x202190:7].
        if let Some(n) = self.delayed_block {
            if n <= 1 { self.input_block_ticks = u32::MAX; self.delayed_block = None; }
            else { self.delayed_block = Some(n - 1); }
        }
        let Some((n, page, cursor)) = self.delayed_page else { return };
        if n > 1 { self.delayed_page = Some((n - 1, page, cursor)); return; }
        self.delayed_page = None;
        self.enter_page(page);
        self.cursor = cursor;
        if self.delayed_iris {
            // The CloseIris 0x44's own processing lifts the block (lparam bit 1 clear →
            // `Manager_SendMessage(mgr, 0x68, 0, 0)` [M 0x21c858:314-315]).
            self.delayed_iris = false;
            self.input_block_ticks = 0;
        } else {
            // Both destinations are only queued from Main, so their 0x4c takes the from-Main arm.
            self.input_block_ticks = MAIN_OPEN_BLOCK;
        }
    }

    /// Queues a delayed page change: input blocked now (0x68/1), the page `DELAYED_PAGE_TICKS`
    /// ticks later [M C_GONIGHTFIRE 0x2169b8:29-37, C_GOCODENAMES 0x216b38:29-37].
    fn delay_page(&mut self, page: Page, cursor: usize) {
        self.input_block_ticks = u32::MAX;
        self.delayed_page = Some((DELAYED_PAGE_TICKS, page, cursor));
    }

    /// G-048(1): `Menu_ChangePageCloseIris(page, mgr, ctl)` 0x202190 — the iris close starts now
    /// (`Menu_StartIris(1, …)`, :6 — the draw code reads [`Self::close_iris_in_flight`]), the
    /// delayed 0x68/1 lands the NEXT tick (:7) and the delayed 0x44 `CLOSE_IRIS_PAGE_TICKS` ticks
    /// out (:8-9), whose own processing unblocks input [M 0x21c858:315]. Every caller list
    /// [M the decompile's xrefs]: C_SBNFDFCTY 0x216ca8:16 (difficulty confirm → the SP list),
    /// P_NFSELECT 0x20aec0:103/:108, C_SBNFCN 0x20b390:47 (→ the name entry 0x40000020),
    /// C_SBNFMAP 0x20b8d8:48 (□ → the Dossier), C_SBMPSCEN 0x20c600:45/:142, C_SBMPOPTIONS
    /// 0x20e818:116 (→ 0x40000027), C_SBBOTS 0x210a08:22 (→ 0x4000003f), P_CNSELECT 0x212ad0:105/:112,
    /// C_SBCNSELECT 0x212f58:41, P_CNMENU 0x213288:49, C_SBCNOPTIONS 0x213528:58, C_SBDOSSIER
    /// 0x216eb0:20/:26 (→ the Records/Rewards/Gadgets/Weapons wheel rows), C_SBMPMAP 0x217538:17.
    fn close_iris_page(&mut self, page: Page, cursor: usize) {
        self.delayed_iris = true;
        self.delayed_block = Some(1); // [M 0x202190:7 — the 0x68/1 delay]
        self.delayed_page = Some((CLOSE_IRIS_PAGE_TICKS, page, cursor));
    }

    /// G-048(1): a CloseIris page change is in flight — the iris-close draw window (the game's
    /// `Menu_StartIris(1, …)` + `Menu_PlayIris(1, …)` per tick [M 0x202190:6, the callers' 0x50s]).
    pub fn close_iris_in_flight(&self) -> bool { self.delayed_page.is_some() && self.delayed_iris }

    /// boot-flow / fe-audit: the intro pages' own 0x50 handlers, one per menu tick, plus the
    /// manager's movie counter. P_INTRO (boot) plays [`INTRO_MOVIES`] then opens the title; START
    /// → P_PARISENUM → P_ESTHERO plays [`ESTHERO_MOVIE`] then opens Main. GameFlow stays in its
    /// runner state throughout — these are menu background movies (`psiStartBackgroundMovie` +
    /// msg 0x68), not GameFlow state 6 [M 0x209e88:62-63, 0x20a060:24-25].
    fn intro_tick(&mut self) {
        if !self.intro_playing { return; }
        // `Menu_UpdateMovieCounter` while the movie plays [M 0x21c3d8:37-39, 0x215970 — the grace
        // byte DAT_002e1c4c counts down]; the headless countdown stands in for psiMovieFinished
        // when no real player decodes.
        if self.intro_movie {
            self.intro_ticks = self.intro_ticks.saturating_add(1);
            if !self.intro_live {
                self.intro_frames = self.intro_frames.saturating_sub(1);
                if self.intro_frames == 0 { self.intro_movie = false; }
            }
        }
        match self.page {
            // G-048(4): P_PARISENUM's 0x50 [M 0x20a648:26-47] — the box's message-box pump runs
            // `Menu_EnumSaves(page, 1)` per tick (the 0x4c's own call is the same function at
            // state 0 [M 0x1f7de8:24, :53-58]) while `DAT_002e1b0a` is clear, and the tick that
            // sees it set sends the 0x44 to P_ESTHERO 0x40000043 lparam 1 (:39-47). The card
            // machine pumps once per menu tick [M PS2PollMemoryCard 0x110fa0 from
            // MenuManager_Update 0x21c3d8:45-47] — the port collapses the two pumps into this arm.
            // The old "check is done on the first 0x50 [S]" is gone: the box now lasts the card
            // machine's walk (see [`ParisCardCheck`]; the sceMc latency is the [S] part).
            Page::ParisEnum => {
                self.paris_card.tick();
                self.paris_card.enum_step();
                // PS2_DoCardFlow's box side [M 0x217bd8:144-175]: the first frame a message stands
                // opens the box page; each message frame counts toward the memo's line-count lag.
                if self.paris_card.flow_msg != 0 && !self.paris_card.flow_done() {
                    self.paris_dialog = true;
                    self.paris_msg_ticks = self.paris_msg_ticks.saturating_add(1);
                }
                if self.paris_card.flow_done() {
                    self.paris_dialog = false; // the flow's end closes the box (0x5f) [M :42-45]
                    // PS2_DoCardFlow 0x217bd8 state 8: the card-dialog teardown runs
                    // Menu_ClearDelayedMessages 0x1f3508 before the flow's queued page opens
                    // [M 0x218470 — Clear + state[2] = 0].
                    self.menu_clear_delayed_messages();
                    self.enter_page(Page::EstHero);
                    self.intro_step = 0; // P_ESTHERO's 0x4c [M 0x20a060:12-13]
                }
            }
            Page::EstHero => {
                if self.intro_step == 1 {
                    // [M 0x20a060:16-25]: grace 0xb4, skippable, the pair removed, menu_movie = 0,
                    // psiStartBackgroundMovie(0x73b0048), input block 0x68/1.
                    self.start_intro_movie(0, ESTHERO_TICKS, true);
                }
                self.intro_step += 1;
                if self.intro_step > 1 && !self.intro_movie {
                    // The finish arm [M 0x20a060:28-45]: the pair restarts while it is down, the
                    // block lifts, 0x44 → Main 0x40000002 with lparam 1.
                    self.open_pair_sfx();
                    self.intro_playing = false;
                    self.enter_page(Page::Main);
                    self.cursor = 0;
                    // attract-mode: Main's 0x4c resets the count [M P_MAIN 0x20a7b0:37].
                    self.no_input_frames = 0;
                }
            }
            Page::Intro => {
                // [M 0x209e88:16-37]: while movie_283 is 1..3 the page waits on psiMovieFinished;
                // the finish restarts the pair while it is down (c4a = 1).
                if (1..=3).contains(&self.intro_step) {
                    if self.intro_movie { return; }
                    self.open_pair_sfx();
                }
                self.intro_step += 1;
                match self.intro_step {
                    // [M :38-47 / :53-62]: c4c = 0, c49 = 0 (unskippable), the pair removed, then
                    // 0x7370048 / 0x7380048.
                    1 | 2 => {
                        let i = self.intro_step as usize - 1;
                        self.start_intro_movie(i, INTRO_MOVIE_TICKS[i], false);
                    }
                    // [M :49-51]: 0x44 → the title 0x40000009 with lparam 1. menu_movie is 1 from
                    // the finish arm, so the title's 0x4c restarts nothing [M 0x20a408:17-23].
                    _ => {
                        self.intro_playing = false;
                        self.enter_page(Page::Start);
                        self.cursor = 0;
                        self.no_input_frames = 0; // P_START's 0x4c [M 0x20a408:43]
                    }
                }
            }
            // The run's page went away (a test set another page): the run is over.
            _ => { self.intro_playing = false; self.intro_movie = false; }
        }
    }

    /// One intro movie starts on the menu's background slot: `skippable` = DAT_002e1c49, the
    /// grace counter restarts, the pair is removed and `menu_movie` cleared [M 0x209e88:39-47,
    /// 0x20a060:17-24].
    fn start_intro_movie(&mut self, index: usize, ticks: u32, skippable: bool) {
        self.intro_index = index;
        self.intro_frames = ticks;
        self.intro_live = false;
        self.intro_movie = true;
        self.intro_ticks = 0;
        self.intro_skippable = skippable;
        self.remove_pair();
        self.menu_movie = false;
    }

    /// attract-mode: the timeout's open — `Manager_SendMessage(own page, 0x44, 0x40000035, 0)`
    /// [M P_START 0x20a408 / P_MAIN 0x20a7b0]. The manager pushes the opener [M 0x21c858 case
    /// 0x44] and hands the attract page its 0x4c [M `P_ATTRACT_Handler` 0x20a1f0]: `movie.291`
    /// 0x30d368 toggles, the movie code is picked (the opener id arrives as the 0x4c's param_6
    /// [M 0x21c858:345]), the menu-music pair is removed and `psiStartBackgroundMovie(code, 0,
    /// vol)` replaces the looping backdrop on the one BGFMV slot — the host does the movie and
    /// the music through `movie::Player` / the sound layer, this only tracks the state.
    fn attract_open(&mut self) {
        self.attract_opener = self.page;
        self.attract_toggle = !self.attract_toggle; // [M movie.291 0x30d368]
        // [M 0x20a1f0's 0x4c pick: `(param_6 != 0x40000002) || movie_291` → A, else B]
        self.attract_movie = if !matches!(self.attract_opener, Page::Main) || self.attract_toggle {
            ATTRACT_MOVIE_A
        } else {
            ATTRACT_MOVIE_B
        };
        // The attract 0x4c kills the pair before its movie starts [M 0x20a1f0:16-35]; the movie
        // start also clears the static (Menu_PlayMovie's tail [M 0x215990]).
        self.remove_pair();
        self.menu_movie = false;
        self.attract_playing = true;
    }

    /// attract-mode: the movie's end — `P_ATTRACT_Handler`'s 0x50 sees `psiMovieFinished` 0x1082e8
    /// [M 0x20a1f0:39-54]: the menu-music pair restarts (`SFXStart(0x1d7,0)`/`SFXStart(0x470,0)`
    /// — the host applies it when the menu music lands), the input block lifts (0x68/0), then
    /// `Manager_SendMessage(own page, 0x5f, 0, 0)` re-opens the stacked opener [M 0x21c858 case
    /// 0x5f], whose 0x4c resets the no-input count [M `Menu_ResetNoInputCount` at 0x20a408's
    /// tail / 0x20a7b0:37]. The host calls this when its player finished; the skip funnels here
    /// too (the game's StopMovie → the same 0x50 path on the next tick — the port collapses the
    /// pair). A no-op when the attract is not up.
    pub fn attract_movie_finished(&mut self) {
        if !self.attract_playing { return; }
        self.attract_playing = false;
        self.attract_movie = 0;
        self.page = self.attract_opener;
        self.no_input_frames = 0; // [M the opener's 0x4c Menu_ResetNoInputCount]
        // The 0x50 restart [M 0x20a1f0:45-50 — remove+start gated on menu_movie==0]: the opener
        // page is already set, so the pair restarts right here.
        self.menu_movie = false;
        self.open_pair_sfx();
    }

    /// Is the manager's movie-skip poll armed — a front-end movie that accepts the skip is up?
    /// The game arms the skip byte `DAT_002e1c49` on the START movie [M P_ESTHERO_Handler
    /// 0x20a060:18] and on the attract trailer [M P_ATTRACT_Handler 0x20a1f0:18/:28]; the boot
    /// logos clear it, so they are never armed [M P_INTRO_Handler 0x209e88:41,:55].
    pub fn movie_skip_armed(&self) -> bool {
        self.attract_playing || (self.intro_playing && self.intro_movie && self.intro_skippable)
    }

    /// The manager's ONE movie-skip poll, for every front-end movie kind:
    /// `MenuManager_Update` 0x21c3d8:37-43 reads the skip action while a movie plays
    /// (`Menu_InputAction(-1, 0x19, 4)`) and calls `Menu_StopMovie(0)`, which stops the movie
    /// only when it accepts the skip (`DAT_002e1c49`) AND the grace (`DAT_002e1c4c`) has run
    /// out [M Menu_StopMovie 0x215a50:6 — the counter ticks down per manager tick,
    /// `Menu_UpdateMovieCounter` 0x215970:6-8]. The attract trailer opens with no grace
    /// [M 0x20a1f0:17-19,:27-29]; the START movie with the 180-tick one (ESTHERO_GRACE)
    /// [M 0x20a060:17-18]; the boot logos never accept the skip. Returns true when a movie was
    /// stopped — the caller swallowed the action either way (the game's msg 0x68/1 input block
    /// owns these pages [M 0x20a060:25, 0x20a1f0:37]).
    pub fn movie_skip_poll(&mut self) -> bool {
        if !self.movie_skip_armed() { return false; }
        if self.attract_playing {
            self.attract_movie_finished();
            return true;
        }
        if self.intro_ticks >= ESTHERO_GRACE {
            self.intro_movie = false;   // psiStopBackgroundMovie [M 0x215a50:11]
            self.intro_live = false;
            self.intro_frames = 0;
            return true;
        }
        false
    }

    /// The pause page opens over a running mission (the game's GS_PauseGame [M 0x17d178 pauses the
    /// sim; Player_Update 0x193600:73 opens page 0x4000004b]; the port only tracks the page — the
    /// caller pauses its own loop, and the sound hold:
    /// `MenuManager_Create` with `pause_sound` runs `SFXPause`+`SFXPauseAllStreams` [M 0x21b908:121-124],
    /// which the host applies through `Sound::set_paused` when this page comes up).
    pub fn open_pause(&mut self) -> bool {
        if self.page != Page::Pause && self.flow.current_level != FRONTEND_LEVEL && self.flow.current_level != 0 {
            self.enter_page(Page::Pause);
            // MenuManager_Create zeroes the static on every manager open [M 0x21b908:125] — the
            // pause page's own 0x4c starts no pair (P_PAUSE 0x203c28 has no pair calls), and the
            // next front-end page after the unpause restarts it fresh [M 0x21c2b0:15]. The music
            // state's mirror follows the static (menu-audio-state).
            self.menu_movie = false;
            self.music.jingles_up = false;
            self.cursor = 0;
            self.pause_tab = 0;
            self.confirming_restart = false;
            self.confirming_quit = false;
            self.confirm_sel = 1;   // the YES/NO list opens on NO [L m0x1d:1; M 0x204408:181/204]
            // objective-hints: a fresh pause has no hint box up and the objectives list's
            // selection comes from the tab's populate (per-entry reset [M 0x204840-0x204850]).
            self.pause_hint = None;
            self.pause_objectives_sel = 0;
            true
        } else { false }
    }

    /// The OBJECTIVES row under the mouse, of the first `n`.
    fn pause_objective_at(&self, x: f32, y: f32, n: usize) -> Option<usize> {
        if !(98.0..543.0).contains(&x) { return None; }
        let (lines, first) = (self.pause_objective_lines.get(), self.pause_objective_top.get());
        if y >= 159.0 + (OBJECTIVE_VIEW as f32 - 0.5) * OBJECTIVE_LINE { return None; }
        (first..n).find(|&i| {
            let top = pause_objective_y(&lines, first, i) - OBJECTIVE_LINE * 0.5;
            y >= top && y < top + lines[i] as f32 * OBJECTIVE_LINE
        })
    }

    /// pause-hint: ✕ on the OBJECTIVES tab — `C_GCPAUSE_Handler` 0x204408's control-1 0x4b arm
    /// [M 0x205b98-0x205c34]: the selected row's record hint (−1 → 0x31d), control 8 hidden, then
    /// `Menu_CreateOptionBox(player, hint, 10, 1, 0)` pushes page 0x4000002f over the pause
    /// (msg 0x44 arg 2 keeps the pause page drawn beneath [M Manager_SendMessage 0x21c858 case
    /// 0x44: bit 2 parks it in +0x1c0, still updated each frame [M MenuManager_Update
    /// 0x21c3d8]]) and re-keys the sound gates to the box page's (`Menu_EnableSounds` → 9
    /// [M 0x1f31f0 default arm]). The box is sized for this hint's own lines
    /// (`fe_pages::HintBoxView::size_lines`). Returns false with no rows.
    pub fn open_objective_hint(&mut self) -> bool {
        let n = self.pause_objectives.len();
        if n == 0 { return false; }
        let hint = self.pause_objectives[self.pause_objectives_sel.min(n - 1)].hint;
        // No-hint records (−1 = 0xffffffff) show label 0x31d [M 0x204408 `if (iStack_304 == -1)
        // iStack_304 = 0x31d`].
        let hint = if hint == 0xffff_ffff { 0x31d } else { hint };
        self.pause_hint = Some(hint);
        self.enabled_sound_flags = menu_enable_sounds(crate::fe_pages::HINTBOX_PAGE);
        true
    }

    /// pause-hint: the box closes — its OK row (✕, msg 0x4b: option_return = the row's value 3)
    /// or a cancel (△, msg 0x6d: option_return 4) both send the manager msg 0x5f [M
    /// C_LBMSGOPTIONS_Handler 0x2022a0], whose stack pop sends 0x44 back to the pause page
    /// (`Menu_EnableSounds(0x4000004b)` → 0xb [M 0x21c858 case 0x5f → case 0x44]); the pause
    /// page's next 0x50 sees the non-zero option_return and re-shows control 8 [M P_PAUSE_Handler
    /// 0x203c28:19-24].
    pub fn close_objective_hint(&mut self) {
        self.pause_hint = None;
        self.enabled_sound_flags = menu_enable_sounds(PAGE_PAUSE);
    }

    /// A mission ended [M Mission_Update 0x182c60]. Cases 2/3 (failed) and 6 (complete) only set
    /// `LevelToEndTo` and count down; case 4 then splits on MissionState [M :65-81]:
    /// - complete (MissionState 6): +0x1c = 0x40000036, `ResetMap_LevelToLoad(LevelToEndTo, 0, 0)`
    ///   and `GameFlow_PushState(60.0, 7, …)` — the outro (or the front end) loads and the results
    ///   page opens on the front-end map [M :66-75].
    /// - failed: `MenuManager_Create(0x80000004, 0x40000042, …)` + `GS_PauseGame(1)` — the fail
    ///   menu opens OVER THE PAUSED MISSION and nothing loads [M :77-80]. The load only comes from
    ///   the fail menu's own row (P_ENDMISSION 0x216618:11-30).
    /// The unlock is NOT here: the results page's enter runs `Menu_SetLevelBonus(GameState+0x48,
    /// medal, 0)` [M 0x208e78:169], which the port drives through [`FrontEnd::results_enter`].
    pub fn mission_ended(&mut self, outcome: Outcome, stats: Stats) {
        // The level the mission ended on, captured NOW: a later front-end load overwrites
        // `flow.current_level` (GameState+0xc) with 0x07000048 — REPLAY then reloaded the menu
        // map instead of the mission (menu-e2e-singleplayer finding 1).
        self.ended_level = Some(self.flow.current_level);
        self.outcome = outcome;
        self.stats = stats;
        // death-loop-07: the end's own load is not a REPLAY pick — the marker only rides the fail
        // menu's REPLAY row (the player's answer).
        self.requested_restart = false;
        if outcome == Outcome::Failed {
            // [M 0x182c60:77-80] the fail menu 0x40000042 over the paused mission: no level
            // request, no fade, the flow stays where the mission runs. MenuManager_Create runs
            // HERE, so the page is up at once.
            self.enter_page(Page::Results);
            self.cursor = 0;
            return;
        }
        // reward-after-outro: case 4 QUEUES the page — GameState+0x28 = 0x40000036 [M 0x182c60:72]
        // — and the MenuManager_Create runs at the LOAD's tail [M 0x1d6360:160-163], after the
        // outro: the state-6 gate holds until `psiMovieFinished` [M 0x1c98c8 case 6], phase 2
        // resolves the 0x7300xx code to the map [M 0x1d3560; 0x1d6360:173-177]. The port used to
        // `enter_page(Results)` here — the reward screen showed before the ending cut-scene.
        // `reopen_queued_page` (the load tail's stand-in) opens it.
        self.flow.page = PAGE_RESULTS;
        self.results_queued = true;
        // Case 6's `LevelToEndTo`: the outro code 0x073000xx for the levels with an outro
        // (compiled switch [M 0x182c60:89-116]; 0x7000016 → 0x7300017 is the one non-identity
        // entry), the front-end map for the rest — with no outro the plain front-end load's tail
        // opens the page the same way [M 0x1d6360:160-163]. Case 4 runs
        // `ResetMap_LevelToLoad(LevelToEndTo, 0, 0)` — the outro rides the briefing machinery, so
        // the movie wrap plays it and phase 2 returns to the map with the results page [M
        // 0x1d6360/0x1d3560; P_NFRESULTS 0x208e78].
        let end_to = outro_for(self.flow.current_level);
        self.requested_level = Some(end_to);
        self.flow.reset_map_level_to_load(end_to, false, false);
        // The game's order [M 0x182c60:73-74]: the load first, THEN the fade push on top —
        // `GameFlow_PushState(60.0, 7, ...)` [M disasm 0x183054-60: f12 = 0x42700000 = 60.0f, a0 = 7].
        self.flow.push_state(7, 60);
        // G-048(3): NO page opens here. Case 4 only queues GameState+0x1c = 0x40000036
        // [M 0x182c60:72] — the page comes up when the front-end map's load tail runs
        // `MenuManager_Create(GameState+0x20, +0x28)` [M 0x1d6360:160-163], which the host drives
        // through [`Self::reopen_queued_page`]. The manager has no page until then [M the game's
        // manager list is empty during a mission — MenuManager_Monitor 0x21d508:27's in-use check].
        self.page_open = false;
        self.cursor = 0;
    }

    /// G-048(3): the manager's current page — `None` while no page is up (the game's
    /// `manager+0x1bc == 0` [M 0x21c858 case 0x44's walk]; the mission end runs with no page
    /// until the load's `MenuManager_Create` [M 0x1d6360:160-163]). The draw code shows nothing
    /// for the menu overlay when this returns None.
    pub fn up_page(&self) -> Option<Page> { self.page_open.then_some(self.page) }

    /// P_NFRESULTS 0x208e78 case 0x4c against the LIVE progress layer — the results page's enter:
    /// `PlrStat_GetScore(0)` (the commit — the game's param 0 [M :77]) builds the page's fields,
    /// then `Menu_SetLevelBonus(GameState+0x48, medal, 0)` writes the award — the level's
    /// `sp_level+0x10` flag AND the next level's [M :169 → 0x1ffa10:62-66], which
    /// `Menu_GetNightfireStatus` 0x202360 packs for the save. `base_map` = GameState+0x48
    /// (`Mission_BaseMapHCode`), `status` = `Mission_Status()` (6 on this path), `difficulty` =
    /// GameState+0x40. The no-medal line composes Txt 0x10001fd with the codename (len > 1) or
    /// Txt 0x10001fe [M :144-154]. Returns whether the fields were built (the game's
    /// score_table != 0 arm — always true for the SP hashes).
    pub fn results_enter(&mut self, progress: &mut nf_game::progress::Progress, base_map: u32, status: u32, difficulty: u32, lang: Option<&Lang>) -> bool {
        let scored = progress.get_score(base_map, status, difficulty, true); // [M :77 — GetScore(0)]
        // memcard-save-flow: `PlrStats_DoneBetter` 0x199ac0 rides the commit [M 0x1984b0:301-308]
        // — it gates the save prompt (the game checks it on the page's Confirm).
        self.results_improved = scored.as_ref().map(|s| s.done_better).unwrap_or(false);
        let bind = |id: u32| -> String {
            lang.and_then(|l| l.bind(id)).map(str::to_string).unwrap_or_else(|| format!("<{id:#x}>"))
        };
        let fields = scored.map(|s| {
            let idx = progress.table.iter().position(|e| e.hash == base_map).unwrap();
            let th = progress.table[idx].thresholds;
            // The medal compare on the last score, with the target it shows — the NEXT threshold,
            // labelled by the medal just missed [M :98-142]:
            // platinum (≥ +0x10): target +0x10, name 0x2c7, label 0x2cc, emblem 0x300013f [M :135-141];
            // gold (≥ +0xc): target +0x10, name 0x2c8, label 0x2cc, emblem 0x300013e [M :127-133];
            // silver (≥ +8): target +0xc, name 0x2c9, label 0x2cd, emblem 0x3000140 [M :119-125];
            // bronze (≥ +4): target +8, name 0x2ca, label 0x2ce, emblem 0x300013d [M :111-117];
            // none: target +4, name 0x10001fd (composed), label 0x2cf, emblem 0x300019a [M :104-110].
            // The tier is the shared compare chain (nf_game::progress::results_medal), so the
            // page, GetScore's port and the level-end hand-off cannot disagree.
            let medal = nf_game::progress::results_medal(s.last, th);
            let (medal_label, target, target_label, emblem) = match medal {
                4 => (0x2c7u32, th[3], 0x2ccu32, 0x0300_013fu32),
                3 => (0x2c8, th[3], 0x2cc, 0x0300_013e),
                2 => (0x2c9, th[2], 0x2cd, 0x0300_0140),
                1 => (0x2ca, th[1], 0x2ce, 0x0300_013d),
                _ => (0x100_01fd, th[0], 0x2cf, 0x0300_019a),
            };
            // The medal plate's text [M :144-158]: a real medal binds its name; the no-medal line
            // is a FORMAT string (Txt 0x10001fd, "%s") filled with the codename when the buffer
            // holds one (DAT_002e1ae0 > 1 [M :145/151]) or with Txt 0x10001fe ("the next agent").
            let codename = self.active_profile.clone().or_else(|| self.profile.as_ref().map(|p| p.name.clone()));
            let medal_text = if medal_label == 0x100_01fd {
                let fmt = bind(0x100_01fd);
                let sub = match codename.filter(|c| c.chars().count() > 1) {
                    Some(c) => c,
                    None => bind(0x100_01fe),
                };
                fmt.replacen("%s", &sub, 1)
            } else {
                bind(medal_label)
            };
            ResultsFields { score: s.last, target, target_label, medal_label, medal_text, emblem, medal }
        });
        self.results = fields;
        // [M :169 — runs outside the score_table != 0 arm.] The return value (just_completed) is
        // Menu_SetLevelBonus's own: level == 0x0700001b [M 0x1ffa10 tail].
        let medal = self.results.as_ref().map_or(5, |r| r.medal);
        self.just_completed = base_map == 0x0700_001b;
        self.results_level = base_map;
        progress.set_level_bonus(base_map, medal, 0);
        self.new_reward = progress.new_reward;
        // sp_level[i]+0x10 is the packed nightfire status's bits [M 0x202360's OR loop] — mirror
        // the award into the front end's wheel flags (the game reads the same bytes).
        let bits = progress.nightfire_status();
        for (i, u) in self.unlocked.iter_mut().enumerate() {
            *u = bits & (1 << i) != 0;
        }
        // memcard-save-flow: the save moved behind the game's prompt — P_NFRESULTS opens the
        // "Do you want to save your progress?" box (Txt 0x1000206, box 0xb) on the page's
        // Confirm (msg 0x4b) when the commit improved AND a SAVED codename is in play [M
        // 0x208e78:24-32]; the answer drives `request_save` and the card flow shows the
        // game's messages. The Default row and Play-without-saving never prompt [M :33-36 —
        // Menu_UpdateDefaultCodename in memory, no file]. (The box itself opens on the
        // Confirm — the enter only computes the gate.)
        self.results_save_answer_no = false;
        self.results.is_some()
    }

    // ── unlock-popups: the post-results pages ────────────────────────────────────────────────

    /// P_NFBONUS 0x209670 case 0x4c — the 007 Bonus page's enter: `Menu_GetLevelBonuses(level)`
    /// 0x1ffe98 builds the four tier lines (`Menu_HasMedal(level, tier, 0)` 0x202580 + the
    /// entry's label/texture pair [L REWARD_TEXT]), the page's texture is tier 1's [M 0x209670
    /// :22-26] and the text is the tier 1 → 4 → 3 → 2 label chain [M :22-41]. `has_text` = the
    /// game's `DAT_002e1c2c` gate [M :16-43] — the host passes `new_reward`'s value at the open.
    /// `level` = GameState+0x48 at the results ([`FrontEnd::results_level`]).
    pub fn bonus_enter(&mut self, progress: &nf_game::progress::Progress, level: u32, has_text: bool) {
        let idx = nf_game::progress::REWARDS_TABLE.iter().position(|e| e.hash == level);
        let lines = [1u32, 2, 3, 4].map(|tier| {
            let (label, texture) = idx.map_or((0, 0), |i| nf_game::progress::REWARD_TEXT[i][(tier - 1) as usize]);
            RewardLine { has: progress.has_medal(level, tier, 0), label, texture }
        });
        // The send order: tier 1's sprintf first, then tiers 4, 3, 2 appended [M 0x209670:22-41].
        let text_labels = if has_text {
            [0usize, 3, 2, 1].iter().filter(|&&i| lines[i].has).map(|&i| lines[i].label).collect()
        } else {
            Vec::new()
        };
        let texture = if lines[0].has && has_text { Some(lines[0].texture) } else { None };
        self.bonus = Some(BonusFields { level, lines, texture, text_labels, has_text });
    }

    /// P_WINGAME 0x215100 case 0x4c — the win page's enter: the movie state goes up (the game
    /// `psiStartBackgroundMovie(0x073f0048, 0, SFXGetVolume())` [M :12-21]; the port's host plays
    /// the movie while `win_movie` stands) and the page's two gate bytes set [M :13-15 —
    /// DAT_002e1c4a/c49=1, DAT_002e1c4c=0]. The host sets `win_movie_vol` to the real
    /// `SFXGetVolume()` value first.
    pub fn win_enter(&mut self) {
        self.win_movie = true;
    }

    /// P_WINGAME 0x215100 case 0x50 — the host reports the background movie's end
    /// (`psiMovieFinished() != 0` [M :23-38]): the game restarts SFX 0x1d7/0x470, clears the
    /// movie flags, sends the manager msg 0x68 arg 0, then msg 0x44 → 0x40000030 (the credits
    /// page) with arg 1 [M :39-49]. The port lands on [`Page::Credits`] through
    /// [`FrontEnd::open_credits`] with the win page as the source [M :48]. Returns whether the
    /// transition happened (false before the movie ran or on a second call).
    pub fn win_movie_finished(&mut self) -> bool {
        if !self.win_movie { return false; }
        self.win_movie = false;
        // [M 0x215100:29-37] the SFX restart + msg 0x68,0 — the audio side is the host's; the
        // port's model keeps only the page flow. [M :48] the credits open with arg 1:
        let vol = self.win_movie_vol;
        let bonus = self.just_completed; // DAT_002e1c49: the page only runs while the campaign ended
        self.open_credits(PAGE_WIN_GAME, vol, bonus);
        true
    }

    /// P_CHEATMEDAL 0x2086b0 case 0x4b — the cheat-medal page's confirm over control
    /// 0x1000021c's selection [M :19-45]: the game deletes the menu manager and either sets
    /// `switch_channels[99]` + parks the level at 0x27031c (row 0 — the mission-FAIL channel
    /// Mission_Update 0x182c60:23 reads) or grants `medal_from_cheat` 0x30cc74 and sets
    /// `switch_channels[100]` + the level at 0x270320 (rows 1..5 → 999/1/2/3/4 — the mission-PASS
    /// channel [M :24-44]). The port records both; the caller decides what a simulated mission end
    /// does (the page itself has no route into the shipped flow [M the doc on PAGE_CHEAT_MEDAL]).
    /// The value is the selected row's +0x2c4 word, 0 with no selected row [M List_SendMessage
    /// 0x2196e8:463-470] — so the shipped page's empty list always takes the fail arm.
    pub fn cheat_medal_confirm(&mut self) {
        let value = self.cheat_medal_rows.get(self.cheat_medal_sel).copied().unwrap_or(0);
        match value {
            0 => self.cheat_medal_channel = 99, // [M :22-25] no grant
            1..=5 => {
                self.medal_from_cheat = [999, 1, 2, 3, 4][value as usize - 1];
                self.cheat_medal_channel = 100; // [M :41-43]
            }
            _ => {} // [M the switch's default: nothing]
        }
    }

    /// P_NFSTATS_Handler 0x209938's page enter — the Mission Stats rows against the LIVE progress
    /// layer. The game's 0x4c build runs `PlrStat_GetScore(0)` (the commit [M 0x209938:36-38])
    /// and adds the rows; the port mirrors it through `nf_game::stats::stats_rows` (order,
    /// gating, formats — docs/systems/mission-stats.md). `base_map` = GameState+0x48,
    /// `status` = `Mission_Status()` (6 on the results path), `difficulty` = GameState+0x40.
    /// Returns whether the rows were built (the game's `score_table != 0` arm).
    pub fn stats_enter(&mut self, progress: &mut nf_game::progress::Progress, base_map: u32, status: u32, difficulty: u32, lang: Option<&Lang>) -> bool {
        self.mission_stats = nf_game::stats::stats_rows(progress, base_map, status, difficulty, lang);
        self.mission_stats.is_some()
    }

    /// The results sub-pages' 0x4c builds, run by the host right after the action that opened
    /// the page (the game delivers the 0x44 page-change to the new page's handler, whose 0x4c
    /// arm builds against the live progress layer — mission-results-page):
    /// - `Page::Stats` — `P_NFSTATS_Handler` 0x209938 case 0x4c: `PlrStat_GetScore(0)` (the
    ///   commit [M :36-38]) then the rows; the port mirrors it through [`FrontEnd::stats_enter`]
    ///   with `Mission_Status()` 6 (the results path [M 0x182c60:88] — the page only opens from
    ///   the results' Del arm [M 0x208e78:225-230]).
    /// - `Page::NfBonus` — `P_NFBONUS_Handler` 0x209670 case 0x4c: `Menu_GetLevelBonuses`
    ///   ([M :14]) and the tier text ONLY when `DAT_002e1c2c` (the new-reward flag) stands
    ///   [M :16-18] — the port's `new_reward`; [`FrontEnd::bonus_enter`]'s `has_text`.
    /// `progress` is the host's mission-end snapshot (the sim dies with the front-end load; the
    /// game's globals persist in BSS until the next Mission_Init). Rebuilt on every open, like
    /// the game's own enter.
    pub fn results_subpages_enter(&mut self, progress: &mut nf_game::progress::Progress, lang: Option<&Lang>) {
        if self.page == Page::Stats {
            // [M 0x209938:31-36 — GetScore(0), the commit, then the rows.]
            self.stats_enter(progress, self.results_level, 6, progress.difficulty, lang);
        } else if self.page == Page::NfBonus && self.bonus.is_none() {
            let has_text = self.new_reward; // DAT_002e1c2c [M 0x209670:16-18]
            self.bonus_enter(progress, self.results_level, has_text);
        }
    }

    // ── fix-save-profile: the codename profiles (the port's memory card) ──────────────────────

    /// Point the front end at the profiles dir (the port's memory card) and enumerate the saved
    /// codenames — Menu_EnumSaves 0x1f7b78's psiStartSaveEnum/psiGetNextSave walk.
    pub fn set_profile_dir(&mut self, dir: std::path::PathBuf) {
        self.profile_dir = Some(dir);
        self.reload_profiles();
    }

    /// Re-enumerate the card [M 0x1f7b78's row order: the two defaults, then the card's names].
    /// `Menu_FlushEnum` 0x202000 (reset of `Menu_EnumSaves` 0x1f7b78's enumeration machine;
    /// `PS2_DoCardFlow` 0x2184f0's terminal block runs it): the port has no persistent
    /// enumeration state — this synchronous reload re-derives everything, so the flush's job is
    /// subsumed by the rebuild itself [M docs/systems/menu-alpha-text-messages.md]. The same
    /// terminal block's other close-out, `LS_FlushStates` 0x1ce1b0 (12 B: `Load_State = 0;
    /// Save_State = 0` — the LS_* state machines back to idle; also called by
    /// `Menu_UpdateMessageBox` 0x1f7de8:25 when the save gate drops the op) has nothing to
    /// reset here: the port's save/load is a synchronous file write with no async state
    /// machine [M 001ce1b0 + both call sites].
    pub fn reload_profiles(&mut self) {
        self.profiles = self
            .profile_dir
            .as_ref()
            .map(|d| nf_game::profile::Profile::list_dir(d))
            .unwrap_or_default();
    }


    /// The "New Codename" save [M the game's flow: the keyboard page validates through
    /// Menu_IsValidCodename 0x1f9930, Menu_MapDefaultCodename 0x1f7fa8 maps the default
    /// template (fresh unlocks via Menu_SetNightfireStatus 0x2023a0's 0x3, the option
    /// defaults, the cheats reset), then Menu_UpdateMessageBox 0x1f7de8 case 1 writes the
    /// chain under the codename]. `reserved` = the def_codename labels resolved through the
    /// language bank (the game strstr's the name against them [M 0x1f9930's loop]).
    pub fn create_codename(
        &mut self,
        name: &str,
        reserved: &[&str],
    ) -> Result<String, nf_game::profile::CodenameError> {
        let name = nf_game::profile::Profile::check_codename(name, reserved)?;
        let Some(dir) = self.profile_dir.clone() else {
            return Err(nf_game::profile::CodenameError::NoCard);
        };
        let path = nf_game::profile::Profile::path_in(&dir, &name);
        if path.exists() {
            // [M MemCard_ASK_OVERWRITE 0x10ee38 — the port refuses; the host decides]
            return Err(nf_game::profile::CodenameError::Exists);
        }
        let profile = nf_game::profile::Profile::default_codename(&name);
        profile
            .save_to_dir(&dir)
            .map_err(|_| nf_game::profile::CodenameError::Io)?;
        self.reload_profiles();
        self.active_profile = Some(name.clone());
        self.profile = Some(profile);
        self.default_slot = None; // DAT_002e1ae0 = 999 [M P_CNNAME 0x213790:58]
        Ok(name)
    }

    /// The codename page's Confirm on a saved row: load it [M Menu_UpdateMessageBox 0x1f7de8
    /// case 0 → LS_Load 0x1cdfc0 → LS_GetLoadStuff 0x1cd2b0 applies each found block] and move
    /// on to the difficulty page (the same continuation the "Play without saving" confirm
    /// uses [M C_SBNFCN 0x20b390:19-21]).
    pub fn load_codename(&mut self, row: usize) -> bool {
        let Some(name) = self.profiles.get(row.wrapping_sub(2)).cloned() else { return false };
        let Some(dir) = self.profile_dir.clone() else { return false };
        let path = nf_game::profile::Profile::path_in(&dir, &name);
        let Ok(profile) = nf_game::profile::Profile::load_file(&path) else {
            // The game's load-failure dialog [M LOAD_DATA's read/CRC failures push LOADERROR
            // 0x110870:29,49 → msg 7 "Load failed!…", Retry+Cancel 0x10f138; the retry re-runs
            // the load].
            self.card_load_failed(row, false);
            return false;
        };
        // The MSSN nightfire status IS the unlock mask [M Menu_SetNightfireStatus 0x2023a0
        // unpacks it into sp_level[i]+0x10; the MSSN load maps 0 → 0x3].
        let status = profile.progress.nightfire_status();
        for (i, u) in self.unlocked.iter_mut().enumerate() {
            *u = status & (1 << i) != 0;
        }
        self.active_profile = Some(name);
        self.profile = Some(profile);
        self.default_slot = None; // a card row: DAT_002e1ae0 = the row [M 0x20b390:30]
        self.enter_page(Page::Difficulty);
        self.cursor = 1; // Agent [M the wheel starts centred on the middle row]
        true
    }

    /// codename-entry: the Edit Codename list's data load — the file read half of `load_codename`
    /// without the play flow's page change [M C_SBCNSELECT 0x212f58 case 0x4b sel ≥ 2: slot = sel,
    /// strcpy(0x2e1ae8, name), box mode 0 = LS_Load 0x1f7de8:15-17 — then the Edit wheel opens].
    fn load_profile_data(&mut self, row: usize) -> bool {
        let Some(name) = self.profiles.get(row.wrapping_sub(2)).cloned() else { return false };
        let Some(dir) = self.profile_dir.clone() else { return false };
        let path = nf_game::profile::Profile::path_in(&dir, &name);
        let Ok(profile) = nf_game::profile::Profile::load_file(&path) else {
            self.card_load_failed(row, true); // the same LOADERROR dialog [M the mode-0 box]
            return false;
        };
        let status = profile.progress.nightfire_status();
        for (i, u) in self.unlocked.iter_mut().enumerate() {
            *u = status & (1 << i) != 0;
        }
        self.active_profile = Some(name);
        self.profile = Some(profile);
        self.default_slot = None; // a card row: DAT_002e1ae0 = the row [M 0x20b390:30]
        true
    }

    /// `Menu_MapDefaultCodename(0, slot, 0xff)` 0x1f7fa8, the progress side: picking New
    /// Codename (slot 0) or Play without saving / the Edit list's Default row (slot 1) puts the
    /// template in play [M C_SBNFCN 0x20b390:19-23/46, C_SBCNSELECT 0x212f58:33-45]. The unlock
    /// flags come from the template's status (0 → rows 0-1 [M 0x2023a0]), the bonus word and
    /// the game-complete byte from its +0x08/+0x19 [M mask 2 + the closing Menu_SetBonus]; the
    /// name buffer becomes the template's label, so no saved codename stays in play and the
    /// results never offer a save [M P_NFRESULTS 0x208e78:24-36's `1 < DAT_002e1ae0`]. The best
    /// scores stand: the map resets only the mission tallies (PlrStat_ResetForMission
    /// 0x1993a0), not the ScoringTable [M]. The option bytes the template also maps (mask 1/4/8)
    /// live in the port's option file and are not modelled here.
    pub fn map_default_codename(&mut self, slot: u8) {
        let t = self.default_templates[(slot as usize).min(1)];
        let status = if t.status == 0 { 3 } else { t.status }; // [M 0x2023a0]
        for (i, u) in self.unlocked.iter_mut().enumerate() {
            *u = status & (1 << i) != 0;
        }
        let mut p = self.saved_progress().cloned().unwrap_or_default();
        p.bonus[0] = t.bonus;
        p.game_complete = t.game_complete;
        p.set_nightfire_status(status);
        self.session_progress = Some(p);
        self.profile = None;
        self.active_profile = None;
        self.default_slot = Some(slot.min(1));
    }

    /// `Menu_UpdateDefaultCodename(0, slot)` 0x1f8218, the progress side: a default codename's
    /// improved results Confirm and the Edit wheel's Save Codename on the Default row copy the
    /// live status, bonus word and game-complete byte back into the template [M P_NFRESULTS
    /// 0x208e78:33-36, C_SBCNOPTIONS 0x213528:57-60], so the next Play without saving resumes
    /// them. No-op while a saved codename is in play.
    pub fn update_default_codename(&mut self) {
        let Some(slot) = self.default_slot else { return };
        if self.saved_codename_in_play() { return; }
        let status = self.packed_unlocks();
        let bonus = self.bonus_bits();
        let game_complete = self.saved_progress().is_some_and(|p| p.game_complete);
        self.default_templates[slot as usize] = DefaultTemplate { status, bonus, game_complete };
    }

    /// The results save [M P_NFRESULTS 0x208e78 awards the level, then the save prompt's
    /// Menu_UpdateMessageBox 0x1f7de8 case 1 writes the chain under the codename]: mirror the
    /// front-end unlock bits into the profile's progress and write the file. The host syncs
    /// the tally/medals in with `sync_profile_progress` first. No-op without a card/profile.
    pub fn save_profile(&mut self) -> bool {
        self.save_profile_kind().is_none()
    }

    /// The same write with the OS error kind visible — the flow maps `StorageFull` to the
    /// game's card-full message and anything else to "Save failed!" (doc §4). None = written.
    fn save_profile_kind(&mut self) -> Option<std::io::ErrorKind> {
        let (Some(dir), Some(name)) = (self.profile_dir.clone(), self.active_profile.clone()) else {
            return Some(std::io::ErrorKind::NotFound); // the old false: no card / no codename
        };
        let Some(profile) = self.profile.as_mut() else { return Some(std::io::ErrorKind::NotFound) };
        let mut status = 0u32;
        for (i, &u) in self.unlocked.iter().enumerate() {
            if u {
                status |= 1 << i;
            }
        }
        profile.progress.set_nightfire_status(status);
        profile.name = name;
        profile.save_to_dir(&dir).err().map(|e| e.kind())
    }

    /// The host merges the sim's mission tally (best scores, moments, medal bits) into the
    /// active profile before `save_profile` — the game writes its MSSN/BNUS blocks from the
    /// same live state the results page reads [M PlrStat_GetScore's DoneBetter commit +
    /// Menu_SetLevelBonus 0x1ffa10, then the save].
    pub fn sync_profile_progress(&mut self, p: &nf_game::progress::Progress) {
        if let Some(profile) = self.profile.as_mut() {
            profile.progress = p.clone();
        }
    }

    /// The Dossier Records' per-row values [M C_RBDSRECORDS 0x20bf00: the level's best score
    /// at ScoringTable+0x30, the moments value, the bonus count] for the records cursor —
    /// the active profile's progress (the save), else the session layer (zeros without either,
    /// the fresh-boot behaviour).
    pub fn record_row(&self, row: usize) -> (u32, u32, u32) {
        // mission-stats-rows: the game's Records reader is `PlrStats_GetLevelTotals(hash)` — the
        // ONE BSS table — so the read is the save's restored table when a codename is in play and
        // the session's own table otherwise [M C_RBDSRECORDS 0x20bf00:19-26; the save restores
        // into the table, `PlrStats_SetupScoreTable` 0x1990e0; the results commit updates it in
        // place, 0x1984b0:301-315]. The port: the active profile's progress (the save) first,
        // else the session layer the host fills at the mission end.
        let progress = self.profile.as_ref().map(|p| &p.progress).or(self.session_progress.as_ref());
        let Some(progress) = progress else { return (0, 0, 0) };
        let Some(entry) = progress.table.get(row) else { return (0, 0, 0) };
        let hash = nf_game::progress::SP_LEVEL_HASHES.get(row).copied().unwrap_or(0);
        // records-medal: the game's census counts the counters 1..4 whose descriptor KIND is 4
        // (the upgrade group) AND whose own bit stands [M C_RBDSRECORDS 0x20bf00:34-44 — the
        // `if ((cStack_94 != '\0') && (aiStack_a0[0] == 4))` arm; every RewardsTable row keeps
        // its kind-4 descriptor at counter 3 [L ee_start_05.bin 0x2bc920]]. The port counted
        // EVERY earned medal — after a platinum finish it showed 4 where the game shows 1.
        let upgrades = (1..=4u32).filter(|&k| {
            progress.has_medal(hash, k, 0)
                && nf_game::progress::REWARDS_TABLE.iter().find(|e| e.hash == hash)
                    .is_some_and(|e| e.desc[k as usize].kind == 4)
        }).count() as u32;
        (entry.best, entry.rows[0].value, upgrades)
    }

    /// The Records page's medal for campaign row `row`: `(label, emblem texture)` or None when no medal is earned [M
    /// C_RBDSRECORDS 0x20bf00:58-110 — the level's four bonus flags k1..k4 (Menu_GetLevelBonuses +4/+0x10/+0x1c/+0x28):
    /// all four → 0x306/0x300013f, k1..k3 → 0x307/0x300013e, k1+k2 → 0x308/0x3000140, k1 → 0x309/0x300013d
    /// [M disasm 0x20c0e4-0x20c154: the all-four arm loads `addiu r17, 0x306; ori r16, 0x013f`, the
    /// k1..k3 arm `addiu r17, 0x307; ori r16, 0x013e` — the port had the two arms swapped, showing
    /// the gold emblem (0x300013e, the results page's gold texture [M 0x208e78:127-133]) after a
    /// platinum finish and vice versa; fixed 2026-10-30 records-medal].
    pub fn record_medal(&self, row: usize) -> Option<(u32, u32)> {
        // mission-stats-rows: the same one-table read as `record_row` — the save, else the
        // session layer [M C_RBDSRECORDS 0x20bf00:34-44 — Menu_GetLevelBonuses' flags].
        let progress = self.profile.as_ref().map(|p| &p.progress).or(self.session_progress.as_ref())?;
        let hash = nf_game::progress::SP_LEVEL_HASHES.get(row).copied()?;
        let k = |n: u32| progress.has_medal(hash, n, 0);
        if !k(1) { return None; }
        Some(if k(2) && k(3) && k(4) { (0x306, 0x0300_013f) } else if k(2) && k(3) { (0x307, 0x0300_013e) } else if k(2) { (0x308, 0x0300_0140) } else { (0x309, 0x0300_013d) })
    }

    /// One Dossier wheel row's page — the C_SBDOSSIER 0x216eb0:12-31 map the Confirm action walks.
    pub fn dossier_row_page(row: usize) -> Page {
        match row { 0 => Page::Records, 1 => Page::Rewards, 2 => Page::Gadgets, _ => Page::Weapons }
    }

    /// The Rewards page's four bonus rows for campaign row `row`: `(shown, caption label, stamp
    /// texture)` [M C_RBDSREWARDS 0x20c248:21-74 — the caption/texture pair comes from
    /// Menu_GetLevelBonuses 0x1ffe98's struct (RewardsTable entry +0x1c/+0x30, see
    /// REWARD_BONUS), shown via msg 0x2b/2 with the texture msg 0x24; the gates are CUMULATIVE:
    /// row k shows only when Medals 1..k are all earned (the handler's flag chain). No profile →
    /// nothing is shown.]
    pub fn reward_rows(&self, row: usize) -> [(bool, u32, u32); 4] {
        let hash = nf_game::progress::SP_LEVEL_HASHES.get(row).copied().unwrap_or(0);
        // The game reads the `bonus` global [M Menu_GetLevelBonuses 0x1ffe98 → Menu_HasMedal(.., 0)],
        // which a Play-without-saving session's awards also fill — the session layer.
        let medal = |k: u32| self.saved_progress().map_or(false, |p| p.has_medal(hash, k, 0));
        let mut all = true;
        let mut out = [(false, 0u32, 0u32); 4];
        for (k, slot) in (1u32..=4).zip(out.iter_mut()) {
            all = all && medal(k);
            let bonus = &REWARD_BONUS.get(row).copied().unwrap_or_default()[k as usize - 1];
            *slot = (all, bonus.0, bonus.1);
        }
        out
    }

    /// One wheel row's bound data: `(preview texture, name label, description label, upgrade
    /// caption, unlocked)` [M Menu_UpdateWheel 0x1f8388 — the preview control's msg 0x24 takes
    /// +0x00, the five wheel rows bind +0x04, the description control binds +0x08 when +0x10 ≠ 0
    /// (else +0x14, and the preview dims to 0x60606060); the upgrade caption is the selected
    /// row's handler compose: C_SBDSGTSCROLL 0x20bcc0:75-111 / C_SBDSWPSCROLL 0x20bab0:76-89 —
    /// `sprintf("%s\n%s", desc, Txt_BindLabel(cap))` (the format string 0x30d358 is "%s\n%s" [D])
    /// when `Menu_GetObjectUpgradeLevel` 0x2025f8's level ≠ 0].
    pub fn wheel_row(&self, row: usize, table: &[(u32, u32, u32, u32)]) -> (u32, u32, u32, Option<u32>, bool) {
        let Some(&(preview, name, desc, object)) = table.get(row) else { return (0, 0, 0, None, false) };
        let unlocked = true; // every boot-state row reads +0x10 = 1 [L]; no runtime writer found [S]
        let level = self.saved_progress().map_or(0, |p| p.object_upgrade_level(object as u32, 0));
        let cap = if object == 0 && table.len() == WEAPONS_TABLE.len() { None } else if table.len() == GADGETS_TABLE.len() { gadget_suffix(object as u32).filter(|_| level != 0) } else { weapon_suffix(object as u32, level) };
        (preview, name, desc, cap, unlocked)
    }

    /// The Gadgets wheel's row `row` [M ds_gadgets 0x2e0150; the suffix map 0x20bcc0:82-104].
    pub fn gadget_row(&self, row: usize) -> (u32, u32, u32, Option<u32>, bool) { self.wheel_row(row, &GADGETS_TABLE) }

    /// The Weapons wheel's row `row`, with row 0 = the overview P_DSWEAPONS rewrites [M
    /// 0x217038:11-33 — ds_weapons[0] +0x00/+0x04/+0x08 per `Menu_GetObjectUpgradeLevel(0, 0)`,
    /// the watch's 3-member gold group → levels 0..3].
    pub fn weapon_row(&self, row: usize) -> (u32, u32, u32, Option<u32>, bool) {
        if row != 0 { return self.wheel_row(row, &WEAPONS_TABLE); }
        let (preview, name, desc) = self.weapon_overview_row();
        (preview, name, desc, None, true)
    }

    /// The Weapons overview row [M P_DSWEAPONS 0x217038:11-33's level table].
    pub fn weapon_overview_row(&self) -> (u32, u32, u32) {
        let level = self.profile.as_ref().map_or(0, |p| p.progress.object_upgrade_level(0, 0)).min(3);
        match level {
            1 => (0x0300_014f, 0x3c5, 0x3c6),
            2 => (0x0300_00f2, 0x33e, 0x35a),
            3 => (0x0300_0150, 0x3c7, 0x3c8),
            _ => (0x0300_00f3, 0x33d, 0x359),
        }
    }

    /// The intro movie the P_INTRO run currently shows [M 0x209e88's movie_283 counter].
    pub fn intro_movie_code(&self) -> u32 { self.intro_list[self.intro_index.min(self.intro_list.len() - 1)] }

    /// boot-flow: the boot P_INTRO run — the EA and MGM logos, then the title [M P_INTRO_Handler 0x209e88].
    /// The window host calls this once when the boot front end opens: the up-page becomes P_INTRO
    /// 0x40000032 (its 0x4c zeroes movie_283 [M :13-14]) and its 0x50s play the pair, unskippable
    /// (DAT_002e1c49 = 0 [M :41, :55; Menu_StopMovie 0x215a50:6]), then open the title. The port
    /// skips P_LANGUAGE / P_PS2MEMCARDINIT (not modelled).
    pub fn start_boot_intro(&mut self) {
        self.intro_playing = true;
        self.intro_step = 0;
        self.intro_movie = false;
        self.intro_index = 0;
        self.intro_list = &INTRO_MOVIES;
        self.intro_end = Page::Start;
        self.intro_ticks = 0;
        self.page = Page::Intro;
        // The run's page opened through the manager's 0x44 [M P_INTRO rides the page list] —
        // G-048(2): its open re-keys the flags [M 0x21c858:268]; 0x40000032 takes the default arm.
        self.enabled_sound_flags = menu_enable_sounds(PAGE_INTRO);
        self.cursor = 0;
    }

    /// The host's psiMovieFinished feed for the intro run: the real player ended (or was never
    /// started) — the page's next 0x50 takes the finish arm.
    pub fn intro_movie_finished(&mut self) {
        self.intro_live = false;
        self.intro_movie = false;
        self.intro_frames = 0;
    }

    // ── codename-entry: the name-entry page 0x40000020 (P_CNNAME_Handler 0x213790 + the grid's
    // C_KEYBOARD_Handler 0x213a98) ──────────────────────────────────────────────────────────────

    /// The grid's special keys [M C_KEYBOARD_Handler 0x213a98 keys on the pressed cell's id
    /// (ctrl+0x20): 1000 = remove the last typed character (:39-42), 1001 = the SPACE cell (the
    /// character at DAT_0030d380 = 0x20 [L ee_snapshot] :28-36), 1002 = the ✓ confirm (:45-65);
    /// P_CNNAME_Handler 0x213790:47 focuses 1002 on open].
    pub const CN_KEY_DELETE: u32 = 1000;
    pub const CN_KEY_SPACE: u32 = 1001;
    pub const CN_KEY_CONFIRM: u32 = 1002;
    /// The four cells P_CNNAME re-labels at init [M 0x213790:50-57 — `__Menu_SendEx(grid
    /// 0x10000074, cell, 0x18, string)` with the single bytes 0xc4/0xc2/0xc6/0xc0 written to
    /// 0x30d8d8/da/dc/de; which glyphs the menu font draws there is the draw code's question].
    pub const CN_GLYPH_CELLS: [u32; 4] = [100, 101, 102, 103];

    /// The name-entry grid as rows of cell ids. Digit/letter cells carry their ASCII code and
    /// type it [M 0x213a98:79-85 appends the first byte of the cell's text]; the last row is the
    /// four glyph cells + ← (delete) → (space) ✓ (confirm). The ROW PACKING is the port's [S] —
    /// the game's packing sits in page 0x40000020's grid data, which the port has not parsed;
    /// the ids and the three special keys are the game's own [M].
    pub const CN_GRID: [&[u32]; 5] = [
        &[0x30, 0x31, 0x32, 0x33, 0x34, 0x35, 0x36, 0x37, 0x38, 0x39],       // 0-9
        &[0x41, 0x42, 0x43, 0x44, 0x45, 0x46, 0x47, 0x48, 0x49],             // A-I
        &[0x4a, 0x4b, 0x4c, 0x4d, 0x4e, 0x4f, 0x50, 0x51, 0x52],             // J-R
        &[0x53, 0x54, 0x55, 0x56, 0x57, 0x58, 0x59, 0x5a],                   // S-Z
        &[100, 101, 102, 103, Self::CN_KEY_DELETE, Self::CN_KEY_SPACE, Self::CN_KEY_CONFIRM],  // glyphs + ← → ✓
    ];

    /// The typed name's capacity [M C_KEYBOARD_Handler 0x213a98:75-77 — an append is refused once
    /// strlen(&buffer) > 7, so the buffer at 0x34e028 holds 8 characters + NUL].
    pub const CN_MAX_CHARS: usize = 8;

    /// Opens the name-entry page. `from` is the page it came from — the 0x4c init's param_6 [M
    /// Manager_SendMessage 0x21c858:344-345 passes the OLD page's id to the new page's init].
    /// 0x4000001d (the wheel) opens the cheat-codename entry (cheat_mode [M P_CNNAME 0x213790:33]).
    /// The typed buffer starts at the game's proposals: "BOND" for a profile name (DAT_0030d530
    /// [L ee_snapshot] — P_CNNAME 0x213790:43-44 copies it over `buffer`) or empty for the cheat
    /// entry (DAT_0030d2d8 [L] :36); the ✓ cell holds the focus [M :47-48]; the first press clears
    /// (del_when_keypressed [M 0x213a98:18-27]).
    /// The codename grid is the M_TEXTBOX component (`TextBox_Update` 0x2237c8, class 0xc,
    /// called from Menu_Update 0x1f1dc0:47): grid cursor +0x1a..+0x1f, '+' appends (cap 0x13),
    /// '-' backspaces, msg 0x4a notifies — the port's cn_* fields reimplement it.
    pub fn cn_open(&mut self, from: u32) {
        self.enter_page(Page::CnName);
        // The mode flag: PROFILE-name entry (from Select Codename / Edit Codename) runs the
        // validator/create flow; the wheel's entry (0x4000001d) is the cheat/secret grid [M
        // P_CNNAME 0x213790:33 cheat_mode = param_6 == 0x4000001d].
        self.cn_profile_mode = from != PAGE_CN_MENU;
        self.cn_from = from;
        self.cn_cell = Self::CN_KEY_CONFIRM;
        self.cn_clear_on_key = true;
        self.cn_box = None;
        self.cn_delete_row = None;
        self.cn_exit = None;
        self.cn_cheat_checked = false;
        self.cn_typed = if from == PAGE_CN_MENU { String::new() } else { "BOND".into() };
        // New Codename maps template 0 before the name page opens [M C_SBNFCN 0x20b390:46,
        // C_SBCNSELECT 0x212f58:33-35 — Menu_MapDefaultCodename(0,0,0xff)]; the wheel's
        // secret entry maps nothing [M P_CNNAME 0x213790:33].
        if from != PAGE_CN_MENU { self.map_default_codename(0); }
        // The cheat grid is the same text box: its cursor opens on the ✓ cell too (PCSX2 11-19: Secret Unlocks
        // opens with ✓ lit [L audits/cn2-1119/b-secret.png]; the port opened on "0").
        if from == PAGE_CN_MENU { self.secret = SecretEntry { cursor: 38, ..SecretEntry::default() }; }
    }

    /// The typed name (the game's `buffer` 0x34e028) for the draw code.
    pub fn cn_typed_name(&self) -> &str { &self.cn_typed }

    /// The focused grid cell id.
    pub fn cn_cursor_cell(&self) -> u32 { self.cn_cell }

    /// The (row, column) of a cell id in [`CN_GRID`].
    fn cn_find(cell: u32) -> Option<(usize, usize)> {
        Self::CN_GRID.iter().enumerate().find_map(|(r, row)| row.iter().position(|&c| c == cell).map(|c| (r, c)))
    }

    /// A cell id's index in the page data's cell list [`CNNAME_CELLS`] (0-9, A-Z, ←, space, ✓);
    /// None for the four re-labelled glyph cells, which the page data does not carry [D].
    pub fn cn_cell_index(cell: u32) -> Option<usize> {
        match cell {
            0x30..=0x39 => Some((cell - 0x30) as usize),
            0x41..=0x5a => Some((cell - 0x41) as usize + 10),
            Self::CN_KEY_DELETE => Some(36),
            Self::CN_KEY_SPACE => Some(37),
            Self::CN_KEY_CONFIRM => Some(38),
            _ => None,
        }
    }

    pub fn cn_index_cell(i: usize) -> u32 {
        match i {
            0..=9 => 0x30 + i as u32,
            10..=35 => 0x41 + (i as u32 - 10),
            36 => Self::CN_KEY_DELETE,
            37 => Self::CN_KEY_SPACE,
            _ => Self::CN_KEY_CONFIRM,
        }
    }

    /// Moves the focus one step (dx, dy) — `Menu_FindControl` 0x1f16d8's direction scoring over
    /// the page data's cell rects [M; D page 0x40000020]; no candidate that way keeps the focus.
    pub fn cn_move(&mut self, dx: i32, dy: i32) {
        use crate::menu_engine::FindDir;
        let Some(cur) = Self::cn_cell_index(self.cn_cell) else { return };
        let dir = match (dx.signum(), dy.signum()) { (-1, _) => FindDir::Left, (1, _) => FindDir::Right, (_, -1) => FindDir::Up, _ => FindDir::Down };
        let next = Self::cn_index_cell(cnname_move(cur, dir));
        if next != self.cn_cell {
            // The focus moved between the grid's cells: MENU_SOUND 7 [M Page_Update 0x21edc8:38-53;
            // the game's clamped edge moves keep the focus, and Page_Update only sounds on a change].
            self.cn_cell = next;
            self.focus_moved();
        }
    }

    /// Types one character through the C_KEYBOARD append path [M 0x213a98:75-85 — the cell's
    /// text's first byte joins `buffer` unless strlen > 7]. Also the direct-keyboard path's
    /// core (the port's own addition [S]; the game's grid stays the reference).
    pub fn cn_type_char(&mut self, ch: char) -> bool {
        if self.cn_typed.chars().count() >= Self::CN_MAX_CHARS { return false; }
        self.cn_typed.push(ch);
        true
    }

    /// Presses a grid cell — C_KEYBOARD_Handler 0x213a98's msg-0x4b path. Returns true when the
    /// press was consumed.
    pub fn cn_press(&mut self, cell: u32) -> bool {
        if cell == Self::CN_KEY_CONFIRM {
            return self.cn_confirm();
        }
        // The first press after open (or after a refused name) clears the proposal first; the
        // SPACE key's press is swallowed by that clear [M del_when_keypressed 0x213a98:18-27 —
        // `buffer` resets to DAT_0030d2d8 and the 0x3e9 arm returns before typing].
        if self.cn_clear_on_key {
            self.cn_clear_on_key = false;
            self.cn_typed.clear();
            if cell == Self::CN_KEY_SPACE { return true; }
        }
        match cell {
            Self::CN_KEY_DELETE => { self.cn_typed.pop(); true }               // [M :39-42]
            Self::CN_KEY_SPACE => self.cn_type_char(' '),                      // [M :28-36]
            // The letter/digit cells type their character [M 0x213a98:79-85]; the four glyph
            // cells carry the menu font's slots 0xc4/0xc2/0xc6/0xc0 [M P_CNNAME 0x213790:50-57].
            100 => self.cn_type_char('\u{c4}'),
            101 => self.cn_type_char('\u{c2}'),
            102 => self.cn_type_char('\u{c6}'),
            103 => self.cn_type_char('\u{c0}'),
            id if (0x20..=0x7e).contains(&id) => self.cn_type_char(char::from_u32(id).unwrap_or('?')),
            _ => false,
        }
    }

    /// The ✓ confirm — C_KEYBOARD_Handler 0x213a98:45-65 + P_CNNAME_Handler 0x213790:59-79.
    fn cn_confirm(&mut self) -> bool {
        // The ✓ opens a NEW box (or none) — a refusal's box does not survive the next press
        // [M Menu_CreateOptionBox 0x202218 opens per-press; the game holds one active box].
        self.cn_box = None;
        if !self.cn_profile_mode {
            // cheat_mode: Menu_SpecialCodenameCheck 0x200238 (52 strcmp names from 0x308578,
            // unlock masks into sp_level+0x10, Menu_SetBonus) — not ported. The
            // game creates nothing on a miss [M C_KEYBOARD 0x213a98:67-73] and neither do we.
            self.cn_cheat_checked = true;
            return true;
        }
        let reserved: Vec<String> = self.cn_reserved.clone();
        let reserved: Vec<&str> = reserved.iter().map(String::as_str).collect();
        match nf_game::profile::Profile::check_codename(&self.cn_typed, &reserved) {
            // The validator's refusals bind their message label onto box 6 [M 0x213a98:47-51 —
            // Menu_CreateOptionBox(player, Menu_IsValidCodename's return, 6, 1, 0)] and the
            // next press clears again [M :50 del_when_keypressed = 1].
            Err(nf_game::profile::CodenameError::Empty) => {
                self.cn_box = Some((6, 0x3bc)); self.cn_clear_on_key = true; false
            }
            Err(nf_game::profile::CodenameError::Reserved) => {
                self.cn_box = Some((6, 0x2c0)); self.cn_clear_on_key = true; false
            }
            Err(_) => false,
            Ok(normalized) => {
                // The validator uppercases + trims the buffer in place [M Menu_IsValidCodename
                // 0x1f9930:60-77 strcpy(param_1, acStack_a0)].
                self.cn_typed = normalized.clone();
                // The save rides the card flow [M C_KEYBOARD 0x213a98:53-65 — mode 1 + the name,
                // pumped by the page's 0x50]: the file exists → the overwrite question (box 4,
                // the caller answers Yes/No), otherwise "Saving data…" runs and the completion
                // routes to the wheel (pending_page = 0x4000001d [M :58]).
                let exists = self.profile_dir.as_ref()
                    .map(|d| nf_game::profile::Profile::path_in(d, &normalized).exists())
                    .unwrap_or(false);
                let reserved: Vec<String> = self.cn_reserved.clone();
                let reserved: Vec<&str> = reserved.iter().map(String::as_str).collect();
                if !self.request_create(&normalized, &reserved) {
                    return false;
                }
                // The accept's working name [M 0x213a98:54-57 strcpy(0x2e1ae8, …)]; the page
                // change happens at the flow's completion (the game's "Saving data…" shows
                // before the wheel).
                self.cn_name = normalized;
                self.cn_exit = Some(PAGE_CN_MENU);
                if exists {
                    self.cn_box = Some((4, 0));
                }
                true
            }
        }
    }

    /// Dismisses the pending option box (the game's Confirm/Back both close the validator's
    /// box; box 4 is the card flow's overwrite question — Confirm answers Yes, Back answers
    /// Cancel [M P_CNNAME 0x50:62-76 + MemCard_ASK_OVERWRITE 0x10ee38]).
    pub fn cn_dismiss_box(&mut self) {
        if self.cn_box == Some((4, 0)) {
            // The overwrite question's dismissal through the flow (Cancel aborts; a Yes runs).
            self.cn_box = None;
            self.card_answer(BTN_CANCEL);
            return;
        }
        self.cn_box = None;
    }

    /// The Edit Codename list's ~X Delete request on a saved row [M C_SBCNSELECT 0x212f58 case
    /// 0x5e — sel > 1, box mode 3 psiDeleteData 0x1f7de8:38-57 under the card-flow confirm;
    /// P_CNSELECT 0x212ad0 case 0x6e re-enumerates after]. Confirm = YES, Back = NO. The
    /// question + walk are the card flow's now (memcard-save-flow): [`FrontEnd::request_delete`].
    pub fn cn_delete_begin(&mut self, row: usize) -> bool {
        self.request_delete(row)
    }

    /// The delete confirm's YES [M the mode-3 box → the ASK_DELETE answer Delete 0x20].
    pub fn cn_delete_confirm(&mut self) -> bool {
        self.card_answer(BTN_DELETE)
    }

    /// The delete confirm's NO [M the ASK_DELETE answer Cancel 4].
    pub fn cn_delete_cancel(&mut self) {
        if !self.card_answer(BTN_CANCEL) { self.cn_delete_row = None; }
    }

    // ── memcard-save-flow: the card flow (docs/systems/memcard-save-flow.md) ─────────────────

    /// A SAVED codename is in play — P_NFRESULTS 0x208e78's gate `DAT_002e1ae0 > 1` [M :24-27]:
    /// the Default row and "Play without saving" hold templates, not card rows, and never save.
    pub fn saved_codename_in_play(&self) -> bool {
        matches!(&self.active_profile, Some(n) if self.profiles.iter().any(|p| p == n))
    }

    /// The save trigger — mode 1 + name + `Menu_UpdateMessageBox(page, 0xff, 0)` [M the
    /// handlers' writes: P_NFRESULTS 0x208e78:175-186, C_SBCNOPTIONS 0x213528:60-69,
    /// C_KEYBOARD 0x213a98:53-65]. Fires the overwrite question when the target file exists
    /// [M MemCard_SAVE_DATA 0x10fa08 sub-7 → ASK_OVERWRITE 0x10ee38 — `OverWriteCheckDone`
    /// is reset per op by psiSaveData 0x110df0, so every save to an existing codename asks],
    /// otherwise starts the run. False without a card/active codename (the game's case-1
    /// gate drops the op and only raises the completion flag [M 0x1f7de8:21-27]).
    pub fn request_save(&mut self) -> bool {
        if self.card.state != CardState::Idle { return false; }
        let Some(name) = self.active_profile.clone() else { return false };
        if self.profile_dir.is_none() || name.is_empty() { return false; }
        self.card.name = name;
        self.card.failed = false;
        self.card.pending_page = None;
        let dir = self.profile_dir.clone().unwrap();
        let path = nf_game::profile::Profile::path_in(&dir, &self.card.name);
        if path.exists() {
            self.card.state = CardState::Ask;
            self.card.msg = Some(CardMsg::AskOverwrite);
            self.card.buttons = CardMsg::AskOverwrite.buttons();
            self.card.awaiting = true;
        } else {
            self.card_begin_run(CardMsg::Saving);
        }
        true
    }

    /// The codename-create save — the keyboard's ✓ [M C_KEYBOARD 0x213a98:53-65 / P_CNNAME
    /// 0x213790:62-76]: the name is already validated; an existing codename arms the overwrite
    /// question (the caller keeps it on box 4 for the draw), a new one runs the save. The
    /// completion routes to the wheel `0x4000001d` [M DAT_002e1ad8 0x213a98:58].
    pub fn request_create(&mut self, name: &str, reserved: &[&str]) -> bool {
        if self.card.state != CardState::Idle { return false; }
        let Some(dir) = self.profile_dir.clone() else { return false };
        self.card.name = name.to_string();
        self.card.failed = false;
        self.card.pending_create = Some((name.to_string(), reserved.iter().map(|s| s.to_string()).collect()));
        self.card.pending_page = Some(PAGE_CN_MENU);
        let path = nf_game::profile::Profile::path_in(&dir, name);
        if path.exists() {
            self.card.state = CardState::Ask;
            self.card.msg = Some(CardMsg::AskOverwrite);
            self.card.buttons = CardMsg::AskOverwrite.buttons();
            self.card.awaiting = true;
        } else {
            self.card_begin_run(CardMsg::Saving);
        }
        true
    }

    /// The delete trigger — C_SBCNSELECT 0x212f58 case 0x5e's mode 3: the confirm question
    /// first [M MemCard_DELETE_DATA 0x110320 sub-2 pushes ASK_DELETE 0x14], the walk under
    /// "Deleting data…" after. Keeps `cn_delete_row` armed (the page's own confirm flag).
    pub fn request_delete(&mut self, row: usize) -> bool {
        if self.card.state != CardState::Idle { return false; }
        let Some(name) = self.profiles.get(row.wrapping_sub(2)).cloned() else { return false };
        if self.profile_dir.is_none() { return false; }
        self.card.name = name;
        self.card.failed = false;
        self.card.pending_delete = Some((self.card.name.clone(), row));
        self.card.pending_page = None;
        self.cn_delete_row = Some(row);
        self.card.state = CardState::Ask;
        self.card.msg = Some(CardMsg::AskDelete);
        self.card.buttons = CardMsg::AskDelete.buttons();
        self.card.awaiting = true;
        true
    }

    fn card_begin_run(&mut self, progress: CardMsg) {
        self.card.state = CardState::Run;
        self.card.msg = Some(progress);
        self.card.buttons = 0;
        self.card.awaiting = false;
    }

    /// Pump the flow — the port's `HandlePS2CardState` 0x110b98 tick. The write/delete itself
    /// runs here (the port's card IS the local file; there is no async device to wait for),
    /// then the completion applies the queued page message [M 0x217bd8:62-64] or, on the
    /// results page, re-opens the save prompt after a failure [M P_NFRESULTS 0x208e78:196-201
    /// — the re-ask while the save did not verify fine and the answer wasn't No]. Returns
    /// whether the flow ran an op this tick.
    pub fn card_tick(&mut self) -> bool {
        if self.card.state != CardState::Run { return false; }
        let failure: Option<std::io::ErrorKind> = match self.card.msg {
            Some(CardMsg::Deleting) => if self.card_run_delete() { None } else { Some(std::io::ErrorKind::Other) },
            _ => self.card_run_save(),
        };
        if failure.is_none() {
            self.card.state = CardState::Idle;
            self.card.msg = None;
            self.card.buttons = 0;
            self.card.awaiting = false;
            self.card.ops_done += 1;
            // The completion [M 0x217bd8:62-71 — the page's queued message, then input back].
            if let Some(pg) = self.card.pending_page.take() {
                if let Some(p) = Page::from_id(pg) {
                    self.enter_page(p);
                    if p == Page::CnMenu {
                        self.cursor = 1; // the wheel opens on Controller Setup [L PCSX2 m30]
                        // P_CNMENU 0x213288:38-40: the wheel's 0x4c, entered from the NAME entry
                        // (param_6 == 0x40000020) with cheat_mode clear, sends Manager 0x44 →
                        // 0x40000022 — after creating a codename the flow never rests on the
                        // wheel. The card completion only enters CnMenu from `request_create`
                        // (the profile-name save [M C_KEYBOARD 0x213a98:53-65]), whose from-page
                        // IS the name entry and whose cheat grid cannot create, so the game's
                        // gate (from 0x40000020 && !cheat) is structural here. The staging is
                        // the Controls enter's own pair, the same one the wheel's row-1 arm
                        // runs [M P_CNCONTROLS 0x213cd0 0x4c stages was_inverted].
                        self.opts_saved = Some(self.opts.clone());
                        self.av_screen_snapshot();
                        self.enter_page(Page::CnControls);
                        self.cursor = 0;
                    }
                }
            } else if self.page == Page::Results && self.outcome == Outcome::Complete {
                self.results_route_on();
            }
        } else {
            // The error dialog [M SAVEERROR 0x10f2d8 / DELETE_ERROR 0x10f068: msg + buttons,
            // DAT_002462d9 = 1 until answered]. The honest card-full: the OS reported the
            // storage is full — CHECK_FREE_SPACE's message means the same thing [M 0x10ef00].
            let msg = match (&self.card.msg, failure) {
                (Some(CardMsg::Deleting), _) => CardMsg::DeleteFailed,
                (_, Some(std::io::ErrorKind::StorageFull)) => CardMsg::CardFull,
                _ => CardMsg::SaveFailed,
            };
            self.card.state = CardState::Error;
            self.card.msg = Some(msg);
            self.card.buttons = msg.buttons();
            self.card.awaiting = true;
            self.card.failed = true;
        }
        true
    }

    fn card_run_save(&mut self) -> Option<std::io::ErrorKind> {
        // The create save [M C_KEYBOARD 0x213a98:53-65] or the plain profile save (the results
        // commit / the codename menu's save row) — the same LS_Save(0x2e1ae8) either way. A
        // confirmed overwrite replaces the file [M the game re-writes the save "directory":
        // ASK_OVERWRITE's Yes pops back into SAVE_DATA's write phases 0x10fa08 sub-8..].
        if let Some((name, reserved)) = self.card.pending_create.clone() {
            self.card.pending_create = None;
            if let Some(dir) = self.profile_dir.clone() {
                let path = nf_game::profile::Profile::path_in(&dir, &name);
                if path.exists() {
                    nf_game::profile::Profile::delete_in(&dir, &name);
                }
            }
            let reserved: Vec<&str> = reserved.iter().map(String::as_str).collect();
            return match self.create_codename(&name, &reserved) {
                Ok(_) => None,
                Err(_) => Some(std::io::ErrorKind::Other),
            };
        }
        self.save_profile_kind()
    }

    fn card_run_delete(&mut self) -> bool {
        let Some((name, row)) = self.card.pending_delete.clone() else { return false };
        self.card.pending_delete = None;
        let gone = self.profile_dir.as_ref()
            .map(|d| nf_game::profile::Profile::delete_in(d, &name))
            .unwrap_or(false);
        if gone {
            self.reload_profiles();
            self.cursor = self.cursor.min(self.rows().saturating_sub(1));
            self.cn_delete_row = None;
        } else {
            // Retry needs the payload back [M SAVEERROR's Retry pushes DELETE_DATA2, the same
            // walk again 0x10f2d8 → 0x110638].
            self.card.pending_delete = Some((name, row));
        }
        gone
    }

    /// The answer to the dialog on the box — the pressed button's bit [M `DAT_002462da`:
    /// OK 1 / Yes 2 / Cancel 4 / Retry 8 / Format 0x10 / Delete 0x20, raised with
    /// `DAT_002462d9 = 1` by C_LBERROPTIONS 0x2185e8's msg-0x4b arm]. Returns whether the
    /// answer was consumed.
    pub fn card_answer(&mut self, row: u32) -> bool {
        if !self.card.awaiting { return false; }
        self.card.awaiting = false;
        match self.card.state {
            CardState::Ask => match self.card.msg {
                // ASK_OVERWRITE: Yes (2) continues the save, Cancel (4) aborts [M 0x10ee38 —
                // Yes pops back to the run, Cancel sets PSIOP_State = 4].
                Some(CardMsg::AskOverwrite) if row == BTN_YES => {
                    self.card_begin_run(CardMsg::Saving);
                    true
                }
                Some(CardMsg::AskOverwrite) => { self.card_abort(); row == BTN_CANCEL }
                // ASK_DELETE: Delete (0x20) runs the walk, Cancel (4) aborts [M 0x10ec98].
                Some(CardMsg::AskDelete) if row == BTN_DELETE => {
                    self.card_begin_run(CardMsg::Deleting);
                    true
                }
                Some(CardMsg::AskDelete) => { self.card_abort(); row == BTN_CANCEL }
                _ => false,
            },
            // The error dialogs: Retry re-runs the op, the others end the flow failed [M the
            // error states' `== 8` retry chains and `== 4` aborts].
            CardState::Error => {
                match self.card.msg {
                    Some(CardMsg::SaveFailed) if row == BTN_RETRY => {
                        self.card_begin_run(CardMsg::Saving);
                        true
                    }
                    Some(CardMsg::DeleteFailed) if row == BTN_RETRY => {
                        self.card_begin_run(CardMsg::Deleting);
                        true
                    }
                    // LOADERROR's Retry re-runs the codename load [M 0x10f138's == 8 arm].
                    Some(CardMsg::LoadFailed) if row == BTN_RETRY => {
                        let load = self.card.pending_load.take();
                        self.card_clear_dialog();
                        match load {
                            Some((r, true)) => { self.load_profile_data(r); true }
                            Some((r, false)) => { self.load_codename(r); true }
                            None => false,
                        }
                    }
                    _ => { self.card_abort(); row == BTN_CANCEL || row == BTN_OK }
                }
            }
            _ => false,
        }
    }

    /// Clears the error dialog without the abort bookkeeping (the Retry path's reset) [M the
    /// states' `PS2CardFlow = 0; DAT_002462d4 = 0` on retry].
    fn card_clear_dialog(&mut self) {
        self.card.state = CardState::Idle;
        self.card.msg = None;
        self.card.buttons = 0;
        self.card.awaiting = false;
    }

    /// Arms the LOADERROR dialog for a failed codename read [M 0x10f138: msg 7, Retry+Cancel,
    /// DAT_002462d9 = 1].
    fn card_load_failed(&mut self, row: usize, edit: bool) {
        self.card.state = CardState::Error;
        self.card.msg = Some(CardMsg::LoadFailed);
        self.card.buttons = CardMsg::LoadFailed.buttons();
        self.card.awaiting = true;
        self.card.failed = true;
        self.card.pending_load = Some((row, edit));
    }

    /// Ends the flow without an op — the dialogs' cancel [M the states' `PSIOP_State = 4`
    /// abort: LS_* maps it to Save_State/Load_State 8, the terminal failure].
    fn card_abort(&mut self) {
        self.card.state = CardState::Idle;
        self.card.msg = None;
        self.card.buttons = 0;
        self.card.failed = true;
        self.card.pending_create = None;
        self.card.pending_delete = None;
        self.card.pending_page = None;
        self.cn_delete_row = None;
        if self.page == Page::Results && self.outcome == Outcome::Complete {
            // The results page treats the aborted save like a failed one: re-ask while the
            // answer wasn't No [M 0x208e78:192-201].
            if !self.results_save_answer_no { self.results_box = true; }
            else { self.results_route_on(); }
        }
    }

    /// The box the draw code renders — `(message id, Txt label id)` while the flow shows one
    /// [M DAT_002462d4 + PS2_DoCardFlow's label table]. The buttons are `card.buttons`.
    pub fn card_message(&self) -> Option<(u32, u32)> {
        self.card.msg.map(|m| (m.id(), m.label()))
    }

    /// The results page's post-save routing — the game's 0x4000001c / 0x40000038 /
    /// 0x40000053 arms [M 0x208e78:203-215; the port elides the bonus page's stop the same
    /// way its Confirm already does, and the win page stays unported].
    fn results_route_on(&mut self) {
        // The page's routing after the save prompt (or with none) — the same three arms as the
        // Confirm [M 0x208e78:39-52]: a new reward → the 007 Bonus page, just_completed → the win
        // page, else the mission list.
        if self.new_reward {
            self.page = Page::NfBonus;
            self.flow.page = PAGE_NF_BONUS;
            self.cursor = 0;
            return;
        }
        if self.just_completed {
            self.win_enter();
            self.page = Page::WinGame;
            self.flow.page = PAGE_WIN_GAME;
            return;
        }
        self.cursor = (0..CAMPAIGN.len()).rev().find(|&i| self.unlocked_row(i)).unwrap_or(0);
        self.enter_page(Page::MissionSelect);
        self.flow.page = PAGE_MISSION_SELECT;
    }

    /// One menu action. Returns true when the action changed the state.
    pub fn action(&mut self, a: Action) -> bool {
        // The M_* widget runtime this page/action model re-expresses (misc-6 citations; the game's
        // pages drive NEW_CONTROL-built M_* widgets through a message pump, the port folds each
        // page's widgets into its own rows/state — the data/state/flow is here, the drawing is
        // on the draw side):
        // - `Manager_HandleMessage` 0x21df10 (28 B — a pure forward to `Handler_HandleMessage`
        //   0x2029e0) sits at the end of `Manager_SendMessage` 0x21c858's dispatch; the port's
        //   terminal per-action handler is THIS fn.
        // - `Button_Init` 0x1efc90 (builds an M_BUTTON from its NEW_CONTROL def: kind byte +0x7b=1,
        //   def words to +0x14/+0x18/+0x20, colours +0x70..+0x76, the M_LABEL child at +0x94 via
        //   `Label_Init`, `Script_PrepareScripting`) — the port's per-page row construction
        //   (`rows()`/`enter_page`/the page handlers' row tables).
        // - `Button_SendMessage` 0x1ef7a0 (the M_BUTTON message pump: 0x14 `Script_ExitLoop`, 0x16
        //   `Script_Play`, 0x18 → `Label_SendMessage`, 0x20 set target, 0x21 select state 0..6,
        //   0x2b enable + `Component_SetupInstance`, 0x2f, 0x39) — the port's per-row Confirm /
        //   step handling inside this `action` + [`Self::opt_step`].
        // - `Window_Init` 0x224110 (M_WINDOW: +0x7b=0xd class, def words, `Script_PrepareScripting`)
        //   and `Window_Update` 0x224270 (8 bytes: `return` — a no-op even in the game) — the
        //   port has no per-widget window step; pages draw their frames directly.
        // - `Font_GetAlignment` 0x1ef728 (walks the label text's embedded 0xFA.. tags and returns
        //   the alignment byte after the 0xFA tag, default 1) — the port's alignment comes from
        //   the page-def rows it re-expresses, not string tags (`Lang::parse` keeps no tags).
        // Dispatch evidence: `Button_Init`/`Window_Init` are reached from `Manager_SendMessage`
        // 0x21c858's control-create switch, `Button_SendMessage` from `__Menu_SendMessage`
        // 0x1f1c18's per-kind dispatch [M grep over work/decomp/ACTION.ELF].
        // `MenuManager_GetStatus` 0x21deb0 (max +0x1b4 over the five manager slots — the
        // create-page results; callers Menu_InputAction 0x1f1f40:102 gates actions 0x1e/0x1f
        // behind `status > 3`, P_PAUSE_Handler 0x203c28:99) — the port's gate is structural:
        // `action` only runs while the front end owns the input (the GameFlow stack), so no
        // status counter is needed.
        // menu-mouse-parity: any action moves the wheel under the pointer — the hover is stale.
        self.wheel_hover = None;
        // death-loop-07: a fresh input decides the restart marker anew — only the results page's
        // REPLAY row sets it (the end-mission menu's row 0 [M 0x216618:19-21]).
        self.requested_restart = false;
        // reward-after-outro: the results page is queued but MenuManager_Create has not run — the
        // game has no page handlers until the load's tail [M 0x1d6360:160-163]. The outro's own
        // skip rides GameFlow case 6's action read (the App's intercept, before this).
        if self.results_queued {
            return false;
        }
        // The card's dialog owns the input while it waits [M C_LBERROPTIONS 0x2185e8's msg-0x4b arm
        // raises DAT_002462da with the pressed button]. The name page's box 4 and the list's delete
        // confirm answer through their own arms.
        if self.card.awaiting && self.cn_box.is_none() && self.cn_delete_row.is_none() {
            let b = self.card.buttons;
            return match a {
                Action::Confirm => self.card_answer([BTN_YES, BTN_RETRY, BTN_OK].into_iter().find(|x| b & x != 0).unwrap_or(BTN_OK)),
                Action::Back => self.card_answer(if b & BTN_CANCEL != 0 { BTN_CANCEL } else { BTN_OK }),
                _ => false,
            };
        }
        // The MP start checks' refusal is the game's option box too (Menu_CreateOptionBox with the
        // error label [M C_SBMPOPTIONS 0x20e818:50-130]); it was never drawn, so Continue just did
        // nothing.
        if self.notice.is_some() || self.net_notice.is_some() || self.mp_error != 0 {
            if matches!(a, Action::Confirm | Action::Back) {
                self.notice = None;
                self.net_notice = None;
                self.mp_error = 0;
                self.sfx(MENU_SOUND_SELECT, SFX_MENU_TICK);
                return true;
            }
            return false;
        }
        // attract-mode: while the attract movie plays the game blocks the page input — msg 0x68
        // cleared the queued actions and the 0x22 dispatcher is gated on the manager's block byte
        // [M 0x21c858 case 0x68 `Input_ClearAllActions`; 0x21c3d8:70] — and polls the skip action
        // 0x19 directly [M 0x21c3d8:40-43 → `Menu_StopMovie(0)` 0x215a50]. The port's Confirm is
        // the 0x19 stand-in (the intro's mapping): stopping the movie makes the page's next 0x50
        // see `psiMovieFinished` and send 0x5f — the port collapses the pair into
        // [`Self::attract_movie_finished`]. Other actions are swallowed and do NOT reach the
        // counter (the game's `Menu_InputAction` never runs for them here).
        if self.attract_playing {
            // movie-skip-keys: Confirm rides the manager's own poll with the 0x19 keys now
            // (App::app_key) — the ONE rule, [`Self::movie_skip_poll`] [M 0x21c3d8:40-43].
            if a == Action::Confirm && self.movie_skip_poll() {
                return true;
            }
            return false;
        }
        // fe-audit: the manager's input block (msg 0x68/1 — a delayed page change in flight, or a
        // page's own open block): the 0x22 dispatcher skips [M 0x21c3d8:70 `puVar14[0x1d4] == 0`]
        // and Menu_InputAction never runs, so the no-input count is not reset either.
        if self.input_block_ticks > 0 && !self.intro_playing { return false; }
        self.no_input_frames = 0; // [M Menu_ResetNoInputCount on every handled input]
        // The intro run is up (P_INTRO / P_PARISENUM / P_ESTHERO — no page controls; P_ESTHERO's
        // 0x68/1 blocks the dispatcher [M 0x20a060:25]). The skip is MenuManager_Update's own poll:
        // action 0x19 (the port's Confirm) → `Menu_StopMovie(0)`, which stops the movie only when
        // DAT_002e1c49 is set and the grace DAT_002e1c4c has run out [M 0x21c3d8:37-43, 0x215a50:6].
        // The stop makes the page's next 0x50 see psiMovieFinished and take its finish arm (the
        // pair restart, then the next page) [M 0x20a060:28-45]. The boot logos clear c49: they
        // are unskippable [M 0x209e88:41, :55].
        if self.intro_playing {
            // movie-skip-keys: Confirm rides the manager's own poll with the 0x19 keys now
            // (App::app_key) — the ONE rule, [`Self::movie_skip_poll`] [M 0x21c3d8:40-43].
            if a == Action::Confirm && self.movie_skip_poll() {
                return true;
            }
            return false;
        }
        // ◀ / ▶ change values on the option pages and the MP value pages and move the Secret Unlocks
        // grid cursor; elsewhere they keep the old Back / Confirm meaning. The MP wheels
        // (scenario/map/options/bots) keep the remap.
        let a = match (a, matches!(self.page, Page::CnAdvanced | Page::CnMp | Page::CnAv | Page::CnName
            | Page::CnControls
            | Page::MpJoin | Page::MpHost | Page::MpSetup | Page::MpRules | Page::MpPlayerMods | Page::MpEnviroMods | Page::MpBotSetup | Page::ScreenAdjust | Page::Pause
            // mp-lobby-one-screen: the one screen's ◀ ▶ step values like the MP value pages [S §6.2].
            | Page::MpOnlineLobby)) {
            (Action::Left, false) => Action::Back,
            (Action::Right, false) => Action::Confirm,
            (a, _) => a,
        };
        // menu-sfx: the widget layer's select/back sounds fire with the input itself, before the
        // page handler decides what the input means [M Button_Update 0x1ef948:104-127 and the other
        // widget Updates play on the raw action edge; the △ buzz rides MenuManager_Update
        // 0x21c3d8:78-105]. Confirm = MENU_SOUND 0 (&1), Back = MENU_SOUND 8 (&8, the manager's △
        // path), Side = MENU_SOUND 2 (&4 — clear in the boot flags 0x0b [L 0x30d184], so ○ is
        // silent on the disc). Dead rows blip in the game too — the widget doesn't know the page
        // handler ignores the message — so the port emits on any cursor-able control [S the dead-
        // row reading; the ScreenAdjust bars select nothing]. The host drains `sfx_out`.
        match a {
            Action::Confirm if self.sfx_selectable() => self.sfx(MENU_SOUND_SELECT, SFX_MENU_TICK),
            // pause-hint: under the hint box the △ never reaches the manager's buzz — the box was
            // pushed with msg 0x44 bit 2 (+0x1d3 = 1 skips MenuManager_Update's pop arm [M
            // 0x21c3d8:78-105]); the focused list's scroll takes it with MENU_SOUND 9, silence
            // [M Scroll_Update 0x221b20:455-458].
            Action::Back if !(self.page == Page::Pause && self.pause_hint.is_some()) => self.sfx(MENU_SOUND_BACK, SFX_MENU_VAL_INC),
            Action::Side if self.sfx_selectable() => self.sfx(MENU_SOUND_SIDE_CIRCLE, SFX_MENU_TICK),
            _ => {}
        }
        match self.page {
            Page::CnSelect => match a {
                Action::Up if self.cursor > 0 => { self.cursor -= 1; return self.focus_moved(); }
                Action::Down if self.cursor + 1 < self.rows() => { self.cursor += 1; return self.focus_moved(); }
                // The ~X Delete on a saved codename asks first [M C_SBCNSELECT 0x212f58 case 0x5e
                // — sel > 1 → box mode 3 psiDeleteData 0x1f7de8:38-57 under the card-flow
                // confirm; P_CNSELECT 0x212ad0 case 0x6e re-enumerates after].
                Action::Side if self.cursor >= 2 && self.cn_delete_row.is_none() => {
                    self.cn_delete_begin(self.cursor);
                    return true;
                }
                // The delete confirm's YES/NO [M the card-flow box].
                Action::Confirm if self.cn_delete_row.is_some() => {
                    self.cn_delete_confirm();
                    return true;
                }
                Action::Back if self.cn_delete_row.is_some() => {
                    self.cn_delete_cancel();
                    return true;
                }
                // Row 0 "New Codename" opens the name entry [M C_SBCNSELECT 0x212f58 case 0x4b
                // sel 0 — Menu_MapDefaultCodename(0,0,0xff) then page 0x40000020 with the
                // return-page send to 0x10000100].
                Action::Confirm if self.cursor == 0 => {
                    self.cn_open(PAGE_CN_SELECT);
                    return true;
                }
                // Edit: the default row or a codename opens its options wheel [M C_SBCNSELECT 0x212f58 → page
                // 0x4000001d]; the picked codename loads first [M case 0x4b sel ≥ 2 — box mode 0 =
                // LS_Load 0x1f7de8:15-17], so the wheel's Save Codename writes the loaded data.
                Action::Confirm if self.cursor >= 1 => {
                    self.cn_name = if self.cursor == 1 { "Default".into() } else { self.profiles.get(self.cursor - 2).cloned().unwrap_or_default() };
                    // The Default row maps template 1 [M C_SBCNSELECT 0x212f58:38-45].
                    if self.cursor == 1 { self.map_default_codename(1); }
                    if self.cursor >= 2 { self.load_profile_data(self.cursor); }
                    self.enter_page(Page::CnMenu);
                    self.cursor = 1; // the wheel opens on Controller Setup [L PCSX2 m30]
                    return true;
                }
                Action::Back => { self.enter_page(Page::Main); self.cursor = 2; return true; }
                _ => return false,
            },
            Page::CnMenu => match a {
                Action::Up if self.cursor > 0 => { self.cursor -= 1; return self.focus_moved(); }
                Action::Down if self.cursor + 1 < self.rows() => { self.cursor += 1; return self.focus_moved(); }
                // [M C_SBCNOPTIONS_Handler 0x213528:32-60: row 0 → page 0x40000020 (Secret
                // Unlocks / the codename entry); rows 3/4/5 → pages 0x4000002d/2e/31; the
                // LAST row (6) is Save Codename: a default re-maps and leaves [M case 6 —
                // Menu_UpdateDefaultCodename + Menu_ChangePageCloseIris], a saved codename saves
                // through box mode 1 = LS_Save(0x2e1ae8) [M 0x1f7de8:21-29] — the port writes the
                // active profile in place.]
                Action::Confirm => {
                    match self.cursor {
                        0 => { self.opts_saved = Some(self.opts.clone()); self.av_screen_snapshot(); self.cn_open(PAGE_CN_MENU); self.cursor = 0; return true; }
                        // Row 1 → Controls [M C_SBCNOPTIONS 0x213528:38-39 case 1 → Manager 0x44
                        // 0x40000022]. The enter snapshot is the staged pair the page commits or
                        // discards [M C_RBCONTROL 0x217908:11-17 commit / no 0x4d arm].
                        1 => { self.opts_saved = Some(self.opts.clone()); self.av_screen_snapshot(); self.enter_page(Page::CnControls); self.cursor = 0; return true; }
                        3 => { self.opts_saved = Some(self.opts.clone()); self.av_screen_snapshot(); self.enter_page(Page::CnAdvanced); self.cursor = 0; return true; }
                        4 => { self.opts_saved = Some(self.opts.clone()); self.av_screen_snapshot(); self.enter_page(Page::CnMp); self.cursor = 0; return true; }
                        5 => { self.opts_saved = Some(self.opts.clone()); self.av_screen_snapshot(); self.enter_page(Page::CnAv); self.cursor = 0; return true; }
                        6 => {
                            if self.profiles.iter().any(|p| *p == self.cn_name) && self.request_save() {
                                // The save rides the card flow [M C_SBCNOPTIONS 0x213528:60-69];
                                // the page change is the flow's completion — the game queues the
                                // row's next page in MENU_LS+8 [M :61 → 0x217bd8:62-64; the row's
                                // own target matches the port's existing CnSelect routing [S]].
                                self.card.pending_page = Some(PAGE_CN_SELECT);
                            } else {
                                // A default row writes the template back [M 0x213528:57-60].
                                if !self.profiles.iter().any(|p| *p == self.cn_name) { self.update_default_codename(); }
                                self.enter_page(Page::CnSelect);
                                self.cursor = 1;
                            }
                            return true;
                        }
                        _ => return false,
                    }
                }
                Action::Back => { self.enter_page(Page::CnSelect); self.cursor = 1; return true; }
                _ => return false,
            },
            Page::CnName => {
                // codename-entry: the PROFILE-name mode (cn_open from 0x40000025 / 0x4000001b)
                // runs the validator/create flow [M C_KEYBOARD 0x213a98:45-65]; the cheat entry
                // (from the wheel) falls through to the Secret Unlocks grid below [M 0x213790:33].
                if self.cn_profile_mode {
                    match a {
                        Action::Left => { self.cn_move(-1, 0); return true; }
                        Action::Right => { self.cn_move(1, 0); return true; }
                        Action::Up => { self.cn_move(0, -1); return true; }
                        Action::Down => { self.cn_move(0, 1); return true; }
                        Action::Confirm => {
                            if self.cn_box.is_some() {
                                // Box 4 is the card flow's overwrite question: Confirm answers
                                // YES and the save runs [M P_CNNAME 0x50:62-76]; the validator's
                                // boxes just close [M Menu_CreateOptionBox's ok-only dismissal].
                                if self.cn_box == Some((4, 0)) {
                                    self.cn_box = None;
                                    self.card_answer(BTN_YES);
                                } else {
                                    self.cn_dismiss_box();
                                }
                                return true;
                            }
                            let cell = self.cn_cell;
                            return self.cn_press(cell);
                        }
                        Action::Back if self.cn_box.is_some() => { self.cn_dismiss_box(); return true; }
                        Action::Back => {
                            self.enter_page(Page::from_id(self.cn_from).unwrap_or(Page::Main));
                            self.cursor = 0;
                            return true;
                        }
                        _ => return false,
                    }
                }
                // The letter grid [M C_KEYBOARD_Handler 0x213a98]: cells append (8-char cap),
                // Delete truncates, Space appends ' ', Submit validates through
                // `nf_game::secret_codes::submit` (Menu_SpecialCodenameCheck 0x200238's port);
                // a match opens the 0x100029d box, a miss is silent [M :67-73].
                match a {
                    // The focus moves by `Menu_FindControl`'s direction scoring over the cells' rects
                    // [M 0x1f16d8; the cells are separate controls of grid 0x10000074 [D]].
                    Action::Left | Action::Right | Action::Up | Action::Down => {
                        use crate::menu_engine::FindDir;
                        let d = match a { Action::Left => FindDir::Left, Action::Right => FindDir::Right, Action::Up => FindDir::Up, _ => FindDir::Down };
                        let n = cnname_move(self.secret.cursor, d);
                        if n != self.secret.cursor { self.secret.cursor = n; return self.focus_moved(); }
                    }
                    Action::Confirm => { self.secret_press(); return true; }
                    // Back lands on the row the page was opened from, Secret Unlocks (row 0), as the other
                    // option pages return to theirs (PCSX2 11-19: Back from Secret Unlocks, then Down x3 = Advanced
                    // Options [L audits/cn2-1119]; the port landed on Controller Setup).
                    Action::Back => { self.secret = SecretEntry::default(); self.enter_page(Page::CnMenu); self.cursor = 0; return true; }
                    _ => return false,
                }
            }
            Page::CnAdvanced | Page::CnMp | Page::CnAv => {
                // CompMenuCtrl 0x1d34c8 [M] — QuickSort comparator id 7, the row→control lookup (`Menu_FindControl` 0x1f16d8 sorts the page's controls by the s16 row/order at +4 with it, 0x1f1b34); the port's `opt_rows()` tables carry each row's ctrl, so there is nothing to sort.
                let rows = self.opt_rows();
                let back_row = match self.page { Page::CnAdvanced => 3, Page::CnMp => 4, _ => 5 };
                match a {
                    Action::Up if self.cursor > 0 => { self.cursor -= 1; return self.focus_moved(); }
                    Action::Down if self.cursor + 1 < rows.len() => { self.cursor += 1; return self.focus_moved(); }
                    Action::Left => { let r = &rows[self.cursor]; self.opt_step(r, -1); return true; }
                    Action::Right => { let r = &rows[self.cursor]; self.opt_step(r, 1); return true; }
                    // The action rows [M P_CNAVOPTIONS 0x214818 msg 0x4b]: Screen Adjust (0x10000137)
                    // pushes page 0x40000047 (:117-126); Restore Defaults (0x100001a3) runs the full
                    // reset list (:96-110); Credits (0x10000138) opens the credits page 0x40000030 (credits-data); the
                    // trailer (0x10000222) opens a page not ported yet (:91-94, 112-115).
                    Action::Confirm if rows[self.cursor].kind == OptKind::Action => {
                        match rows[self.cursor].ctrl {
                            0x1000_0137 => {
                                self.screen_adjust_open();          // the subscreen's own 0x4c snapshot [M 0x217a58:8-10]
                                self.enter_page(Page::ScreenAdjust);
                                self.cursor = 0;                    // the vertical bar first [L page data's d1 0 arm]
                                return true;
                            }
                            0x1000_01a3 => {
                                // The game's own reset list [M 0x214818:97-110]: music slider 0xe →
                                // volume 70, sfx 0x14 → 100, subtitles per LanguageToLoad (NTSC-U's
                                // language 0 → Off), split 0, speaker 1, widescreen 0, and
                                // psiRestoreScreenPos. (default_opts holds the same 70/100.)
                                self.opts.insert(0x1000_0135, 70);
                                self.opts.insert(0x1000_0134, 100);
                                self.opts.insert(0x1000_0136, 0);
                                self.opts.insert(0x1000_019a, 0);
                                self.opts.insert(0x1000_0198, 1);
                                self.opts.insert(0x1000_0223, 0);
                                self.screen_restore_defaults();
                                return true;
                            }
                            0x1000_0138 => {
                                let vol = self.opts.get(&0x1000_0135).copied().unwrap_or(100);
                                return self.open_credits(crate::credits::PAGE_CN_AV, vol, false);
                            }
                            _ => return false,
                        }
                    }
                    // Any other row's ✕ commits: the option globals keep the edits and the offset's
                    // cancel baseline re-snapshots [M 0x214818:127-136 — psiGetScreenPos at :135],
                    // then the page closes back to the wheel (Manager 0x5f(0,0)).
                    Action::Confirm => {
                        self.opts_saved = None;
                        // settings-persist: the edits stand — the host writes the option file.
                        self.settings_save_pending = true;
                        if self.page == Page::CnAv { self.av_screen_snapshot(); }
                        self.enter_page(Page::CnMenu); self.cursor = back_row; return true;
                    }
                    Action::Back => {
                        if let Some(o) = self.opts_saved.take() { self.opts = o; }
                        // The game's Back restores the offset snapshot too (msg 0x4d) — but only
                        // when no subscreen was opened; a subscreen trip re-snapshots on re-enter,
                        // so the stored baseline is always the right one [M 0x214818:79-85].
                        if self.page == Page::CnAv { self.av_screen_restore(); }
                        // settings-persist: backed out — the file re-saves the RESTORED values
                        // (idempotent when it already holds them; repairs a missing/corrupt file).
                        self.settings_save_pending = true;
                        self.enter_page(Page::CnMenu); self.cursor = back_row; return true;
                    }
                    _ => return false,
                }
            }
            // The codename Controls page [M P_CNCONTROLS_Handler 0x213cd0 + C_RBCONTROL_Handler
            // 0x217908; docs/systems/cn-controls-page.md]: row 0 the style spinner (its value is
            // the committed style [M 0x217908:13-14]), row 1 the Y-Axis flip (the game's single
            // 0x5e toggle [M :24-33]). ✕ commits both and closes to the wheel ([M :11-17 —
            // cn_modified_flag = 1, PlayerSetting+0x0 = was_inverted, Manager 0x5f]; the port's
            // edits already stand in the map, so the commit drops the snapshot and saves the
            // file). ○/Back discards ([M the handler has no 0x4d arm — the next open re-stages
            // was_inverted = PlayerSetting, 0x213cd0:30]).
            Page::CnControls => {
                let rows = self.opt_rows();
                match a {
                    Action::Up if self.cursor > 0 => { self.cursor -= 1; return self.focus_moved(); }
                    Action::Down if self.cursor + 1 < rows.len() => { self.cursor += 1; return self.focus_moved(); }
                    Action::Left => { let r = &rows[self.cursor]; self.opt_step(r, -1); return true; }
                    Action::Right => { let r = &rows[self.cursor]; self.opt_step(r, 1); return true; }
                    Action::Confirm if self.cursor == 1 => { self.opt_step(&rows[1], 1); return true; }
                    Action::Confirm => {
                        self.opts_saved = None;
                        self.settings_save_pending = true;
                        self.enter_page(Page::CnMenu); self.cursor = 1; return true;
                    }
                    Action::Back => {
                        if let Some(o) = self.opts_saved.take() { self.opts = o; }
                        self.enter_page(Page::CnMenu); self.cursor = 1; return true;
                    }
                    _ => return false,
                }
            }
            // The Screen Adjust page [M P_SCREENADJUST 0x217a58 + C_SBSCREEN 0x217b08]: two sliders
            // (row 0 vertical/Y, row 1 horizontal/X — the page data's d1 0/1); a slider step calls
            // psiAdjustScreenPos with the −1..1 value (X step 12, Y step 4); ✕ keeps (Manager 0x5f(1)
            // skips the restore notification [M 0x21c858 case 0x5f]) and ○/Back restores the enter
            // snapshot (the msg 0x6b path, the page hint's "Cancel" [L 0x67b]).
            // Both scrolls share the focused id, so each takes its own axis at any time [M
            // Scroll_Update 0x221b20:42-43]: the vertical ▲/▼ (actions 0x1a/0x1b), the horizontal
            // ◀/▶ (0x1c/0x1d) [M :50-140]. A press moves the scroll's value 0 → ∓1 (range −1..1
            // from C_SBSCREEN's 0x51 [M 0x217b08:22-24]), plays MENU_SOUND 3 / 4, and the 0x49
            // runs psiAdjustScreenPos with it, then msg 0x2e puts the value back to 0 [M
            // 0x217b08:9-20]. The manager's direction walk only moves its cursor sprite
            // (Menu_FindControl 0x1f16d8:170-181 writes mgr+0x94's sprite, not the focus).
            Page::ScreenAdjust => {
                let step = |fe: &mut FrontEnd, bar: usize, dir: i32| {
                    if bar == 1 { fe.screen_adjust(0, dir); } else { fe.screen_adjust(dir, 0); }
                    fe.screen_adjust_held[bar] = if dir < 0 { 0x40 } else { 0x80 };
                    fe.screen_adjust_held_ticks = SCREEN_ADJUST_HELD_TICKS;
                    fe.sfx(if dir < 0 { MENU_SOUND_VAL_DEC } else { MENU_SOUND_VAL_INC },
                           if dir < 0 { SFX_MENU_VAL_DEC } else { SFX_MENU_VAL_INC });
                    true
                };
                match a {
                    Action::Up => return step(self, 1, -1),
                    Action::Down => return step(self, 1, 1),
                    Action::Left => return step(self, 0, -1),
                    Action::Right => return step(self, 0, 1),
                    Action::Confirm => {
                        self.screen_adjust_held = [0; 2];
                        self.av_screen_snapshot();   // the AV page's re-enter re-snapshots [M 0x214818:135]
                        self.enter_page(Page::CnAv);
                        self.cursor = 6;             // the Screen Adjust row [L page data y=256 is the 7th row]
                        return true;
                    }
                    Action::Back => {
                        self.screen_adjust_cancel();
                        self.av_screen_snapshot();
                        self.enter_page(Page::CnAv);
                        self.cursor = 6;
                        return true;
                    }
                    _ => return false,
                }
            }
            Page::Start => {
                if a == Action::Confirm {
                    // START → P_PARISENUM 0x4000004a → P_ESTHERO 0x40000043, which plays 0x073B0048
                    // and opens Main only when the movie finishes [M 0x20a648:43, 0x20a060:16-45].
                    // The title's START send itself lives in the menu-def scripts, not in code [S
                    // unverified — no code sender of 0x4000004a exists in ACTION.ELF; the chain is
                    // the PCSX2 fresh boot of 2026-10-16]. The intro run (`intro_tick`) carries
                    // the pages; the page is P_PARISENUM now, not Main.
                    self.intro_playing = true;
                    self.intro_step = 0;
                    self.intro_movie = false;
                    self.intro_index = 0;
                    self.intro_list = std::slice::from_ref(&ESTHERO_MOVIE);
                    self.intro_end = Page::Main;
                    self.intro_ticks = 0;
                    self.enter_page(Page::ParisEnum);
                    self.cursor = 0;
                    return true;
                }
            }
            Page::Intro | Page::ParisEnum | Page::EstHero => {}
            Page::Main => match (a, self.cursor) {
                (Action::Up, _) => { self.cursor = (self.cursor + self.rows() - 1) % self.rows(); return self.focus_moved(); }
                (Action::Down, _) => { self.cursor = (self.cursor + 1) % self.rows(); return self.focus_moved(); }
                // NightFire → Select Codename after 0x13 ticks with input blocked [M C_GONIGHTFIRE
                // 0x2169b8:29-37]. Opened from Main, P_NFSELECT selects row 1 "Play without saving"
                // [M 0x20aec0:83 select_def_codename = (opener == 0x40000002); :96-97 0x2e index 1].
                (Action::Confirm, 0) => { self.delay_page(Page::Codename, 1); return true; }
                // Multiplayer → the port's mode choice [S net-online-lobby — the game's own route
                // C_GOMULTIPLAYER 0x216a78 sends the delayed msg 0x44 → 0x40000019 after 0x13
                // frames; the port asks Local / Host Online / Join Online first and the Local row
                // keeps the game's page].
                (Action::Confirm, 1) => { self.enter_page(Page::MpMode); self.cursor = 0; return true; }
                // Codenames → Edit Codename after 0x13 ticks with input blocked [M C_GOCODENAMES
                // 0x216b38:29-37 → 0x4000001b], on the Default row [M P_CNSELECT 0x212ad0:81, :94-95
                // — opened from Main it sends 0x2e index 1].
                (Action::Confirm, 2) => { self.delay_page(Page::CnSelect, 1); return true; }
                // P_MAIN_Handler 0x20a7b0 has no Back arm at all — the page's 0x50 only takes
                // the 45 s idle attract (0xa8c ticks → 0x40000035) and the row controls
                // C_GONIGHTFIRE 0x2169b8 / C_GOMULTIPLAYER 0x216a78 / C_GOCODENAMES 0x216b38
                // handle only the 0x4b select. The game's ○/Esc on Main is IGNORED — no title
                // return, no start-movie replay (the old port route replayed P_ESTHERO).
                (Action::Back, _) => { return true; }
                _ => {}
            },
            Page::Codename => match a {
                // The wheel steps both ways over New Codename / Play without saving / the saved codenames (Up went
                // forward too, harmless with two rows, backwards once the card holds codenames).
                Action::Up => { let n = self.rows(); self.cursor = (self.cursor + n - 1) % n; return self.focus_moved(); }
                Action::Down => { self.cursor = (self.cursor + 1) % self.rows(); return self.focus_moved(); }
                Action::Confirm => {
                    // Row 0 "New Codename" opens the game's name-entry page (not ported).
                    // Row 1 "Play without saving" pops the confirm box [M C_SBNFCN 0x20b390:19-21 —
                    // selecting index 1 pops Menu_CreateOptionBox(0x10000bb, 9, 1, 1)], ✕ continues,
                    // △ cancels.
                    // fix-save-profile: rows 2+ are the card's codenames — Confirm loads the
                    // profile [M the select handler's LS_Load through Menu_UpdateMessageBox
                    // 0x1f7de8 case 0] and continues to the difficulty page.
                    if self.cursor >= 2 {
                        self.load_codename(self.cursor);
                        return true;
                    }
                    if self.cursor == 0 {
                        // Row 0 "New Codename" opens the game's name entry [M C_SBNFCN
                        // 0x20b390:46-49 — Menu_MapDefaultCodename(0,0,0xff) then
                        // Menu_ChangePageCloseIris(0x40000020) with the return-page send].
                        self.cn_open(PAGE_CODENAME);
                        return true;
                    }
                    if self.cursor == 1 {
                        if !self.confirming_default_profile {
                            self.confirming_default_profile = true;
                            // The row's pick maps template 1 as the box opens [M C_SBNFCN
                            // 0x20b390:19-23 — DAT_002e1ae0 = 1, Menu_MapDefaultCodename(0,1,0xff)].
                            self.map_default_codename(1);
                        } else {
                            self.confirming_default_profile = false;
                            // G-048(1): the game's play-without-saving path rides
                            // Menu_ChangePageCloseIris 0x40000023 [M P_NFSELECT 0x20aec0:103 —
                            // the option-box resolve arm] — the 10-tick delayed 0x44.
                            self.close_iris_page(Page::Difficulty, 0);
                            // Opened from the codename page, P_NFDFCTY sends 0x2e index 0 to the
                            // wheel 0x100000bf [M 0x216bf8:10-12] — the first row (Operative).
                        }
                        return true;
                    }
                    return false;
                }
                Action::Back => {
                    if self.confirming_default_profile { self.confirming_default_profile = false; return true; }
                    self.enter_page(Page::Main); self.cursor = 0; return true;
                }
                _ => {}
            },
            Page::Difficulty => match a {
                // fe-audit: the wheel WRAPS. Scroll_Init sets the wrap flag +0x144 = 1 on every
                // normal init [M 0x2214f0:102-103]; msg 0x69 turns it OFF [M Scroll_SendMessage
                // 0x221810:136-138], and Scroll_Update wraps while it is set [M 0x221b20:186-210].
                // The front-end menu-def carries no msg 0x69 [L the tag-stream dump, 891 messages,
                // zero 0x69], so nothing clears it here. (The old comment had the flag inverted.)
                // C_SBNFDFCTY 0x216ca8:25-28 sets this wheel's range [0,2]. A fresh-boot PCSX2
                // press is still owed to confirm the wheel is this scroll [S].
                Action::Up => { let n = self.rows(); self.cursor = (self.cursor + n - 1) % n; return self.focus_moved(); }
                Action::Down => { let n = self.rows(); self.cursor = (self.cursor + 1) % n; return self.focus_moved(); }
                Action::Confirm => {
                    self.difficulty = self.cursor.min(DIFFICULTIES.len() - 1);
                    // difficulty-effects: the pick writes GameState+0x28 NOW (1-based: the
                    // wheel's rows are values 1/2/3 = Operative/Agent/00 Agent) [M 0x216ca8:15; D difficulty 0x2df4c0 +0xc = 1/2/3].
                    self.requested_difficulty = Some(self.difficulty as u32 + 1);
                    // → the Single Player list [M C_SBNFDFCTY 0x216ca8:10-17 Menu_ChangePageCloseIris
                    // 0x4000001c — the driver's observed order Select Difficulty → Single Player].
                    // G-048(1): the open is a 10-tick delayed 0x44 [M 0x202190], iris closing and
                    // input blocked from the next tick; the delayed 0x44's b is DAT_002e1adc, 0
                    // through the SP chain (C_SBNFCN 0x20b390:30 set it last), and b bit 0 clear
                    // pushes [M 0x21c858 case 0x44]. The list's Back pops it back
                    // [M 0x21c858:588-600]. The push is queued with the call; the 0x44's arrival
                    // lands the list on its highest-unlocked row.
                    self.back_stack.push((Page::Difficulty, self.cursor));
                    self.close_iris_page(Page::MissionSelect, self.highest_unlocked());
                    return true;
                }
                Action::Back => { self.enter_page(Page::Codename); self.cursor = 0; return true; }
                _ => {}
            },
            Page::MissionSelect => match a {
                Action::Left | Action::Right => {}   // remapped to Back / Confirm before the page match
                Action::Up => { self.cursor = self.step(-1); return self.focus_moved(); }
                Action::Down => { self.cursor = self.step(1); return self.focus_moved(); }
                Action::Confirm => {
                    // Locked rows can't be chosen [M C_SBNFMAP 0x20b8d8:21-23 `if
                    // (!menu_unlock_everything && !sp_level[i*0x18+0x10]) return`]. Starting:
                    // GameState+8 = sp_level[i]+0xc, then the split [M :29-40] — an on-foot hash
                    // runs ResetMap_LevelToLoad + the 84-frame fade push (0x42a00000 = 84.0f) and
                    // deletes the menu manager; a DRIVING hash only sets level_chosen (P_NFMAP
                    // 0x20b608 walks the iris first — the port runs it at once) and lands in
                    // GameFlow state 9, the DRIVING.ELF handover the port does not model: the flow
                    // holds there and no `requested_level` goes out (a 0x09 hash has no level
                    // archive on the ISO [D] — the old path failed the load).
                    if !self.unlocked_row(self.cursor) { return false; }
                    // One request per pick: the game deletes the menu manager with it [M the
                    // ResetMap_LevelToLoad + MenuManager_Delete pair]; the port's overlay stays up
                    // until the host takes the request.
                    if self.requested_level.is_some() { return false; }
                    self.mission = self.cursor.min(CAMPAIGN.len() - 1);
                    let level = CAMPAIGN[self.mission].3;   // +0x0c [M 0x20b8d8:21]
                    // The port has no DRIVING.ELF hand-over (GameFlow state 9 would hold for good): a
                    // driving row requests its 0x09 code like an on-foot pick instead, and the host
                    // loads the track (`driving::load_driving_scene`). `unlocked_row` still lets the
                    // next on-foot row open through it [S port choice].
                    // The driving port draws only part of the track yet: players keep the notice; the
                    // drive itself is behind NF_DRIVING=1 until the road and sky draw.
                    if is_driving_level(level) && !driving_enabled() {
                        self.notice = Some(format!("{} is a driving mission.
Driving isn't in the PC port yet -
the next mission is unlocked.",
                            CAMPAIGN_NAMES.get(self.mission).copied().unwrap_or("This")));
                        return true;
                    }
                    if is_driving_level(level) {
                        self.flow.push_state(7, 84);
                        self.requested_level = Some(level);
                        self.menu_movie = false;
                        self.back_stack.clear();
                        self.remove_pair();
                        return true;
                    }
                    self.flow.reset_map_level_to_load(level, false, false);
                    if self.flow.get_state() == ST_LAUNCH_DRIVING {
                        eprintln!(
                            "sp list: driving level {level:08x} — the game launches DRIVING.ELF here \
                             (GameFlow state 9 → Boot_GetPTPData 0x1c8198: PTP+0x14c = hash, \
                             PTP+0x974 = index {}; psiLaunchDriving 0x120af0) — not ported",
                            nf_game::ptp::driving_index(level)
                        );
                    } else {
                        // C_SBNFMAP pushes the 84-frame fade AFTER the load request (disasm
                        // 0x20ba50-5c: f12 = 0x42a00000 = 84.0f, a0 = 7) — the loader sits under
                        // the fade hold and runs when it pops [M 0x1c98c8: state 3 is below 8].
                        self.flow.push_state(7, 84);
                        self.requested_level = Some(level);
                        // The game DELETES the menu manager at the pick (C_SBNFMAP case 0x4b's
                        // load hand-over [M 0x20b8d8]), so the pair dies here — the port's manager
                        // only goes at the async swap, and without this the jingle played on under
                        // the briefing (menu-audio-state). menu_movie clears with it [M
                        // MenuManager_Delete 0x21c2b0:15]. The page stack dies with the manager.
                        self.menu_movie = false;
                        self.back_stack.clear();
                        self.remove_pair();
                    }
                    return true;
                }
                // The Dossier opens with the wheel at row 0 [M P_DOSSIER_Handler 0x216de0:9-16 —
                // the page msg 0x4c from 0x4000001c/36/38 sends msg 0x2e param 0 to the scroll
                // 0x1000010c, which rejects out-of-range indices and redraws (Scroll_SendMessage
                // 0x221810:98-106); without the reset the port entered with the missions cursor
                // and the wheel showed an extra Weapons row on screen].
                // The open pushes the list {page, cursor} — the dossier's opener rides the same
                // 0x44 push rule as every forward hop [M 0x21c858 case 0x44]; G-048(1): the game
                // rides Menu_ChangePageCloseIris here [M C_SBNFMAP 0x20b8d8:48 — □ → 0x4000002b],
                // the 10-tick delayed 0x44 with the iris close [M 0x202190], so the push queues
                // with the call and the arrival lands the Dossier.
                Action::Side => {
                    self.back_stack.push((Page::MissionSelect, self.cursor));
                    self.close_iris_page(Page::Dossier, 0);
                    return true;
                }   // □ Dossier — the delayed 0x44's open pushes the list {page, cursor} [M 0x21c858 case 0x44]
                // fe-audit 1019: the list's Back is ROUTE-DEPENDENT, and both halves are pinned.
                // 0x5f runs the page's msg-99 SCRIPT first [M 0x21c858:588-592] — the disc binds
                // none (the Dossier note below), so the decision is the stack:
                // • pushed over the difficulty wheel (the SP chain: the confirm's 0x44 b=0,
                //   [M C_SBNFDFCTY 0x216ca8:10-17 + 0x21c858 case 0x44]) — the default pop
                //   reopens the wheel with its saved cursor [M 0x21c858:592-600];
                // • on a FRESH manager with an empty stack (the results/bonus route: the confirm
                //   opens 0x4000001c with b=1, no push [M P_NFRESULTS 0x208e78:43,
                //   P_NFBONUS 0x209670:51-56]) — the pop's else sends msg 99 to the manager
                //   [M 0x21c858:612-620] and P_NFMAP's 99 arm opens MAIN, stack-clearing
                //   [M 0x20b608:67-68]. The old single-target arms (the wheel, then Main) each
                //   half-contradicted the decompile.
                Action::Back => {
                    if let Some((p, cur)) = self.back_stack.pop() {
                        self.enter_page(p);
                        self.cursor = cur;
                    } else {
                        self.enter_page(Page::Main);   // P_NFMAP's 99 arm: 0x44(0x40000002, 1)
                        self.cursor = 0;
                    }
                    return true;
                }
                Action::Extra => {}
            },
            Page::Dossier => match a {
                // fe-audit: the scroll 0x1000010c WRAPS — Scroll_Init sets +0x144 = 1 [M
                // 0x2214f0:102-103], only msg 0x69 clears it [M 0x221810:136-138] and nothing sends
                // 0x69 to it; Scroll_Update wraps at the ends while it is set [M 0x221b20:186-210].
                // Up on Records lands on Weapons. (A fresh-boot PCSX2 press is still owed [S].)
                Action::Up => { let n = self.rows(); self.cursor = (self.cursor + n - 1) % n; return self.focus_moved(); }
                Action::Down => { let n = self.rows(); self.cursor = (self.cursor + 1) % n; return self.focus_moved(); }
                Action::Confirm => {
                    // The wheel's row opens its page [M C_SBDOSSIER 0x216eb0:12-32 — index 0 →
                    // 0x4000003a Records, 1 → 0x4000003b Rewards, 2 → 0x4000003c Gadgets,
                    // 3 → 0x4000003d Weapons]. Rows 0/1 ride the handler's DIRECT
                    // Manager_SendMessage(0x44, page, 0) (:29-31 — immediate); rows 2/3 ride
                    // Menu_ChangePageCloseIris (:20/:26 — the 10-tick delayed 0x44 [M 0x202190]).
                    // Every one of those 0x44s carries lparam 0, whose bit-0-clear PUSHES the
                    // opener {page, cursor} onto the manager's stack [M 0x21c858:262-274] — so
                    // Back on the sub-page re-opens THIS page with the wheel on the row that
                    // opened it [M 0x21c858:592-600].
                    // Cursor on arrival: Records/Rewards select sp_level's highlighted row
                    // (msg 0x1e GameState+0x72 [M 0x217248:11-13, 0x2172c8:11-13]); Gadgets/
                    // Weapons reset to row 0 (the init MSG 0x2e (0,0) [D page data] + P_DSGADGETS
                    // 0x217190:10 / P_DSWEAPONS 0x217038:35).
                    let to = Self::dossier_row_page(self.cursor);
                    self.back_stack.push((Page::Dossier, self.cursor));
                    if matches!(to, Page::Records | Page::Rewards) {
                        let cur = self.mission.min(CAMPAIGN.len() - 1);
                        self.enter_page(to);
                        self.cursor = cur;
                    } else {
                        self.close_iris_page(to, 0);
                    }
                    return true;
                }
                // Back is the manager's pop: the opener {page, cursor} rides the stack
                // [M 0x21c858:582-602 — the pop re-opens the top's page via the 0x44/lparam-5
                // re-entry and restores its cursor with the 0x22]. On an EMPTY stack the 0x5f
                // sends msg 99 to the page's handler [M 0x21c858:604-610]; P_DOSSIER 0x216de0
                // arms only 0x4c/0x50 — nothing happens and the Dossier stays (the old
                // MissionSelect hop had no decompile arm).
                Action::Back => {
                    if let Some((p, cur)) = self.back_stack.pop() {
                        self.enter_page(p);
                        self.cursor = cur;
                        self.flow.page = p.id();
                    }
                    return true;
                }
                // □ has no arm on the Dossier: P_DOSSIER 0x216de0 handles only 0x4c/0x50 and
                // C_SBDOSSIER 0x216eb0 only 0x4b/0x49/0x51/0x54 [M] — the old "□ reopens the
                // list" hop was a port choice, not the game's.
                Action::Side => return false,
                _ => {}
            },
            Page::Records => match a {
                Action::Left | Action::Right => {}   // remapped to Back / Confirm before the page match
                // The mission list walks the campaign [M the list control 0x10000174 is filled from
                // sp_level by Menu_AddItemsToControl (P_DSRECORDS 0x217248:11-13); a row's selection
                // drives C_RBDSRECORDS 0x20bf00's binds].
                // The list wraps at both ends: Scroll_Update 0x2221b20 wraps while the scroll's
                // +0x144 flag stands, Scroll_Init 0x2214f0 sets it from the control record
                // (disasm 0x2217b8-0x2217cc: the record's != 0xff field — 0x10000174's d1 = 0 and
                // f1 = 25 [D 08000002's parsed record]) and msg 0x69 — the only clear
                // [M 0x221810:136-139] — appears in none of the Dossier family's streams
                // [D the parsed pages' MSG tags].
                Action::Up => { self.cursor = (self.cursor + CAMPAIGN.len() - 1) % CAMPAIGN.len(); return self.focus_moved(); }
                Action::Down => { self.cursor = (self.cursor + 1) % CAMPAIGN.len(); return self.focus_moved(); }
                // Back pops to the Dossier with the wheel's saved row [M 0x21c858:582-602]; the
                // opener is the wheel itself (its 0x44 carried lparam 0 [M 0x216eb0:29-31]).
                // ✕ and □ do nothing: C_RBDSRECORDS 0x20bf00 arms only msg 0x49 (the rebind) and
                // P_DSRECORDS 0x217248 only 0x4c [M] — the old ✕-returns-to-Dossier arm had no
                // decompile basis.
                Action::Back => {
                    if let Some((p, cur)) = self.back_stack.pop() {
                        self.enter_page(p);
                        self.cursor = cur;
                        self.flow.page = p.id();
                    }
                    return true;
                }
                Action::Confirm | Action::Side => return false,
                Action::Extra => {}
            },
            // The three pages the Dossier wheel's rows 1-3 open. Their scroll controls are the
            // game's own wheels: Up/Down step ±1 and WRAP at both ends — Scroll_Update 0x2221b20
            // wraps while the scroll's +0x144 flag stands, Scroll_Init sets it at create from the
            // control record (disasm 0x2217b8-0x2217cc: `lw +0x10` != 0xff — 0x1000017a/0x1000016f/
            // 0x10000173 carry d1 = 0, f1 = 25, f2 = 2-3 [D the parsed records], and their last
            // bound MSG's a-parameter is 0 or 4, both != 0xff), and msg 0x69 — the only clear
            // [M 0x221810:136-139] — appears in none of their streams [D the parsed MSG tags].
            // Every move notifies the owner (msg 0x49) which rebinds [M 0x2221b20:237-241];
            // Confirm does nothing (no handler arm [M C_RBDSREWARDS 0x20c248, C_SBDSGTSCROLL
            // 0x20bcc0, C_SBDSWPSCROLL 0x20bab0]); Back pops to the Dossier with the wheel's
            // saved row [M 0x21c858:582-602 — the wheel's 0x44 carried lparam 0, 0x216eb0:20/:26/:31];
            // □ has no arm on any of them [M the same handlers].
            Page::Rewards => match a {
                Action::Left | Action::Right => {}
                Action::Up => { self.cursor = (self.cursor + CAMPAIGN.len() - 1) % CAMPAIGN.len(); return self.focus_moved(); }
                Action::Down => { self.cursor = (self.cursor + 1) % CAMPAIGN.len(); return self.focus_moved(); }
                Action::Back => {
                    if let Some((p, cur)) = self.back_stack.pop() {
                        self.enter_page(p);
                        self.cursor = cur;
                        self.flow.page = p.id();
                    }
                    return true;
                }
                Action::Side => return false,
                Action::Confirm => return false,             // no select arm [M 0x20c248]
                Action::Extra => {}
            },
            Page::Gadgets => match a {
                Action::Left | Action::Right => {}
                Action::Up => { self.cursor = (self.cursor + GADGETS_TABLE.len() - 1) % GADGETS_TABLE.len(); return self.focus_moved(); }
                Action::Down => { self.cursor = (self.cursor + 1) % GADGETS_TABLE.len(); return self.focus_moved(); }
                Action::Back => {
                    if let Some((p, cur)) = self.back_stack.pop() {
                        self.enter_page(p);
                        self.cursor = cur;
                        self.flow.page = p.id();
                    }
                    return true;
                }
                Action::Side => return false,
                Action::Confirm => return false,
                Action::Extra => {}
            },
            Page::Weapons => match a {
                Action::Left | Action::Right => {}
                Action::Up => { self.cursor = (self.cursor + WEAPONS_TABLE.len() - 1) % WEAPONS_TABLE.len(); return self.focus_moved(); }
                Action::Down => { self.cursor = (self.cursor + 1) % WEAPONS_TABLE.len(); return self.focus_moved(); }
                Action::Back => {
                    if let Some((p, cur)) = self.back_stack.pop() {
                        self.enter_page(p);
                        self.cursor = cur;
                        self.flow.page = p.id();
                    }
                    return true;
                }
                Action::Side => return false,
                Action::Confirm => return false,
                Action::Extra => {}
            },
            Page::Options => match a {
                Action::Up => { self.cursor = (self.cursor + 2) % 3; return true; }
                Action::Down => { self.cursor = (self.cursor + 1) % 3; return true; }
                Action::Back | Action::Confirm if self.cursor == 2 => { self.enter_page(Page::Main); self.cursor = 2; return true; }
                _ => {}
            },
            Page::Pause => {
                // The YES/NO confirm list runs while either confirm is armed [M 0x204408's msg-0x4b
                // d1=0xd case reads the list's row (msg 0x34) and 0 = YES executes].
                if self.confirming_restart || self.confirming_quit {
                    match a {
                        Action::Left | Action::Right => {}   // remapped to Back / Confirm before the page match
                        Action::Up | Action::Down => { self.confirm_sel = 1 - self.confirm_sel; return true; }
                        Action::Confirm => {
                            if self.confirm_sel == 1 {
                                // NO: back to the MISSION rows [M the case's cVar4==1 arm re-binds the
                                // 0x201 hint, re-enables d1=6 and sets state_ignore_167].
                                self.confirming_restart = false;
                                self.confirming_quit = false;
                                self.confirm_sel = 1;
                                return true;
                            }
                            let restart = self.confirming_restart;
                            self.confirming_restart = false;
                            self.confirming_quit = false;
                            self.confirm_sel = 1;
                            if restart {
                                // YES on RESTART [M 0x204408:138-141 — state_quit_166 == 0:
                                // ResetMap_LevelToLoad(Mission_BaseMapHCode(), 0, 1)].
                                self.music.quit_fade(); // the game's SFXFadeDown(1) runs on both arms [M 0x204408:150]
                                let level = CAMPAIGN[self.mission].3;
                                self.requested_level = Some(level);
                                self.flow.reset_map_level_to_load(level, false, true);
                                // The shared tail pushes the 84-frame fade for BOTH arms [M
                                // 0x204408:151 — 0x42a00000 = 84.0f, disasm 0x205cec-f8].
                                self.flow.push_state(7, 84);
                                // The page closes and play resumes on the reloaded map (the menu manager is deleted
                                // with the restart [M 0x204408:139-141]); leaving Page::Main up kept the main menu
                                // over the reloaded level.
                                self.closed = true;
                                return true;
                            }
                            // YES on QUIT [M 0x204408:142-152 — +0x1c = 0x4000001c (the SP quit page),
                            // ResetMap_LevelToLoad(0x7000048, 0, 0), the fade push and the delete].
                            self.music.quit_fade(); // SFXFadeDown(1) before the push + delete [M 0x204408:150]
                            self.flow.page = PAGE_RESULTS_QUIT_TARGET;
                            self.requested_level = Some(FRONTEND_LEVEL);
                            self.flow.reset_map_level_to_load(FRONTEND_LEVEL, false, true);
                            // The shared tail's 84-frame fade [M 0x204408:151].
                            self.flow.push_state(7, 84);
                            // fe-audit: the front end reopens on +0x1c's page, the mission list —
                            // P_NFMAP's 0x4c [M 0x204408:141-152 sets 0x4000001c then
                            // MenuManager_Delete; 0x20b608:31-64]. The port's old Main was wrong.
                            self.open_mission_list();
                            return true;
                        }
                        Action::Back => {
                            self.confirming_restart = false;
                            self.confirming_quit = false;
                            self.confirm_sel = 1;
                            return true;
                        }
                        Action::Side => return false,
                        Action::Extra => {}
                    }
                }
                // objective-hints: the ✕ hint box is modal (option-box page 0x4000002f pushed
                // over the pause [M Menu_CreateOptionBox 0x1f9608:45]). Its OK row (0x4b) or a
                // cancel (0x6d) pops it [M C_LBMSGOPTIONS_Handler 0x2022a0]; the page handler
                // then re-shows the list on msg 0x50 [M P_PAUSE_Handler 0x203c28:19-24 —
                // option_return != 0 → control 8 0x2b(0); the ok-only box returns 3 on OK and 4
                // on cancel, both non-zero] — the port closes the box (`close_objective_hint`). The game's box is the authored TYPE-6 list control 0x10000120 on that
                // page [D census]: Menu_CreateOptionBox fills its row text via
                // `List_SendMessage` 0x2196e8 arm 0x10 (:27-41) and calls `List_Update`
                // 0x21a598 directly (:68) — the port's `ListState` + this modal stand in for
                // that flow.
                // pause-hint: the box's input is the focused list's embedded scroll [M
                // Scroll_Update 0x221b20, run from List_Update]: ✕ plays MENU_SOUND 0 (the gate
                // is the box page's 9 → 0x1da, played above) and sends 0x4b; △ plays MENU_SOUND 9
                // (silence) and sends 0x6d; ~V steps the one-row range 0..0, which wraps (+0x144 =
                // 1 from Scroll_Init 0x2214f0's init arm) onto the same row with MENU_SOUND 3 (up,
                // 0x1d8) / 4 (down, 0x1d9) and a msg 0x49 nothing handles [M :188-204]. Nothing
                // else reaches the pause page (its controls test the focus, which is the box's).
                if self.pause_hint.is_some() {
                    match a {
                        Action::Confirm | Action::Back => { self.close_objective_hint(); return true; }
                        Action::Up => { self.sfx(MENU_SOUND_VAL_DEC, SFX_MENU_VAL_DEC); return false; }
                        Action::Down => { self.sfx(MENU_SOUND_VAL_INC, SFX_MENU_VAL_INC); return false; }
                        _ => return false,
                    }
                }
                // objective-hints: the OBJECTIVES tab's own list — ~V scrolls ITS selection and
                // ✕ shows the selected objective's hint (control 1's 0x4b activation [M
                // 0x204408 0x205b98-0x205c34]; the MISSION rows' cursor is idle here).
                if self.pause_tab == 1 {
                    let n = self.pause_objectives.len();
                    match a {
                        Action::Confirm => return self.open_objective_hint(),
                        Action::Up if n > 0 => { if self.pause_objectives_sel > 0 { self.pause_objectives_sel -= 1; } return true; }
                        Action::Down if n > 0 => { if self.pause_objectives_sel + 1 < n { self.pause_objectives_sel += 1; } return true; }
                        _ => {}
                    }
                }
                match a {
                    // PC: ← / → switch tabs (the hint's ~H Next is the D-pad left/right on the pad).
                    Action::Left | Action::Right => {
                        self.pause_tab = if a == Action::Right { (self.pause_tab + 1) % 4 } else { (self.pause_tab + 3) % 4 };
                        if self.pause_tab == 1 { self.pause_objectives_sel = self.pause_objectives.len().saturating_sub(1); }
                        return true;
                    }
                    // ~H Next: the tab cycle [L the page hint 0x201 "~A Select ~V Scroll ~H Next";
                    // the four tabs are the page's type-1 controls]. Every entry re-populates the
                    // tab — the OBJECTIVES list re-selects its LAST row (msg 0x1d = numVis−1
                    // [M 0x204408 0x204840-0x204850]).
                    Action::Side => {
                        self.pause_tab = (self.pause_tab + 1) % 4;
                        if self.pause_tab == 1 {
                            self.pause_objectives_sel = self.pause_objectives.len().saturating_sub(1);
                        }
                        return true;
                    }
                    Action::Up => { self.cursor = (self.cursor + 2) % 3; return self.focus_moved(); }
                    Action::Down => { self.cursor = (self.cursor + 1) % 3; return self.focus_moved(); }
                    Action::Back => { self.closed = true; return true; }   // resume [M the d1=6 case-0 arm → MenuManager_Delete]
                    Action::Confirm => {
                        match self.cursor {
                            0 => { self.closed = true; return true; }   // continue/resume — the host closes the menu
                            1 => {                                       // restart → its confirm [M 0x204408 case 1 binds 0x1ff]
                                self.confirming_restart = true;
                                self.confirm_sel = 1;
                                return true;
                            }
                            2 => {                                       // quit → its confirm [M 0x204408 case 2 binds 0x200]
                                self.confirming_quit = true;
                                self.confirm_sel = 1;
                                return true;
                            }
                            _ => {}
                        }
                    }
                    Action::Extra => {}
                }
            },
            Page::Results if self.outcome == Outcome::Complete => match a {
                Action::Left | Action::Right => {}   // remapped to Back / Confirm before the page match
                // fe-audit [M P_NFRESULTS 0x208e78:222-230]: msg 0x5d → 0x44 0x4000002b (the
                // Dossier), msg 0x5e → 0x44 0x40000037 (Mission Stats). Button_Update sends 0x5d on
                // action 0x20 and 0x5e on action 0x21 [M 0x1ef948:80-87, :115-125]; the port's Side
                // is the 0x5d key (□ — MissionSelect's Dossier arm), and the 0x5e key here is Extra
                // [S unverified — the pad meaning of actions 0x20/0x21 is U-011]. The host calls
                // `stats_enter` when the Stats page comes up (the game's 0x4c build).
                // mission-results-page: both arms pass 0x44's arg 0 — `uStack_b0 = (arg ^ 1) & 1`
                // [M 0x21c858 case 0x44] makes arg 0 PUSH the current page + its saved cursor
                // (+0x1bc/+0xac → Stack_Push) onto the manager's back stack, so the sub-page's
                // default pop returns here (the wheel path's own push [M the MissionSelect □ arm]).
                Action::Side if !self.results_box => {
                    // [M P_NFRESULTS 0x208e78:222-224 → LAB_0020947c:230 — msg 0x5d runs
                    // Manager_SendMessage(0x44, 0x4000002b, 0); lparam 0's bit-0-clear pushes the
                    // opener {page, cursor} [M 0x21c858:262-274], so Back on the Dossier returns
                    // HERE with the results cursor — the old push-less hop stranded the player on
                    // the mission list (the Dossier's empty-stack 0x5f does nothing [M
                    // 0x21c858:604-610 + P_DOSSIER 0x216de0's 0x4c/0x50-only arms]).
                    self.back_stack.push((Page::Results, self.cursor));
                    self.enter_page(Page::Dossier);
                    self.flow.page = PAGE_DOSSIER;
                    self.cursor = 0;   // the wheel resets on open [M 0x216de0:9-16]
                    return true;
                }
                Action::Extra if !self.results_box => {
                    // [M 0x208e78:225-226 → :230 — msg 0x5e runs 0x44 0x40000037 lparam 0 — the
                    // same push; Back on the Stats page pops back here.]
                    self.back_stack.push((Page::Results, self.cursor));
                    self.enter_page(Page::Stats);
                    self.flow.page = PAGE_STATS;
                    return true;
                }
                Action::Side | Action::Extra => return false,
                // With the save prompt up, Back is the box's NO [M 0x208e78:186-189 — only the
                // completion flag stands, and the page routes on].
                Action::Back if self.results_box => {
                    self.results_box = false;
                    self.results_save_answer_no = true;
                    self.results_route_on();
                    return true;
                }
                // △ is the manager's 0x5f pop; the page was opened by the load's MenuManager_Create,
                // so there is nothing to pop to [S unverified — no PCSX2 check of △ on the results].
                Action::Back => return false,
                // P_NFRESULTS has no row list [L page 0x40000036's controls] — the wheel keys idle.
                Action::Up | Action::Down => return false,
                Action::Confirm => {
                    // memcard-save-flow [M 0x208e78:24-36]: the save prompt opens on the FIRST
                    // Confirm (the commit improved + a saved codename); the NEXT Confirm answers
                    // Yes — `request_save` runs the card flow (the overwrite question when the
                    // file exists [M 0x10fa08 sub-7], then "Saving data…"), and the completion
                    // routes below. No prompt (or a No answer) routes straight on.
                    if self.results_box {
                        self.results_box = false;
                        self.results_save_answer_no = false;
                        self.request_save();
                        return true;
                    }
                    if self.results_improved && self.saved_codename_in_play() {
                        self.results_box = true;
                        return true;
                    }
                    // A default codename's improvement goes back into its template, in RAM
                    // only [M 0x208e78:33-36 — Menu_UpdateDefaultCodename(0, DAT_002e1ae0)].
                    if self.results_improved { self.update_default_codename(); }
                    // Case 0x4b [M 0x208e78:39-52]: a new reward (DAT_002e1c2c) routes to the
                    // bonus page 0x40000038 — whose fields build on the host's next `bonus_enter`
                    // call (the action handler owns no Progress — the results_enter split);
                    // just_completed routes to the win page 0x40000053 [M :46]; else the mission
                    // list [M :40-43].
                    if self.new_reward {
                        self.page = Page::NfBonus;
                        self.flow.page = PAGE_NF_BONUS;
                        self.cursor = 0;
                        return true;
                    }
                    if self.just_completed {
                        self.win_enter();
                        self.page = Page::WinGame;
                        self.flow.page = PAGE_WIN_GAME;
                        return true;
                    }
                    // P_NFMAP 0x20b608 case 0x4c's cursor rule: scan sp_level+0x10 from row 11 down
                    // — the list opens on the HIGHEST unlocked row [M :57-64].
                    self.cursor = (0..CAMPAIGN.len()).rev().find(|&i| self.unlocked_row(i)).unwrap_or(0);
                    self.enter_page(Page::MissionSelect);
                    self.flow.page = PAGE_MISSION_SELECT;
                    return true;
                }
            },
            Page::Results => match a {
                Action::Left | Action::Right => {}   // remapped to Back / Confirm before the page match
                Action::Side => {}
                Action::Up | Action::Down => { self.cursor = (self.cursor + 1) % 2; return self.focus_moved(); }
                Action::Confirm => {
                    // The list's item VALUES [L page 0x40000042: REPLAY = 0, QUIT = 2; M 0x216618 msg 0x35].
                    match [0usize, 2][self.cursor.min(1)] {
                        // The arms in row order [M P_ENDMISSION_Handler 0x216618:19-27]:
                        // row 0 → `ResetMap_LevelToLoad(GameState._12_4_, 1, 1)` + `Player_RamLoad(Bond, 1)`
                        // — the CURRENT level, WARM, on the entry checkpoint (fix-restart-target; the old
                        // row 0 sent arm 1). Row 1 → `ResetMap_LevelToLoad(Mission_BaseMapHCode(), 0, 1)`
                        // — BaseMap, COLD. Row 2 → `GameState+0x1c = 0x4000001c` + 0x7000048.
                        0 => {
                            let level = self.ended_level.unwrap_or(self.flow.current_level);
                            self.requested_level = Some(level);
                            // death-loop-07: the row's `Player_RamLoad(Bond, 1)` half [M
                            // 0x216618:21] — the host serves the ENTRY checkpoint, not the
                            // dying live capture (the carried fail channel was the loop).
                            self.requested_restart = true;
                            self.flow.reset_map_level_to_load(level, true, true);
                            // The shared tail of all three rows [M 0x216618:28-30]: `SFXFadeDown(1)`
                            // (the level's sound fades over the reload instead of cutting), the
                            // 84-frame fade push (0x42a00000 = 84.0f), then MenuManager_Delete: play
                            // resumes on the reloaded map.
                            self.fail_row_tail();
                            self.closed = true;
                            return true;
                        }
                        1 => {
                            // The mission's base map: the campaign row's level code (fix-menus2's `sp_level`
                            // table; `Mission_BaseMapHCode`).
                            let level = CAMPAIGN[self.mission].3;
                            self.requested_level = Some(level);
                            self.flow.reset_map_level_to_load(level, false, true);
                            self.fail_row_tail(); // [M 0x216618:28-29]
                            self.closed = true; // MenuManager_Delete [M 0x216618:30]
                            return true;
                        }
                        2 => {
                            // [M 0x216618:24-26]: +0x1c = 0x4000001c, ResetMap_LevelToLoad(0x7000048,
                            // 0, 0) — the front end reopens on the mission list (P_NFMAP's 0x4c).
                            self.requested_level = Some(FRONTEND_LEVEL);
                            self.flow.reset_map_level_to_load(FRONTEND_LEVEL, false, false);
                            self.fail_row_tail(); // [M 0x216618:28-29]
                            self.open_mission_list();
                            self.flow.page = PAGE_RESULTS_QUIT_TARGET;
                            return true;
                        }
                        _ => {}
                    }
                }
                Action::Back => { self.cursor = 1; return self.focus_moved(); }
                Action::Extra => {}
            },
            // Mission Stats 0x40000037 [M `Handler_HandleMessage` 0x2029e0:448 →
            // P_NFSTATS_Handler 0x209938]. The handler arms ONLY the 0x4c build [M 0x209938:31-124]
            // — no key arms — so the port idles everything but the back action: the page's △
            // returns to the opener (the results page) [S — the game's △ plays the page's own
            // menu-def script (Page_SendMessage 0x21ec68 case 0x5d → Script_PlayDefault), whose
            // target is in the unparsed front-end archive; live check in the report]. The
            // page-open keyframe runtime itself (`Script_RunFrame` 0x220580 + splines 0x2208b8/
            // 0x220bc8) is unported — menus render final states only (uncited-audit gap M1).
            Page::Stats => match a {
                // [M the manager's 0x5f pop 0x21c858:582-602 — the Stats page was opened by the
                // results page's 0x5e 0x44 lparam 0 [M 0x208e78:225-230], so the pop re-opens
                // Results with its saved cursor. P_NFSTATS 0x209938 arms no keys [M :31-124], so
                // an empty stack does nothing (the old hard-coded Results hop bypassed the
                // stack).]
                Action::Back => {
                    if let Some((p, cur)) = self.back_stack.pop() {
                        self.enter_page(p);
                        self.cursor = cur;
                        self.flow.page = p.id();
                    }
                    return true;
                }
                Action::Up | Action::Down | Action::Confirm | Action::Side | Action::Left | Action::Right => {}
                Action::Extra => {}
            },
            // ── mp-menu-flow: the multiplayer front end ──
            // net-online-lobby: the port's mode choice [S docs/systems/net-online-lobby.md §2 —
            // the game's Multiplayer row lands straight on 0x40000019; the port asks Local /
            // Host Online / Join Online first, and row 0 keeps the game's own page].
            Page::MpMode => {
                match a {
                    Action::Up if self.cursor > 0 => { self.cursor -= 1; return true; }
                    Action::Down if self.cursor + 1 < 3 => { self.cursor += 1; return true; }
                    Action::Confirm => {
                        match self.cursor.min(2) {
                            // Local: the game's own couch flow, from the top [M the pre-port
                            // route C_GOMULTIPLAYER 0x216a78 → 0x40000019]. The page enter is
                            // P_MPJOIN's 0x4c: fresh records every time.
                            0 => { self.enter_mp_join(); return true; }
                            1 => { self.mp_net_state = MpNetState::Idle; self.mp_net_error = None; self.page = Page::MpHost; self.cursor = 0; return true; }
                            _ => { self.mp_net_state = MpNetState::Idle; self.mp_net_error = None; self.page = Page::MpNetJoin; self.cursor = 0; return true; }
                        }
                    }
                    Action::Back => { self.page = Page::Main; self.cursor = 1; return true; }
                    _ => {}
                }
            }
            // The host setup: the port number + Start Listening [S §2.1].
            Page::MpHost => {
                match a {
                    Action::Up if self.cursor > 0 => { self.cursor -= 1; return true; }
                    Action::Down if self.cursor + 1 < 2 => { self.cursor += 1; return true; }
                    // The port row is a typed field (digits + Backspace through mp_net_type /
                    // mp_net_backspace): the port number used to count down — the old
                    // ◀ ▶ stepping (and the mouse's value columns) knocked it down on every click.
                    Action::Confirm if self.cursor == 1 => { return self.mp_host_begin(); }
                    Action::Confirm => {}   // the port row's ✕ does nothing
                    Action::Back => { self.mp_net_cancel(); self.page = Page::MpMode; self.cursor = 1; return true; }
                    _ => {}
                }
            }
            // The join address page: the typing rides mp_net_type / mp_net_backspace /
            // mp_net_paste (the keyboard layer routes around action()), ✕ = Connect [S §2.2].
            Page::MpNetJoin => {
                // mp-online-failures: while the late join runs only Back acts (it cancels the join).
                if self.mp_net_state == MpNetState::Joining && a != Action::Back { return false; }
                match a {
                    // net-lobby-list: ▲▼ walk the address row (0) and the lobby rows (1..).
                    Action::Up if self.cursor > 0 => { self.cursor -= 1; return true; }
                    Action::Down if self.cursor < self.mp_lobby_rows.len() => { self.cursor += 1; return true; }
                    Action::Confirm if self.cursor > 0 => {
                        let Some(row) = self.mp_lobby_rows.get(self.cursor - 1).cloned() else { return false };
                        if !row.joinable { self.mp_net_error = Some(MpNetError::Denied); return false; }
                        self.mp_net_addr = row.addr;
                        return self.mp_net_dial();
                    }
                    Action::Confirm => { return self.mp_net_dial(); }
                    Action::Back => { self.mp_net_cancel(); self.page = Page::MpMode; self.cursor = 2; return true; }
                    _ => {}
                }
            }
            // The client's lobby: read-only — the mirror updates in the tick, Back leaves [S §2.2].
            Page::MpLobby => {
                if a == Action::Back { self.mp_net_cancel(); self.page = Page::MpMode; self.cursor = 2; return true; }
            }
            // Join Game [M P_MPJOIN 0x20ca00 + C_RBMPSTART 0x20d048 + C_RBMPCNAME 0x20d448].
            // Keyboard = agent 1 only: the game joins agents 2-4 through their own pads (msg 0x6a
            // with the controller id), which the port has none of. The panel cursor picks the
            // agent; Confirm is that agent's ✕. The port folds the game's two ✕ presses after the
            // codename (C_RBMPCNAME's 0x4b then C_RBMPSTART's 0x4b on state 5) into: Confirm on
            // state 1 chooses the codename (state 5), Confirm again readies (mpjoin+1).
            Page::MpJoin => {
                let slot = self.cursor.min(3);
                let can_join = slot == 0;   // keyboard = agent 1 [S — the task's scope; see mp_join doc]
                match a {
                    Action::Up if self.cursor > 0 => { self.cursor -= 1; return self.focus_moved(); }
                    Action::Down if self.cursor + 1 < 4 => { self.cursor += 1; return self.focus_moved(); }
                    Action::Left if can_join && self.mp_join[0].state == 1 => {
                        // ◀ ▶ move the codename list [M C_RBMPCNAME's list control 0x1000022b; the
                        // rows are the two defaults ("Player N" via Menu_MapDefaultCodename) then
                        // the card's codenames [M Menu_PutCodenamesIntoControl 0x1f79c0]].
                        self.mp_join[0].codename_row = self.mp_join[0].codename_row.saturating_sub(1);
                        return true;
                    }
                    Action::Right if can_join && self.mp_join[0].state == 1 => {
                        self.mp_join[0].codename_row = (self.mp_join[0].codename_row + 1).min(self.mp_codename_rows() - 1);
                        return true;
                    }
                    Action::Confirm if can_join => {
                        match self.mp_join[0].state {
                            // ✕ on the idle panel: join, prompt "Choose Codename" (0x37b) [M
                            // C_RBMPSTART 0x20d048's 0x4b state-0 arm: mpjoin[slot·0x10] = 1,
                            // mp_stuff+0x360 = 1].
                            0 => { self.mp_join[0].state = 1; self.mp_join[0].joined = true; return true; }
                            // ✕ on the codename list: pick it [M C_RBMPCNAME 0x20d448's 0x4b: the
                            // template rows 0/1 map to the default codename, the name lands in
                            // MPSettings+slot·0x30, mp_stuff+0x360 = 5]. The port's rows beyond
                            // the two defaults would open the game's keyboard page (not ported —
                            // the join flow's defaults are what Quick Game itself uses).
                            1 => {
                                self.mp_join[0].codename = self.mp_codename_at(self.mp_join[0].codename_row);
                                self.mp_join[0].state = 5;
                                return true;
                            }
                            // ✕ once joined: "Player Ready" [M C_RBMPSTART's 0x4b state-5 arm sets
                            // mpjoin+1 = 1 and fades — the fade is Menu_MPFadeWhenReady 0x201fc0,
                            // a 30-frame colour-fade process toward 0x60606080
                            // (docs/systems/menu-alpha-text-messages.md); P_MPJOIN's msg-0x50 arm
                            // checks Menu_MPAreWeReady → page 0x4000001a].
                            5 if !self.mp_join[0].ready => { self.mp_join[0].ready = true; self.enter_page(Page::MpScenario); self.cursor = 0; return true; }
                            // net-online-lobby: while hosting, the host's own panel is ready by
                            // definition (mp_host_begin set it) — ✕ walks to the scenario page
                            // [S §2.1; the game's ready gate is the arm above].
                            5 if self.mp_hosting => { self.enter_page(Page::MpScenario); self.cursor = 0; return true; }
                            _ => {}
                        }
                    }
                    // net-online-lobby: while hosting, △ leaves the host lobby and cancels the
                    // session cleanly [S §2.1 — the local △ arm below is the couch un-join].
                    Action::Back if self.mp_hosting => {
                        self.mp_net_cancel();
                        self.page = Page::MpMode;
                        self.cursor = 1;
                        return true;
                    }
                    // △ leaves [M C_RBMPSTART's 0x6b arm un-joins state-1 agents; C_RBMPCNAME's
                    // 0x6b un-chooses codenames]. The arms act on the LOCAL agent and the page's
                    // own close — not on the panel cursor (the game's △ is the pad's back, agent
                    // 1's, wherever the wheel cursor stands; the menu-mouse-parity fuzz's
                    // Back-leaves invariant caught the old can_join gate freezing Back while the
                    // cursor sat on panels 2-4).
                    Action::Back if self.mp_join[0].state != 0 => {
                        self.mp_join[0] = MpJoinAgent::default();
                        return true;
                    }
                    // net-online-lobby: △ with nothing joined pops the page — the game's msg-0x6b
                    // close sends the delayed Manager 0x5f pop, so the under-page shows [M
                    // 0x20ca00's 0x6b arm → 0x5f(1); in the port's stack that under-page is the
                    // mode choice (S — the game's own under-page is Main)].
                    Action::Back => {
                        self.page = Page::MpMode;
                        self.cursor = 0;
                        return true;
                    }
                    _ => {}
                }
            }
            // Select Scenario [M P_MPSCENARIO 0x217348 + C_SBMPSCEN 0x20c600].
            Page::MpScenario => {
                match a {
                    Action::Up if self.mp_scenario_row > 0 => { self.mp_scenario_row -= 1; return true; }
                    Action::Down if self.mp_scenario_row + 1 < MP_SCENARIO_ROWS.len() => { self.mp_scenario_row += 1; return true; }
                    Action::Back => { self.enter_page(Page::Main); self.cursor = 1; return true; }  // [M P_MPSCENARIO:29 → 0x40000002]
                    Action::Confirm => {
                        let row = self.mp_scenario_row.min(MP_SCENARIO_ROWS.len() - 1);
                        // Locked rows refuse [M C_SBMPSCEN:40-42 — the +0x10 gate, unless
                        // menu_unlock_everything].
                        if self.mp_scenario_locked(row) { return false; }
                        // Row 0 = Quick Game: the fixed quick-start config then straight to the
                        // confirm page [M C_SBMPSCEN:48-145].
                        if MP_SCENARIO_ROWS[row].3 == 0 { self.mp_quick_start(); return true; }
                        // Confirm stores the scenario word [M disasm 0x20c9c8 `sw 0x4944($t0)`]
                        // and opens the map page [M 0x20c9a8-0x20c9b4 → 0x40000013] — G-048(1):
                        // through Menu_ChangePageCloseIris [M C_SBMPSCEN 0x20c600:45].
                        self.mp_scenario = MP_SCENARIO_ROWS[row].3;
                        self.close_iris_page(Page::MpMap, 0);
                        self.mp_map_row = self.mp_map_row.min(MP_MAP_ROWS.len() - 1);
                        return true;
                    }
                    _ => {}
                }
            }
            // Select Map [M P_MPMAP 0x217468 + C_SBMPMAP 0x217538].
            Page::MpMap => {
                match a {
                    Action::Up if self.mp_map_row > 0 => { self.mp_map_row -= 1; return true; }
                    Action::Down if self.mp_map_row + 1 < MP_MAP_ROWS.len() => { self.mp_map_row += 1; return true; }
                    Action::Back => { self.enter_page(Page::MpScenario); return true; }   // [M the wheel's back — C_SBMPSCEN's page again; the game's own back is msg 0x63]
                    Action::Confirm => {
                        let row = self.mp_map_row.min(MP_MAP_ROWS.len() - 1);
                        // [M C_SBMPMAP:12-14's lock gate — a no-op on retail data (all +0x10 = 1).]
                        // Confirm writes the level code to MPSettings+0x1A8 AND GameState+0x08
                        // [M disasm 0x217654/0x21765c] and opens the setup page [M
                        // 0x217638-0x217644 → 0x40000051].
                        self.mp_level = MP_MAP_ROWS[row].3;
                        self.enter_mp_setup();
                        return true;
                    }
                    _ => {}
                }
            }
            // The per-agent team/character/handicap page [M P_MPSETUP 0x20d7a8 + C_RBMPSETUP
            // 0x20de58]. Keyboard = agent 1: ◀ ▶ move the pick, ✕ confirms (the game's
            // C_RBMPSETUP:0x4b steps 2 → 3 → 4 → 5; state 4's list is the 8 handicap nodes).
            Page::MpSetup => {
                let n = match self.mp_setup_state {
                    2 => 2usize,
                    4 => MP_HANDICAPS.len(),
                    _ => MP_CHARACTERS.len(),
                };
                // The character list holds only the open rows [M Menu_GetMPSkins 0x1ffc98:24-27 —
                // a row whose mp_characters+0x10 byte is 0 is skipped unless
                // menu_unlock_everything], so ◀ ▶ step over locked rows.
                if self.mp_setup_state == 3 {
                    match a {
                        Action::Left => {
                            if let Some(r) = (0..self.mp_setup_sel.min(n)).rev().find(|&r| !self.mp_character_locked(r)) { self.mp_setup_sel = r; return true; }
                            return false;
                        }
                        Action::Right => {
                            if let Some(r) = (self.mp_setup_sel + 1..n).find(|&r| !self.mp_character_locked(r)) { self.mp_setup_sel = r; return true; }
                            return false;
                        }
                        Action::Confirm if self.mp_character_locked(self.mp_setup_sel) => return false,
                        _ => {}
                    }
                }
                match a {
                    Action::Left if self.mp_setup_sel > 0 => { self.mp_setup_sel -= 1; return true; }
                    Action::Right if self.mp_setup_sel + 1 < n => { self.mp_setup_sel += 1; return true; }
                    Action::Confirm => {
                        match self.mp_setup_state {
                            // The team list: the selection IS the team [M P_MPSETUP's items
                            // Phoenix(0x1c7) = 0 / MI6(0x1c8) = 1 → mpjoin+4]. State 3 re-selects
                            // the agent's stored skin [M 0x4b's msg-0x1e of mpjoin+8].
                            2 => {
                                self.mp_join[0].team = self.mp_setup_sel as u32;
                                self.mp_setup_state = 3;
                                self.mp_setup_sel = self.mp_setup_char_sel(self.mp_join[0].skin as usize);
                                return true;
                            }
                            // The character list → mpjoin+8; state 4 builds the handicap list and
                            // re-selects MPSettings+slot·0x30+0x2c [M 0x4b's state-3 arm].
                            3 => {
                                self.mp_join[0].skin = self.mp_setup_sel as u32;
                                self.mp_setup_state = 4;
                                self.mp_setup_sel = MP_HANDICAPS.iter().position(|h| h.0 == self.mp_handicap).unwrap_or(3);
                                return true;
                            }
                            // The handicap pick lands in MPSettings+slot·0x30+0x2c, mpjoin+1 = 1
                            // and state 5; when every joined agent is done the page changes to
                            // 0x40000012 [M 0x4b's state-4 arm + Menu_MPAreWeReady 0x1f78d8 → the
                            // 0x44/0x40000012 send]. The port's one keyboard agent is the only
                            // joined human, so ready follows immediately.
                            4 => {
                                self.mp_handicap = MP_HANDICAPS[self.mp_setup_sel.min(MP_HANDICAPS.len() - 1)].0;
                                // options-census: same storage as the MP-options row — the lobby
                                // writes MPSettings+slot·0x30+0x2c [M C_RBMPSETUP 0x20de58:112],
                                // the options page seeds it [M 0x2144d8:14]. Sync fe.opts.
                                self.opts.insert(0x1000_011c, self.mp_handicap);
                                self.mp_setup_state = 5;
                                // C_RBMPFINISH_Handler 0x20db48's focus pair rides this step:
                                // C_RBMPSETUP 0x20de58:114 activates the FINISH control 0x1000022a
                                // (0x5a → 0x5c/0x60 focus pair, "Press ~A when ready" 0x1e9); the
                                // handler's 0x6b back arm vetoes the pop and steps mp_stuff
                                // +0x360+p·4 5→4. The ready/launch job itself is this arm (same
                                // job, another name — docs/systems/menu-alpha-text-messages.md).
                                self.mp_join[0].ready = true;
                                self.enter_page(Page::MpOptions);
                                self.cursor = 0;
                                self.mp_options_row = 0;
                                return true;
                            }
                            _ => return false,
                        }
                    }
                    // The game's back walks the prompts: 4 → 3 always, 3 → 2 only in team games
                    // [M C_RBMPSETUP 0x20de58's 0x6b arm]; at 2 the page pops back to the map wheel.
                    Action::Back => {
                        match self.mp_setup_state {
                            4 => {
                                self.mp_setup_state = 3;
                                self.mp_setup_sel = self.mp_setup_char_sel(self.mp_join[0].skin as usize);
                            }
                            3 if self.mp_scenario & 0x2000_0000 != 0 => {
                                self.mp_setup_state = 2;
                                self.mp_setup_sel = self.mp_join[0].team as usize;
                            }
                            _ => { self.enter_page(Page::MpMap); }
                        }
                        return true;
                    }
                    _ => {}
                }
            }
            // The options hub [M P_MPOPTIONS 0x217678 + C_SBMPOPTIONS 0x20e818].
            Page::MpOptions => {
                match a {
                    Action::Up if self.mp_options_row > 0 => { self.mp_options_row -= 1; return true; }
                    Action::Down if self.mp_options_row + 1 < MP_OPTIONS_ROWS.len() => { self.mp_options_row += 1; return true; }
                    // Back to the setup page re-runs its 0x4c: the prompt from the scenario's team
                    // bit [M P_MPSETUP 0x20d7a8] — the stale state left a free-for-all on the team
                    // prompt after backing out.
                    Action::Back => { self.enter_mp_setup(); return true; }
                    Action::Confirm => {
                        let row = self.mp_options_row.min(MP_OPTIONS_ROWS.len() - 1);
                        // AI Bots is locked on Ravine [M P_MPOPTIONS 0x217678:20-25].
                        if row == 1 && !self.unlock_all && self.mp_level == 0x0700_004b { return false; }
                        match row {
                            // Continue: the start checks then the confirm page [M C_SBMPOPTIONS
                            // 0x20e818:50-130 — the team/FFA checks, then 0x40000049 or the
                            // error box].
                            0 => { return self.mp_start_checks(); }
                            1 => { self.enter_page(Page::MpBots); self.mp_bots_row = self.mp_bot_slot + 1; return true; }  // [M :116 → 0x40000027; the cursor = mp_stuff[0x37a]+1]
                            2 => { self.enter_page(Page::MpRules); return true; }    // [M :119 → 0x40000014]
                            3 => { self.enter_page(Page::MpPlayerMods); return true; }  // [M :122 → 0x40000017]
                            _ => { self.enter_page(Page::MpEnviroMods); return true; }  // [M :125 → 0x40000028]
                        }
                    }
                    _ => {}
                }
            }
            // Game Rules [M P_MPRULES 0x20f790: two list rows; Confirm reads both and closes].
            Page::MpRules => {
                match a {
                    Action::Up if self.cursor > 0 => { self.cursor -= 1; return self.focus_moved(); }
                    Action::Down if self.cursor + 1 < 2 => { self.cursor += 1; return self.focus_moved(); }
                    Action::Left => { self.mp_rules_step(-1); return true; }
                    Action::Right => { self.mp_rules_step(1); return true; }
                    // Confirm AND Back close the page (the game's confirm reads both rows; the
                    // 0x5f close is the same manager pop either way [M :14 → Manager 0x5f]).
                    Action::Confirm | Action::Back => { self.enter_page(Page::MpOptions); self.cursor = 0; return true; }
                    _ => {}
                }
            }
            // Player Mods [M P_MPPLAYERMODS 0x2104d0: five list rows, Confirm reads all five].
            Page::MpPlayerMods => {
                match a {
                    Action::Up if self.cursor > 0 => { self.cursor -= 1; return self.focus_moved(); }
                    Action::Down if self.cursor + 1 < 5 => { self.cursor += 1; return self.focus_moved(); }
                    Action::Left => { self.mp_playermods_step(-1); return true; }
                    Action::Right => { self.mp_playermods_step(1); return true; }
                    Action::Confirm | Action::Back => { self.enter_page(Page::MpOptions); self.cursor = 0; return true; }
                    _ => {}
                }
            }
            // Enviro-Mods [M P_MPENVIROMODS 0x210030: five list rows].
            Page::MpEnviroMods => {
                match a {
                    Action::Up if self.cursor > 0 => { self.cursor -= 1; return self.focus_moved(); }
                    Action::Down if self.cursor + 1 < 5 => { self.cursor += 1; return self.focus_moved(); }
                    Action::Left => { self.mp_envmods_step(-1); return true; }
                    Action::Right => { self.mp_envmods_step(1); return true; }
                    // The game's msg-0x4b writes every row's current node value back on close [M
                    // P_MPENVIROMODS 0x210030's stores 0x210424/0x210444/0x210464/0x21047c/0x210498]:
                    // the locked row's only node is 0x10 ("Locked") so a visit leaves +0x1D4 = 0x10;
                    // unlocked, a stale 0x10 falls to the first-added node (On, 1) [M
                    // List_SendMessage 0x2196e8's msg-0x1e no-match keeps the first node current].
                    Action::Confirm | Action::Back => {
                        self.mp_envmods[2] = if self.mp_explosive_unlocked() { self.mp_envmods[2].min(1) } else { 0x10 };
                        self.enter_page(Page::MpOptions); self.cursor = 0; return true;
                    }
                    _ => {}
                }
            }
            // The AI Bots list [M P_MPBOTS 0x217790 + C_SBBOTS 0x210a08].
            Page::MpBots => {
                match a {
                    Action::Up if self.mp_bots_row > 0 => { self.mp_bots_row -= 1; return true; }
                    Action::Down if self.mp_bots_row + 1 < MP_BOTS_ROWS.len() => { self.mp_bots_row += 1; return true; }
                    Action::Back => { self.enter_page(Page::MpOptions); self.cursor = 1; return true; }  // row 0 = Continue [M C_SBBOTS:15 → Manager 0x5f]
                    Action::Confirm => {
                        // Row 0 closes [M C_SBBOTS:15]; rows 1-4 pick the slot [M :20 `mp_stuff[0x37a]
                        // = sel-1`] and open the bot choose wheel [M :23 → 0x4000003f].
                        if self.mp_bots_row == 0 { self.enter_page(Page::MpOptions); self.cursor = 1; return true; }
                        self.mp_bot_slot = self.mp_bots_row - 1;
                        self.mp_bot_char = self.mp_bots[self.mp_bot_slot].character as usize;
                        self.enter_page(Page::MpBotChoose);
                        return true;
                    }
                    _ => {}
                }
            }
            // The bot character wheel [M P_MPBOTCHOOSE 0x210cd8 + C_SBMPBTCHOOSE 0x210f08].
            Page::MpBotChoose => {
                match a {
                    Action::Up if self.mp_bot_char > 0 => { self.mp_bot_char -= 1; return true; }
                    Action::Down if self.mp_bot_char + 1 < MP_CHARACTERS.len() => { self.mp_bot_char += 1; return true; }
                    Action::Back => { self.enter_page(Page::MpBots); self.mp_bots_row = self.mp_bot_slot + 1; return true; }
                    Action::Confirm => {
                        let ch = self.mp_bot_char.min(MP_CHARACTERS.len() - 1);
                        // Locked characters refuse [M C_SBMPBTCHOOSE:18-20's unlock gate].
                        if self.mp_character_locked(ch) { return false; }
                        // [M C_SBMPBTCHOOSE:26-43 — record+0x10 = the character, +0x0F team =
                        // Menu_IsBotGood (the preset's side), the name into MPSettings+slot·0x30+0xC0,
                        // +0x0E enabled = 1; then page 0x4000002c.]
                        let b = &mut self.mp_bots[self.mp_bot_slot.min(3)];
                        b.character = ch as u32;
                        b.team_mi6 = MP_CHARACTER_SIDE_MI6[ch];
                        b.enabled = true;
                        b.dirty = false;
                        let (skill, aim, hp, speed, r1, r2, trait_id) = MpBot::preset(ch);
                        (b.skill, b.aim, b.hit_points, b.speed, b.recovery1, b.recovery2, b.trait_id) = (skill, aim, hp, speed, r1, r2, trait_id);
                        self.enter_page(Page::MpBotSetup);
                        self.cursor = 0;
                        return true;
                    }
                    _ => {}
                }
            }
            // The per-bot stats [M P_MPBOTSETUP 0x211270: eight list rows; the reward characters
            // (>= 15) lock all seven stat rows [M :23-48] and Confirm still closes [M :138-169]].
            Page::MpBotSetup => {
                match a {
                    Action::Up if self.cursor > 0 => { self.cursor -= 1; return self.focus_moved(); }
                    Action::Down if self.cursor + 1 < 8 => { self.cursor += 1; return self.focus_moved(); }
                    Action::Left => { self.mp_botsetup_step(-1); return true; }
                    Action::Right => { self.mp_botsetup_step(1); return true; }
                    // [M :138-169 — the values store back, +0x11 dirty = 1, Manager 0x5f twice =
                    // back to the Bots list.]
                    Action::Confirm | Action::Back => {
                        self.mp_bots[self.mp_bot_slot.min(3)].dirty = true;
                        self.enter_page(Page::MpBots);
                        self.mp_bots_row = self.mp_bot_slot + 1;
                        self.cursor = 0;
                        return true;
                    }
                    _ => {}
                }
            }
            // mp-lobby-one-screen: the ONE-screen online lobby [S docs/systems/net-online-lobby.md
            // §6 — the model owns the navigation; the front end owns Start's handover].
            Page::MpOnlineLobby => {
                match a {
                    Action::Back => {
                        // Back cancels cleanly: the session closes, the model resets, the mode
                        // page [S §6.2 — the §2 pages' Back contract].
                        self.mp_net_cancel();
                        self.enter_page(Page::MpMode);
                        self.cursor = 0;
                        return true;
                    }
                    Action::Confirm => {
                        let on_start = self.mp_one.focused_row().map_or(false, |(id, _)| id == crate::mp_lobby::MpLobbyRowId::Start);
                        if on_start { return self.mp_lobby_start(); }
                        return self.mp_one.apply(a);
                    }
                    _ => return self.mp_one.apply(a),
                }
            }
            // The match summary [M P_MPCONFIRM 0x20ec00: the enter builds the lines, Confirm
            // starts the match].
            Page::MpConfirm => {
                if a == Action::Confirm { return self.mp_confirm_start(); }
                // No back arm: △ is the manager's 0x5f pop to the opener [M P_MPCONFIRM 0x20ec00;
                // 0x21c858 case 0x5f] — MpOptions on the full walk, the scenario page for Quick Game.
                if a == Action::Back { let to = self.mp_confirm_from; self.enter_page(to); if to != Page::MpScenario { self.cursor = 0; } return true; }
            }
            // The debriefing [M P_MPDEBRIEFING 0x212198 + C_MPDBG 0x217860 — exactly two arms
            // (disasm 0xa8 bytes): Confirm (0x4b, ~A) restores the MPSettings backup and returns
            // to the scenario page; Extra (0x5d, ~Y "Replay") reloads the level straight from
            // MPSettings+0x1A8 (mp-debriefing.md §4). The port keeps the menu-side MP state —
            // the game's restore exists because the match compacted MPSettings in place, which
            // the port's copy never does.]
            Page::MpDebriefing => {
                // [M C_MPDBG 0x217860:9-10 → 0x44 0x4000001a; the page's 0x4c re-selects the row
                // of MPSettings+0x1A4 (0x217348:25) — see enter_page.]
                // Online: Continue (and Replay — the local re-request would run one machine's arena
                // alone) goes back to the online lobby: the host re-listens on its port and the
                // client re-dials it, then the host starts the next match [S port design].
                if matches!(a, Action::Confirm | Action::Extra) {
                    if let Some((host, target)) = self.mp_online_rejoin.take() {
                        self.mp_net_state = MpNetState::Idle;
                        self.mp_net_error = None;
                        if host {
                            if let Ok(port) = target.parse::<u32>() { self.mp_net_port = port; }
                            self.page = Page::MpHost;
                        } else {
                            self.mp_net_addr = target.clone();
                            self.page = Page::MpNetJoin;
                        }
                        self.cursor = 0;
                        self.mp_auto_rejoin = Some((host, target, 40, 0));
                        return true;
                    }
                }
                if a == Action::Confirm { self.enter_page(Page::MpScenario); return true; }
                if a == Action::Extra {
                    // C_MPDBG 0x217860:12-16: ResetMap_LevelToLoad(MPSettings+0x1A8) + the fade
                    // push + MenuManager_Delete — the same match straight back on. The port
                    // re-requests the arena and leaves `mp_match_settings` in place for the host.
                    self.requested_level = Some(self.mp_level);
                    self.flow.reset_map_level_to_load(self.mp_level, false, false);
                    // C_MPDBG 0x217860:15 pushes the 84-frame fade (0x42a00000 = 84.0f [M disasm
                    // 0x217860's site]) after the load request, like every menu exit.
                    self.flow.push_state(7, 84);
                    return true;
                }
            }
            // credits-data: the credits take no input — the handler has no input cases at all
            // (the roll cannot be skipped) [M P_CREDITS_Handler 0x2152b0's message cases].
            Page::Credits => {}
            // unlock-popups — P_NFBONUS 0x209670 case 0x4b: Confirm/Back (the page's msg-0x4b
            // arm is the hint's continue): the win page while the campaign just ended, else the
            // mission list [M 0x209670:46-57].
            Page::NfBonus => match a {
                // [M P_NFBONUS 0x209670:60-68 — msg 0x5d runs 0x44 0x4000002b lparam 0 and 0x5e
                // runs 0x44 0x40000037 lparam 0; both push the Bonus onto the manager's stack
                // [M 0x21c858:262-274], so Back on the Dossier/Stats returns here.]
                Action::Side if !self.results_box => {
                    self.back_stack.push((Page::NfBonus, self.cursor));
                    self.enter_page(Page::Dossier);
                    self.flow.page = PAGE_DOSSIER;
                    self.cursor = 0;   // the wheel resets on open [M 0x216de0:9-16]
                    return true;
                }
                Action::Extra if !self.results_box => {
                    self.back_stack.push((Page::NfBonus, self.cursor));
                    self.enter_page(Page::Stats);
                    self.flow.page = PAGE_STATS;
                    return true;
                }
                Action::Side | Action::Extra => {}
                Action::Up | Action::Down | Action::Left | Action::Right => {}
                Action::Confirm | Action::Back => {
                    if self.just_completed {
                        self.win_enter();
                        self.page = Page::WinGame;
                        self.flow.page = PAGE_WIN_GAME;
                    } else {
                        self.cursor = (0..CAMPAIGN.len()).rev().find(|&i| self.unlocked_row(i)).unwrap_or(0);
                        self.page = Page::MissionSelect;
                        self.flow.page = PAGE_MISSION_SELECT;
                    }
                    return true;
                }
            }
            // P_WINGAME 0x215100 — the page has no controls [L its PAGE record] and no input
            // cases [M :12-51: only 0x4c/0x50]; the movie path is `win_movie_finished()`.
            // fe-audit: P_WINGAME's 0x4c sets DAT_002e1c49 = 1 and the grace DAT_002e1c4c = 0
            // [M 0x215100:13-15], so the manager's skip poll (action 0x19 → Menu_StopMovie(0)
            // [M 0x21c3d8:37-43, 0x215a50:6]) stops the movie at once, and the page's next 0x50
            // sees psiMovieFinished and opens the credits [M 0x215100:23-48]. The port's Confirm
            // is the 0x19 stand-in; the next-0x50 step collapses into `win_movie_finished`.
            Page::WinGame => if a == Action::Confirm { return self.win_movie_finished(); },
            // P_CHEATMEDAL 0x2086b0 — the list is control 0x1000021c; Up/Down move the selection
            // (the list's msg-0x11 walk), Confirm is the handler's 0x4b case [M :19-45].
            // The walk stays inside the list's rows — none on the shipped page [M 0x2086b0:14-16].
            Page::CheatMedal => match a {
                Action::Up if self.cheat_medal_sel > 0 => { self.cheat_medal_sel -= 1; return true; }
                Action::Down if self.cheat_medal_sel + 1 < self.cheat_medal_rows.len() => { self.cheat_medal_sel += 1; return true; }
                Action::Confirm => { self.cheat_medal_confirm(); return true; }
                _ => {}
            }
        }
        false
    }

    /// secret-codes: press the grid cell the cursor stands on. Characters append (the 8-char cap
    /// [M 0x213a98:29-31]), Delete truncates [M :39-43], Space appends ' ' [M :28-36/:75-85],
    /// Submit flags the drain [M :67-74 — the handler calls Menu_SpecialCodenameCheck; the port
    /// splits it so the host supplies the Progress, like `results_enter`].
    pub fn secret_press(&mut self) -> bool {
        self.secret.accepted = false;
        match SECRET_GRID[self.secret.cursor.min(SECRET_GRID.len() - 1)] {
            SecretKey::Char(c) => {
                if self.secret.typed.chars().count() >= 8 { return false; }
                self.secret.typed.push(c);
                true
            }
            SecretKey::Space => {
                if self.secret.typed.chars().count() >= 8 { return false; }
                self.secret.typed.push(' ');
                true
            }
            SecretKey::Delete => { self.secret.typed.pop(); true }
            SecretKey::Submit => { self.secret.pending_submit = true; true }
        }
    }

    /// secret-codes: the host drains a pending Submit here — `Menu_SpecialCodenameCheck`
    /// 0x200238's port applies the unlock to the live progress; `true` opens the 0x100029d box
    /// [M 0x213a98:67-73], `false` is the game's silent miss.
    pub fn secret_submit(&mut self, progress: &mut nf_game::progress::Progress) -> bool {
        if !self.secret.pending_submit { return false; }
        self.secret.pending_submit = false;
        let hit = nf_game::secret_codes::submit(progress, &self.secret.typed);
        self.secret.accepted = hit;
        hit
    }

    /// `P_ENDMISSION_Handler` 0x216618's tail after any row's `ResetMap_LevelToLoad` [M :28-29]:
    /// `SFXFadeDown(1)` then `GameFlow_PushState(84.0f, 7, 0xff)`; the pause page's arms run the
    /// same pair [M 0x204408:150-151].
    fn fail_row_tail(&mut self) {
        self.music.quit_fade();
        self.flow.push_state(7, 84);
    }

    /// The menu-def page the screen is: `Page::Results` is TWO pages — the fail menu 0x40000042 (a mission
    /// archive's own menu-def, no aux movie: it draws over the paused, red-faded frame [L 07000005 08000001]) and the
    /// results page 0x40000036 (the front-end's, aux 0x07350048).
    pub fn page_id(&self) -> u32 {
        if self.page == Page::Results && self.outcome == Outcome::Failed { PAGE_FAIL_MENU } else { self.page.id() }
    }

    /// The first unlocked row (the cursor's landing spot when the page opens).
    /// P_NFMAP's 0x4c cursor rule: 0x2e index 0, then a scan of sp_level+0x10 from row 0xb
    /// down — the list opens on the HIGHEST unlocked row [M 0x20b608:58-64]. (fe-audit: the port
    /// opened on the first unlocked row.)
    fn highest_unlocked(&self) -> usize {
        (0..CAMPAIGN.len()).rev().find(|&i| self.unlocked_row(i)).unwrap_or(0)
    }

    /// Opens the mission list 0x4000001c on its 0x4c row [M 0x20b608:58-64].
    fn open_mission_list(&mut self) {
        self.enter_page(Page::MissionSelect);
        self.flow.page = PAGE_MISSION_SELECT;
        self.cursor = self.highest_unlocked();
    }

    fn first_unlocked(&self) -> usize {
        (0..CAMPAIGN.len()).find(|&i| self.unlocked_row(i)).unwrap_or(0)
    }

    /// sp_level[i]+0x10, with `menu_unlock_everything` [M 0x20b8d8:18].
    pub fn unlocked_row(&self, i: usize) -> bool {
        if self.unlock_all || self.unlocked.get(i).copied().unwrap_or(false) { return true; }
        // A row after an unlocked DRIVING row opens through it (the port can't play driving yet, so
        // the campaign would otherwise stop at Paris Prelude) [S port choice].
        i > 0 && i < CAMPAIGN.len() && is_driving_level(CAMPAIGN[i - 1].3) && self.unlocked_row(i - 1)
    }

    /// The unlock flags packed the game's way — bit i = `sp_level[i]+0x10`
    /// [M `Menu_GetNightfireStatus` 0x202360's OR loop]. `save_profile` writes this into the
    /// MSSN block and the host seeds a fresh sim's `Progress::nightfire_status` from it at the
    /// scene swap (the game keeps ONE sp_level global; the port splits it across the view and
    /// the sim — docs/systems/mission-unlock-flow.md). The `unlock_all` cheat is NOT packed:
    /// `menu_unlock_everything` is its own flag in the game, never an sp_level byte.
    pub fn packed_unlocks(&self) -> u32 {
        let mut bits = 0u32;
        for (i, &u) in self.unlocked.iter().enumerate() {
            if u { bits |= 1 << i; }
        }
        bits
    }

    /// pickup-medal-gate: the active profile's `bonus[0]` word — the game's `bonus[]` global
    /// `LS_LoadBonus` 0x1ce488 fills from the save's BUNS block and `PlrStats_HasGoldMedal`
    /// 0x199a40 reads for `Pickup_Create`'s kind-6 gate [M 0x18dda0:93-95]. A Play-without-saving
    /// session reads its session layer; 0 before any award (the fresh-boot BSS word
    /// [L ee_start_05 0x2e1b88]).
    pub fn bonus_bits(&self) -> u64 { self.saved_progress().map_or(0, |p| p.bonus[0]) }

    /// The session's progress store: the active profile's, else the session layer.
    pub fn saved_progress(&self) -> Option<&nf_game::progress::Progress> {
        self.profile.as_ref().map(|p| &p.progress).or(self.session_progress.as_ref())
    }

    /// The SP list's driving handover [M `C_SBNFMAP` 0x20b8d8 case 0x4b → `ResetMap_LevelToLoad`
    /// 0x1d3800:104-108]: Some(hash) while the flow sits at GameFlow state 9 — the state whose
    /// game handler launches DRIVING.ELF (`Boot_GetPTPData` 0x1c8198 → `psiLaunchDriving`
    /// 0x120af0). The port has no driving program, so the state holds (the draw is skipped) and
    /// the host/draw code calls this to report the attempt; it clears when the flow leaves the
    /// state. The hash is the confirmed row's `sp_level[i]+0x0c`.
    pub fn launching_driving(&self) -> Option<u32> {
        if self.flow.get_state() == ST_LAUNCH_DRIVING { Some(self.flow.level_to_load) } else { None }
    }


    /// Scroll one row, skipping locked rows [M the driver: locked missions "can't be scrolled to"].
    fn step(&self, dir: i32) -> usize {
        let n = CAMPAIGN.len() as i32;
        let mut r = self.cursor as i32;
        for _ in 0..n {
            r = (r + dir).rem_euclid(n);
            if self.unlocked_row(r as usize) { return r as usize; }
        }
        self.cursor
    }

    // ── mp-menu-flow: the multiplayer front end's helpers ────────────────────────────────────

    /// mp_scenario[row]+0x10 with `menu_unlock_everything`: the shipped flag is 1 for the
    /// always-open rows and 0 for the reward rows, which `Menu_UnlockMPSettings` 0x1ff698:53-104
    /// re-derives from the campaign rewards (the port carries the reward ids in the rows' last
    /// field and gates on the profile's rewards — None here means a fresh profile [S the reward
    /// tracking is the results page's job, not yet wired to MP]).
    /// The row opens once its reward bit is in `mp_bonus_mask` (the page open's
    /// `unlock_mp_settings` walk) [M 0x1ff698:56-75 sets mp_scenario+row·0x18+0x10 for ids
    /// 0x38..0x3d; C_SBMPSCEN 0x20c600:40-42 tests that byte].
    pub fn mp_scenario_locked(&self, row: usize) -> bool {
        let (_, _, _, _, reward) = MP_SCENARIO_ROWS[row.min(MP_SCENARIO_ROWS.len() - 1)];
        reward != 0 && !self.unlock_all && self.mp_bonus_mask >> reward & 1 == 0
    }

    /// mp_characters[row]+0x10 with the same unlock [M Menu_UnlockMPSkins 0x1ff2f8:94-160 — the
    /// kind-1 reward bits of the OR of the four bonus words (the 0xff arm P_MPBOTCHOOSE 0x210cd8:17
    /// passes)]. The page open recomputes it, so a pure read of the words is equivalent.
    pub fn mp_character_locked(&self, row: usize) -> bool {
        let id = MP_CHARACTERS[row.min(MP_CHARACTERS.len() - 1)].3;
        id != 0 && !self.unlock_all && self.mp_skin_mask() >> id & 1 == 0
    }

    /// The character list's selection for a stored skin: the skin's row when it is in the list,
    /// else the list's first row [M Menu_GetMPSkins 0x1ffc98 lists only open rows; the msg-0x1e
    /// select of a value not in the list leaves the first item].
    pub fn mp_setup_char_sel(&self, skin: usize) -> usize {
        if skin < MP_CHARACTERS.len() && !self.mp_character_locked(skin) { return skin; }
        (0..MP_CHARACTERS.len()).find(|&r| !self.mp_character_locked(r)).unwrap_or(0)
    }

    /// The OR of the session's four bonus words [M 0x1ff2f8:20 / 0x1ff698:19 —
    /// `bonus | DAT_002e1b90 | DAT_002e1b98 | DAT_002e1ba0`].
    fn mp_bonus_words(&self) -> u64 {
        self.saved_progress().map_or(0u64, |p| p.bonus.iter().take(4).fold(0u64, |a, &b| a | b))
    }

    /// The kind-1 (character) reward ids earned [M Menu_UnlockMPSkins 0x1ff2f8].
    pub fn mp_skin_mask(&self) -> u64 { nf_game::progress::reward_mask(self.mp_bonus_words(), &[1]) }

    /// The Join page's codename list length: the two defaults then the card's rows [M
    /// Menu_PutCodenamesIntoControl 0x1f79c0:15-23 — def_codename's two rows, then the saves].
    pub fn mp_codename_rows(&self) -> usize { 2 + self.profiles.len() }

    /// The codename at `row` [M C_RBMPCNAME 0x20d448: the template rows map through
    /// Menu_MapDefaultCodename and the name becomes "Player N" — Txt 0x1c3 + slot+1 through
    /// sprintf "%s %d" @0x30d388; a card row is the codename itself].
    pub fn mp_codename_at(&self, row: usize) -> String {
        match row {
            0 | 1 => format!("Player {}", self.cursor.min(3) + 1),
            r => self.profiles.get(r - 2).cloned().unwrap_or_else(|| format!("Player {}", self.cursor.min(3) + 1)),
        }
    }

    /// P_MPRULES's row-1 unit: "Lives" for the death-limit scenario (Top Agent 0x10), "Points"
    /// otherwise [M P_MPRULES 0x20f790:78-95].
    pub fn mp_rules_lives(&self) -> bool { self.mp_scenario == 0x10 }

    /// P_MPRULES's two lists, steps by `dir`. Duration (control 0x10000008, MPSettings+0x1a0):
    /// item values 1..10, then 15, 20 … 60 in steps of 5, then the 0x3ca "Unlimited" item with
    /// value −1 [M 0x20f790:21-42]. Points/Lives (control 0x100000f6, MPSettings+0x19c): 1..10,
    /// then 15 … 120 in steps of 5, no Unlimited [M 0x20f790:45-76]. Both WRAP at the ends —
    /// Scroll_Update's ◀▶ at the max/min re-enters from the other end while the wrap flag stands
    /// [M 0x221b20:186-210], the flag defaults on (Scroll_Init 0x22214f0:102-103 sets +0x144 = 1;
    /// only msg 0x69 clears it [M 0x221810:136-138]) and nothing sends 0x69 to the rules page.
    fn mp_rules_step(&mut self, dir: i32) {
        if self.cursor.min(1) == 0 {
            let times = MP_RULES_DURATIONS;
            let idx = times.iter().position(|&t| t == self.mp_time_limit).unwrap_or(0) as i32;
            self.mp_time_limit = times[(idx + dir).rem_euclid(times.len() as i32) as usize];
        } else {
            let pts = MP_RULES_POINTS;
            let idx = pts.iter().position(|&t| t == self.mp_frag_limit).unwrap_or(0) as i32;
            self.mp_frag_limit = pts[(idx + dir).rem_euclid(pts.len() as i32) as usize];
        }
    }

    /// P_MPPLAYERMODS's rows: friendly fire (On/Off), weapon set (0..10), +0x1BC, +0x1C8 (On/Off),
    /// radar (On/Off) [M 0x2104d0:12-16, 20-61].
    fn mp_playermods_step(&mut self, dir: i32) {
        match self.cursor.min(4) {
            0 => { self.mp_friendly_fire = (self.mp_friendly_fire as i32 ^ 1) as u32; }   // the two-item list wraps
            1 => { self.mp_weapon_set = (self.mp_weapon_set as i32 + dir).rem_euclid(11) as u32; }
            2 => { self.mp_player_mods[0] = (self.mp_player_mods[0] as i32 ^ 1) as u32; }
            3 => { self.mp_player_mods[1] = (self.mp_player_mods[1] as i32 ^ 1) as u32; }
            _ => {
                // The Player Mods radar is MPSettings+0x1C4 [M 0x2104d0:16] — NOT the codename's
                // +0x28 option (0x10000128) [daily audit 2026-10-22: the old sync wrote the profile].
                self.mp_radar = (self.mp_radar as i32 ^ 1) as u32;
            }
        }
    }

    /// P_MPENVIROMODS's rows: view distance (Near 0/Far 1/Random 2), +0x1B8, +0x1D4 (the
    /// reward-locked row), +0x1D0 (On/Off), vehicles (Off 0/Tanks 1/Helicopters 2/Random 3) [M
    /// 0x210030:12-16, 20-27, 35-61].
    fn mp_envmods_step(&mut self, dir: i32) {
        match self.cursor.min(4) {
            0 => { self.mp_envmods[0] = (self.mp_envmods[0] as i32 + dir).rem_euclid(3) as u32; }
            1 => { self.mp_envmods[1] = (self.mp_envmods[1] as i32 ^ 1) as u32; }
            // Explosive Scenery: the locked row's list holds ONE node (0x10 "Locked"), so ◀ ▶
            // cannot move it — a no-op [M P_MPENVIROMODS 0x210030's mp_stuff[0x370]==0 branch
            // binds the single 0x10 node and the page has no 0x49 arm]. Unlocked the list is
            // On(1)/Off(0) and a stale 0x10 falls to the first node (On) [M List_SendMessage
            // 0x2196e8's msg-0x1e no-match keeps the first-added node current].
            2 => {
                if self.mp_explosive_unlocked() {
                    self.mp_envmods[2] = if self.mp_envmods[2] > 1 { 1 } else { self.mp_envmods[2] ^ 1 };
                }
            }
            3 => { self.mp_envmods[3] = (self.mp_envmods[3] as i32 ^ 1) as u32; }
            _ => { self.mp_envmods[4] = (self.mp_envmods[4] as i32 + dir).rem_euclid(4) as u32; }
        }
    }

    /// mp_stuff[0x370] @0x2df2d0, the Explosive-Scenery unlock byte [M Menu_UnlockMPSettings
    /// 0x1ff698: cleared, then set iff some (level, counter) reward is type 3 id 0x3e; on the
    /// shipped RewardsTable that is exactly level 0x07000014 counter 3 [D 0x2bc920 row 10 — the
    /// only type-3 entry], unlocked = mask bit 0x3e]. P_MPSCENARIO 0x217348 recomputes it on every
    /// page enter, so a pure read is equivalent. The unlock-everything cheat does NOT set it [M
    /// menu_unlock_everything never touches the bonus words].
    /// (mp-lobby-settings: the port's unlock-everything default opens it too, like every other
    /// locked MP row — `MpLobby::explosive_unlocked` [S].)
    pub fn mp_explosive_unlocked(&self) -> bool { self.unlock_all || self.mp_bonus_mask >> 0x3e & 1 != 0 }

    /// [M Menu_UnlockMPSettings 0x1ff698 — decomp work/decomp/ACTION.ELF/001ff698:53-104: the
    /// OR of the four player bonus words (`bonus | DAT_002e1b90 | DAT_002e1b98 | DAT_002e1ba0`
    /// @0x2e1b88..0x2e1ba8), the unlock flags cleared, then the 12 campaign rows' counters 1..4
    /// read through `PlrStarts_ProcessRewardCounter` 0x199210's get arm; a set bit with
    /// descriptor kind 2 raises the scenario/bot unlock flags by id 0x38..0x3d (mp_scenario
    /// [0x100/0x70/0x130/0xa0/0xb8/0xe8]) and kind 3 id 0x3e raises `mp_stuff[0x370]`. Kinds
    /// 0/1/4 set nothing, so the mask keeps exactly the kind-2/3 ids found set.] The words are
    /// the active profile's (the load applied the BNUS block to the game's globals); without a
    /// codename in play the port has no session layer here, so the mask clears [S — the game's
    /// in-memory globals would carry a Play-without-saving session's awards].
    pub fn unlock_mp_settings(&mut self) {
        let all = self.mp_bonus_words();
        let mut mask = 0u64;
        for hash in nf_game::progress::SP_LEVEL_HASHES {
            let Some(e) = nf_game::progress::REWARDS_TABLE.iter().find(|e| e.hash == hash) else { continue };
            for counter in 1..=4usize {
                let d = e.desc[counter];
                if d.kind != 2 && d.kind != 3 { continue; }
                let bit = d.bit as u64;
                if bit >= 0x3f || all >> bit & 1 == 0 { continue; }
                mask |= 1u64 << bit;
            }
        }
        self.mp_bonus_mask = mask;
    }

    /// The Enviro-Mods rows' value labels — P_MPENVIROMODS 0x210030's msg-0x4c node lists [M the
    /// msg-0x10 binds]: row 0 view distance 0x1b0/0x1b1/0x1b2 at 0/1/2, row 1 (+0x1B8) and row 4
    /// (+0x1D0) On(0x1b7)/Off(0x1b6), row 3 (+0x1D4) the locked branch's single 0x1000076
    /// "Locked" node (value 0x10) vs unlocked On/Off, vehicles (+0x1CC)
    /// 0x1b6/0x10002d8/0x10002d9/0x1b2.
    pub fn mp_enviro_value_label(&self, row: usize) -> u32 {
        mp_enviro_row_label(&self.mp_envmods, self.mp_explosive_unlocked(), row)
    }

    /// The setup prompt's label id — the msg-0x18 binds to 0x100001a2 [M P_MPSETUP 0x20d7a8 binds
    /// 0x37c (team) / 0x37d (character) on enter; C_RBMPSETUP 0x20de58 rebinds them on its
    /// transitions and 0x296 (Health Handicap — the same label P_CNMPOPTIONS 0x2144d8 uses for its
    /// per-profile handicap row) entering state 4].
    pub fn mp_setup_prompt_label(&self) -> u32 {
        match self.mp_setup_state { 2 => MP_SETUP_TEAM_PROMPT, 4 => 0x296, _ => MP_SETUP_CHAR_PROMPT }
    }

    /// The prompt's image (the msg-0x24 id on 0x100001a0): team Phoenix 0x30001a3 / MI6 0x30001a2
    /// [M C_RBMPSETUP's 0x49/0x54 arm — value 1 binds 0x30001a2, else 0x30001a3; the entry bind is
    /// [S] — the page-def or the first scroll sets it], character = the character row's preview
    /// [M Menu_GetItemFromHash(0x2df8f8, value, 0x1d) → item+0], handicap = 0x30001a1 (the green
    /// cross) [M the state-4 arm's 0x24 bind].
    pub fn mp_setup_image(&self) -> u32 {
        match self.mp_setup_state {
            2 => [0x0300_01a3, 0x0300_01a2][self.mp_setup_sel.min(1)],
            4 => 0x0300_01a1,
            _ => MP_CHARACTERS[self.mp_setup_sel.min(MP_CHARACTERS.len() - 1)].0,
        }
    }

    /// The current list item's text: the team/character labels through Lang, the handicap's own
    /// .data string [D 0x30d390..0x30d3c8 — raw strings, not Txt labels].
    pub fn mp_setup_value_text<'a>(&self, lang: Option<&'a Lang>) -> String {
        let bind = |id: u32| lang.and_then(|l| l.bind(id)).map(str::to_string).unwrap_or_else(|| format!("<{id:#x}>"));
        match self.mp_setup_state {
            2 => bind([0x1c7, 0x1c8][self.mp_setup_sel.min(1)]),
            4 => MP_HANDICAPS[self.mp_setup_sel.min(MP_HANDICAPS.len() - 1)].1.into(),
            _ => bind(MP_CHARACTERS[self.mp_setup_sel.min(MP_CHARACTERS.len() - 1)].1),
        }
    }

    /// P_MPBOTSETUP's rows in page order (the y order of MP_BOT_SETUP_LABELS): Enabled, Speed,
    /// Trait, Aim, Skill, Hit points, Recovery 1, Recovery 2 — the value lists of P_MPBOTSETUP
    /// 0x211270:17-135.
    fn mp_botsetup_step(&mut self, dir: i32) {
        let b = &mut self.mp_bots[self.mp_bot_slot.min(3)];
        let (list, len): (&[i32], i32) = match self.cursor.min(7) {
            0 => return,                                              // Enabled is not a stat row here (the game's own list Yes/No)
            1 => (&[0, 1, 2], 3),                                     // Speed
            2 => (&[0, 1, 2, 3, 4, 5, 6, 7, 8], 9),                   // Trait 0..8
            3 => (&[2, 3, 4], 3),                                     // Aim
            4 => (&[1, 3, 5, 8], 4),                                  // Skill (Very Good..Poor)
            5 => (&[50, 75, 100, 125, 150, 175, 200, 250, 300], 9),   // Hit points
            6 => (&[50, 75, 100, 125, 150, 175, 200], 7),             // Recovery 1
            _ => (&[50, 75, 100, 125, 150, 175, 200], 7),             // Recovery 2
        };
        let _ = len;
        let cur = match self.cursor.min(7) {
            1 => b.speed, 2 => b.trait_id, 3 => b.aim, 4 => b.skill,
            5 => b.hit_points, 6 => b.recovery1, _ => b.recovery2,
        };
        let i = list.iter().position(|&v| v == cur).unwrap_or(0);
        let nv = list[(i as i32 + dir).rem_euclid(list.len() as i32) as usize];
        match self.cursor.min(7) {
            1 => b.speed = nv, 2 => b.trait_id = nv, 3 => b.aim = nv, 4 => b.skill = nv,
            5 => b.hit_points = nv, 6 => b.recovery1 = nv, _ => b.recovery2 = nv,
        }
    }

    /// C_SBMPOPTIONS row 0's start checks [M 0x20e818:50-130]. Returns whether the state changed:
    /// on success the page becomes the confirm page; on failure the error-box label lands in
    /// mp_error (the game pops Menu_CreateOptionBox with it).
    pub fn mp_start_checks(&mut self) -> bool {
        self.mp_error = self.mp_start_check_error();
        if self.mp_error != 0 { return false; }
        self.mp_confirm_from = Page::MpOptions;
        self.enter_page(Page::MpConfirm);
        self.cursor = 0;
        true
    }

    /// The same checks as a pure gate for the one-screen lobby's Start [M 0x20e818:50-130 —
    /// mp-lobby-one-screen; 0 = pass, else the error-box label].
    pub fn mp_start_check_error(&self) -> u32 {
        let hs = self.mp_humans();
        let humans = hs.len();
        let bots = self.mp_bots.iter().filter(|b| b.enabled).count();
        let team = self.mp_scenario & 0x2000_0000 != 0;
        if !team {
            // FFA: the game refuses more than one "good" (MI6-side) player [M the uVar1 > 1 arm,
            // Txt 0x1000311; the decomp's counting is thin — the string settles the intent].
            // The online lobby has no FFA team row (the rows' team word is a team-game pick
            // only), so its stale team words never refuse an FFA start [S].
            let good = if self.mp_hosting { 0 } else { hs.iter().filter(|h| h.1 == 1).count() };
            if good > 1 { return 0x0100_0311; }
        } else {
            // Team: both sides need someone [M the 0x389 arm with 0x1c7/0x1c8].
            let blue = hs.iter().filter(|h| h.1 == 1).count()
                + self.mp_bots.iter().filter(|b| b.enabled && b.team_mi6).count();
            let red = hs.iter().filter(|h| h.1 == 0).count()
                + self.mp_bots.iter().filter(|b| b.enabled && !b.team_mi6).count();
            if blue == 0 || red == 0 { return 0x389; }
        }
        // At least two players overall [M the 0x39e arm].
        if humans + bots < 2 { return 0x39e; }
        0
    }

    /// The Quick Game row: the fixed quick-start config then straight to the confirm page [M
    /// C_SBMPSCEN 0x20c600:48-145 + the disassembly's stores at 0x20c72c-0x20c864: time 10,
    /// frags 10, Deathmatch, radar on, no friendly fire, weapon set 0 (Normal), FFA, 3 bots
    /// (Drake/Kiko/Rook, all Phoenix, default stats), the map sampled from mp_level rows 0..6,
    /// the joined players' teams/skins fixed, humans = joined count]. The debug 1-player map
    /// board launch (C_LBPMMAP_Handler 0x215ac8 — `MPSettings+0x1AC = 1`,
    /// `ResetMap_LevelToLoad`, `GameFlow_PushState(80,7,0xff)`) is UNREACHED in the shipped game
    /// (docs/port-map/unreached.md — its page 0x40000007 never opens); this shipped path covers
    /// the same job.
    pub fn mp_quick_start(&mut self) {
        self.mp_time_limit = 10;
        self.mp_frag_limit = 10;
        self.mp_scenario = 1;                 // Deathmatch [M +0x1A4 = 1]
        self.mp_friendly_fire = 0;            // [M +0x198 = 0]
        self.mp_weapon_set = 0;               // [M +0x1B4 = 0]
        self.mp_radar = 1;                    // [M +0x1C4 = 1]
        // The quick start's store list (disasm 0x20c72c-0x20c768, docs/systems/quick-game.md §2)
        // writes ONLY +0x1A0/+0x19C/+0x1A4/+0x180/+0x198/+0x1C4/+0x1B4/+0x1CC/+0x190/+0x1D4/
        // +0x18C/+0x1D0 — NOT +0x1B8/+0x1BC/+0x1C0/+0x1C8: whatever they hold persists. Boot
        // leaves +0x1C8 = 1 (Location Damage ON) and +0x1C0 = 2 [M bootup 0x1c7e78:45,28], and a
        // custom visit's Player/Enviro-Mods picks survive a later Quick Game [M the store list].
        self.mp_envmods[2] = 0;               // [M 0x20c748: +0x1D4 = 0]
        self.mp_envmods[3] = 0;               // [M 0x20c758: +0x1D0 = 0]
        self.mp_envmods[4] = 2;               // [M 0x20c734: +0x1CC = 2 = Helicopters (Car_Create 0x1305b0:29-40 spawns choppers on 2)]
        // The map sample: `Rand_Random() % 7` over mp_level rows 0..6 — never Ravine [M
        // 0x20c76c-0x20c7b4]. Headless determinism: the shared RNG is not wired here, so the port
        // takes row 0 (Skyrail) and records the gap [S — the game's sample is random].
        self.mp_level = MP_MAP_ROWS[0].3;
        // The joined players: slot 0 → team MI6 (1) / skin Bond (0); the unjoined slots carry the
        // game's placeholder skins 6/7/8 [M disasm 0x20c7f8-0x20c834].
        self.mp_join[0].team = 1;
        self.mp_join[0].skin = 0;
        self.mp_join[0].joined = true;
        self.mp_join[0].state = 5;
        self.mp_join[0].codename = "Player 1".into();
        // The bots: count byte 0x2DEEA9 = 3, MPSettings+0x1B0 = 3; characters 1/3/2 (Drake, Kiko,
        // Rook), teams Phoenix, enabled, fresh stats [M the quick start's bot setup].
        for (slot, ch) in [1usize, 3, 2].iter().enumerate() {
            let b = &mut self.mp_bots[slot];
            b.character = *ch as u32;
            b.team_mi6 = MP_CHARACTER_SIDE_MI6[*ch];
            b.enabled = true;
            b.dirty = false;
            let (skill, aim, hp, speed, r1, r2, trait_id) = MpBot::preset(*ch);
            (b.skill, b.aim, b.hit_points, b.speed, b.recovery1, b.recovery2, b.trait_id) = (skill, aim, hp, speed, r1, r2, trait_id);
        }
        for b in self.mp_bots.iter_mut().skip(3) { b.enabled = false; }
        self.mp_confirm_from = Page::MpScenario;   // the push [M 0x202190:8-9, DAT_002e1adc = 0]
        self.enter_page(Page::MpConfirm);          // [M 0x20c978-0x20c984 → 0x40000049]
        self.cursor = 0;
    }

    /// The joined humans [M P_MPCONFIRM's compaction counts mpjoin != 0].
    pub fn mp_human_count(&self) -> usize { self.mp_humans().len() }

    /// The match's humans as (slot, team, skin, codename): the couch's four join panels, or —
    /// while hosting the online lobby — the one screen's 16 player rows (the panels hold 4, so a
    /// 5th..16th human was dropped from the count and the settings) [S mp-16-slots].
    pub fn mp_humans(&self) -> Vec<(usize, u32, u32, String)> {
        if self.mp_hosting {
            return self.mp_one.players.iter().enumerate().filter(|(_, p)| p.joined)
                .map(|(i, p)| (i, p.team & 1, p.character.min(28), p.codename.clone())).collect();
        }
        self.mp_join.iter().enumerate().filter(|(_, a)| a.joined)
            .map(|(i, a)| (i, a.team, a.skin, a.codename.clone())).collect()
    }
    /// The enabled bots [M Menu_PrepareBots 0x1f94a0 compacts the enabled records; MPSettings
    /// +0x1B0 = the count, or 0 on Ravine [M :85-88]].
    pub fn mp_bot_count(&self) -> usize {
        if self.mp_level == 0x0700_004b { return 0; }   // [M P_MPOPTIONS's gate + Menu_PrepareBots' zeroing]
        self.mp_bots.iter().filter(|b| b.enabled).count()
    }

    /// The debriefing's re-entry [M C_GCPAUSE 0x204408:146 — quitting a match (the QUIT row's
    /// msg-0xd arm) with `MPSettings+0x180 != 0` sets GameState+0x1c = 0x40000033 and reloads
    /// 0x0700048, so the front end re-opens on the debriefing page; P_MPDEBRIEFING 0x212198's
    /// enter builds it]. The host calls this when an MP match quit re-enters the front end (the
    /// port's in-match pause loop is not wired yet — the game's own handoff is this page id).
    pub fn mp_debrief_enter(&mut self) {
        self.enter_page(Page::MpDebriefing);
        self.cursor = 0;
    }

    /// The Join Game page's enter [M P_MPJOIN 0x20ca00's 0x4c — `memset(&mpjoin, 0, 0x40)`
    /// runs on EVERY 0x4c (the gate reads DAT_002e1b09, just set to 2), then the per-agent
    /// states at mp_stuff+0x360 zero and the defaults re-seat: the skins 0/1/2/3
    /// (DAT_002dee70/80/90/a0) and the teams MI6/Phoenix/MI6/Phoenix (DAT_002dee6c/7c/8c/9c)].
    /// A re-entered join page is always a FRESH join — the stale ready panel a back-out left
    /// must not survive it (back out of a half-done setup to Main, forward again).
    fn enter_mp_join(&mut self) {
        self.mp_join = std::array::from_fn(|slot| MpJoinAgent {
            state: 0,
            joined: false,
            ready: false,
            team: if slot % 2 == 0 { 1 } else { 0 },
            skin: slot as u32,
            codename_row: 0,
            codename: String::new(),
        });
        self.enter_page(Page::MpJoin);
        self.cursor = 0;
    }

    /// The confirm page's Confirm — P_MPCONFIRM 0x20ec00:53-94: `Menu_StoreMPSettings` (the port
    /// has no MP card — the backup/restore pair is the debriefing's own [S]); the joined players'
    /// records compact; `+0x1A0 != -1 → ×60` (minutes → seconds); `+0x1D4 &= 1`; `+0x180 = 1`;
    /// `GameState+0x08 = +0x1A8`; `+0x1AC = joined`; `ResetMap_LevelToLoad(+0x1A8, 0, 0)` +
    /// `GameFlow_PushState(80.0f, 7, 0xff)` + `SFXFadeDown` + `MenuManager_Delete`. The port's
    /// handover: the level request rides the existing `requested_level`/load machinery, the
    /// match config lands in `mp_match_settings` for the host's MP core.
    /// P_MPSETUP's page enter [M 0x20d7a8]: the prompt from the scenario's team bit (team pick for a
    /// team game, else the character), the pick on the agent's stored value.
    fn enter_mp_setup(&mut self) {
        self.enter_page(Page::MpSetup);
        // The setup page drives agent 1's single pick row — the page cursor starts on it [M
        // C_RBMPSETUP 0x20de58's 0x4c re-selects the per-agent list's row on every state step;
        // the port keeps the pick in mp_setup_sel, so the row cursor is 0]. Without the reset
        // the map wheel's cursor rode in and the walk's cursor<rows() check tripped.
        self.cursor = 0;
        // The enter clears EVERY agent's ready byte [M P_MPSETUP 0x20d7a8's 0x4c loop —
        // `pcVar5[1] = '\0'` per slot over the 4 records]: a back-out (the hub's △ re-runs this
        // enter) un-readies everyone and the picks must be walked again.
        for slot in self.mp_join.iter_mut() {
            slot.ready = false;
        }
        if self.mp_scenario & 0x2000_0000 != 0 {
            self.mp_setup_state = 2;
            self.mp_setup_sel = self.mp_join[0].team as usize;
        } else {
            self.mp_setup_state = 3;
            self.mp_setup_sel = self.mp_setup_char_sel(self.mp_join[0].skin as usize);
        }
    }

    // ── mp-screens: the draw-side data for the two pages the overlay left empty ────────────────

    /// The Setup page's per-agent panel data [M P_MPSETUP 0x20d7a8:15-89]. The game walks the 4
    /// `mpjoin` records: per agent, msg 0x39 finds/creates the per-slot list (control
    /// 0x100001a1), the prompt text rides 0x100001a2 — a team game binds 0x37c ("choose your
    /// team") and fills the list with Phoenix 0x1c7 / MI6 0x1c8 (state `mp_stuff+0x360+p = 2`),
    /// a free-for-all binds 0x37d ("choose your character") and `Menu_GetMPSkins` fills the list
    /// (state 3) with the agent's team byte forced to 1 (MI6). An unjoined agent's 4 controls
    /// hide (msg 0x2b, 1) — 0x1000022a finish, 0x100001a1 list, 0x100001a2 prompt, 0x100001a0
    /// plate; a joined one gets the manager's 0x5a activate. C_RBMPSETUP 0x20de58's confirm
    /// steps the state 2 → 3 → 4 (the handicap list, the 8 .data strings 0x30d390..0x30d3c8)
    /// → 5 and writes `MPSettings+p·0x30+0x2c` — the page-enter defaults are per-agent
    /// `PlayerSetting+0x156` = 1/3/2/0 [M 0x20d7a8:20-23: DAT_002a3b76=1, 0x2a3e26=3,
    /// 0x2a3cce=2, 0x2a3a1e=0]. The port's state machine (mp_setup_state 2/3/4/5) drives agent
    /// 1; this getter hands the draw code every panel's line. Public: the overlay and the tests.
    pub fn mp_setup_panels(&self, lang: Option<&nf_formats::hud::Lang>) -> [MpSetupPanel; 4] {
        let bind = |id: u32| lang.and_then(|l| l.bind(id)).map(str::to_string).unwrap_or_else(|| format!("<{id:#x}>"));
        let team_game = self.mp_scenario & 0x2000_0000 != 0;
        let defaults = [1i32, 3, 2, 0]; // [M 0x20d7a8:20-23's DAT_002a3b76=1, 0x2a3e26=3, 0x2a3cce=2, 0x2a3a1e=0]
        std::array::from_fn(|p| {
            let a = &self.mp_join[p.min(3)];
            let (state, prompt, pick) = if !a.joined {
                (0u32, 0u32, String::new())
            } else if team_game {
                // The state-2 team list [M 0x20d7a8:44-54]: the pick is mpjoin+4 (0/1 → 0x1c7/0x1c8).
                (2, 0x37c, bind([0x1c7, 0x1c8][(a.team == 1) as usize]))
            } else if self.mp_setup_state == 4 && p == 0 {
                // C_RBMPSETUP's state-4 handicap list [M 0x20de58's 0x4b state-3 arm] — agent 1's
                // active pick (the port's single keyboard agent drives the shared state). The
                // list items are raw .data strings, not Txt labels [D 0x30d390..0x30d3c8].
                (4, 0x37d, MP_HANDICAPS[self.mp_setup_sel.min(MP_HANDICAPS.len() - 1)].1.to_string())
            } else {
                (3, 0x37d, bind(MP_CHARACTERS[(a.skin as usize).min(MP_CHARACTERS.len() - 1)].1))
            };
            MpSetupPanel {
                joined: a.joined,
                state,
                prompt_label: prompt,
                pick,
                handicap: if a.joined { Some(if p == 0 { self.mp_handicap } else { defaults[p] }) } else { None },
            }
        })
    }

    /// The Confirm page's whole content [M P_MPCONFIRM 0x20ec00's 0x4c arm, lines 143-389]. The
    /// game hides every panel first (msg 0x2b, 1), then fills: the header 0x1000023f = Txt(0x295)
    /// free-for-all / Txt(0x1c8) team with the picture control 0x1000023e shown 1/2; per joined
    /// human (blue = team 1 or a free-for-all, else red): the name 0x10000237/0x10000239, the
    /// handicap line 0x10000238/0x1000023a = sprintf("%s%d", 0x30d3e0, or 0x30d2d8 when the value
    /// is negative, the handicap) [M :203-207], the portrait 0x10000235/0x10000236 with msg 0x24
    /// = `mp_characters_small[char·0x18]` (the icon id); the summary rows 0x1000022d "MAP"
    /// (0x3d4) + the arena's mp_level name, 0x1000022e "SCENARIO" (0x3d5) + the mp_scenario
    /// name, 0x1000022f "WEAPON SET" (0x24d) + the per-value label switch (0→0x1a0, 1→0x1a2,
    /// 2→0x1a4, 3→0x1a6, 4→0x1a8, 5→0x24f, 6→0x3db, 7→0x3dc, 8→0x3dd, 9→0x3de, 10→0x1b2)
    /// [M :248-270], 0x10000230 the time ("TIME" 0x3d8, or "LIVES" 0x3d7 for the death-limit
    /// scenario 0x10; "NONE" 0x3ca when −1 — the scenarios 0x40000800/0x60001000 bind 0x10001de
    /// instead) [M :273-303], 0x10000231 the points ("POINTS" 0x3d6 / "NONE" 0x3ca)
    /// [M :305-311], 0x10000232 friendly fire (0x3da: OFF 0x1b6 / ON 0x1b7 from +0x198)
    /// [M :313-318]; the bots' portrait columns 0x10000233 (blue) / 0x10000234 (red), 10 slots
    /// each, shown per enabled bot with msg 0x24 = the character icon (a free-for-all fills the
    /// blue column only) [M :320-389]. Public: the draw code and tests.
    pub fn mp_confirm_summary(&self, lang: Option<&nf_formats::hud::Lang>) -> MpConfirmSummary {
        let bind = |id: u32| lang.and_then(|l| l.bind(id)).map(str::to_string).unwrap_or_else(|| format!("<{id:#x}>"));
        let team_game = self.mp_scenario & 0x2000_0000 != 0;
        let humans: Vec<MpConfirmAgent> = self.mp_join.iter().enumerate().filter(|(_, a)| a.joined).map(|(p, a)| {
            let blue = a.team == 1 || !team_game;
            MpConfirmAgent { blue, name: if a.codename.is_empty() { format!("Player {}", p + 1) } else { a.codename.clone() }, handicap: if p == 0 { self.mp_handicap } else { 0 }, portrait: mp_small_portrait(a.skin) }
        }).collect();
        // The bots' columns: a free-for-all fills the blue column only (the 0x4c's arm — the
        // `if (+0x420 & 0x20000000) == 0` jump straight to 0x10000233); a team game splits by
        // the bot's team byte [M :337-352]. Only ENABLED bots show.
        let (bots_blue_n, bots_red_n) = self.mp_bots.iter().fold((0u32, 0u32), |(bl, rd), b| {
            if !b.enabled { return (bl, rd); }
            if !team_game || b.team_mi6 { (bl + 1, rd) } else { (bl, rd + 1) }
        });
        let weapon_label = MP_CONFIRM_WEAPON_LABELS[self.mp_weapon_set.min(10) as usize];
        let time_row = if self.mp_time_limit != -1 {
            if self.mp_scenario == 0x10 { format!("{}: {}", bind(0x3d7), self.mp_time_limit) }
            else { format!("{}: {}", bind(0x3d8), self.mp_time_limit) }
        } else if self.mp_scenario == 0x40000800 || self.mp_scenario == 0x60001000 {
            format!("{}: {}", bind(0x10001de), bind(0x3ca))
        } else {
            format!("{}: {}", bind(0x3d8), bind(0x3ca))
        };
        let points_row = if self.mp_frag_limit == -1 { format!("{}: {}", bind(0x3d6), bind(0x3ca)) }
            else { format!("{}: {}", bind(0x3d6), self.mp_frag_limit) };
        // The rows' value names come off the wheel records [M :281-296 — `Menu_GetItemFromHash`
        // over mp_level 0x2df400 (type 8) / mp_scenario 0x2df508 (type 13), the name at record+4;
        // the port's tables carry the same name labels].
        let map_name = MP_MAP_ROWS.iter().find(|r| r.3 == self.mp_level).map_or(0, |r| r.1);
        let scenario_name = MP_SCENARIO_ROWS.iter().find(|r| r.3 == self.mp_scenario).map_or(0, |r| r.1);
        MpConfirmSummary {
            team_game,
            header_label: if team_game { 0x1c8 } else { 0x295 },
            humans,
            bots_blue: bots_blue_n,
            bots_red: bots_red_n,
            bot_portraits_blue: self.mp_bots.iter().filter(|b| b.enabled && (!team_game || b.team_mi6)).map(|b| mp_small_portrait(b.character)).collect(),
            bot_portraits_red: self.mp_bots.iter().filter(|b| b.enabled && team_game && !b.team_mi6).map(|b| mp_small_portrait(b.character)).collect(),
            rows: MpConfirmRows {
                map_label: 0x3d4, map_name_label: map_name,
                scenario_label: 0x3d5, scenario_name_label: scenario_name,
                weapon_label,
                time_label: if self.mp_scenario == 0x10 { 0x3d7 } else { 0x3d8 },
                points_label: 0x3d6, friendly_fire_label: 0x3da,
                time_row, points_row,
                friendly_fire_row: format!("{}: {}", bind(0x3da), bind(if self.mp_friendly_fire == 0 { 0x1b6 } else { 0x1b7 })),
            },
        }
    }

    pub fn mp_confirm_start(&mut self) -> bool {
        // One start per confirm: the game deletes the menu manager with the request, so a second
        // press never reaches the page [M P_MPCONFIRM's MenuManager_Delete]. The port's overlay
        // stays up until the host takes the request — refuse while one is pending.
        if self.requested_level.is_some() { return false; }
        let humans = self.mp_human_count();
        if humans == 0 { return false; }
        let time = if self.mp_time_limit == -1 { -1 } else { self.mp_time_limit * 60 };   // [M the ×0x3c]
        let bots = self.mp_bot_count() as u32;
        let mut s = nf_game::mp::MpSettings::deathmatch(self.mp_level);
        s.scenario = self.mp_scenario;
        s.gametype_mask = self.mp_scenario;       // [M the same word — MP_Init 0x183438:41-42 reads the scenario word itself as the gametype: team bit 29, assassin bit 30]
        s.level_code = self.mp_level;
        s.frag_limit = self.mp_frag_limit;
        s.time_limit = time;
        s.human_count = humans as u32;
        s.player_count = humans as u16;           // [M +0x1AC = the joined count]
        s.bot_count = bots;
        s.weapon_set = self.mp_weapon_set;
        s.radar = self.mp_radar;
        // [M MPSettings+0x198 — the game's Player Mods page writes the friendly-fire enable in
        // place (mp-menus.md row 0x1ae) and MP_RegisterBulletHit 0x1857c0:43-57 reads it; the
        // port rebuilds the struct here, so the choice must be mapped or it is dropped.]
        s.friendly_fire = self.mp_friendly_fire;
        // mp-combat-weapons: the other two Player Mods rows — +0x1BC Professional Mode (the
        // port's `capture_reward` word) and +0x1C8 Location Damage [M P_MPPLAYERMODS
        // 0x2104d0:14-15]; the MP pain path reads both [M Player_HandlePain 0x1902c8:62-81].
        s.capture_reward = self.mp_player_mods[0];
        s.location_damage = self.mp_player_mods[1];
        // [M P_MPCONFIRM 0x20ec00's msg-0x4b: 0x20f708 andi 1 → 0x20f710 sw — Explosive Scenery
        // masks to 0/1 at match start, so the locked page's stale 0x10 can never arm it]
        self.mp_envmods[2] &= 1;
        // mp-lobby-settings: the Player Mods / Enviro-Mods words ride the settings — the game's
        // pages write them straight into MPSettings (+0x1BC/+0x1C8 [M P_MPPLAYERMODS 0x2104d0:14-15],
        // +0x1C0/+0x1B8/+0x1D4/+0x1D0/+0x1CC [M P_MPENVIROMODS 0x210030]) and the match reads them
        // there; the port rebuilt the struct here and dropped all seven (no setting on either
        // page reached a match).
        s.spawn_policy = self.mp_envmods[0];
        s.gun_emplacements = self.mp_envmods[1];
        s.explosive_scenery = self.mp_envmods[2] & 1;
        s.grapple = self.mp_envmods[3];
        s.vehicles = self.mp_envmods[4];
        // `Menu_PrepareBots` 0x1f94a0: the enabled records compacted to the front, slot order
        // [M]; the match inits one bot per record (the port used the disc's initial records, so
        // the menu's characters/skills/teams never reached a bot).
        s.bot_records = if self.mp_level == 0x0700_004b { Vec::new() } else {
            self.mp_bots.iter().filter(|b| b.enabled).map(|b| b.record()).collect()
        };
        s.master = 1;                             // [M +0x180 = 1]
        s.total_players = humans as u32 + bots;   // [M MP_Start 0x183a50:164]
        s.team_game = (self.mp_scenario >> 29) & 1;   // [M MP_Init 0x183438:41 — the core re-derives]
        for (i, team, skin, codename) in self.mp_humans() {
            if i >= s.players.len() { continue; }
            // +0x28: the codename's radar option [M 0x2144d8:13] — the local profile's (the port's
            // one codename set; split-screen players share it [S]).
            // R7 (2026-10-22): read the codename's option VALUE (`opts`, loaded from the saved
            // settings) — `mp_player_radar` alone was only set when the row was edited, so a saved
            // Radar Off came back as On after a restart.
            let radar_on = self.opts.get(&0x1000_0128).map_or(self.mp_player_radar, |&v| v as u32);
            // +0x2c: the Health Handicap, the Setup page's state-4 pick [M C_RBMPSETUP 0x20de58:112]
            // or the codename's MP options row [M P_CNMPOPTIONS 0x2144d8:14, slot 0's word]; the
            // confirm's compaction copies the whole 0x30 record, +0x2c included [M P_MPCONFIRM
            // 0x20ec00:113], and Player_Init / MP_ReSpawn spawn at +0x2c + 100 health [M
            // 0x1910f8:128-131, 0x185368:71-72]. Agent 1 (slot 0) is the port's one local agent;
            // the other rows keep the boot 0 [M bootup 0x1c7e78:52]. This was a hard 0, so the
            // pick never reached a match.
            let handicap = if i == 0 { self.opts.get(&0x1000_011c).copied().unwrap_or(self.mp_handicap) } else { 0 };
            s.players[i] = nf_game::mp::MpPlayer { team, skin, armor_bonus: handicap as u32, radar_on, codename };
        }
        // mp-bot-objectives: the enabled bots' team bytes (record +0x0F — blue = MI6 = team 1,
        // the confirm summary's split [M :337-352]) ride the bot slots' team words; the bots follow
        // the humans in enabled order (`Menu_PrepareBots` 0x1f94a0 compacts them [M]) and the
        // match's `create_bots` keeps the word in a team game.
        for (k, b) in self.mp_bots.iter().filter(|b| b.enabled).take(bots as usize).enumerate() {
            let slot = humans + k;
            if slot < nf_game::mp::MP_MAX_SLOTS { s.players[slot].team = b.team_mi6 as u32; }
        }
        self.mp_match_settings = Some(s.clone());
        // app-state-parity: the confirm arm writes GameState+0x28 = 1 BEFORE the level request
        // [M P_MPCONFIRM 0x20ec00:150 — between `MPSettings._384_4_ = 1` and
        // `GameState._8_4_ = MPSettings._424_4_`]: every MP match starts at difficulty 1 and the
        // value PERSISTS after the match until the difficulty page or a driving return rewrites
        // it (the other writers: boot 0x1c7e78:25 = 2, C_SBNFDFCTY 0x216ca8:15,
        // Menu_RunMiniMission 0x1ffb90:22, Boot_LoadPTPData 0x1c8560:36). The App adopts it
        // through the same channel the difficulty page's pick rides (`menu_after`'s take).
        self.requested_difficulty = Some(1);
        // mp-lobby-settings: an online match draws its own lockstep seed (the flag path's
        // `--net-host` does the same); the lobby's matches all ran on seed 0, so the Random weapon
        // set / turrets / vehicles (seeded from it) were the same every match [S]. The host draws
        // it once and the settings carry it to every client.
        if self.mp_hosting {
            let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.subsec_nanos()).unwrap_or(1);
            s.seed = nanos | 1;
            self.mp_match_settings = Some(s.clone());
        }
        // net-online-lobby: while hosting, the settings ride the session — the clients' poll
        // turns them into their own handover [S docs/systems/net-online-lobby.md §2.1].
        if self.mp_hosting {
            if let Some(sess) = self.mp_session.as_mut() { sess.start_match(&s.clone()); }
        }
        // [M the match-start calls] — the level request + the fade push; MenuManager_Delete is
        // the host closing the overlay once the load leaves the front-end map. The delete takes
        // the pair with it [M 0x21c2b0:11-15] — the port's manager only goes at the async swap,
        // so the pair dies here (menu-audio-state).
        self.requested_level = Some(self.mp_level);
        self.menu_movie = false;
        self.remove_pair();
        self.flow.reset_map_level_to_load(self.mp_level, false, false);
        // P_MPCONFIRM 0x20ec00 pushes 0x42a00000 = 84.0f [M its PushState site] after the load.
        self.flow.push_state(7, 84);
        true
    }

    /// The match-end handover (mp-debriefing-data2) — the host calls this when the sim's MP
    /// machine reaches state 4 (`MpGame::request_debriefing`): it mirrors `MP_Update`
    /// 0x184bd0's case 4 navigation (`GameState+0x1C = 0x40000033` — disasm 0x184e80) by
    /// opening the front end at the debriefing page with the board built from the match
    /// [M P_MPDEBRIEFING 0x212198 msg 0x4c]. The level request itself stays the host's
    /// (`ResetMap_LevelToLoad(0x7000048)` — the front-end map the host already manages).
    pub fn open_mp_debriefing(&mut self, m: &nf_game::mp::MpMatch) {
        let board = m.debriefing();
        self.show_mp_debriefing(board);
    }

    /// mp-match-end: the handover's page half with an already-built board — the host cannot
    /// borrow the match (it lives in the sim the front end replaces), so the board travels by
    /// value from `Sim::take_mp_debrief_request`.
    pub fn show_mp_debriefing(&mut self, board: nf_game::mp::debrief::MpDebriefing) {
        // G-048(3): the game's match end [M MP_Update 0x184bd0 case 4, :62-78] only QUEUES the
        // debriefing page (GameState+0x1c = 0x40000033 = P_MPDEBRIEFING [M the handler table
        // 0x2029e0:434-437]), loads the front-end map and pushes the fade — the page comes up at
        // the load's `MenuManager_Create` [M 0x1d6360:160-163], not over the arena. The port's
        // load tail drives it through [`Self::reopen_queued_page`]; the board data rides along.
        self.flow.page = PAGE_MP_DEBRIEFING;
        self.page_open = false;
        self.cursor = 0;
        self.mp_debriefing = Some(board);
    }

    /// mp-match-end: `Menu_RestoreMPSettings` 0x202848's port — the game memcpy's the pre-match
    /// MPSettings backup (0x1dc bytes @0x2dec68) and the four PlayerSetting records (0x158 each)
    /// back over the live state before C_MPDBG's Confirm reopens the scenario page
    /// [M 0x217860:8-11]. The port's match never compacts its settings (`mp_confirm_start`
    /// clones), but the front end that started it is GONE — the host builds a fresh one at the
    /// handover — so the menu state is restored from the finished match's own settings copy:
    /// the arena, the scenario, the limits (the time limit back to minutes [M the confirm's
    /// ×0x3c inverse]), the weapon set, the radar and the friendly-fire choice, and the agents'
    /// join records (the humans joined+ready with their codenames/teams/skins; the game's
    /// per-agent PlayerSetting backup holds the same records [M the 0x158-byte rows]).
    pub fn restore_mp_match(&mut self, s: &nf_game::mp::MpSettings) {
        self.mp_level = s.level_code;
        self.mp_scenario = s.scenario;
        self.mp_scenario_row = MP_SCENARIO_ROWS.iter().position(|r| r.3 == s.scenario).unwrap_or(0);
        self.mp_map_row = MP_MAP_ROWS.iter().position(|r| r.3 == s.level_code).unwrap_or(0);
        self.mp_frag_limit = s.frag_limit;
        self.mp_time_limit = if s.time_limit == -1 { -1 } else { s.time_limit / 60 };
        self.mp_weapon_set = s.weapon_set;
        self.mp_radar = s.radar;
        self.mp_friendly_fire = s.friendly_fire;
        self.mp_player_mods = [s.capture_reward, s.location_damage];
        for (i, slot) in self.mp_join.iter_mut().enumerate().take(4) {
            let joined = (i as u32) < s.human_count;
            slot.joined = joined;
            slot.ready = joined;
            slot.state = if joined { 5 } else { 0 };
            slot.team = s.players[i].team as u32;
            slot.skin = s.players[i].skin;
            slot.codename = s.players[i].codename.clone();
        }
        // The bots: the enabled records are the match's bot slots, in slot order [M MP_Start
        // 0x183a50:164's total = humans + bots; Menu_PrepareBots 0x1f94a0 compacts the enabled
        // records into the settings' bot rows].
        for (i, bot) in self.mp_bots.iter_mut().enumerate() {
            let slot = s.human_count as usize + i;
            bot.enabled = i < s.bot_count as usize;
            if bot.enabled {
                if let Some(p) = s.players.get(slot) { bot.character = p.skin; }
            }
        }
    }

    /// The debriefing's rows (up to 4, display order) [M P_MPDEBRIEFING 0x212198:131-219].
    /// Each entry: (rank label, name cell, portrait texture, points, victories, deaths, total).
    /// The rank label is `nf_game::mp::debrief::RANK_LABELS[rank]`; a bot's name cell binds
    /// `MpMatch::bot_short_name_label(character)` (None → the literal "Bot").
    pub fn mp_debriefing_rows(
        &self,
    ) -> Vec<(u32, nf_game::mp::debrief::MpDebriefName, u32, i32, i32, i32, i32)> {
        let empty = nf_game::mp::debrief::MpDebriefing {
            rows: Vec::new(),
            result: nf_game::mp::debrief::MpDebriefResult::Draw,
        };
        let board = self.mp_debriefing.as_ref().unwrap_or(&empty);
        board
            .rows
            .iter()
            .take(4)
            .map(|row| {
                (
                    nf_game::mp::debrief::RANK_LABELS[(row.rank as usize).min(3)],
                    row.name.clone(),
                    self.mp_debriefing_portrait(row.character).unwrap_or(0),
                    row.points,
                    row.victories,
                    row.deaths,
                    row.total,
                )
            })
            .collect()
    }

    /// The result line's data [M P_MPDEBRIEFING 0x212198:220-250]: (label id, the %s argument
    /// — the codename for a non-team win, empty for a draw/team line where the label id names
    /// the team).
    pub fn mp_debriefing_result(&self) -> (u32, String) {
        use nf_game::mp::debrief::MpDebriefResult as R;
        let board = match self.mp_debriefing.as_ref() {
            Some(b) => b,
            None => return (nf_game::mp::debrief::RESULT_DRAW_LABEL, String::new()),
        };
        match &board.result {
            R::Draw => (nf_game::mp::debrief::RESULT_DRAW_LABEL, String::new()),
            R::Wins(name) => (nf_game::mp::debrief::RESULT_WINS_LABEL, name.clone()),
            R::Team(label) => (*label, String::new()),
        }
    }

    /// The debriefing portrait texture for a character id — `mp_characters_small` @0x2df8f8
    /// row+0x00 by key [M P_MPDEBRIEFING 0x212198:159-166's Menu_GetItemFromHash lookup;
    /// unknown ids send nothing, mirroring the game's null check].
    pub fn mp_debriefing_portrait(&self, character: u32) -> Option<u32> {
        MP_CHARACTERS_SMALL.iter().find(|r| r.3 == character).map(|r| r.0)
    }

    /// A summary line's value text for the confirm page [M P_MPCONFIRM's
    /// enter builds the lines with sprintf "%s : %s" @0x30d3e8: Map 0x3d4, Scenario 0x3d5,
    /// Weapon Set 0x24d, the limit line 0x3d8/0x3d7 (0x3ca Unlimited), Duration 0x3d6 (0x3ca),
    /// Friendly Fire 0x3da (0x1b7/0x1b6)].
    pub fn mp_confirm_lines(&self, lang: Option<&Lang>) -> [(u32, String); 6] {
        let bind = |id: u32| lang.and_then(|l| l.bind(id)).map(str::to_string).unwrap_or_else(|| format!("<{id:#x}>"));
        let pair = |a: u32, b: String| (a, b);
        let map_row = MP_MAP_ROWS.iter().find(|r| r.3 == self.mp_level);
        let scen_row = MP_SCENARIO_ROWS.iter().find(|r| r.3 == self.mp_scenario);
        let limit = if self.mp_rules_lives() { 0x3d7 } else { 0x3d8 };
        [
            pair(0x3d4, map_row.map_or(String::new(), |r| bind(r.1))),
            pair(0x3d5, scen_row.map_or(String::new(), |r| bind(r.1))),
            pair(0x24d, bind(MP_WEAPON_SETS[self.mp_weapon_set.min(10) as usize])),
            pair(limit, if self.mp_frag_limit >= 0 { self.mp_frag_limit.to_string() } else { bind(0x3ca) }),
            pair(0x3d6, if self.mp_time_limit == -1 { bind(0x3ca) } else { self.mp_time_limit.to_string() }),
            pair(0x3da, bind(if self.mp_friendly_fire != 0 { 0x1b7 } else { 0x1b6 })),
        ]
    }

    /// The wheel rows' preview texture for the draw code (the game's msg-0x24 binds) — the
    /// scenario/map/options/bots/character wheels' per-row previews.
    pub fn mp_row_preview(&self, row: usize) -> u32 {
        match self.page {
            Page::MpScenario => MP_SCENARIO_ROWS.get(row).map_or(0, |r| r.0),
            Page::MpMap => MP_MAP_ROWS.get(row).map_or(0, |r| r.0),
            Page::MpOptions => MP_OPTIONS_ROWS.get(row).map_or(0, |r| r.0),
            Page::MpBots if row == 0 => MP_BOTS_ROWS[0].0,
            Page::MpBots => self.mp_bots.get(row - 1).map_or(0, |b| MP_CHARACTERS.get(b.character as usize).map_or(0, |c| c.0)),
            Page::MpBotChoose => MP_CHARACTERS.get(row).map_or(0, |r| r.0),
            _ => 0,
        }
    }
    /// The wheel rows' description label (the game's msg-0x18 bind of +0x08, or +0x14 when
    /// locked [M Menu_UpdateWheel 0x1f8388:114-147]; the bots list binds none [M C_SBBOTS's
    /// UpdateWheel call passes 0]).
    pub fn mp_row_desc(&self, row: usize) -> u32 {
        match self.page {
            Page::MpScenario => if self.mp_scenario_locked(row) { MP_LOCKED_SCENARIO_DESC } else { MP_SCENARIO_ROWS.get(row).map_or(0, |r| r.2) },
            Page::MpMap => MP_MAP_ROWS.get(row).map_or(0, |r| r.2),
            Page::MpOptions if row == 1 && !self.mp_options_ai_bots_open() => 0x0100_00ae,
            Page::MpOptions => MP_OPTIONS_ROWS.get(row).map_or(0, |r| r.2),
            Page::MpBotChoose => if self.mp_character_locked(row) { 0x0100_00ad } else { MP_CHARACTERS.get(row).map_or(0, |r| r.2) },
            _ => 0,
        }
    }
    /// The AI Bots row's enable byte [M P_MPOPTIONS 0x217678:20-25 — 0 on Ravine].
    pub fn mp_options_ai_bots_open(&self) -> bool { !(self.mp_level == 0x0700_004b && !self.unlock_all) }
    /// The per-row locked flag for the draw code's dimming [M Menu_UpdateWheel's locked colour
    /// 0x60606060 vs 0x808080ff].
    pub fn mp_row_locked(&self, row: usize) -> bool {
        match self.page {
            Page::MpScenario => self.mp_scenario_locked(row),
            Page::MpOptions => row == 1 && !self.mp_options_ai_bots_open(),
            Page::MpBotChoose => self.mp_character_locked(row),
            _ => false,
        }
    }

    // ── net-online-lobby: the online Host / Join flow (docs/systems/net-online-lobby.md) ──────

    /// The lobby codename this machine shows in its own panel: the active profile's codename,
    /// else the game's template "Player 1" [M C_RBMPCNAME 0x20d448's default row — Txt 0x1c3 +
    /// sprintf "%s %d" @0x30d388 with slot+1].
    /// An online player's shown name: its codename, or "Player N" by slot when it sent none.
    fn mp_net_codename(&self) -> String {
        self.mp_save_name().unwrap_or_else(|| "Player 1".into())
    }

    /// The online name: the player's single-player save codename — the one picked this session,
    /// else the most recently saved profile on disk; None with no save at all (the host then names the slot "Player N") [S].
    pub fn mp_save_name(&self) -> Option<String> {
        if let Some(n) = self.active_profile.as_ref().filter(|n| !n.trim().is_empty()) { return Some(n.clone()); }
        // The disk scan is the game's (the app arms it at startup): tests never read the
        // machine's real profiles.
        if !SAVE_NAMES_FROM_DISK.load(std::sync::atomic::Ordering::Relaxed) { return None; }
        let dir = self.profile_dir.clone().or_else(crate::settings::config_dir)?;
        std::fs::read_dir(dir).ok()?
            .filter_map(|e| e.ok())
            .filter(|e| e.path().extension().is_some_and(|x| x == "profile"))
            .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path().file_stem()?.to_string_lossy().into_owned())))
            .max_by_key(|(m, _)| *m)
            .map(|(_, n)| n)
            .filter(|n| !n.trim().is_empty())
    }

    /// Host: the Start Listening row [S §2.1]. Arms host mode: the session binds the port, the
    /// host's own panel (slot 0) joins with the lobby codename (state 5, ready — the game's own
    /// join is pad-side and the host needs no pick to run the flow), and the page becomes the
    /// game's own Join Game page. Without a session the page stays and reports it (the status
    /// line reads mp_net_error).
    pub fn mp_host_begin(&mut self) -> bool {
        self.mp_net_error = None;
        if !(1024..=65535).contains(&self.mp_net_port) {
            self.mp_net_error = Some(MpNetError::BadAddress);
            return false;
        }
        let codename = self.mp_net_codename();
        let Some(sess) = self.mp_session.as_mut() else {
            self.mp_net_error = Some(MpNetError::Denied);
            return false;
        };
        sess.set_codename(&codename);
        match sess.listen(self.mp_net_port.min(65535) as u16) {
            Ok(()) => {
                self.mp_hosting = true;
                self.mp_host_published = None;
                self.mp_join[0] = MpJoinAgent {
                    state: 5, joined: true, ready: true, team: 0, skin: 0,
                    codename_row: 0, codename: codename.clone(),
                };
                // mp-lobby-one-screen: the online path lands on the ONE screen with the front
                // end's current words (the boot defaults at this point) [S §6.1].
                self.unlock_mp_settings();
                let reward_mask = self.mp_bonus_mask | self.mp_skin_mask();
                self.mp_one = crate::mp_lobby::MpLobby::new_host(
                    self.mp_scenario, if self.mp_level != 0 { self.mp_level } else { 0x0700_0024 },
                    self.mp_weapon_set, self.mp_radar, self.mp_friendly_fire,
                    self.mp_frag_limit, self.mp_time_limit, self.mp_player_mods, self.mp_envmods,
                    self.mp_bots, &codename, self.unlock_all, reward_mask);
                self.mp_one_published = None;
                self.mp_one_sent = None;
                self.page = Page::MpOnlineLobby;
                self.cursor = 0;
                true
            }
            Err(e) => { self.mp_net_error = Some(e); false }
        }
    }

    /// Back / cancel on any online page: the session closes, host mode drops, the panels and
    /// the mirror reset [S §2 — "Back cancels cleanly"]. The local flow never calls this.
    pub fn mp_net_cancel(&mut self) {
        if let Some(sess) = self.mp_session.as_mut() { sess.close(); }
        self.mp_hosting = false;
        self.mp_net_state = MpNetState::Idle;
        self.mp_net_error = None;
        self.mp_net_timeout = 0;
        self.mp_lobby_choices = None;
        self.mp_host_published = None;
        self.mp_join = std::array::from_fn(|_| MpJoinAgent::default());
        // mp-lobby-one-screen: the one screen resets with the session [S §6.2 — Back cancels].
        self.mp_one.players = std::array::from_fn(|_| crate::mp_lobby::MpLobbyPlayer::default());
        self.mp_one.focus = 0;
        self.mp_one_published = None;
        self.mp_one_sent = None;
    }

    /// Join: the Connect action [S §2.2]. A usable address (mp_net_addr_ok) starts the
    /// handshake and the page shows Connecting… (the tick's countdown makes it TimedOut at
    /// MP_NET_TIMEOUT_TICKS); anything else keeps the page and reports it.
    pub fn mp_net_dial(&mut self) -> bool {
        self.mp_net_error = None;
        let addr = self.mp_net_addr.trim().to_string();
        // Every form the join box accepts — IP:PORT, the 16-symbol join code, and the 4-character
        // lobby code the public list and friends share — is `parse_join_target`'s, the same parse
        // the session's dial runs. The old gate here (IP:PORT or the long code only) refused every
        // 4-character code before it reached the lookup (the code and the
        // listed lobby's Enter did nothing).
        if !mp_net_addr_ok(&addr) && nf_net::p2p::parse_join_target(&addr).is_err() {
            self.mp_net_error = Some(MpNetError::BadAddress);
            return false;
        }
        // A client without a profile sends no name: the host names it by its slot ("Player 2"…),
        // so two profile-less machines don't both read "Player 1" (the two-window check) [S].
        let codename = self.mp_save_name().unwrap_or_default();
        let Some(sess) = self.mp_session.as_mut() else {
            self.mp_net_error = Some(MpNetError::Denied);
            return false;
        };
        sess.set_codename(&codename);
        match sess.connect(&addr) {
            Ok(()) => {
                self.mp_net_state = MpNetState::Dialing;
                self.mp_net_timeout = MP_NET_TIMEOUT_TICKS;
                true
            }
            Err(e) => { self.mp_net_error = Some(e); false }
        }
    }

    /// The per-tick session drive [S §2-3]: the host keeps the transport fed and republishes
    /// its choices when they changed; the join side walks Dialing → (Connected → the lobby) /
    /// Refused / TimedOut, mirrors the lobby and hands the match over when the host starts it.
    /// The fake (tests) and the real session (051) both ride this.
    pub fn mp_net_poll(&mut self) {
        if self.mp_session.is_none() { return; }
        // Online rematch: the host re-listens / the client re-dials (retrying while the host's
        // listen comes up) until the lobby is back.
        if let Some((host, target, tries, cool)) = self.mp_auto_rejoin.clone() {
            if self.page == Page::MpOnlineLobby || tries == 0 {
                self.mp_auto_rejoin = None;
            } else if cool > 0 {
                self.mp_auto_rejoin = Some((host, target, tries, cool - 1));
            } else if host && self.page == Page::MpHost {
                let ok = self.mp_host_begin();
                self.mp_auto_rejoin = if ok { None } else { Some((host, target, tries - 1, 60)) };
            } else if !host && self.mp_net_state == MpNetState::Joining {
                // The re-dial reached a match in progress: the late join takes it from here.
                self.mp_auto_rejoin = None;
            } else if !host && self.page == Page::MpNetJoin && self.mp_net_state != MpNetState::Dialing {
                self.mp_net_addr = target.clone();
                self.mp_net_error = None;
                let _ = self.mp_net_dial();
                self.mp_auto_rejoin = Some((host, target, tries - 1, 90));
            }
        }
        // net-lobby-list: the Join Online page lists the LAN's lobbies while nothing is dialing.
        let browsing = self.page == Page::MpNetJoin && !matches!(self.mp_net_state, MpNetState::Dialing | MpNetState::Joining) && !self.mp_hosting;
        self.mp_session.as_mut().unwrap().browse(browsing);
        if browsing {
            self.mp_session.as_mut().unwrap().poll();
            self.mp_lobby_rows = self.mp_session.as_ref().unwrap().browse_rows();
            // net-cloud-lobby: the internet's public lobbies (the Cloudflare service) follow the LAN's. Their `addr`
            // is the 4-character code — dialing a code is the lookup path, so choosing the row joins it.
            let cloud = self.mp_session.as_ref().unwrap().cloud_lobbies();
            self.mp_lobby_rows.extend(cloud.into_iter().map(|l| MpLobbyRow {
                name: l.name, host: "Internet".into(), level: l.level, scenario: l.scenario,
                players: l.players, max_players: l.max_players, in_progress: false, ping_ms: 0, joinable: true, addr: l.code,
            }));
            self.cursor = self.cursor.min(self.mp_lobby_rows.len());
        }
        if self.mp_hosting {
            let joined = self.mp_join.iter().filter(|a| a.joined).count() as u8;
            let c0 = self.mp_net_choices();
            let name = format!("{}'s game", self.mp_join[0].codename);
            self.mp_session.as_mut().unwrap().set_lobby(&name, c0.level, c0.scenario, joined.max(1));
            self.mp_session.as_mut().unwrap().poll();
            let c = self.mp_net_choices();
            if self.mp_host_published.as_ref() != Some(&c) {
                self.mp_session.as_mut().unwrap().publish_choices(&c);
                self.mp_host_published = Some(c);
            }
            self.mp_net_mirror_agents();
            // mp-lobby-one-screen: the agents land in the model's player rows first (an edit
            // for an unjoined slot would drop), then the clients' own-row edits merge [S §6.4],
            // then the whole snapshot publishes on the next tick when it changed.
            self.mp_net_mirror_lobby_players();
            while let Some(e) = self.mp_session.as_mut().unwrap().take_row_edit() {
                self.mp_one.apply_edit(&e);
            }
            let st = self.mp_one.to_state();
            if self.mp_one_published.as_ref() != Some(&st) {
                self.mp_session.as_mut().unwrap().publish_lobby(&st);
                self.mp_one_published = Some(st);
            }
        }
        match self.mp_net_state {
            MpNetState::Dialing => {
                self.mp_net_timeout = self.mp_net_timeout.saturating_sub(1);
                self.mp_session.as_mut().unwrap().poll();
                let link = self.mp_session.as_ref().unwrap().link();
                match link {
                    // mp-online-failures: the host's match is RUNNING — the HELLO began the
                    // late-join handover, not a lobby seat. The page stays and says so; the app
                    // adopts the session (mpnet::LobbyAdopt::LateJoin) and runs the replay.
                    MpNetLink::Connected if self.mp_session.as_ref().unwrap().joining_match() => {
                        self.mp_net_state = MpNetState::Joining;
                    }
                    MpNetLink::Connected => {
                        self.mp_net_state = MpNetState::InLobby;
                        // mp-lobby-one-screen: the client lands on the same ONE screen; its
                        // own row is its session slot (host-relative) [S §6.4].
                        self.mp_one.own_slot = self.mp_session.as_ref().unwrap().local_slot();
                        self.mp_one.host = false;
                        self.page = Page::MpOnlineLobby;
                        self.cursor = 0;
                        // The mirror is current the moment the lobby opens (the next tick
                        // keeps it live in the InLobby arm below).
                        self.mp_net_mirror_agents();
                        self.mp_lobby_choices = self.mp_session.as_ref().unwrap().host_choices();
                    }
                    MpNetLink::Refused => {
                        self.mp_net_state = MpNetState::Refused;
                        self.mp_session.as_mut().unwrap().close();
                    }
                    MpNetLink::TimedOut => {
                        self.mp_net_state = MpNetState::TimedOut;
                        self.mp_session.as_mut().unwrap().close();
                    }
                    _ if self.mp_net_timeout == 0 => {
                        self.mp_net_state = MpNetState::TimedOut;
                        self.mp_session.as_mut().unwrap().close();
                    }
                    _ => {}
                }
            }
            MpNetState::InLobby => {
                self.mp_session.as_mut().unwrap().poll();
                // The host went away: back to the address page cleanly [S §2.2], with the
                // reason on screen (mp-online-failures: the host's LEAVE lands at once — Lost).
                if self.mp_session.as_ref().unwrap().link() == MpNetLink::Lost {
                    self.mp_net_cancel();
                    self.page = Page::MpNetJoin;
                    self.cursor = 0;
                    self.net_notice = Some("The host left the lobby".into());
                    return;
                }
                // The WELCOME came before the late-join handover's first packet: the lobby
                // page was a guess — the match is running, the join is in progress.
                if self.mp_session.as_ref().unwrap().joining_match() {
                    self.mp_net_state = MpNetState::Joining;
                    self.page = Page::MpNetJoin;
                    self.cursor = 0;
                    return;
                }
                self.mp_net_mirror_agents();
                self.mp_lobby_choices = self.mp_session.as_ref().unwrap().host_choices();
                // mp-lobby-one-screen: the host's snapshot drives the one screen [S §6.4] and
                // the own-row edits ride out when they changed.
                if let Some(st) = self.mp_session.as_ref().unwrap().lobby_state() {
                    self.mp_one.apply_state(&st);
                    self.mp_one_published = Some(st);
                }
                let own = self.mp_one.own_row_words();
                if self.mp_one_sent != Some(own) {
                    for e in self.mp_one.own_row_edits() {
                        self.mp_session.as_mut().unwrap().push_row_edit(&e);
                    }
                    self.mp_one_sent = Some(own);
                }
                // The match start: the same handover the host's confirm page runs [M
                // mp_confirm_start's tail — P_MPCONFIRM 0x20ec00:53-94].
                if let Some(s) = self.mp_session.as_ref().unwrap().match_started() {
                    self.mp_client_start(s.clone());
                }
            }
            // mp-online-failures: the late-join handover runs (the app owns the replay and the
            // drop into the match; it closes this front end when the replay verifies). Here only
            // the failure: the host went away mid-transfer — back to the address page, said.
            MpNetState::Joining => {
                self.mp_session.as_mut().unwrap().poll();
                if self.mp_session.as_ref().unwrap().link() == MpNetLink::Lost {
                    self.mp_net_cancel();
                    self.page = Page::MpNetJoin;
                    self.cursor = 0;
                    self.net_notice = Some("The host left the match".into());
                }
            }
            _ => {}
        }
    }

    /// mp-online-failures: the front end a failed online match lands on — the online page this
    /// machine came from with the reason on screen (`net_notice`, the modal box): the host's
    /// port page (port kept, cursor on Start Listening) or the client's address page (address
    /// kept), else the mode page. Called by the app's `net_fail` (a lost host, a desync, a
    /// refused/failed join) on a front end it then hands the front-end map load. The lobby
    /// state resets (the old session is closed by the caller; the app wires a fresh one).
    pub fn mp_net_return(&mut self, rejoin: Option<(bool, String)>, msg: &str) {
        self.mp_net_cancel();
        self.mp_auto_rejoin = None;
        self.mp_online_rejoin = None;
        self.mp_match_settings = None;
        self.requested_level = None;
        self.closed = false;
        self.net_notice = Some(msg.to_string());
        match rejoin {
            Some((true, port)) => {
                if let Ok(p) = port.parse::<u32>() { self.mp_net_port = p; }
                self.enter_page(Page::MpHost);
                self.cursor = 1;
            }
            Some((false, addr)) => {
                self.mp_net_addr = addr;
                self.enter_page(Page::MpNetJoin);
                self.cursor = 0;
            }
            None => {
                self.enter_page(Page::MpMode);
                self.cursor = 0;
            }
        }
    }

    /// The session's agents mirrored into the game's own mp_join panels [S §3 — the existing
    /// panel getters, the start checks (C_SBMPOPTIONS 0x20e818:50-130) and the confirm lines all
    /// read mp_join, so network agents need nothing new]. Slots 1..3 = panels 2-4; slot 0 is
    /// this machine's agent (the host joined it at mp_host_begin; the client mirrors it).
    fn mp_net_mirror_agents(&mut self) {
        let agents: Vec<MpNetAgent> = self.mp_session.as_ref().unwrap().agents();
        if !self.mp_hosting && self.mp_net_state != MpNetState::InLobby { return; }
        if !self.mp_hosting {
            if let Some(me) = agents.iter().find(|a| a.slot == 0) {
                if !self.mp_join[0].joined {
                    self.mp_join[0] = MpJoinAgent {
                        state: 5, joined: true, ready: true, team: 0, skin: 0,
                        codename_row: 0, codename: me.codename.clone(),
                    };
                }
            }
        }
        // The remote agents land in panels 2-4, joined and ready on arrival [S §2.1]; an agent
        // the session no longer reports un-joins its panel.
        for slot in 1..4usize {
            match agents.iter().find(|a| a.slot == slot) {
                Some(ag) => {
                    let j = &mut self.mp_join[slot];
                    let name = mp_slot_name(&ag.codename, slot);
                    if !j.joined || j.codename != name {
                        *j = MpJoinAgent {
                            state: 5, joined: true, ready: ag.ready, team: 0, skin: 0,
                            codename_row: 0, codename: name,
                        };
                    }
                }
                None => { if self.mp_join[slot].joined { self.mp_join[slot] = MpJoinAgent::default(); } }
            }
        }
    }

    /// mp-lobby-one-screen: the session's agents mirrored into the model's host-relative
    /// player rows [S §6.4 — slot 0 stays the host's own row; a gone agent un-joins].
    fn mp_net_mirror_lobby_players(&mut self) {
        let agents: Vec<MpNetAgent> = self.mp_session.as_ref().unwrap().agents();
        // Every client slot (1..16 — this walked the couch's 4 panels, so the 5th..16th joiner
        // never got a lobby row, a ready toggle or a place in the match) [S mp-16-slots].
        for slot in 1..nf_net::lobby::SLOTS {
            match agents.iter().find(|a| a.slot == slot) {
                Some(ag) => {
                    let p = &mut self.mp_one.players[slot];
                    let name = mp_slot_name(&ag.codename, slot);
                    if !p.joined || p.codename != name {
                        *p = crate::mp_lobby::MpLobbyPlayer {
                            codename: name,
                            character: 0, team: 0,
                            ready: ag.ready, joined: true, ping_ms: 0,
                        };
                    }
                }
                None => {
                    let p = &mut self.mp_one.players[slot];
                    if p.joined { *p = crate::mp_lobby::MpLobbyPlayer::default(); }
                }
            }
        }
    }

    /// mp-lobby-one-screen: the host's Start [S §6.2]. The gate is the model's (every joined
    /// human ready), then the game's own start checks [M C_SBMPOPTIONS 0x20e818:50-130], then
    /// the couch confirm's build — the model's words copy into the front end's mp_* fields and
    /// `mp_confirm_start` builds the MpSettings, so the struct is what the couch pages build
    /// for the same choices by construction [M mp_confirm_start, P_MPCONFIRM 0x20ec00:53-94].
    pub fn mp_lobby_start(&mut self) -> bool {
        if !self.mp_one.start_enabled() { return false; }
        // The model's words into the couch fields (the map row is never 0 — the boot 0 is
        // "no map" and the lobby starts on MP_MAP_ROWS row 0 [S §6.1]).
        self.mp_scenario = self.mp_one.scenario;
        self.mp_level = self.mp_one.level;
        self.mp_scenario_row = MP_SCENARIO_ROWS.iter().position(|r| r.3 == self.mp_one.scenario).unwrap_or(0);
        self.mp_map_row = MP_MAP_ROWS.iter().position(|r| r.3 == self.mp_one.level).unwrap_or(0);
        self.mp_weapon_set = self.mp_one.weapon_set;
        self.mp_radar = self.mp_one.radar;
        self.mp_friendly_fire = self.mp_one.friendly_fire;
        self.mp_frag_limit = self.mp_one.frag_limit;
        self.mp_time_limit = self.mp_one.time_limit;
        self.mp_player_mods = self.mp_one.player_mods;
        self.mp_envmods = self.mp_one.envmods;
        self.mp_bots = self.mp_one.bots;
        for (i, p) in self.mp_one.players.iter().enumerate().take(4) {
            self.mp_join[i] = MpJoinAgent {
                state: if p.joined { 5 } else { 0 },
                joined: p.joined, ready: p.ready,
                team: p.team, skin: p.character,
                codename_row: 0, codename: p.codename.clone(),
            };
        }
        // The game's own team/FFA/count gates [M C_SBMPOPTIONS 0x20e818:50-130] — the same
        // checks the couch Options page's Continue runs, without the couch page change.
        self.mp_error = self.mp_start_check_error();
        if self.mp_error != 0 { return false; }
        // The couch confirm's build + the session handover (mp_confirm_start rides mp_hosting).
        self.mp_confirm_start()
    }

    /// The host's current one-screen rows for the draw code — None off the lobby page [S §6.3].
    pub fn mp_lobby_rows(&mut self) -> Option<Vec<crate::mp_lobby::MpLobbyRow>> {
        if self.page != Page::MpOnlineLobby { return None; }
        Some(self.mp_one.rows())
    }

    /// The one screen's player rows — None off the lobby page [S §6.3].
    pub fn mp_lobby_players(&self) -> Option<&[crate::mp_lobby::MpLobbyPlayer; nf_net::lobby::SLOTS]> {
        if self.page != Page::MpOnlineLobby { return None; }
        Some(&self.mp_one.players)
    }

    /// The Start gate for the draw code — false off the lobby page [S §6.3].
    pub fn mp_lobby_start_enabled(&self) -> bool {
        self.page == Page::MpOnlineLobby && self.mp_one.start_enabled()
    }

    /// The host's current lobby choices as the publishable struct [S §3 — the words the mirror
    /// page shows; the names ride the shared tables on every machine].
    pub fn mp_net_choices(&self) -> MpNetChoices {
        MpNetChoices {
            scenario: self.mp_scenario,
            level: self.mp_level,
            weapon_set: self.mp_weapon_set,
            radar: self.mp_radar,
            friendly_fire: self.mp_friendly_fire,
            frag_limit: self.mp_frag_limit,
            time_limit: self.mp_time_limit,
            player_mods: self.mp_player_mods,
            envmods: self.mp_envmods,
        }
    }

    /// The client's match handover — the host's confirm-page tail [M mp_confirm_start's
    /// handover] with the settings as the host published them [S §2.2]. Pub for the
    /// app-state-parity test (the arm's difficulty write is pinned there).
    pub fn mp_client_start(&mut self, mut s: nf_game::mp::MpSettings) {
        // The wire's settings carry no codenames: the lobby's player rows (the host's published
        // names) fill them, so the client's HUD/debriefing name every human (the two-window
        // rematch check showed blank names on the client only) [S].
        for (i, p) in self.mp_one.players.iter().enumerate() {
            if p.joined && i < s.players.len() && s.players[i].codename.is_empty() { s.players[i].codename = p.codename.clone(); }
        }
        self.mp_match_settings = Some(s.clone());
        // app-state-parity: the host's confirm tail writes GameState+0x28 = 1 before the load
        // [M 0x20ec00:150]; the client's handover mirrors that tail, so the difficulty rides it
        // too [S — the game has no net client; the port choice keeps both arms' loads equal].
        self.requested_difficulty = Some(1);
        self.requested_level = Some(s.level_code);
        self.flow.reset_map_level_to_load(s.level_code, false, false);
        // P_MPCONFIRM's 84-frame fade [M 0x20ec00's PushState site — 0x42a00000 = 84.0f].
        self.flow.push_state(7, 84);
        self.mp_net_state = MpNetState::Idle;
        self.mp_hosting = false;
    }

    /// The lobby mirror's lines for the draw code — the confirm page's own pairs (Map 0x3d4,
    /// Scenario 0x3d5, Weapon Set 0x24d, the limit line 0x3d8/0x3d7, Duration 0x3d6, Friendly
    /// Fire 0x3da [M P_MPCONFIRM's enter builds the same pairs]) built from the host's last
    /// published choices. Empty strings until the first publish arrives.
    pub fn mp_lobby_lines(&self, lang: Option<&Lang>) -> [(u32, String); 6] {
        let bind = |id: u32| lang.and_then(|l| l.bind(id)).map(str::to_string).unwrap_or_else(|| format!("<{id:#x}>"));
        let c = self.mp_lobby_choices.clone().unwrap_or_default();
        let map_row = MP_MAP_ROWS.iter().find(|r| r.3 == c.level);
        let scen_row = MP_SCENARIO_ROWS.iter().find(|r| r.3 == c.scenario);
        let limit = if c.scenario == 0x10 { 0x3d7 } else { 0x3d8 };
        [
            (0x3d4, map_row.map_or(String::new(), |r| bind(r.1))),
            (0x3d5, scen_row.map_or(String::new(), |r| bind(r.1))),
            (0x24d, bind(MP_WEAPON_SETS[c.weapon_set.min(10) as usize])),
            (limit, if c.frag_limit >= 0 { c.frag_limit.to_string() } else { bind(0x3ca) }),
            (0x3d6, if c.time_limit == -1 { bind(0x3ca) } else { c.time_limit.to_string() }),
            (0x3da, bind(if c.friendly_fire != 0 { 0x1b7 } else { 0x1b6 })),
        ]
    }

    /// The online pages' status line for the draw code, None = nothing to say [S §2 — port-only
    /// pages, so the strings are the port's own literals].
    pub fn mp_net_status(&self) -> Option<&'static str> {
        let err = match self.mp_net_error {
            Some(MpNetError::BadAddress) => Some("Enter a 4-character code, IP:PORT, or a join code"),
            Some(MpNetError::Busy) => Some("Port already in use"),
            Some(MpNetError::Denied) => Some("No network session is wired"),
            None => None,
        };
        match self.page {
            Page::MpHost => err.or(if self.mp_hosting { Some("Listening") } else { None }),
            Page::MpNetJoin => match self.mp_net_state {
                MpNetState::Dialing => Some("Connecting..."),
                MpNetState::Refused => Some("Connection refused"),
                MpNetState::TimedOut => Some("Connection timed out"),
                MpNetState::Joining => Some("Joining the match in progress..."),
                _ => err,
            },
            Page::MpLobby => if self.mp_lobby_choices.is_none() { Some("Waiting for the host...") } else { None },
            // mp-lobby-one-screen: the same waiting note on the one screen until the first
            // snapshot lands [S §6.2 — port-only page, the port's own string].
            Page::MpOnlineLobby => {
                if !self.mp_hosting && self.mp_one_published.is_none() { Some("Waiting for the host...") } else { None }
            }
            _ => None,
        }
    }

    /// The address page's typing: digits, dots, the colon, capped at 22 chars [S §2.2]. Returns
    /// whether the character landed (the page is the join address page and the set fits).
    pub fn mp_net_type(&mut self, c: char) -> bool {
        if self.page == Page::MpHost && self.cursor == 0 && !self.mp_hosting {
            let Some(d) = c.to_digit(10) else { return false };
            let next = self.mp_net_port * 10 + d;
            if next > 65535 { return false; }
            self.mp_net_port = next;
            self.mp_net_error = None;
            return true;
        }
        if self.page != Page::MpNetJoin { return false; }
        // net-p2p: a join code types too (Crockford letters + the dashes) [S net-p2p §2].
        if !(c.is_ascii_alphanumeric() || c == '.' || c == ':' || c == '-') { return false; }
        if self.mp_net_addr.chars().count() >= 22 { return false; }
        self.mp_net_addr.push(c.to_ascii_uppercase());
        true
    }

    /// The address page's Backspace — the keyboard layer routes it BEFORE the menu's Back
    /// (key_action maps the physical key to Back) [S §2.2].
    pub fn mp_net_backspace(&mut self) -> bool {
        if self.page == Page::MpHost && self.cursor == 0 && !self.mp_hosting {
            self.mp_net_port /= 10;
            return true;
        }
        if self.page != Page::MpNetJoin { return false; }
        self.mp_net_addr.pop();
        true
    }

    /// Ctrl+C: copy the typed address into the page's own clipboard [S §2.2 — the system
    /// clipboard needs a crate; see the report].
    pub fn mp_net_copy(&mut self) -> bool {
        if self.page != Page::MpNetJoin { return false; }
        self.mp_net_clip = self.mp_net_addr.clone();
        true
    }

    /// Ctrl+V: paste a "simple" string — anything that is not a digit, dot or colon is dropped,
    /// then the 22-char cap applies [S §2.2]. Returns whether anything landed.
    pub fn mp_net_paste(&mut self, s: &str) -> bool {
        if self.page != Page::MpNetJoin { return false; }
        let room = 22usize.saturating_sub(self.mp_net_addr.chars().count());
        if room == 0 { return false; }
        let take: String = s.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '.' || *c == ':' || *c == '-')
            .map(|c| c.to_ascii_uppercase()).take(room).collect();
        if take.is_empty() { return false; }
        self.mp_net_addr.push_str(&take);
        true
    }
}

// ---------------------------------------------------------------------------
// The menu overlay: one HudFrame per tick, drawn with the game's own font, textures and page data.
// All positions are the menu-def's own (the doc comment on each page cites its controls); the
// strings come from USATxt.dat through `Lang` (`Txt_BindLabel` 0x1cad60).
// ---------------------------------------------------------------------------

/// The front-end archive textures the pages draw [M each page's msg-0x24 controls in the menu-def;
/// sizes from the archive: 0x03000074 512×512 title art, 0x030000b3 512×256 panel, 0x030000bf 128×128
/// ring emblem, 0x03000084/b6/c4/a5 the ring-masked previews, 0x0300016d 256×128 logo,
/// 0x0300014c 256×256 stamp, 0x03000042 64×64 button/arrow atlas].
pub const MENU_TEXTURES: [u32; 42] = [0x0300_0042, 0x0300_0074, 0x0300_00b3, 0x0300_00bf, 0x0300_0084, 0x0300_00b6, 0x0300_00c4, 0x0300_00a5, 0x0300_016d, 0x0300_014c,
    // The hint-bar icon font `specialchar` [M 0x2dd8d8: every entry's texture is 0x03000075].
    0x0300_0075,
    // The 12 per-mission ring previews = sp_level[i]+0x00 [L ee_snapshot 0x2df2e0; all 12 live in the
    // 07000048.bin menu archive's texture entry 5 [L nf-extract tex-list]].
    0x0300_0085, 0x0300_00b0, 0x0300_00b2, 0x0300_008c, 0x0300_008e, 0x0300_008d, 0x0300_008f, 0x0300_00ae, 0x0300_00af, 0x0300_0151, 0x0300_0142,
    // fix-pause-menu: the in-game pages' art [L the mission menu-def's msg-0x24 controls; sizes from
    // the archives' tex lists — 0x03000070 512×256 backdrop plate and 0x030000db 128×128 Bond image
    // live in every mission archive (07000029/0700004b/07000043/…), 0x03000140 256×128 results photo
    // in the front-end 07000048.bin].
    0x0300_0070, 0x0300_00db, 0x0300_0140,
    // fix-menus-real: the codename wheel's per-cursor previews (Menu_UpdateCodenameWheel 0x1f89f0:80-99
    // sends 0x300013b for the create row, 0x3000135 for the default/profile rows) and the dossier
    // wheel's per-row previews + Records' medal (table 0x2dfcd0; P_DSRECORDS 0x217248's 0x0300013d).
    0x0300_013b, 0x0300_0135, 0x0300_019b, 0x0300_019c, 0x0300_00ee, 0x0300_013d,
    // fix-menus-real2: the page headers' bold-italic face — FontTable[0] = FONTNFont2, texture
    // 0x03000005 [L ee_snapshot 0x2dd8b0; the page dump's header NAME strings \xff\x01]. 512×128
    // in the front-end archive [L nf-extract tex-list 07000048.bin].
    0x0300_0005,
    // The difficulty wheel's per-row previews [L ee_snapshot table 0x2df4c0 +0x00] and the Records medals
    // [M C_RBDSRECORDS 0x20bf00:58-110].
    0x0300_00a6, 0x0300_00a7, 0x0300_013e, 0x0300_013f,
    // The codename options wheel's previews [L ee_snapshot table 0x2dfc28].
    0x0300_0121, 0x0300_0124, 0x0300_0123, 0x0300_011f, 0x0300_0125,
    // The third menu face FONTMedium's atlas (MEDIUM_FONT_TEX) — the results page's score lines.
    0x0300_00d8];

/// The menu text renderer's special-character table `specialchar` (0x2dd8d8, 17 × 0x18 bytes: the token
/// char, the texture hash 0x03000075, u0, v0, w, h, advance, height) [M ACTION.ELF symtab + the table's
/// bytes; the hint strings' ~A/~B/... tokens draw through it — the game's own button glyphs, NOT the
/// 64×64 atlas 0x03000042 the port guessed before]. (token, u, v, w, h, advance)
/// The button icons draw ~1.25× their atlas size in the hint bars (PCSX2 2026-10-13/15 captures: the 19-px ✕ and
/// D-pad span ~24 of 640).
const ICON_SCALE: f32 = 1.25;

pub const SPECIALCHAR: [(char, u32, f32, f32, f32, f32, f32); 17] = [
    ('A', 0x0300_0075, 235.0, 1.0, 19.0, 19.0, 19.0),   // the blue ✕ cross [D atlas (235,1,19×19)]
    ('B', 0x0300_0075, 235.0, 21.0, 19.0, 19.0, 19.0),  // the green △ triangle [D atlas (235,21)]
    ('C', 0x0300_0075, 213.0, 111.0, 22.0, 17.0, 20.0),
    ('D', 0x0300_0075, 190.0, 111.0, 22.0, 17.0, 20.0),
    ('E', 0x0300_0075, 192.0, 72.0, 18.0, 18.0, 20.0),
    ('F', 0x0300_0075, 215.0, 72.0, 18.0, 18.0, 20.0),
    ('H', 0x0300_0075, 236.0, 80.0, 18.0, 19.0, 20.0),
    ('I', 0x0300_0075, 198.0, 59.0, 7.0, 7.0, 7.0),
    ('J', 0x0300_0075, 176.0, 57.0, 16.0, 12.0, 16.0),
    ('L', 0x0300_0075, 213.0, 93.0, 22.0, 13.0, 20.0),
    ('R', 0x0300_0075, 190.0, 93.0, 22.0, 13.0, 20.0),
    ('S', 0x0300_0075, 162.0, 113.0, 26.0, 13.0, 20.0),
    ('T', 0x0300_0075, 150.0, 109.0, 9.0, 7.0, 16.0),
    ('V', 0x0300_0075, 236.0, 100.0, 18.0, 19.0, 20.0), // the gold D-pad [D atlas (236,100)]
    ('W', 0x0300_0075, 167.0, 90.0, 20.0, 20.0, 20.0),
    ('X', 0x0300_0075, 235.0, 41.0, 19.0, 19.0, 19.0),  // the orange ○ circle [D atlas (235,41)]
    ('Y', 0x0300_0075, 235.0, 61.0, 19.0, 19.0, 19.0),  // the pink □ square [D atlas (235,61)]
];

/// The menu text colours [M the pages' msg-0x1b/0x1c colour pairs; 0x7d6d59ff is rewritten to
/// 0x645a49ff by `MenuManager_Create` [M 0x21b908:238-243] — cream text on the warm 007 red].
const CREAM: u32 = 0x645a49;
const BRIGHT: u32 = 0xfff8ec;
const ORANGE: u32 = 0xe6661e;
/// The title's yellow prompt [M page 0x40000009 control 0x100000fa's msg-0x1b/0x1c payload
/// 0x7f621fff (parsed 2026-10-14) — the GS-scale gold the prompt flashes in].
const YELLOW: u32 = 0x7f621f;

/// One menu frame's draw data. `menu_overlay` fills a `HudFrame` the host submits like the HUD's.
pub fn menu_overlay(fe: &FrontEnd, font: &nf_formats::hud::Font, hfont: &nf_formats::hud::Font, lang: Option<&Lang>, textures: &[(u32, crate::scene::TextureImage)], aspect: f32) -> HudFrame {
    menu_overlay_fonts(fe, font, hfont, None, lang, textures, aspect)
}

/// `menu_overlay` with the third menu face, `FONTMedium` (`HudTables::font_medium`, the "\xff\x03"
/// format code) — the results page's score lines and medal text use it [D page 0x40000036's NAME
/// tags; M P_NFRESULTS 0x208e78:159]. Without it (`None`) those lines fall back to the SerpLight
/// face. All three menu faces: `font` FONTSerpLight (face 2), `hfont` FONTNFont2 (face 1), `mfont`
/// FONTMedium (face 3) [L FontTable 0x2dd8b0] — the 007 Bonus page's text list (msg 0x23 with
/// 0x30d348 [M P_NFBONUS 0x209670:15]) and the credits' kind-2 lines (0x30d568 [M P_CREDITS
/// 0x2152b0:122-147]) carry face 3. `menu_overlay` passes SerpLight for face 3 (the callers
/// without the third face).
#[allow(clippy::too_many_arguments)]
pub fn menu_overlay_fonts(fe: &FrontEnd, font: &nf_formats::hud::Font, hfont: &nf_formats::hud::Font, mfont: Option<&nf_formats::hud::Font>, lang: Option<&Lang>, textures: &[(u32, crate::scene::TextureImage)], aspect: f32) -> HudFrame {
    let mut h = Hud { quads: Vec::new(), aspect, textures };
    let bind = |id: u32| -> String { lang.and_then(|l| l.bind(id)).unwrap_or("").to_string() };
    // Without the language file the hint bars keep their button layout (the ~N tokens) so the pages
    // still render [S].
    let hint = |id: u32, fallback: &str| -> String { let s = bind(id); if s.is_empty() { fallback.into() } else { s } };
    let cream = gs(CREAM, 0xff);
    let bright = gs(BRIGHT, 0xff);
    let dim = gs(CREAM, 0x80);
    let dimmest = gs(CREAM, 0x40);
    // The intro movie owns the screen: P_INTRO's page has no controls, the two FMVs are the whole
    // picture (the fog pass is suppressed while a movie plays [M psiDrawFogPass 0x0010b960:
    // BGFMVPlaying == 0]), and the frame fills the 512×448 screen [M DecodeBGFMVFrame 0x00108550:
    // every movie is exactly 512×448, centred]. fix-menu-movies2: the frame draws on the ONE movie
    // plane (gpu.rs), so the host suppresses this overlay entirely while a real frame is up; what
    // is drawn here is only the plate stand-in for the headless countdown (no `movies` feature, or
    // the stubbed slim ISO — the pre-movies look).
    if fe.intro_playing {
        plate(&mut h, 0.0, 0.0, MW, MH, gs(0x180c08, 0xff));
        return h.finish();
    }
    // The win page 0x40000053 is the same shape: its PAGE record is the bare root window and the
    // 0x4c starts the background movie 0x073f0048 [D the record; M P_WINGAME 0x215100:20] — the
    // movie plane is the whole picture (crate::fe_pages::wingame_elems is empty). With no live
    // frame (no `movies` feature, a stubbed image) the plate stands in, like the intro.
    if fe.page == Page::WinGame {
        if !fe.backdrop_live { plate(&mut h, 0.0, 0.0, MW, MH, gs(0x180c08, 0xff)); }
        draw_page_elems(&mut h, &crate::fe_pages::wingame_elems(), [hfont, font, mfont.unwrap_or(font)], textures);
        return h.finish();
    }
    // The backdrop: the pages' aux FMVs are the real background — parsed from the menu-def's PAGE
    // records (aux_movie_for: the main menu's 0x07330048, the boot/list/results pages' 0x07350048;
    // `Manager_SendMessage` 0x21c858:338 plays the page's aux code as a LOOPING background movie
    // under the page controls on every page change). fix-menu-movies2: the decoded frame draws on
    // the ONE movie plane (gpu.rs), BEFORE this overlay's quads — the game's backdrop is the page's
    // own background texture, not an overlay [M movies.md §Presentation; PS2UploadBGMImage 0x108740].
    // When the plane has no live frame (no `movies` feature, or the slim ISO's zeroed PSS files [L])
    // the port keeps the dark plate the pages fade from [M the pages' 0x1b/0x1c fade colours].
    let aux = aux_movie_for(fe.page_id());
    // fix-pause-menu: the IN-GAME pages (pause 0x4000004b, fail menu 0x40000042) draw OVER THE PAUSED
    // FRAME — the game dims nothing full-screen; their own backdrop plate (45,107,550×266, TEX 0x03000070
    // [L the pages' 0x10000001 control]) carries the menu.
    // The cheat-medal page is an in-game page too (the mission defs' 08000001 [D]) with no
    // full-screen control: the list draws over the frame beneath.
    if !(aux != 0 && fe.backdrop_live) && !matches!(fe.page, Page::Pause | Page::Results | Page::CheatMedal) {
        plate(&mut h, 0.0, 0.0, MW, MH, gs(0x180c08, 0xff));
    }
    // The corner stamp on every front-end page that carries it (control 0x10000224, msg 0x2b 6 [D
    // 07000048 08000002], `CORNER_STAMP_PAGES`): the orange-edged corner at the bottom right that
    // PCSX2 shows on Select Map, Scenario Options and the bot pages and not on Join Game or the Start
    // summary [L 2026-11-19, audits/mpmenus-1119]. The stats / results / 007 Bonus pages draw it in
    // their own arms.
    if CORNER_STAMP_PAGES.contains(&fe.page_id()) && !matches!(fe.page_id(), 0x4000_0036..=0x4000_0038) {
        corner_stamp(&mut h);
    }
    match fe.page {
        // mp-menu-flow: the multiplayer pages draw from the same getters the other wheels use
        // (mp_row_preview/mp_row_desc/mp_row_locked + row_label); the drawing itself is not
        // done here — the overlay leaves them empty.
        // Select Scenario / Select Map [L pages 0x4000001a (header 0x2c3) / 0x40000013 (header 0x158): the codename
        // wheel's layout — panel, emblem, five wheel rows, the description plate, hint 0x218; PCSX2 m45-m48].
        Page::MpScenario | Page::MpMap => {
            let (hdr, n, cur) = if fe.page == Page::MpScenario { (0x2c3, MP_SCENARIO_ROWS.len(), fe.mp_scenario_row) } else { (0x158, MP_MAP_ROWS.len(), fe.mp_map_row) };
            let cur = cur.min(n - 1);
            page_header(&mut h, hfont, &bind(hdr));
            panel(&mut h);
            let c = if fe.mp_row_locked(cur) { gs(0x7f7f7f, 0x60) } else { gs(0x7f7f7f, 0xff) };
            emblem_col(&mut h, fe.mp_row_preview(cur), 0x0300_00bf, c, c);
            // Locked rows still show their name, greyed (PCSX2 m48: "Uplink", "Demolition"); the locked text is the description.
            let name = |r: usize| -> String { if fe.page == Page::MpScenario { bind(MP_SCENARIO_ROWS[r].1) } else { fe.row_label(lang, r) } };
            wheel_at(&mut h, font, n, cur, name, |r| fe.mp_row_locked(r), cream);
            desc_block(&mut h, font, &bind(fe.mp_row_desc(cur)), bright);
            hint_bar(&mut h, font, &hint(0x218, "~A Select  ~V Scroll  ~B Back"), 50.0, 419.0, cream);
            logo_stamp(&mut h);
        }
        // Join Game [L page 0x40000019 (parsed 2026-10-15): header 0x29e, hint 0x49b; four panels TEX 0x03000199
        // (50/328, 103/253, 262×134) titled 0x5f0..0x5f3 at (70/346, 105/255); each panel's message box
        // (55/332, 135/285, 253×70); agent 1's codename prompt 0x37b (70,132), its emblem (117,150,128×64) and the
        // codename spinner 0x1000022b (70,215,226×16). PCSX2 m42-m44.]
        Page::MpJoin => {
            page_header(&mut h, hfont, &bind(0x29e));
            let panels = [(50.0f32, 103.0f32), (328.0, 103.0), (50.0, 253.0), (328.0, 253.0)];
            for (i, &(px, py)) in panels.iter().enumerate() {
                quad640(&mut h, 0x0300_0199, px, py, 262.0, 134.0, [0.0, 0.0, 256.0, 128.0], gs(0x7f7f7f, 0xff));
                label(&mut h, font, &bind(0x5f0 + i as u32), px + 20.0, py + 2.0, 226.0, 16.0, bright, true, 1.0);
                let a = &fe.mp_join[i];
                let (bx, by) = (px + 5.0, py + 32.0);
                // The message lines, centred in the box at pitch 19 (PCSX2: middles 152/171/190 in a box from 135).
                let lines_at = |h: &mut Hud, text: &str, mid: f32| {
                    let lines: Vec<String> = text.split('\n').flat_map(|p| wrap_px(p, font, mx(240.0))).collect();
                    let n = lines.len() as f32;
                    // A text with a button glyph spaces its lines wider (PCSX2 m44: "Press ✕" / "when ready" 29 apart; the
                    // plain wrapped lines 19).
                    let pitch = if text.contains('~') && n > 1.0 { 29.0 } else { 19.0 };
                    for (k, l) in lines.iter().enumerate() {
                        let m = mid + (k as f32 - (n - 1.0) / 2.0) * pitch;
                        hint_row(h, font, l, bx + 126.5 - 270.0, m - 8.5, cream, None);
                    }
                };
                // hint_row centres on its x640 + 270 and puts the words' middle at y640 + 8.5.
                let _ = by;
                match (i, a.state) {
                    (0, 1) => {
                        label(&mut h, font, &bind(0x37b), 70.0, 132.0, 226.0, 16.0, cream, true, 1.0);
                        // [M C_RBMPSTART 0x20d048:51-53: the image control gets TEX 0x030001a0, uv (0,0)-(127,63)]
                        quad640(&mut h, 0x0300_01a0, 117.0, 150.0, 128.0, 64.0, [0.0, 0.0, 128.0, 64.0], gs(0x7f7f7f, 0xff));
                        label(&mut h, font, &fe.mp_codename_at(a.codename_row), 70.0, 215.0, 226.0, 16.0, cream, true, 1.0);
                        for (cx, left) in [(80.0f32, true), (284.0, false)] { atlas_arrow(&mut h, cx, 223.0, left); }
                    }
                    (0, _) => { let t = fe.row_label(lang, 0); lines_at(&mut h, &t, py + 32.0 + 43.0); }
                    // Agents 2-4: the game's insert-controller texts (the port has one input) [L USATxt 0x3c0 / 0x4a2;
                    // PCSX2 m42: port 2 for agent 2, the multitap line for 3 and 4].
                    (1, _) => { let t = bind(0x3c0).replace("%s", "2"); lines_at(&mut h, &t, py + 32.0 + 36.0); }
                    _ => { let t = bind(0x4a2); lines_at(&mut h, t.trim_end(), py + 32.0 + 36.0); }
                }
            }
            // net-p2p: the hosting lobby's internet line + join code, in the band between the
            // panels (bottom 387) and the hint bar (419) [S docs/systems/net-p2p.md §4].
            if fe.mp_hosting {
                if let Some(r) = fe.mp_session.as_ref().and_then(|s| s.reach()) {
                    let line = match &r.code { Some(c) => format!("{}    Code: {}  (Ctrl+C)", r.state, c), None => r.state.clone() };
                    label(&mut h, font, &line, 50.0, 389.0, 540.0, 13.0, cream, true, 1.0);
                    if !r.note.is_empty() { label(&mut h, font, &r.note, 50.0, 403.0, 540.0, 11.0, dim, true, 1.0); }
                }
            }
            hint_bar(&mut h, font, &hint(0x49b, "~A Confirm  ~V Change  ~B Back"), 50.0, 419.0, cream);
            quad640(&mut h, 0x0300_016d, 434.0, 38.0, 156.0, 43.0, [0.0, 0.0, 256.0, 128.0], gs(0x7f7f7f, 0xff));
            // net-match-host's message box now draws with the general notice at the end of the
            // overlay (fe.net_notice) — dismissable with Enter/Esc on any page.
        }
        // The MP wheels with the codename wheel's layout [L pages 0x40000012 (header 0x2c4 Scenario Options),
        // 0x40000027 / 0x4000003f (header 0x294 Multiplayer Bot Setup); hint 0x218; PCSX2 m55, m56, m57, m61, m63].
        Page::MpOptions | Page::MpBots | Page::MpBotChoose => {
            let (hdr, n, cur) = match fe.page {
                Page::MpOptions => (0x2c4, MP_OPTIONS_ROWS.len(), fe.mp_options_row),
                Page::MpBots => (0x294, MP_BOTS_ROWS.len(), fe.mp_bots_row),
                _ => (0x294, MP_CHARACTERS.len(), fe.mp_bot_char),
            };
            let cur = cur.min(n - 1);
            // Scenario Options' header control is authored one unit higher (y 39) [D page 0x40000012].
            page_header_y(&mut h, hfont, &bind(hdr), if fe.page == Page::MpOptions { 39 } else { HEADER_RECT.1 });
            panel(&mut h);
            let c = if fe.mp_row_locked(cur) { gs(0x7f7f7f, 0x60) } else { gs(0x7f7f7f, 0xff) };
            emblem_col(&mut h, fe.mp_row_preview(cur), 0x0300_00bf, c, c);
            let page = fe.page;
            // The wheels' rows: the bots list's rows 1-4 read "Setup Bot N" (PCSX2 m57); the others the getters' labels.
            let name = |r: usize| -> String {
                match page {
                    Page::MpOptions => bind(MP_OPTIONS_ROWS[r].1),
                    Page::MpBotChoose => bind(MP_CHARACTERS[r].1),
                    _ => bind(MP_BOTS_ROWS[r].1),
                }
            };
            wheel_at(&mut h, font, n, cur, name, |r| fe.mp_row_locked(r), cream);
            let desc = match fe.page {
                // [PCSX2 m57/m63: "Playing : No" / "Playing : Yes" for the slot's enabled byte]
                Page::MpBots if cur > 0 => format!("{} : {}", bind(0x295), bind(if fe.mp_bots[cur - 1].enabled { 0x181 } else { 0x182 })),
                Page::MpBots => String::new(),
                // [PCSX2 m61: the character's description, then "Team : Phoenix" (the preset's side)]
                Page::MpBotChoose => format!("{}\n{} : {}", bind(fe.mp_row_desc(cur)), "Team", bind(if MP_CHARACTER_SIDE_MI6[cur] { 0x1c8 } else { 0x1c7 })),
                _ => bind(fe.mp_row_desc(cur)),
            };
            let lines: Vec<String> = desc.split('\n').flat_map(|p| wrap_px(p, font, mx(505.0))).collect();
            let nl = lines.len().min(4) as f32;
            for (i, line) in lines.iter().take(4).enumerate() {
                // The description plate's lines at pitch 28 (PCSX2 m56/m61, like the other wheel pages' desc_block).
                let mid = 366.0 + (i as f32 - (nl - 1.0) / 2.0) * 28.0;
                centred(&mut h, font, -2, line, mx(320.0), my(mid + 6.0), bright, true, 1.0);
            }
            hint_bar(&mut h, font, &hint(0x218, "~A Select  ~V Scroll  ~B Back"), 50.0, 419.0, cream);
            logo_stamp(&mut h);
        }
        // The MP value-list pages [L pages 0x40000014 Game Rules (header 0x19b), 0x40000017 Player Mods (0x19d),
        // 0x40000028 Enviro-Mods (0x19e), 0x4000002c Bot Setup (0x294); hint 0x217; labels at x 54, values centred on
        // the value controls, the description plate (50,355,540×40); the value labels per row from the handlers
        // (P_MPRULES 0x20f790, P_MPPLAYERMODS 0x2104d0, P_MPENVIROMODS 0x210030, P_MPBOTSETUP 0x211270); PCSX2
        // m58-m60, m62].
        Page::MpRules | Page::MpPlayerMods | Page::MpEnviroMods | Page::MpBotSetup => {
            let onoff = |v: bool| bind(if v { 0x1b7 } else { 0x1b6 });
            let num = |v: i32| v.to_string();
            // (label, value text, row y, control, value)
            let rows: Vec<(u32, String, f32, u32, i32)> = match fe.page {
                Page::MpRules => {
                    let t = fe.mp_time_limit;
                    vec![(0x156, if t < 0 { bind(0x3ca) } else { num(t) }, 191.0, 0x1000_0008, t),
                         (if fe.mp_rules_lives() { 0x3d3 } else { 0x24c }, num(fe.mp_frag_limit), 223.0, 0x1000_00f6, fe.mp_frag_limit)]
                }
                Page::MpPlayerMods => {
                    const SETS: [u32; 11] = [0x1a0, 0x1a2, 0x1a4, 0x1a6, 0x1a8, 0x24f, 0x3db, 0x3dc, 0x3dd, 0x3de, 0x1b2];
                    vec![(0x1ae, onoff(fe.mp_friendly_fire != 0), 143.0, 0x1000_0081, fe.mp_friendly_fire as i32),
                         (0x24d, bind(SETS[(fe.mp_weapon_set as usize).min(10)]), 175.0, 0x1000_0084, fe.mp_weapon_set as i32),
                         (0x1ac, onoff(fe.mp_player_mods[0] != 0), 207.0, 0x1000_0080, fe.mp_player_mods[0] as i32),
                         (0x24e, onoff(fe.mp_player_mods[1] != 0), 239.0, 0x1000_008c, fe.mp_player_mods[1] as i32),
                         (0x1e5, onoff(fe.mp_radar != 0), 271.0, 0x1000_008d, fe.mp_radar as i32)]
                }
                Page::MpEnviroMods => {
                    let e = fe.mp_envmods;
                    // mp-enviro-mods-apply: the rows' value text is the one decompile-derived
                    // node list — `mp_enviro_value_label` (P_MPENVIROMODS 0x210030's msg-0x10
                    // binds [M]) — not a second copy here. Row 2 (the locked Explosive-Scenery
                    // row) binds by the unlock flag [M 0x210030:35-44]: a locked row shows the
                    // single Locked item (0x1000076 at node 0x10) whatever the stored value,
                    // and an unlocked row with the stale 0x10 shows the first-bound On node
                    // (the spin control's value 0x10 matches neither 0 nor 1) [S — the same
                    // display mp_defaults_setup pins on the label fn].
                    vec![(0x1af, bind(fe.mp_enviro_value_label(0)), 143.0, 0x1000_00a2, e[0] as i32),
                         (0x1ab, bind(fe.mp_enviro_value_label(1)), 177.0, 0x1000_009f, e[1] as i32),
                         (0x1aa, bind(fe.mp_enviro_value_label(2)), 209.0, 0x1000_019b, e[2] as i32),
                         (0x328, bind(fe.mp_enviro_value_label(3)), 241.0, 0x1000_0227, e[3] as i32),
                         (0x5b9, bind(fe.mp_enviro_value_label(4)), 273.0, 0x1000_0228, e[4] as i32)]
                }
                _ => {
                    let b = &fe.mp_bots[fe.mp_bot_slot.min(3)];
                    let pick = |v: i32, t: &[(i32, u32)]| t.iter().find(|x| x.0 == v).map_or(num(v), |x| bind(x.1));
                    vec![(0x295, bind(if b.enabled { 0x181 } else { 0x182 }), 85.0, 0x1000_0116, b.enabled as i32),
                         (0x247, pick(b.speed, &[(0, 0x23c), (1, 0x23d), (2, 0x23e)]), 117.0, 0x1000_018c, b.speed),
                         (0x232, pick(b.trait_id, &[(0, 0x100_02d0), (1, 0x233), (2, 0x234), (3, 0x235), (4, 0x24a), (5, 0x237), (6, 0x238), (7, 0x239), (8, 0x24b)]), 149.0, 0x1000_0195, b.trait_id),
                         (0x246, pick(b.aim, &[(2, 0x3bd), (3, 0x31b), (4, 0x31c)]), 181.0, 0x1000_0185, b.aim),
                         (0x15e, pick(b.skill, &[(8, 0x241), (5, 0x242), (3, 0x243), (1, 0x244)]), 213.0, 0x1000_0186, b.skill),
                         (0x1c6, num(b.hit_points), 245.0, 0x1000_0187, b.hit_points),
                         (0x23a, num(b.recovery1), 277.0, 0x1000_0188, b.recovery1),
                         (0x249, num(b.recovery2), 309.0, 0x1000_018a, b.recovery2)]
                }
            };
            let hdr = match fe.page { Page::MpRules => 0x19b, Page::MpPlayerMods => 0x19d, Page::MpEnviroMods => 0x19e, _ => 0x294 };
            page_header(&mut h, hfont, &bind(hdr));
            let on = gs(CREAM, 0xff);
            let off = gs(0x73330f, 0xc0);
            let cur = fe.cursor.min(rows.len() - 1);
            for (i, (lbl, val, y, _, _)) in rows.iter().enumerate() {
                let c = if i == cur { on } else { off };
                let mid = y + 8.0;
                left_text(&mut h, font, &bind(*lbl), mx(54.0), my(mid + 6.0), c, true, 1.3);
                centred(&mut h, font, -2, val, mx(457.0), my(mid + 6.0), c, true, 1.3);
                if i == cur {
                    // The value rows' arrows pulse with the menu alpha (PCSX2 11-19 Enviro-Mods: R 104..234 across samples
                    // [L audits/pulse-env-1119]; Bot Setup caught bright, Game Rules dim — phases of the same pulse).
                    for (cx, left) in [(357.0f32, true), (555.0, false)] { atlas_arrow_c(&mut h, cx, mid, left, cursor_pulse(fe)); }
                }
            }
            if let Some(&(_, _, _, ctrl, v)) = rows.get(cur) {
                if let Some(dl) = opt_desc(ctrl, v) {
                    let plate_mid = if fe.page == Page::MpBotSetup { 375.0 } else { 375.0 };
                    centred(&mut h, font, -2, &bind(dl), mx(320.0), my(plate_mid + 6.0), gs(CREAM, 0xff), true, 1.0);
                }
            }
            hint_bar(&mut h, font, &hint(0x217, "~A Confirm  ~V Scroll  ~H Change  ~B Back"), 50.0, 419.0, cream);
            logo_stamp(&mut h);
        }
        // The per-agent setup step [PCSX2 m52 Choose Team / m53 Choose Character / m54 Health Handicap]: the Join Game
        // page's four panels (the same page geometry as MpJoin, page 0x40000019's panels TEX 0x03000199), agent 1's
        // prompt (70,132), its 128×64 picture (117,150) and the pick with the arrows (70,215); the other agents' panels
        // stay empty (the game hides an unjoined agent's controls [M P_MPSETUP 0x20d7a8:73-78]). Until 2026-10-19 this
        // page drew nothing — no screen after selecting a map.
        Page::MpSetup => {
            page_header(&mut h, hfont, &bind(0x29e));
            let panels = fe.mp_setup_panels(lang);
            let spots = [(50.0f32, 103.0f32), (328.0, 103.0), (50.0, 253.0), (328.0, 253.0)];
            for (i, &(px, py)) in spots.iter().enumerate() {
                quad640(&mut h, 0x0300_0199, px, py, 262.0, 134.0, [0.0, 0.0, 256.0, 128.0], gs(0x7f7f7f, 0xff));
                label(&mut h, font, &bind(0x5f0 + i as u32), px + 20.0, py + 2.0, 226.0, 16.0, bright, true, 1.0);
                let p = &panels[i];
                if !p.joined || p.state == 0 { continue; }
                let (dx, dy) = (px - 50.0, py - 103.0);
                if i == 0 && (2..=4).contains(&fe.mp_setup_state) {
                    label(&mut h, font, &bind(fe.mp_setup_prompt_label()), 70.0 + dx, 132.0 + dy, 226.0, 16.0, cream, true, 1.0);
                    // The picture control (117,150,128×64): the team emblems and the handicap cross are 128×64
                    // images; a character's preview is the 128×128 ring art, its middle band shown.
                    let tex = fe.mp_setup_image();
                    let uv = if fe.mp_setup_state == 3 { [0.0, 32.0, 128.0, 96.0] } else { [0.0, 0.0, 128.0, 64.0] };
                    quad640(&mut h, tex, 117.0 + dx, 150.0 + dy, 128.0, 64.0, uv, gs(0x7f7f7f, 0xff));
                    label(&mut h, font, &fe.mp_setup_value_text(lang), 70.0 + dx, 215.0 + dy, 226.0, 16.0, cream, true, 1.0);
                    for (cx, left) in [(80.0f32 + dx, true), (284.0 + dx, false)] { atlas_arrow(&mut h, cx, 223.0 + dy, left); }
                } else {
                    // A finished agent (or another joined one): its choice, centred in the panel.
                    label(&mut h, font, &p.pick, 70.0 + dx, 160.0 + dy, 226.0, 16.0, cream, true, 1.0);
                }
            }
            hint_bar(&mut h, font, "~A Confirm  ~H Change  ~B Back", 50.0, 419.0, cream);
            logo_stamp(&mut h);
        }
        // The match summary "Start" [PCSX2 m65; the content per P_MPCONFIRM 0x20ec00's 0x4c arm via
        // `mp_confirm_summary`]: the settings band (50..590, 82..158) with map/scenario/weapon set on the left and
        // points/duration/friendly fire right-aligned; the blue column (50..317) and the red one (324..591), 167..412,
        // each a header bar with the team name, the humans' rows (portrait, name, handicap) and the "AI Bots" bar with
        // the bots' portraits under it. A free-for-all fills the blue column only. Positions from m65 (the 640-space
        // mapping the Join Game panels pin: x = (px − 307.5)/2.15, y = (py − 18.6)/2.15).
        Page::MpConfirm => {
            let s = fe.mp_confirm_summary(lang);
            page_header(&mut h, hfont, &bind(0x173));
            let right_text = |h: &mut Hud, s: &str, xr: f32, y: f32| {
                let (placed, _) = font.layout(s, 0.0, 0.0);
                let w = placed.last().map_or(0.0, |p| p.x + font.glyphs[p.glyph].w as f32) * 1.3;
                left_text(h, font, s, mx(xr) - w, my(y), cream, true, 1.3);
            };
            // The page's own plates, SET 7 boxes and title bars, back to front (crate::fe_pages::SUMMARY_PLATES):
            // drawn first, behind the portraits and text.
            draw_page_elems(&mut h, &crate::fe_pages::summary_plate_elems(s.team_game), [hfont, font, mfont.unwrap_or(font)], textures);
            let r = &s.rows;
            let colon = |l: u32, v: String| format!("{} : {}", bind(l), v);
            left_text(&mut h, font, &colon(r.map_label, bind(r.map_name_label)), mx(60.0), my(101.0), cream, true, 1.3);
            left_text(&mut h, font, &colon(r.scenario_label, bind(r.scenario_name_label)), mx(60.0), my(124.0), cream, true, 1.3);
            left_text(&mut h, font, &colon(0x24d, bind(r.weapon_label)), mx(60.0), my(147.0), cream, true, 1.3);
            // The PCSX2 m65 order: 0x10000230 (the time row, label 0x3d8 [M :273-279]) on top, then 0x10000231 (the points
            // row, 0x3d6), then friendly fire. Which value each label carries is open (m65 has both at 10) — a PCSX2
            // capture with different limits settles it (queued 2026-10-19).
            for (row, y) in [(&r.time_row, 101.0f32), (&r.points_row, 124.0), (&r.friendly_fire_row, 147.0)] {
                right_text(&mut h, &row.replace(": ", " : "), 579.0, y);
            }
            // The two columns.
            let cols = [(50.0f32, 317.0f32, true), (324.0, 591.0, false)];
            for &(x0, x1, blue) in &cols {
                if !blue && !s.team_game { continue; }
                let title = if s.team_game { bind(if blue { 0x1c8 } else { 0x1c7 }) } else { bind(s.header_label) };
                centred(&mut h, font, -2, &title, mx((x0 + x1) / 2.0), my(186.0), cream, true, 1.5);
                for (k, a) in s.humans.iter().filter(|a| a.blue == blue).enumerate() {
                    let y = 195.0 + k as f32 * 40.0;
                    if a.portrait != 0 { quad640(&mut h, a.portrait, x0 + 5.0, y, 40.0, 37.0, [32.0, 0.0, 96.0, 64.0], gs(0x7f7f7f, 0xff)); }
                    left_text(&mut h, font, &a.name, mx(x0 + 54.0), my(y + 24.0), cream, true, 1.4);
                    let hc = if a.handicap < 0 { a.handicap.to_string() } else { format!("+{}", a.handicap) };
                    right_text(&mut h, &hc, x1 - 14.0, y + 24.0);
                }
                centred(&mut h, font, -2, &bind(0x1ad), mx((x0 + x1) / 2.0), my(377.0), cream, true, 1.5);
                let bots = if blue { &s.bot_portraits_blue } else { &s.bot_portraits_red };
                for (k, &tex) in bots.iter().enumerate().take(10) {
                    if tex != 0 { quad640(&mut h, tex, x0 + 4.0 + k as f32 * 26.0, 384.0, 24.0, 24.0, [32.0, 0.0, 96.0, 64.0], gs(0x7f7f7f, 0xff)); }
                }
            }
            hint_bar(&mut h, font, "~A Start Game  ~B Back", 50.0, 419.0, cream);
            logo_stamp(&mut h);
        }
        // mp-lobby-one-screen: the one screen (the draw over the model's getters
        // [S docs/systems/net-online-lobby.md §6]): the settings column on the panel's left, the
        // players on its right, the internet line + join code in the band under the panel. The
        // look is the couch MP pages' (the header face, the 0x030000b3 panel, cream rows, the
        // bright focus, dim read-only rows).
        Page::MpOnlineLobby => {
            page_header(&mut h, hfont, "Online Lobby");
            // Dark plates behind the two columns (the couch pages' ring panel art sat behind the
            // text and swallowed it).
            let plate = |h: &mut Hud, x: f32, y: f32, w: f32, hh: f32| {
                let c = [0.02, 0.02, 0.03, 0.62];
                let (a, b) = (h.ndc(Anchor::Centre, mx(x), my(y)), h.ndc(Anchor::Centre, mx(x + w), my(y + hh)));
                let p = |q: [f32; 2]| HudVertex { p: q, uv: [0.0, 0.0], c };
                h.ndc_solid(-1, [p([a[0], a[1]]), p([b[0], a[1]]), p([b[0], b[1]]), p([a[0], a[1]]), p([b[0], b[1]]), p([a[0], b[1]])], c);
            };
            plate(&mut h, 56.0, 64.0, 296.0, 284.0);
            plate(&mut h, 358.0, 64.0, 272.0, 200.0);
            let bind = |id: u32| lang.and_then(|l| l.bind(id)).map(str::to_string).unwrap_or_default();
            let mut one = fe.mp_one.clone();
            // An Off bot's Skill row carries no value — drop such empty, disabled rows (clutter in the list).
            let rows: Vec<_> = one.rows().into_iter().filter(|r| r.focused || r.enabled || r.value_id != 0 || !r.value_text.is_empty()).collect();
            // Rows sharing a label (the five Enviro-Mods, the four bots' Bot/Skill pairs) number themselves.
            let names: Vec<String> = rows.iter().map(|r| if r.label_id != 0 { bind(r.label_id) } else { r.label_text.to_string() }).collect();
            let names: Vec<String> = names.iter().enumerate().map(|(k, n)| {
                let total = names.iter().filter(|x| *x == n).count();
                if total < 2 { return n.clone(); }
                let nth = names[..k].iter().filter(|x| *x == n).count() + 1;
                format!("{n} {nth}")
            }).collect();
            // The lobby keeps its text a constant size on screen (a small window scrolls instead —
            // the 16-player lobbies): `k` is the
            // page units per 720p unit, so a taller window fits more rows; a list that overflows its
            // column scrolls with the focus and draws a scroll bar [S].
            // Floor 0.8 (on a 1440p window at k 0.5 the rows were packed
            // tighter than the text): below it the lists scroll instead of shrinking.
            let k = (720.0 / fe.view_h.max(1.0)).clamp(0.8, 1.25);
            let scroll_bar = |h: &mut Hud, x: f32, y: f32, hh: f32, first: usize, vis: usize, total: usize| {
                if total <= vis || total == 0 { return; }
                plate(h, x, y, 3.0, hh);
                let th = (hh * vis as f32 / total as f32).max(8.0);
                let ty = y + (hh - th) * first as f32 / (total - vis) as f32;
                let c = [0.55, 0.50, 0.38, 0.9];
                let (a, b) = (h.ndc(Anchor::Centre, mx(x), my(ty)), h.ndc(Anchor::Centre, mx(x + 3.0), my(ty + th)));
                let p = |q: [f32; 2]| HudVertex { p: q, uv: [0.0, 0.0], c };
                h.ndc_solid(-1, [p([a[0], a[1]]), p([b[0], a[1]]), p([b[0], b[1]]), p([a[0], a[1]]), p([b[0], b[1]]), p([a[0], b[1]])], c);
            };
            // The settings column, scrolled to keep the focus in view.
            let (col_top, col_h) = (72.0f32, 272.0f32);
            let rh = 17.0 * k;
            let vis = ((col_h / rh) as usize).max(3);
            let focus = rows.iter().position(|r| r.focused).unwrap_or(0);
            let first = focus.saturating_sub(vis.saturating_sub(3)).min(rows.len().saturating_sub(vis));
            for (n, r) in rows.iter().enumerate().skip(first).take(vis) {
                let y = col_top + rh * (n - first) as f32;
                let name = names[n].clone();
                let value = if r.value_id != 0 { bind(r.value_id) } else { r.value_text.clone() };
                let col = if r.focused { bright } else if !r.enabled || !r.editable { dim } else { cream };
                // Name and value on ONE baseline (the value used to be centred in its own box, which drifted off the
                // name's line as k shrank — overlapping rows).
                let base = my(y + 11.0 * k);
                left_text(&mut h, font, &name, mx(66.0), base, col, true, 0.85 * k);
                if !value.is_empty() {
                    let shown = if r.focused && r.editable { format!("< {value} >") } else { value };
                    centred(&mut h, font, -2, &shown, mx(283.0), base, col, true, 0.85 * k);
                }
            }
            scroll_bar(&mut h, 346.0, col_top - 4.0, col_h, first, vis, rows.len());
            // The focused setting's own one-line description, as the couch pages show it (`opt_desc` by the couch
            // page's control id) — names like "enviromods" need their description.
            if let Some(r) = rows.get(focus) {
                use crate::mp_lobby::MpLobbyRowId as R;
                let m = &fe.mp_one;
                let cv: Option<(u32, i32)> = match r.id {
                    R::FriendlyFire => Some((0x1000_0081, m.friendly_fire as i32)),
                    R::WeaponSet => Some((0x1000_0084, m.weapon_set as i32)),
                    R::PlayerMod(0) => Some((0x1000_0080, m.player_mods[0] as i32)),
                    R::PlayerMod(_) => Some((0x1000_008c, m.player_mods[1] as i32)),
                    R::Radar => Some((0x1000_008d, m.radar as i32)),
                    R::Enviro(i) => Some(([0x1000_00a2, 0x1000_009f, 0x1000_019b, 0x1000_0227, 0x1000_0228][(i as usize).min(4)], m.envmods[(i as usize).min(4)] as i32)),
                    _ => None,
                };
                if let Some(text) = cv.and_then(|(c, v)| opt_desc(c, v)).map(bind).filter(|s| !s.is_empty()) {
                    for (n, line) in wrap_px(&text, font, mx(560.0)).iter().take(2).enumerate() {
                        centred(&mut h, font, -2, line, mx(320.0), my(362.0 + n as f32 * 13.0), cream, true, 0.9);
                    }
                }
            }
            // The players column.
            left_text(&mut h, font, "Players", mx(366.0), my(70.0), cream, true, 0.95);
            let team_game = fe.mp_one.team_game();
            // The players list: as many as fit at the constant text size; it follows a focused
            // Player row (own-row edits) and scrolls with a bar when the lobby is bigger [S].
            // 16-player lobbies: one line per JOINED player (name, team, ready, ping), the open slots
            // summed in one line under them; the list scrolls with a bar when it overflows [S].
            let (pl_top, pl_h) = (90.0f32, 150.0f32);
            let ph = 17.0 * k;
            let joined: Vec<usize> = (0..fe.mp_one.players.len()).filter(|&i| fe.mp_one.players[i].joined).collect();
            let open = fe.mp_one.players.len() - joined.len();
            let lines = joined.len() + usize::from(open > 0);
            let pvis = ((pl_h / ph) as usize).max(1);
            let pfocus_slot = rows.get(focus).and_then(|r| if let crate::mp_lobby::MpLobbyRowId::Player(i) | crate::mp_lobby::MpLobbyRowId::PlayerTeam(i) = r.id { Some(i) } else { None })
                .unwrap_or(fe.mp_one.own_slot);
            let pfocus = joined.iter().position(|&i| i == pfocus_slot).unwrap_or(0);
            let pfirst = pfocus.saturating_sub(pvis.saturating_sub(1)).min(lines.saturating_sub(pvis));
            scroll_bar(&mut h, 624.0, pl_top - 6.0, pl_h, pfirst, pvis, lines);
            for (n, &i) in joined.iter().enumerate().skip(pfirst).take(pvis) {
                let pl = &fe.mp_one.players[i];
                let y = pl_top + ph * (n - pfirst) as f32;
                let col = if pl.ready { cream } else { dim };
                left_text(&mut h, font, &format!("{}  {}", i + 1, pl.codename), mx(366.0), my(y), col, true, 0.85 * k);
                let mut info = Vec::new();
                // Each player's character on its line (the preview shows the focused one).
                info.push(bind(MP_CHARACTERS[(pl.character as usize).min(MP_CHARACTERS.len() - 1)].1));
                if team_game { info.push(if pl.team == 1 { "MI6".to_string() } else { "Phoenix".to_string() }); }
                info.push(if pl.ready { "Ready".to_string() } else { "Not ready".to_string() });
                if i != 0 || !fe.mp_hosting { info.push(format!("{} ms", pl.ping_ms)); }
                left_text(&mut h, font, &info.join("  "), mx(500.0), my(y), dim, true, 0.75 * k);
            }
            if open > 0 && lines - 1 >= pfirst && lines - 1 < pfirst + pvis {
                let y = pl_top + ph * (lines - 1 - pfirst) as f32;
                let s = if open == 1 { "1 open slot".to_string() } else { format!("{open} open slots") };
                left_text(&mut h, font, &s, mx(366.0), my(y), dim, true, 0.8 * k);
            }
            let start_line = if fe.mp_hosting {
                if fe.mp_lobby_start_enabled() { "Everyone is ready - Start the match" } else { "Waiting for every player to be ready" }
            } else { "The host starts the match" };
            left_text(&mut h, font, start_line, mx(366.0), my(250.0), if fe.mp_lobby_start_enabled() { bright } else { dim }, true, 0.8);
            // The chosen map's picture:
            // the Select Map wheel's own preview texture [the MP_MAP_ROWS preview ids], disc-masked
            // like that page's emblem, under the players column.
            // mp-lobby-settings: the character preview beside it (each player picks
            // their own character from their row) — the Bot Choose wheel's
            // own portrait [MP_CHARACTERS +0x00, the same textures], for the focused player row
            // (else this machine's own row), or the focused bot row's character [S layout].
            if let Some(row) = MP_MAP_ROWS.iter().find(|r| r.3 == fe.mp_one.level) {
                circle_clipped_quad(&mut h, row.0, 372.0, 256.0, 80.0, 80.0, [0.0, 0.0, 128.0, 128.0], gs(0x7f7f7f, 0xff));
                centred(&mut h, font, -2, &bind(row.1), mx(412.0), my(344.0), cream, true, 0.8);
            }
            let focused_id = rows.get(focus).map(|r| (r.id, r.editable));
            let (pv_char, pv_who, pv_edit) = match focused_id {
                Some((crate::mp_lobby::MpLobbyRowId::Bot(i) | crate::mp_lobby::MpLobbyRowId::BotSkill(i), _)) if fe.mp_one.bots[i].enabled =>
                    (fe.mp_one.bots[i].character, format!("Bot {}", i + 1), false),
                Some((crate::mp_lobby::MpLobbyRowId::Player(i) | crate::mp_lobby::MpLobbyRowId::PlayerTeam(i), ed)) =>
                    (fe.mp_one.players[i].character, fe.mp_one.players[i].codename.clone(), ed),
                _ => {
                    let me = &fe.mp_one.players[fe.mp_one.own_slot.min(fe.mp_one.players.len() - 1)];
                    (me.character, me.codename.clone(), false)
                }
            };
            let ch = MP_CHARACTERS[(pv_char as usize).min(MP_CHARACTERS.len() - 1)];
            circle_clipped_quad(&mut h, ch.0, 468.0, 256.0, 80.0, 80.0, [0.0, 0.0, 128.0, 128.0], gs(0x7f7f7f, 0xff));
            centred(&mut h, font, -2, &bind(ch.1), mx(508.0), my(344.0), cream, true, 0.8);
            left_text(&mut h, font, &pv_who, mx(554.0), my(276.0), cream, true, 0.75);
            if pv_edit { left_text(&mut h, font, "< > character", mx(554.0), my(294.0), bright, true, 0.7); }
            // The internet band (net-p2p): the state, the join code (Ctrl+C), the small print.
            if let Some(r) = fe.mp_session.as_ref().and_then(|s| s.reach()) {
                let line = match &r.code { Some(c) => format!("{}    Code: {}  (Ctrl+C)", r.state, c), None => r.state.clone() };
                if !line.is_empty() { label(&mut h, font, &line, 50.0, 356.0, 540.0, 13.0, cream, true, 0.9); }
                if !r.note.is_empty() { label(&mut h, font, &r.note, 50.0, 374.0, 540.0, 11.0, dim, true, 0.8); }
                if let Some(mine) = &r.my_code { label(&mut h, font, &format!("Your code: {mine}  (Ctrl+C)"), 50.0, 390.0, 540.0, 11.0, dim, true, 0.8); }
            }
            hint_bar(&mut h, font, &hint(0x217, "~A Confirm  ~V Scroll  ~H Change  ~B Back"), 50.0, 419.0, cream);
        }
        // The debriefing [L the menu-def page 0x40000033 (mp-debriefing.md §4): header (50,40,376×17)
        // 0x151; the column titles (120×16) x=52 at y 183/217/250/284/318 = Agent/Points/Victories/
        // Deaths/TOTAL; the four slot panels x 176/280/384/488 (the portrait 81×81 at y=102, the name
        // 100×16 at y=183, the values 78×16 at 217/250/284/318, the rank caption 72×17 over the
        // portrait, the placeholder portrait texes 0x0300015d/c/56/6b); the result plate
        // (176,355,408×52) + line (178,369,405×24); the hint (50,419) 0x2c1; the logo (434,38,156×43)
        // TEX 0x0300016d. The rows/result come from `MpMatch::debriefing` through the getters
        // (mp-debriefing-data2); the small-table portraits draw [0,0,128,128] like the join page's.]
        Page::MpDebriefing => {
            // mp-hud-real: the header in the header face, left-aligned at the control's x 50
            // (PCSX2 debriefing 2026-10-18: "Debriefing" bold italic at the top-left, like every
            // page header) — it was font 2 centred.
            page_header(&mut h, hfont, &hint(MP_DEBRIEFING_HEADER, "Debriefing"));
            if textures.iter().any(|(hash, _)| *hash == 0x0300_016d) {
                quad640(&mut h, 0x0300_016d, 434.0, 38.0, 156.0, 43.0, [0.0, 0.0, 256.0, 128.0], gs(0x7f7f7f, 0xff));
            }
            const COL_YS: [f32; 5] = [183.0, 217.0, 250.0, 284.0, 318.0];
            // More than the game's 4 columns (16-player matches): a ranked table, one line per
            // participant, sized so every line fits above the result plate [S port layout].
            let all_rows = fe.mp_debriefing.as_ref().map_or(0, |b| b.rows.len());
            // The frame buttons [D page 0x40000033: SET 7 — the four participant columns 0x1000015d and
            // the result box]: a column's box stands only for a participant [M P_MPDEBRIEFING
            // 0x212198:148-150, :206-207]; the ranked table (more than four) shows none.
            // Drawn first: the boxes sit behind the portraits and text (layer 0x1a against their 0x19).
            let cols = if all_rows > 4 { 0 } else { fe.mp_debriefing_rows().len() };
            draw_page_elems(&mut h, &crate::fe_pages::debrief_frame_elems(cols), [hfont, font, mfont.unwrap_or(font)], textures);
            if all_rows > 4 {
                let board = fe.mp_debriefing.as_ref().unwrap();
                let (top, avail) = (112.0f32, 232.0f32);
                let rh = (avail / all_rows as f32).min(18.0);
                let s = (rh / 16.0).clamp(0.6, 1.0);
                let xs = [60.0f32, 170.0, 330.0, 400.0, 470.0, 540.0];
                centred(&mut h, font, -2, "Rank", mx(xs[0] + 20.0), my(top - 14.0), bright, true, 0.9);
                for (c, id) in MP_DEBRIEFING_COLS.iter().enumerate() {
                    let x = if c == 0 { xs[1] + 40.0 } else { xs[c + 1] + 20.0 };
                    centred(&mut h, font, -2, &bind(*id), mx(x), my(top - 14.0), bright, true, 0.9);
                }
                for (n, row) in board.rows.iter().enumerate() {
                    let y = top + rh * n as f32 + rh * 0.5;
                    let rank = row.rank as usize;
                    let rank_txt = if rank < 4 { bind(nf_game::mp::debrief::RANK_LABELS[rank]) } else {
                        let r = rank + 1;
                        format!("{r}{}", match (r % 10, r % 100) { (1, x) if x != 11 => "st", (2, x) if x != 12 => "nd", (3, x) if x != 13 => "rd", _ => "th" })
                    };
                    let nm = match &row.name {
                        nf_game::mp::debrief::MpDebriefName::Human(s) => s.clone(),
                        nf_game::mp::debrief::MpDebriefName::Bot(ch) => nf_game::mp::MpMatch::bot_short_name_label(*ch)
                            .map(|l| bind(l)).filter(|s| !s.is_empty()).unwrap_or_else(|| "Bot".into()),
                    };
                    let col = if n == 0 { bright } else { cream };
                    centred(&mut h, font, -2, &rank_txt, mx(xs[0] + 20.0), my(y), col, true, s);
                    left_text(&mut h, font, &nm, mx(xs[1]), my(y), col, true, s);
                    for (c, v) in [row.points, row.victories, row.deaths, row.total].iter().enumerate() {
                        centred(&mut h, font, -2, &v.to_string(), mx(xs[c + 2] + 20.0), my(y), cream, false, s);
                    }
                }
            } else {
            // mp-hud-real: the controls' own rects [L the menu-def page 0x40000033, re-dumped
            // 2026-10-18 through `nf_formats::menudef`]: the column titles left-aligned in
            // (52, y, 120×16); per shown slot i the panel box 0x1000015d (176+104i, 94, 96×253),
            // the portrait 0x10000157 (184+104i, 102, 81×81) with the uv msg 0x2d (32,0)+(64,64),
            // the rank caption 0x10000156 (187+104i, 103, 72×17) at the portrait's top-left, the
            // name 0x10000158 (174+104i, 183, 100×16) and the values (185+104i, y, 78×16)
            // centred in their boxes. The PCSX2 debriefing (2026-10-18, 1 human + 3 bots) shows
            // exactly this: dark panels behind each column, "1st" over the portrait's top-left.
            // The port had the portraits 8 units left, the captions centred above them, the
            // values 9 units left, the titles centred and no panels.
            for (i, id) in MP_DEBRIEFING_COLS.iter().enumerate() {
                left_text(&mut h, font, &bind(*id), mx(52.0), my(COL_YS[i] + 8.0 + 6.0), bright, true, 1.0);
            }
            const PORTRAIT_PLACEHOLDER: [u32; 4] = [0x0300_015d, 0x0300_015c, 0x0300_0156, 0x0300_016b];
            for (i, (rank, name, tex, points, victories, deaths, total)) in fe.mp_debriefing_rows().iter().enumerate() {
                let dx = i as f32 * 104.0;
                let ptex = if *tex != 0 { *tex } else { PORTRAIT_PLACEHOLDER[i] };
                tex_quad_or_plate(&mut h, textures, ptex, 184.0 + dx, 102.0, 81.0, 81.0, [32.0, 0.0, 64.0, 64.0], gs(0x7f7f7f, 0xff));
                left_text(&mut h, font, &bind(*rank), mx(187.0 + dx), my(103.0 + 8.5 + 6.0), bright, true, 1.0);
                let nm = match name {
                    nf_game::mp::debrief::MpDebriefName::Human(s) => s.clone(),
                    nf_game::mp::debrief::MpDebriefName::Bot(ch) => nf_game::mp::MpMatch::bot_short_name_label(*ch)
                        .map(|l| bind(l)).filter(|s| !s.is_empty()).unwrap_or_else(|| "Bot".into()),
                };
                centred(&mut h, font, -2, &nm, mx(174.0 + 50.0 + dx), my(183.0 + 8.0 + 6.0), bright, true, 1.0);
                for (j, v) in [points, victories, deaths, total].iter().enumerate() {
                    centred(&mut h, font, -2, &v.to_string(), mx(185.0 + 39.0 + dx), my(COL_YS[j + 1] + 8.0 + 6.0), cream, true, 1.0);
                }
            }
            }
            let (rl, mut rarg) = fe.mp_debriefing_result();
            // A bot winner has no codename in the settings: its name cell's caption stands in
            // (the line read "%s wins the match." when the Guard bot won the two-window match) [S].
            if rarg.is_empty() && rl == nf_game::mp::debrief::RESULT_WINS_LABEL {
                if let Some(nf_game::mp::debrief::MpDebriefName::Bot(ch)) = fe.mp_debriefing.as_ref().and_then(|b| b.rows.first()).map(|r| &r.name) {
                    rarg = nf_game::mp::MpMatch::bot_short_name_label(*ch).map(|l| bind(l)).filter(|s| !s.is_empty()).unwrap_or_else(|| "Bot".into());
                }
            }
            let line = if rarg.is_empty() { bind(rl) } else { bind(rl).replace("%s", &rarg) };
            centred(&mut h, font, -2, &line, mx(178.0 + 202.5), my(369.0 + 12.0), bright, true, 1.0);
            hint_bar(&mut h, font, &hint(MP_DEBRIEFING_HINT, "~A Continue  ~Y Replay"), 50.0, 419.0, cream);
            logo_stamp(&mut h);
        }
        Page::Start => {
            // The title [M menu-def page 0x40000009: the art control 0x10000196 (0,0,640,480) TEX
            // 0x03000074; the prompt control 0x100000fa (131,309,379×16) LBL 0x1c9, colours 0x7f621fff;
            // the legal plate 0x10000197 (50,332,540×108). The handler binds 0x10001eb to the prompt
            // [M 0x20a408] and 0x375 to the plate, flashing on the 240-frame cycle.]
            quad640(&mut h, 0x0300_0074, 0.0, 0.0, MW, MH, [0.0, 0.0, 512.0, 512.0], gs(0x7f7f7f, 0xff));
            if fe.press_start_on {
                centred(&mut h, font, -2, &bind(0x100_01eb), mx(320.5), my(326.0), gs(YELLOW, 0xff), true, 1.25); // PCSX2 m00: 266 units wide, middle y 320
            }
            let legal = bind(0x375);
            if !legal.is_empty() {
                // The legal text wraps inside its plate (50,332,540×108) and each line is centred in it
                // [L PCSX2 captures; the port's raw 92-column run went off
                // the right edge]. Wrap to the plate's pixel width, centre at the plate's centre x=320.
                // PCSX2 m00 (2026-10-15): lines up to ~482 units, middles from y 345 at pitch 18, full cream with shadow.
                for (i, line) in wrap_px(&legal, font, mx(490.0)).iter().take(6).enumerate() {
                    centred(&mut h, font, -3, line, mx(320.0), my(351.0 + i as f32 * 18.0), gs(CREAM, 0xff), true, 1.0);
                }
            }
        }
        Page::Main => {
            // The main menu [M menu-def page 0x40000002 (parsed 2026-10-14): rows 0x10000002/3/4
            // (167,262/294/326,306×28) LBL 0x28/0x149/0x14b, colours msg-0x1b 0x7d6d59ff (→0x645a49ff
            // — the SELECTED row's bright cream) / msg-0x1c 0x73330f80 (the dark orange the others
            // keep); the description plate 0x10000225 (103,357,434×42) LBL runtime-filled (Txt
            // 0x10000000/1/2), colour cream; the hint bar 0x10000001 (50,419,540×21) LBL 0x54e.
            // The page has NO static art control: the backdrop is its aux FMV 0x07330048 [L PAGE
            // record] — see the plate comment above.]
            for (i, &lbl) in MAIN_ITEMS.iter().enumerate() {
                let y = 262.0 + i as f32 * 32.0;
                // The rows draw in the header face, centred in their controls (PCSX2 07000048 main, 2026-10-15:
                // "NightFire" centred on x 320, middles at 279/311/343).
                let c = if i == fe.cursor { cream } else { gs(0x73330f, 0x80) };
                centred_tex(&mut h, hfont, 0x0300_0005, -2, &bind(lbl), mx(167.0 + 153.0), my(y + 14.0 + 3.0 + 6.0), c, true, 1.0);
            }
            // Wrapped inside its plate, the lines centred on y 379 at pitch 16 (PCSX2 m03/m05: one line at 379, two at
            // 371/387 breaking after "saved").
            let lines = wrap_px(&bind(MAIN_DESCS[fe.cursor.min(2)]), font, mx(380.0));
            let n = lines.len().min(3) as f32;
            for (i, line) in lines.iter().take(3).enumerate() {
                let mid = 379.0 + (i as f32 - (n - 1.0) / 2.0) * 16.0;
                centred(&mut h, font, -2, line, mx(320.0), my(mid + 6.0), cream, true, 1.0);
            }
            hint_bar(&mut h, font, &hint(0x54e, "~V Scroll  ~A Select"), 50.0, 419.0, cream);
            // No logo or stamp: the page's only art is its aux FMV.
        }
        Page::Codename => {
            // Select Codename [M menu-def page 0x40000025 (parsed 2026-10-14): header 0x10000001
            // (50,40,376×17) LBL 0x1f2; the panel 0x10000001 (50,53,590×295) TEX 0x030000b3; the
            // emblem 0x10000103 (ring TEX 0x030000bf) + 0x100001cc (preview, static TEX 0x030000b6)
            // (114,118,150×150); the five wheel rows 0x100000e4; the confirm plate 0x100001f2
            // (50,301,540×113); the hint bar (50,419) LBL 0x216. Runtime: Menu_UpdateCodenameWheel
            // 0x1f89f0:80-99 swaps the preview to 0x300013b (the create row) / 0x3000135 (the
            // default row) and binds the row's description 0x1000004 (create) / 0x1000003 (default)
            // [M].]
            page_header(&mut h, hfont, &bind(0x1f2));
            panel(&mut h);
            let preview = if fe.cursor == 0 { 0x0300_013b } else { 0x0300_0135 };
            emblem(&mut h, preview, 0x0300_00bf);
            wheel(&mut h, fe, font, lang, |fe, row| fe.row_label(lang, row), if fe.confirming_default_profile { dimmest } else { cream });
            // The row's description under the wheel [M 0x1f89f0's desc binds].
            // A saved codename's row binds 0x1000005 ("Select this custom profile ...") like the Codenames page
            // [M Menu_UpdateCodenameWheel's descriptions: create 0x1000004, default 0x1000003, a codename 0x1000005].
            let desc = bind([0x100_0004, 0x100_0003, 0x100_0005][fe.cursor.min(2)]);
            desc_block(&mut h, font, &desc, bright);
            // The confirm box: the game pops it for "Play without saving" [M C_SBNFCN 0x20b390:19-21
            // Menu_CreateOptionBox(0x10000bb, 9, 1, 1); the plate 0x100001f2].
            if fe.confirming_default_profile {
                confirm_box(&mut h, font, &bind(0x100_00bb), &hint(0x100_01d6, "Press ~A to continue or ~B to cancel."), bright);
            }
            // The box takes the footer's place (PCSX2 m07: no hint while it shows).
            if !fe.confirming_default_profile {
                hint_bar(&mut h, font, &hint(0x216, "~A Select  ~Y Create  ~V Scroll  ~B Back"), 50.0, 419.0, cream);
            }
            logo_stamp(&mut h);
        }
        Page::Difficulty => {
            // Select Difficulty [M menu-def page 0x40000023: header LBL 0x1f8 (50,40); panel TEX
            // 0x030000b3 (50,53,590×295); the emblems 0x100000be/0x10000104 (114,118,150×150) TEX
            // 0x030000a5/0x030000bf; the five wheel rows 0x100000e6 with the selected row's full
            // alpha and the neighbours' 0x80/0x40 [M the rows' msg-0x1b colours]; the description
            // plate 0x100001ee (50,301,540×113); the hint bar LBL 0x218.]
            page_header(&mut h, hfont, &bind(0x1f8));
            panel(&mut h);
            // The preview is per row [M C_SBNFDFCTY_Handler 0x216ca8 → Menu_UpdateWheel with the table 0x2df4c0; L
            // ee_snapshot: +0x00 = 0x030000a5/a6/a7].
            emblem(&mut h, [0x0300_00a5, 0x0300_00a6, 0x0300_00a7][fe.cursor.min(2)], 0x0300_00bf);
            wheel(&mut h, fe, font, lang, |_fe, row| bind(DIFFICULTIES[row.min(2)]), cream);
            // The description wraps inside its plate (50,301,540×113) [L PCSX2 captures:
            // the port's single line ran off the right edge].
            desc_block(&mut h, font, &bind(DIFFICULTY_DESCS[fe.cursor.min(2)]), bright);
            hint_bar(&mut h, font, &hint(0x218, "~A Select  ~V Scroll  ~B Back"), 50.0, 419.0, cream);
            logo_stamp(&mut h);
        }
        Page::MissionSelect => {
            // Single Player [M menu-def page 0x4000001c: header 0x10000029 (50,40) LBL 0x14c; the
            // panel TEX 0x030000b3; the emblem 0x10000020 (114,118,150×150) TEX = the ring-masked
            // preview UNDER 0x10000102 TEX 0x030000bf (the ring, f1 0x1c < the preview's 0x1d — the
            // ring draws on top); the five wheel rows 0x100000e3; the description plate 0x1000001f
            // (50,301,540×113); the hint bar LBL 0x218 (□ Dossier, Txt 0x208). The preview texture is
            // PER ROW: sp_level[cursor]+0x00 [M Menu_UpdateWheel 0x1f8388's msg 0x24 to 0x10000020].]
            page_header(&mut h, hfont, &bind(0x14c));
            panel(&mut h);
            let row = fe.cursor.min(CAMPAIGN.len() - 1);
            let (c, ring_c) = if fe.unlocked_row(row) { (gs(0x7f7f7f, 0xff), gs(0x7f7f7f, 0xff)) } else { (gs(0x7f7f7f, 0x60), gs(0x7f7f7f, 0x60)) }; // [M 0x1f8388: locked rows' 0x60606060 colour]
            emblem_col(&mut h, CAMPAIGN[row].0, 0x0300_00bf, c, ring_c);
            wheel_dim(&mut h, fe, font, lang, |_fe, row| bind(CAMPAIGN[row].1), |fe, row| !fe.unlocked_row(row), cream);
            // The description: +0x08 for an unlocked row, +0x14 for a locked one [M 0x1f8388], wrapped
            // inside the plate.
            let desc = if fe.unlocked_row(row) { bind(CAMPAIGN[row].2) } else { bind(LOCKED_DESC) };
            desc_block(&mut h, font, &desc, bright);
            hint_bar(&mut h, font, &hint(0x208, "~A Select  ~Y Dossier  ~V Scroll  ~B Back"), 50.0, 419.0, cream);
            logo_stamp(&mut h);
        }
        Page::Dossier => {
            // The Dossier [M menu-def page 0x4000002b (parsed 2026-10-14): header LBL 0x27f (50,40);
            // hint LBL 0x218; panel TEX 0x030000b3; the emblem 0x1000010a (preview TEX 0x030000c4)
            // UNDER 0x1000010b (ring TEX 0x030000bf); the five wheel rows 0x1000010d. The wheel's
            // rows + previews + descriptions come from the game's table 0x2dfcd0 [L ACTION.ELF .data
            // dump: {0x300019b, 0x280, 0x100000a}, {0x300019c, 0x281, 0x100000b}, {0x30000c4, 0x282,
            // 0x100000c}, {0x30000ee, 0x19c, 0x100000d}], walked by C_SBDOSSIER 0x216eb0:48-49 and
            // drawn by Menu_UpdateWheel 0x1f8388 (the per-row preview msg-0x24 + desc bind).]
            page_header(&mut h, hfont, &bind(0x27f));
            panel(&mut h);
            const DOSSIER_ROWS: [(u32, u32, u32); 4] = [
                (0x0300_019b, 0x280, 0x100_000a), (0x0300_019c, 0x281, 0x100_000b),
                (0x0300_00c4, 0x282, 0x100_000c), (0x0300_00ee, 0x19c, 0x100_000d)];
            let row = fe.cursor.min(3);
            emblem(&mut h, DOSSIER_ROWS[row].0, 0x0300_00bf);
            wheel(&mut h, fe, font, lang, |_fe, r| bind(DOSSIER_ROWS[r.min(3)].1), cream);
            desc_block(&mut h, font, &bind(DOSSIER_ROWS[row].2), bright);
            hint_bar(&mut h, font, &hint(0x218, "~A Select  ~V Scroll  ~B Back"), 50.0, 419.0, cream);
            logo_stamp(&mut h);
        }
        Page::Records => {
            // The Dossier's Records table [M menu-def PAGE 0x4000003a (parsed 2026-10-14): header
            // LBL 0x280 (50,40,376×17); hint LBL 0x49e (50,419,540×21); the mission list 0x10000174
            // (132,124,376×16) filled from sp_level by Menu_AddItemsToControl [M P_DSRECORDS
            // 0x217248:11-13]; the score rows: LBL 0x302 (83,169,248×25) + value 0x10000175
            // (375,169,185×16), LBL 0x165 (83,202,352×25) + value 0x10000177 (375,202,185×16),
            // LBL 0x305 (83,235,352×25) + value 0x10000178 (375,235,185×16); the medal image
            // 0x10000176 (435,282,128×64) TEX 0x0300013d + the medal label 0x100001f8 LBL 0x307
            // (76,306,240×16); the logo 0x0300016d. Per-row values are C_RBDSRECORDS 0x20bf00:79-92's
            // binds (the level's own high score / best / upgrades) — headless has no save data, so
            // the values draw as 0.]
            page_header(&mut h, hfont, &bind(0x280));
            // The three frame buttons [D page 0x4000003a: type 1, SET 0xc at (68,120,505×34), SET 7 at
            // (68,162,505×113) and (68,285,505×60)] draw their sprite sets (crate::fe_pages::FRAME_BUTTONS).
            draw_page_elems(&mut h, &crate::fe_pages::page_frame_elems(PAGE_RECORDS), [hfont, font, mfont.unwrap_or(font)], textures);
            let m = fe.cursor.min(CAMPAIGN.len() - 1);
            // The spinner 0x10000174 (132,124,376×16): the mission name centred, a yellow ◀ ▶ at its ends (PCSX2:
            // x 144 / 497) [M P_DSRECORDS 0x217248:11-13 fills it from sp_level].
            const REC_SCALE: f32 = 1.25; // the Records labels measure 1.25× the port's base face (PCSX2: "High Score" 120 units)
            // The spinner's name in the labels' cream 0x645a49 (PCSX2 11-19: (216,196,156), not white) [L audits/list2-1119].
            label(&mut h, font, &bind(CAMPAIGN[m].1), 132.0, 124.0, 376.0, 16.0, cream, true, REC_SCALE);
            for (cx, left) in [(144.0f32, true), (497.0, false)] { atlas_arrow_c(&mut h, cx, 133.0, left, SPINNER_ARROW); }
            // The rows [L LBL 0x302/0x165/0x305 at (83,169/202/235)] left-aligned, the values [L 0x10000175/177/178
            // (375,·,185×16)] right-aligned to x 560 (PCSX2 558).
            let (best, moments, bonuses) = fe.record_row(m);
            for ((id, y), v) in [(0x302u32, 169.0f32), (0x165, 202.0), (0x305, 235.0)].into_iter().zip([best, moments, bonuses]) {
                let yc = my(y + 12.5 + 6.0);
                h.text_scaled(Anchor::Centre, font, -2, &bind(id), mx(83.0), yc, false, cream, true, REC_SCALE);
                h.text_scaled(Anchor::Centre, font, -2, &v.to_string(), mx(560.0), yc, true, cream, true, REC_SCALE);
            }
            // The medal: shown only once earned [M C_RBDSRECORDS 0x20bf00:58-110 — the level's four bonus flags pick
            // 0x306/0x300013f (all four), 0x307/0x300013e (k1..k3), 0x308/0x3000140 (k1+k2) or 0x309/0x300013d (k1); none → both controls hidden].
            if let Some((lbl_id, tex)) = fe.record_medal(m) {
                quad640(&mut h, tex, 435.0, 282.0, 128.0, 64.0, [0.0, 0.0, 255.0, 127.0], gs(0x7f7f7f, 0xff));
                label(&mut h, font, &bind(lbl_id), 76.0, 306.0, 240.0, 16.0, cream, true, REC_SCALE);
            }
            hint_bar(&mut h, font, &hint(0x49e, "~V Change  ~B Back"), 50.0, 419.0, cream);
            // Only the logo [L 0x10000001 (434,38,156×43) TEX 0x0300016d] — this page has no ring stamp.
            quad640(&mut h, 0x0300_016d, 434.0, 38.0, 156.0, 43.0, [0.0, 0.0, 256.0, 128.0], gs(0x7f7f7f, 0xff));
        }
        Page::Rewards => {
            // The Dossier's Rewards table [M menu-def PAGE 0x4000003b (parsed 2026-10-15): header
            // LBL 0x281 (50,40,376×17); hint LBL 0x49e; the spinner 0x1000017a (132,93,376×16)
            // filled from sp_level [M P_DSREWARDS 0x2172c8:11-13]; the four stamp controls
            // 0x100001d6..d9 (76,130/202/274/346, 51×51) + captions 0x100001d2..d5 (137,147/219/291/
            // 363, 453×16) — runtime-filled by C_RBDSREWARDS 0x20c248 (texture msg 0x24 from
            // RewardsTable+0x30..+0x3c, caption msg 0x18 from +0x1c..+0x28, hidden until their
            // cumulative medal chain); the logo. The stamp UVs are the draw pass's to verify.]
            page_header(&mut h, hfont, &bind(0x281));
            // The five frame buttons [D page 0x4000003b: type 1, SET 7 — the spinner box (68,84,505×34)
            // and the reward rows 0x100001da..dd (68,121/193/265/337,505×69)]; every one stays shown
            // (C_RBDSREWARDS hides the stamps and captions, not the boxes [M 0x20c248]).
            draw_page_elems(&mut h, &crate::fe_pages::page_frame_elems(PAGE_REWARDS), [hfont, font, mfont.unwrap_or(font)], textures);
            let m = fe.cursor.min(CAMPAIGN.len() - 1);
            // The spinner's mission name at the Records size and its dim ◀ ▶ (PCSX2 11-19: the same face and
            // arrows as Records, arrows at x ~142 / 497) [L audits/list2-1119].
            label(&mut h, font, &bind(CAMPAIGN[m].1), 132.0, 93.0, 376.0, 16.0, cream, true, 1.25);
            for (cx, left) in [(144.0f32, true), (497.0, false)] { atlas_arrow_c(&mut h, cx, 101.0, left, SPINNER_ARROW); }
            for (i, (shown, cap, tex)) in fe.reward_rows(m).into_iter().enumerate() {
                if !shown { continue; }
                quad640(&mut h, tex, 76.0, 130.0 + i as f32 * 72.0, 51.0, 51.0, [0.0, 0.0, 128.0, 128.0], gs(0x7f7f7f, 0xff));
                label(&mut h, font, &bind(cap), 137.0, 147.0 + i as f32 * 72.0, 453.0, 16.0, bright, true, 1.0);
            }
            hint_bar(&mut h, font, &hint(0x49e, "~V Change  ~B Back"), 50.0, 419.0, cream);
            quad640(&mut h, 0x0300_016d, 434.0, 38.0, 156.0, 43.0, [0.0, 0.0, 256.0, 128.0], gs(0x7f7f7f, 0xff));
        }
        Page::Gadgets => {
            // The Dossier's Gadgets wheel [M menu-def PAGE 0x4000003c (parsed 2026-10-15): header
            // LBL 0x282; hint 0x49f; panel TEX 0x030000b3 (50,53,590×295); the preview 0x1000016c
            // (114,118,150×150) f1 0x1d UNDER the ring 0x1000016d f1 0x1c TEX 0x030000bf; the five
            // wheel rows 0x1000016a; the description plate 0x1000016b (50,301,540×113). The rows,
            // preview and description come from ds_gadgets 0x2e0150 [L ee_start_05.bin] via
            // Menu_UpdateWheel 0x1f8388 + the upgrade caption compose of C_SBDSGTSCROLL 0x20bcc0.]
            page_header(&mut h, hfont, &bind(0x282));
            panel(&mut h);
            let row = fe.cursor.min(GADGETS_TABLE.len() - 1);
            let (preview, _name, desc, cap, unlocked) = fe.gadget_row(row);
            emblem_col(&mut h, preview, 0x0300_00bf, if unlocked { cream } else { gs(0x7f7f7f, 0x60) }, cream); // [M 0x1f8388's locked 0x60606060]
            wheel(&mut h, fe, font, lang, |_fe, r| bind(GADGETS_TABLE[r.min(GADGETS_TABLE.len() - 1)].1), cream);
            let mut text = bind(desc);
            if let Some(c) = cap { text.push('\n'); text.push_str(&bind(c)); }   // [M "%s\n%s" 0x30d358]
            desc_block(&mut h, font, &text, bright);
            hint_bar(&mut h, font, &hint(0x49f, "~V Scroll  ~B Back"), 50.0, 419.0, cream);
            logo_stamp(&mut h);
        }
        Page::Weapons => {
            // The Dossier's Weapons wheel [M menu-def PAGE 0x4000003d (parsed 2026-10-15): header
            // LBL 0x19c; hint 0x49f; the ring 0x1000016e f1 0x1c TEX 0x030000bf with the preview
            // 0x10000170 f1 0x1d UNDER it; the five wheel rows 0x10000171; the description plate
            // 0x10000172 (50,301,540×113). Rows from ds_weapons 0x2dfec8 [L ee_start_05.bin]; row 0
            // is the overview P_DSWEAPONS 0x217038 rewrites per the watch's upgrade level.]
            page_header(&mut h, hfont, &bind(0x19c));
            panel(&mut h);
            let row = fe.cursor.min(WEAPONS_TABLE.len() - 1);
            let (preview, _name, desc, cap, unlocked) = fe.weapon_row(row);
            emblem_col(&mut h, preview, 0x0300_00bf, if unlocked { cream } else { gs(0x7f7f7f, 0x60) }, cream);
            wheel(&mut h, fe, font, lang, |fe, r| bind(fe.weapon_row(r.min(WEAPONS_TABLE.len() - 1)).1), cream);
            let mut text = bind(desc);
            if let Some(c) = cap { text.push('\n'); text.push_str(&bind(c)); }
            desc_block(&mut h, font, &text, bright);
            hint_bar(&mut h, font, &hint(0x49f, "~V Scroll  ~B Back"), 50.0, 419.0, cream);
            logo_stamp(&mut h);
        }
        Page::Options => { page_rows(&mut h, fe, font, "OPTIONS", dim, bright); }
        // net-online-lobby: the port-only online pages — the stand-in draw below is NOT the
        // task's layout (no drawing in this task's scope): it lists the same getters the draw
        // code replaces, so the pages are never blank [S docs/systems/net-online-lobby.md §2].
        // The port-only mode page (local / host online / join online) in the game's page frame:
        // the Difficulty page's header, panel, row wheel, description plate and hint bar
        // (menu-def page 0x40000023's layout), so it reads as one of the game's own pages.
        Page::MpMode => {
            page_header(&mut h, hfont, "Multiplayer");
            panel(&mut h);
            wheel(&mut h, fe, font, lang, |fe, row| fe.row_label(None, row), cream);
            let desc = ["Play split screen and against bots on this PC.",
                "Host a match that players can join over the internet.",
                "Join a match hosted over the internet."][fe.cursor.min(2)];
            desc_block(&mut h, font, desc, bright);
            hint_bar(&mut h, font, &hint(0x218, "~A Select  ~V Scroll  ~B Back"), 50.0, 419.0, cream);
            logo_stamp(&mut h);
        }
        Page::MpHost | Page::MpNetJoin | Page::MpLobby => {
            page_rows(&mut h, fe, font, match fe.page { Page::MpHost => "HOST ONLINE", Page::MpNetJoin => "JOIN ONLINE", _ => "LOBBY" }, dim, bright);
            let mut y = 250.0f32;
            match fe.page {
                Page::MpHost => {
                    let editing = fe.cursor == 0 && !fe.mp_hosting;
                    let port = if fe.mp_net_port == 0 { String::new() } else { fe.mp_net_port.to_string() };
                    label(&mut h, font, &format!("Port  {}{}", port, if editing { "_" } else { "" }), 200.0, y, 240.0, 18.0, bright, true, 1.0);
                    // The address a friend on the same network types into Join Online: this PC's
                    // LAN address and the port. Over the internet the lobby shows a join code once
                    // listening (net-p2p: UPnP / NAT-PMP open the port, else STUN + punching).
                    let ip = local_ip().unwrap_or_else(|| "this PC's IP".into());
                    label(&mut h, font, &format!("Same network:  {}:{}", ip, fe.mp_net_port), 200.0, y + 30.0, 240.0, 14.0, dim, true, 1.0);
                    label(&mut h, font, "Internet: a join code shows in the lobby", 200.0, y + 50.0, 240.0, 14.0, dim, true, 1.0);
                }
                Page::MpNetJoin => {
                    let shown = if fe.mp_net_addr.is_empty() { "IP:PORT or JOIN CODE" } else { &fe.mp_net_addr };
                    label(&mut h, font, shown, 200.0, y, 240.0, 18.0, if fe.cursor == 0 { bright } else { dim }, true, 1.0);
                    // net-lobby-list: the LAN's lobbies under the address row (▲▼ + ✕ joins).
                    if !matches!(fe.mp_net_state, MpNetState::Dialing | MpNetState::Joining) {
                        if fe.mp_lobby_rows.is_empty() {
                            label(&mut h, font, "Searching the network for games...", 120.0, y + 30.0, 400.0, 14.0, dim, true, 1.0);
                        }
                        let bind = |id: u32| lang.and_then(|l| l.bind(id)).map(str::to_string).unwrap_or_default();
                        for (k, r) in fe.mp_lobby_rows.iter().take(8).enumerate() {
                            let map = MP_MAP_ROWS.iter().find(|m| m.3 == r.level).map(|m| bind(m.1)).unwrap_or_else(|| format!("{:08x}", r.level));
                            let status = if !r.joinable { "  (other version)" } else if r.in_progress { "  (in progress)" } else { "" };
                            // An internet lobby (the cloud list) shows its code where a LAN lobby shows its ping.
                            let tail = if r.host == "Internet" { format!("Internet  {}", r.addr) } else { format!("{} ms", r.ping_ms) };
                            let line = format!("{}  -  {}  -  {}/{}  -  {}{}", r.name, map, r.players, r.max_players, tail, status);
                            let col = if fe.cursor == k + 1 { bright } else { dim };
                            label(&mut h, font, &line, 60.0, y + 30.0 + 20.0 * k as f32, 520.0, 15.0, col, true, 1.0);
                        }
                    }
                    // net-p2p: while dialing, the host may need THIS machine's code to punch [S net-p2p §3].
                    if let Some(r) = fe.mp_session.as_ref().and_then(|s| s.reach()) {
                        let mut yy = y + 34.0;
                        for l in [r.state.clone(), r.my_code.as_ref().map(|c| format!("Your code: {c}  (Ctrl+C)")).unwrap_or_default(), r.note.clone()] {
                            if l.is_empty() { continue; }
                            label(&mut h, font, &l, 120.0, yy, 400.0, 14.0, dim, true, 1.0);
                            yy += 18.0;
                        }
                    }
                }
                _ => {
                    for (i, a) in fe.mp_join.iter().enumerate() {
                        if a.joined { label(&mut h, font, &format!("{}  {}", i + 1, a.codename), 200.0, y, 280.0, 16.0, bright, true, 1.0); y += 16.0; }
                    }
                    for (lbl, val) in fe.mp_lobby_lines(lang) {
                        if val.is_empty() { continue; }
                        label(&mut h, font, &format!("{}  {}", bind(lbl), val), 200.0, y, 300.0, 16.0, bright, true, 1.0); y += 16.0;
                    }
                }
            }
            if let Some(s) = fe.mp_net_status() { label(&mut h, font, s, 200.0, 388.0, 240.0, 16.0, dim, true, 1.0); }
            hint_bar(&mut h, font, &hint(0x218, "~A Select  ~B Back"), 50.0, 419.0, cream);
        }
        Page::CnSelect => {
            // Edit Codename [L page 0x4000001b: header LBL 0x1f1, the codename wheel 0x100000ec, the emblem
            // 0x100001cd (preview) under 0x10000108 (ring), hint 0x20a; PCSX2 m29].
            page_header(&mut h, hfont, &bind(0x1f1));
            panel(&mut h);
            emblem(&mut h, if fe.cursor == 0 { 0x0300_013b } else { 0x0300_0135 }, 0x0300_00bf);
            wheel(&mut h, fe, font, lang, |fe, row| fe.row_label(lang, row), cream);
            // [M Menu_UpdateCodenameWheel's descriptions: create 0x1000004, default 0x1000003, a codename 0x1000005]
            desc_block(&mut h, font, &bind([0x100_0004, 0x100_0003, 0x100_0005][fe.cursor.min(2)]), bright);
            // ~X Delete only offers on a saved codename (PCSX2 m29: Default shows Edit / Create / Scroll / Back).
            let mut hs = hint(0x20a, "~A Edit  ~Y Create  ~X Delete  ~V Scroll  ~B Back");
            if fe.cursor < 2 { if let Some(i) = hs.find("~X") { let j = hs[i..].find("  ").map_or(hs.len(), |k| i + k + 2); hs.replace_range(i..j, ""); } }
            hint_bar(&mut h, font, &hs, 50.0, 419.0, cream);
            logo_stamp(&mut h);
        }
        Page::CnMenu => {
            // "Edit <name>" [L page 0x4000001d: header 0x100001f9 runtime-filled (PCSX2 m30 "Edit Default"), the
            // wheel 0x100000ff, the preview 0x100001a5 under the ring 0x10000109, hint 0x5cb; table 0x2dfc28].
            page_header(&mut h, hfont, &format!("Edit {}", if fe.cn_name.is_empty() { "Default" } else { &fe.cn_name }));
            panel(&mut h);
            emblem(&mut h, CN_MENU[fe.cursor.min(CN_MENU.len() - 1)].0, 0x0300_00bf);
            // The default profile's last row reads "Codenames" (PCSX2 m37) — it has nothing to save.
            let default = fe.cn_name.is_empty() || fe.cn_name == "Default";
            wheel(&mut h, fe, font, lang, |fe, row| if row == 6 && default { bind(MAIN_ITEMS[2]) } else { fe.row_label(lang, row) }, cream);
            desc_block(&mut h, font, &bind(CN_MENU[fe.cursor.min(CN_MENU.len() - 1)].2), bright);
            hint_bar(&mut h, font, &hint(0x5cb, "~A Select  ~V Scroll  ~B Cancel"), 50.0, 419.0, cream);
            logo_stamp(&mut h);
        }
        Page::CnName => {
            // The name-entry page, drawn from its own page data [D menu-def page 0x40000020 in
            // 07000048.bin, parsed 2026-10-21]: the title 0x10000242 (50,40) LBL 0x1f5 "Enter New
            // Codename" — 0x10002d4 "Secret Unlocks" in cheat mode [M 0x213790:37/41]; the two frame
            // controls (b=1) around the typed field (117,126,406×42) and the grid (117,161,407×191);
            // the typed field 0x10000075 (117,135,406×16), its text centred; the 39 cells of grid
            // control 0x10000074 (`CNNAME_CELLS`), each a label coloured msg-0x1b 0x645a49ff when
            // focused / msg-0x1c 0x73330f80 otherwise (the main menu's row convention); the ← / space
            // / ✓ cells draw their glyphs from TEX 0x03000075 at the msg-0x2d UV rects; the hint bar
            // (50,419) LBL 0x48e; the logo.
            // Secret Unlocks' header is label 0x10002d4 (the wheel row's own name, CN_MENU[0]); the id had an extra 0.
            let title = if fe.cn_profile_mode { 0x1f5 } else { 0x100_02d4 };
            // The two entries keep separate state (profile name: `cn_*`; cheat grid: `secret`).
            let (typed, focus): (&str, Option<usize>) = if fe.cn_profile_mode {
                (fe.cn_typed.as_str(), FrontEnd::cn_cell_index(fe.cn_cell))
            } else {
                (fe.secret.typed.as_str(), Some(fe.secret.cursor))
            };
            page_header(&mut h, hfont, &bind(title));
            draw_page_elems(&mut h, &crate::fe_pages::page_frame_elems(PAGE_CN_NAME), [hfont, font, mfont.unwrap_or(font)], textures);
            centred(&mut h, font, -2, typed, mx(117.0 + 203.0), my(135.0 + 8.0 + 3.0), cream, true, 1.0);
            let off = gs(0x73330f, 0x80);
            for (i, &(x, y, w, hh)) in CNNAME_CELLS.iter().enumerate() {
                let c = if Some(i) == focus { cream } else { off };
                if let Some(uv) = CNNAME_GLYPH_UV[i.saturating_sub(36).min(2)].filter(|_| i >= 36) {
                    quad640(&mut h, 0x0300_0075, x as f32, y as f32, w as f32, hh as f32, uv, c);
                } else {
                    let label = bind(i as u32 + 1);
                    let text = if label.trim().is_empty() {
                        match SECRET_GRID[i] { SecretKey::Char(ch) => ch.to_string(), _ => String::new() }
                    } else { label };
                    // The cells' format is "ff 01 fe 03" — face 1 FONTNFont2 (the main menu rows' face), centred
                    // [D page 0x40000020 control 0x10000074's NAME]; PCSX2 shows the big italic letters (11-19).
                    centred_tex(&mut h, hfont, 0x0300_0005, -2, &text, mx(x as f32 + w as f32 / 2.0), my(y as f32 + hh as f32 / 2.0 + 6.0), c, true, 1.0);
                }
            }
            if !fe.cn_profile_mode && fe.secret.accepted {
                centred(&mut h, font, -2, &bind(0x100_029d), mx(320.0), my(370.0), cream, true, 1.0); // "Unlock successful" [M 0x213a98:71]
            }
            hint_bar(&mut h, font, &hint(0x48e, "~A Select  ~H Move  ~B Back"), 50.0, 419.0, cream);
            logo_stamp(&mut h);
        }
        Page::CnAdvanced | Page::CnMp | Page::CnAv => {
            let header = match fe.page { Page::CnAdvanced => 0x37a, Page::CnMp => 0x199, _ => 0x2bb };
            page_header(&mut h, hfont, &bind(header));
            opt_list(&mut h, fe, font, lang);
            hint_bar(&mut h, font, &hint(0x217, "~A Confirm  ~V Scroll  ~H Change  ~B Back"), 50.0, 419.0, cream);
            logo_stamp(&mut h);
        }
        // cn-controls-page: the same option-page bones — the header 499 (0x1f3, the wheel row's
        // own label [L the dump ctrl[39]]) and the hint 1175 (0x497 [L ctrl[43]]); the rows are
        // the style spinner + the Y-Axis toggle (opt_list renders them from CN_CONTROLS_ROWS with
        // the live opts — the style row's value is bind(CN_CONTROLS_STYLES[v])). The pad diagram
        // (the 0x10000061 line art, tex 50331714 [L]) and the per-style display jumps are the
        // draw pass's.
        Page::CnControls => {
            page_header(&mut h, hfont, &bind(0x1f3));
            // The page's frame buttons [D page 0x40000022: the style band (53,104,535×32) SET 0xc and
            // the Y-axis button 0x100000c9 (461,109,99×25) SET 7].
            draw_page_elems(&mut h, &crate::fe_pages::page_frame_elems(PAGE_CN_CONTROLS), [hfont, font, mfont.unwrap_or(font)], textures);
            cn_controls_rows(&mut h, fe, font, lang);
            hint_bar(&mut h, font, &hint(0x497, "~A Confirm  ~H Change  ~B Back"), 50.0, 419.0, cream);
            logo_stamp(&mut h);
        }
        // The Screen Adjust page [D menu-def page 0x40000047; M P_SCREENADJUST 0x217a58 +
        // C_SBSCREEN 0x217b08 + Scroll_Update 0x221b20]: crate::fe_pages::screenadjust_elems —
        // the reference picture, the 24 corner brackets, the hint (the shared hint bar draws its
        // button glyphs) and the two scroll controls' SET 3 arrows, both focused (one shared id),
        // the held direction bright.
        Page::ScreenAdjust => {
            let elems = crate::fe_pages::screenadjust_elems(fe.screen_adjust_held[0], fe.screen_adjust_held[1], fe.menu_alpha_get(), &bind);
            for e in &elems {
                match &e.what {
                    crate::fe_pages::ElemWhat::Text { label: Some(0x67b), .. } => hint_bar(&mut h, font, &hint(0x67b, "~A Confirm  ~B Cancel"), 50.0, 419.0, cream),
                    _ => draw_page_elems(&mut h, std::slice::from_ref(e), [hfont, font, mfont.unwrap_or(font)], textures),
                }
            }
        }
        Page::Pause => pause_page(&mut h, fe, font, lang, textures, cream, bright, dim),
        Page::Results => results_page(&mut h, fe, font, hfont, mfont, lang, textures, cream, bright, dim),
        // The Mission Stats page, drawn from its own page data [D 08000002 page 0x40000037 — the
        // controls in STATS_PAGE_ELEMENTS], the handler's list build [M P_NFSTATS 0x209938:43-119]
        // and the list widget's draw [M List_Update 0x21a598]; compared with a PCSX2 capture of the
        // same page (Double Cross 07000004 finish, 2026-10-31):
        // - the backdrop is the page's aux movie 0x07350048 (aux_movie_for), with the corner stamp
        //   over it (corner_stamp);
        // - the header 0x2d1 in the header face, the logo, the hint 0x49d;
        // - the list (STATS_LIST): 15 rows at the widget's stride, the even rows on the striped
        //   plate, four columns, the second row in the highlight colour.
        Page::Stats => {
            let title = bind(0x2d1);
            corner_stamp(&mut h);
            page_header(&mut h, hfont, if title.is_empty() { "Mission Stats" } else { &title });
            logo_stamp(&mut h);
            hint_bar(&mut h, font, &hint(0x49d, "~B Back"), 50.0, 419.0, cream);
            let mut rows: Vec<(String, String, String, String)> = Vec::new();
            let (h0, h1, h2, h3) = nf_game::stats::STATS_HEADER;
            let lit = |id: u32, fb: &str| -> String { let s = bind(id); if s.is_empty() { fb.to_string() } else { s } };
            rows.push((lit(h0, "Category"), lit(h1, "Current"), lit(h2, "Target"), lit(h3, "TOTAL")));
            for r in fe.mission_stats.iter().flatten() {
                let name = if r.indented { format!("  {}", r.category) } else { r.category.clone() };
                rows.push((name, r.current.clone(), r.target.clone(), r.total.clone()));
            }
            stats_list(&mut h, font, &rows);
        }
        // The credits roll [D page 0x40000030; M P_CREDITS_Handler 0x2152b0]: the background
        // label, the 26-slot left/right lists the 0x50 tick fills and scrolls, the exit fade —
        // crate::fe_pages::credits_elems builds the list from fe.credits (the handler's statics).
        Page::Credits => {
            let elems = crate::fe_pages::credits_elems(&fe.credits, &bind);
            draw_page_elems(&mut h, &elems, [hfont, font, mfont.unwrap_or(font)], textures);
        }
        // P_INTRO / P_ESTHERO draw only the plate (above). P_PARISENUM [D page 0x4000004a +
        // the card box page 0x4000002a; M P_PARISENUM 0x20a648, PS2_DoCardFlow 0x217bd8,
        // Memo_Update 0x21e490]: its black plate, and while the card flow's message stands the
        // box — crate::fe_pages::parisenum_elems.
        Page::ParisEnum => {
            let view = paris_box_view(fe, font, lang);
            let elems = crate::fe_pages::parisenum_elems(fe.paris_dialog, view.as_ref());
            draw_page_elems(&mut h, &elems, [hfont, font, mfont.unwrap_or(font)], textures);
        }
        Page::Intro | Page::EstHero => {}
        // The 007 Bonus page [D menu-def page 0x40000038; M P_NFBONUS 0x209670]: the element list
        // (crate::fe_pages::nfbonus_elems) — the header and hint ride the shared header / hint-bar
        // drawers every page uses, the rest draws generically. The page animates nothing (its one
        // script focuses the button [D]); the 007 flash that goes with the bonus sound is the
        // HUD's health-pane sprite (hud.rs bond_moment_flash).
        Page::NfBonus => {
            let elems = crate::fe_pages::nfbonus_elems(fe.bonus.as_ref(), &bind);
            for e in &elems {
                match &e.what {
                    crate::fe_pages::ElemWhat::Text { label: Some(0x2c5), s, .. } => page_header(&mut h, hfont, s),
                    crate::fe_pages::ElemWhat::Text { label: Some(0x2d0), .. } => hint_bar(&mut h, font, &hint(0x2d0, "~A Continue"), 50.0, 419.0, cream),
                    // The corner stamp: the stats/results pages' draw (its forced unscaled
                    // (340,198) rect clipped at the 512-wide screen, behind the text).
                    _ if e.ctrl == 0x1000_0224 => corner_stamp(&mut h),
                    _ => draw_page_elems(&mut h, std::slice::from_ref(e), [hfont, font, mfont.unwrap_or(font)], textures),
                }
            }
        }
        // P_CHEATMEDAL [D the mission defs' page 0x4000004c; M 0x2086b0]: the emptied list's
        // frame and scroll arrows — crate::fe_pages::cheatmedal_elems.
        Page::CheatMedal => {
            let elems = crate::fe_pages::cheatmedal_elems(fe.menu_alpha_get());
            draw_page_elems(&mut h, &elems, [hfont, font, mfont.unwrap_or(font)], textures);
        }
        Page::WinGame => {}
    }
    // The port's message box over whatever page is up (the option-box plate the MP pages use).
    // The MP start checks' refusal [M C_SBMPOPTIONS 0x20e818:50-130]: the game's label, with a
    // plain fallback when the language file doesn't resolve it.
    let mp_err = (fe.mp_error != 0).then(|| {
        let s = bind(fe.mp_error);
        if !s.is_empty() { s } else {
            match fe.mp_error {
                0x39e => "A match needs at least two players.\nAdd bots on the Options page.".to_string(),
                0x389 => "Both teams need at least one player.".to_string(),
                _ => "Only one MI6 player is allowed in a free-for-all.".to_string(),
            }
        }
    });
    // The results save question and the card flow's messages [M DAT_002462d4] ride the same box.
    let save_ask = fe.results_box.then(|| "Save your progress?".to_string());
    let card_msg = fe.card_message().map(|(_, l)| bind(l)).filter(|s| !s.is_empty());
    let asks = save_ask.is_some() || (card_msg.is_some() && fe.card.buttons & BTN_CANCEL != 0);
    if let Some(t) = fe.notice.as_ref().or(fe.net_notice.as_ref()).or(mp_err.as_ref()).or(card_msg.as_ref()).or(save_ask.as_ref()) {
        // The page under a message box dims so the box reads on its own (it sat on the list rows'
        // text in the live check).
        // In FRONT of every page layer (the HUD sorts higher layers to the back; the page rows draw
        // at -2/-3, so the box takes -9..-12): the dim, the box fill, its frame, then the text.
        // Solid fills through the renderer's white texture — the font-atlas plates draw nothing
        // on pages without that atlas.
        let solid = |h: &mut Hud, layer: i32, x: f32, y: f32, w: f32, hh: f32, c: [f32; 4]| {
            let (a, b) = (h.ndc(Anchor::Centre, mx(x), my(y)), h.ndc(Anchor::Centre, mx(x + w), my(y + hh)));
            let p = |q: [f32; 2]| HudVertex { p: q, uv: [0.0, 0.0], c };
            h.ndc_solid(layer, [p([a[0], a[1]]), p([b[0], a[1]]), p([b[0], b[1]]), p([a[0], a[1]]), p([b[0], b[1]]), p([a[0], b[1]])], c);
        };
        solid(&mut h, -9, 0.0, 0.0, MW, MH, gs(0x000000, 0x90));
        solid(&mut h, -10, 100.0, 180.0, 440.0, 120.0, gs(0x180c08, 0xf0));
        solid(&mut h, -11, 100.0, 180.0, 440.0, 2.0, gs(CREAM, 0xc0));
        solid(&mut h, -11, 100.0, 298.0, 440.0, 2.0, gs(CREAM, 0xc0));
        let lines: Vec<String> = t.split('\n').flat_map(|p| wrap_px(p, font, mx(400.0))).collect();
        let n = lines.len().min(3) as f32;
        for (k, l) in lines.iter().take(3).enumerate() {
            let mid = 230.0 + (k as f32 - (n - 1.0) / 2.0) * 22.0;
            centred(&mut h, font, -12, l, mx(320.0), my(mid), cream, true, 1.0);
        }
        let hint = if asks { "Enter: Yes    Esc: No" } else if card_msg.is_some() && fe.card.buttons == 0 { "" } else { "Press Enter" };
        centred(&mut h, font, -12, hint, mx(320.0), my(282.0), dim, true, 1.0);
    }
    h.finish()
}

/// A game colour word 0xRRGGBBAA as the overlay's colour: the channels over 0x80 = 1.0 and the
/// alpha byte clamped to 0x80 [M Label_Update 0x218cb8:116-121].
/// A menu sprite's colour word as the GS gets it: `psiDrawSprites` 0x120e68 hands the sprite's
/// alpha byte over halved (`srl v1,v1,1` at 0x120fe0, stored to SpriteColourA 0x30d70f at
/// 0x121004) [M], so 0xff draws at 0x7f/128 and the option box's 0x0000007f at 0x3f/128.
/// [L the 07000005 hint box halves the pause backdrop behind it: 0.49-0.50 on six samples.]
pub fn sprite_colour(c: u32) -> [f32; 4] {
    let [r, g, b, _] = word_colour(c);
    [r, g, b, ((c & 0xff) >> 1) as f32 / 128.0]
}

fn word_colour(c: u32) -> [f32; 4] {
    [(c >> 24) as f32 / 128.0, ((c >> 16) & 0xff) as f32 / 128.0, ((c >> 8) & 0xff) as f32 / 128.0, ((c & 0xff).min(0x80)) as f32 / 128.0]
}

/// Draw a page's element list (crate::fe_pages) — rects in the 512×448 space, which is the HUD's.
/// `fonts` = [face 1 FONTNFont2, face 2 FONTSerpLight, face 3 FONTMedium].
/// A text label's pen follows Label_Update 0x218cb8:157-200: x = ctrl.x (left) or ctrl.x + w/2
/// with `__Font_DrawText`'s half-width shift (centred); y = trunc(ctrl.y + (h>>1) + lh/2 − 1)
/// for one line, trunc(ctrl.y + (h>>1) − 1) when the text holds a newline (the extent term is
/// dropped [M :186-193]), lh = the face's line advance (Font_GetTextExtent's height). Lines
/// advance by lh [M __Font_DrawText 0x1ee598:65-71]; Menu_ClipString 0x1f2e70 keeps the
/// characters until the widest line passes w (the rest of the string is dropped).
fn draw_page_elems(h: &mut Hud, elems: &[crate::fe_pages::PageElem], fonts: [&nf_formats::hud::Font; 3], textures: &[(u32, crate::scene::TextureImage)]) {
    use crate::fe_pages::{Align, ElemWhat};
    const FACE_TEX: [u32; 3] = [0x0300_0005, 0x0300_0003, 0x0300_00d8];
    for e in elems {
        let [x, y, w, hh] = e.rect.map(|v| v as f32);
        let c = word_colour(e.colour);
        match &e.what {
            ElemWhat::Tex { tex, uv } => {
                if c[3] <= 0.0 { continue; }
                if textures.iter().any(|(t, _)| t == tex) {
                    quad_uv(h, *tex, x, y, w, hh, *uv, c);
                } else {
                    // An unloaded texture: the colour alone (the credits' black background).
                    let (a, b) = (h.ndc(Anchor::Centre, x, y), h.ndc(Anchor::Centre, x + w, y + hh));
                    let p = |q: [f32; 2]| HudVertex { p: q, uv: [0.0, 0.0], c };
                    h.ndc_solid(0, [p([a[0], a[1]]), p([b[0], a[1]]), p([b[0], b[1]]), p([a[0], a[1]]), p([b[0], b[1]]), p([a[0], b[1]])], c);
                }
            }
            ElemWhat::Fill => {
                if c[3] <= 0.0 { continue; }
                let (a, b) = (h.ndc(Anchor::Centre, x, y), h.ndc(Anchor::Centre, x + w, y + hh));
                let p = |q: [f32; 2]| HudVertex { p: q, uv: [0.0, 0.0], c };
                h.ndc_solid(-12, [p([a[0], a[1]]), p([b[0], a[1]]), p([b[0], b[1]]), p([a[0], a[1]]), p([b[0], b[1]]), p([a[0], b[1]])], c);
            }
            ElemWhat::Pen { s, face, shadow } => {
                if s.trim().is_empty() || c[3] <= 0.0 { continue; }
                let fi = (*face as usize).clamp(1, 3) - 1;
                let (font, tex) = (fonts[fi], FACE_TEX[fi]);
                let x0 = font.layout(s, 0.0, 0.0).0.first().map(|p| p.x).unwrap_or(0.0);
                h.text_scaled_tex(Anchor::Centre, font, -2, tex, s, x - x0, y, false, c, *shadow, 1.0);
            }
            ElemWhat::Text { s, face, align, shadow, .. } => {
                if s.trim().is_empty() || c[3] <= 0.0 { continue; }
                let fi = (*face as usize).clamp(1, 3) - 1;
                let (font, tex) = (fonts[fi], FACE_TEX[fi]);
                let lh = font.line_height();
                let multi = s.contains('\n');
                let pen_y = if multi { (y + (e.rect[3] >> 1) as f32 - 1.0).trunc() } else { (y + (e.rect[3] >> 1) as f32 + lh * 0.5 - 1.0).trunc() };
                for (k, line) in clip_lines(s, font, w).iter().enumerate() {
                    if line.is_empty() { continue; }
                    let ly = pen_y + k as f32 * lh;
                    match align {
                        Align::Centre => centred_tex(h, font, tex, -2, line, x + w / 2.0, ly, c, *shadow, 1.0),
                        Align::Left => {
                            let x0 = font.layout(line, 0.0, 0.0).0.first().map(|p| p.x).unwrap_or(0.0);
                            h.text_scaled_tex(Anchor::Centre, font, -2, tex, line, x - x0, ly, false, c, *shadow, 1.0);
                        }
                    }
                }
            }
        }
    }
}

/// The card box's view on P_PARISENUM this frame: the flow's message text (DAT_002462d4 0xb →
/// `sprintf(Txt 0x277, slot_type[MultitapPresent])` — "1", the port has no multitap [M
/// PS2_DoCardFlow 0x217bd8:119-121, :161-163; D slot_type.121 0x30d588 = "1", "1-A"]) wrapped at
/// memo w − 16 with FONTSerpLight, the memo's previous line count (the box height's one-frame
/// lag) and the line pitch (the face's extent ×1.5 [M Memo_Init 0x21df38:70]). None while no
/// message stands.
fn paris_box_view(fe: &FrontEnd, font: &nf_formats::hud::Font, lang: Option<&Lang>) -> Option<crate::fe_pages::CardBoxView> {
    if fe.paris_card.flow_msg != 0xb || fe.paris_card.done { return None; }
    let fmt = lang.and_then(|l| l.bind(0x277)).unwrap_or("Checking memory card (PS2) in slot %s");
    let text = fmt.replacen("%s", "1", 1);
    let m = crate::fe_pages::cardbox_rects(0).1;
    let lines: Vec<(String, f32)> = wrap_px(&text, font, (m[2] - 16) as f32).into_iter().map(|l| { let w = font.layout(&l, 0.0, 0.0).1; (l, w) }).collect();
    let prev = if fe.paris_msg_ticks > 1 { lines.len() as u32 } else { 0 };
    Some(crate::fe_pages::CardBoxView { lines, prev_lines: prev, stride: font.line_height() * 1.5 })
}

/// Menu_ClipString 0x1f2e70 over a (possibly multi-line) label: Font_GetTextCountExtent counts the
/// characters while the widest line so far stays within `w` [M __Font_DrawText 0x1ee598:272-279],
/// so the line that first passes `w` is cut there and the lines after it are gone.
fn clip_lines(s: &str, font: &nf_formats::hud::Font, w: f32) -> Vec<String> {
    let mut out = Vec::new();
    for line in s.split('\n') {
        if font.layout(line, 0.0, 0.0).1 <= w { out.push(line.to_string()); continue; }
        let mut cut = String::new();
        for ch in line.chars() {
            let mut t = cut.clone();
            t.push(ch);
            if font.layout(&t, 0.0, 0.0).1 > w { break; }
            cut = t;
        }
        out.push(cut);
        break;
    }
    out
}

/// A textured 640-space quad; when the texture isn't loaded draws the dim plate the pages fade from
/// instead. The in-game pages' art (0x03000070/0x030000db) lives in the mission archives, so a
/// front-end `--page pause` shot (the front-end archive loaded) falls back to the plate.
fn tex_quad_or_plate(h: &mut Hud, textures: &[(u32, crate::scene::TextureImage)], tex: u32, x: f32, y: f32, w: f32, hh: f32, uv: [f32; 4], c: [f32; 4]) {
    if textures.iter().any(|(hash, _)| *hash == tex) {
        quad640(h, tex, x, y, w, hh, uv, c);
    } else {
        // `plate` takes HUD units; the callers pass 640-space rects like `quad640` (the plate
        // used to land 25% right of its texture's spot — the debriefing's portrait plates).
        plate(h, mx(x), my(y), mx(w), my(hh), gs(0x1e1210, 0xd0));
    }
}

/// fix-pause-menu2: the SCORE tab's per-level TARGET column [L ACTION.ELF static data — the
/// `PTR_HT_Level_Driving_Paris_ST` pointer table 0x2bc658, 12 levels × 15 dwords, level row i's
/// pointer → 9 × 0x14-byte slots whose +0x00 the pause handler reads as the targets [M
/// PlrStats_SetupScoreTable 0x1990e0 + C_GCPAUSE_Handler 0x204408:464-498]]. Extracted from the
/// retail disc 2026-10-14 and cross-checked: campaign row 1 (07000005 The Exchange) reads
/// [2, 30, 3, 3, 30, 100, 100, 540, 7] = Bond Moves 2, Dispatched 30, Subdued 3, Surrendered 3,
/// —, Accuracy 100, Health 100, Time 09:00 (540 s), 007 Bonus 7 — the PCSX2 capture's numbers.
/// Row order = `CAMPAIGN` (sp_level) order [M Menu_GetLevelIndex 0x2023e8 walks sp_level[i]+0xc].
/// Slot layout: 0 Bond Moves (0x165), 1 Dispatched (0x15b), 2 Subdued (0x15c), 3 Surrendered
/// (0x16e), 4 unused by the pause display, 5 Accuracy (0x15e), 6 Health (0x15f; the game prints
/// the literal 100 as its target), 7 Time in seconds (0x160), 8 007 Bonus (0x161).
pub const SCORE_TARGETS: [[u32; 9]; 12] = [
    [7, 1, 0, 0, 0, 100, 60, 240, 4],   // 09000001 Paris Prelude
    [2, 30, 3, 3, 30, 100, 100, 540, 7], // 07000005 The Exchange
    [5, 1, 0, 0, 0, 100, 92, 250, 3],   // 09000005 Alpine Escape
    [3, 1, 0, 0, 0, 100, 90, 240, 5],   // 09000006 Enemies Vanquished
    [2, 45, 3, 3, 38, 100, 100, 480, 7], // 07000001 Double Cross
    [2, 8, 0, 0, 10, 100, 100, 270, 7], // 07000009 Night Shift
    [2, 45, 0, 0, 0, 100, 100, 1200, 7], // 0700000c Chain Reaction
    [2, 65, 0, 0, 0, 100, 100, 720, 7], // 07000011 Phoenix Fire
    [3, 1, 0, 0, 0, 100, 90, 420, 6],   // 09000002 Deep Descent
    [7, 1, 0, 0, 0, 100, 75, 609, 4],   // 09000003 Island Infiltration
    [1, 65, 0, 0, 68, 100, 100, 900, 7], // 07000014 Countdown
    [0, 15, 0, 0, 0, 100, 100, 255, 7], // 0700001b Equinox
];

/// The campaign row a level code plays [M Menu_GetLevelIndex 0x2023e8 — sp_level[i]+0x0c].
pub fn score_row_for_level(level: u32) -> Option<usize> {
    CAMPAIGN.iter().position(|c| c.3 == level)
}

/// The in-game pause page — menu-def page 0x4000004b, the mission archives' kind-8 entry 08000001
/// [L parsed 2026-10-14; MenuManager_Create(0x80000002, 0x4000004b) on Start [M Player_Update
/// 0x193600:73], handler C_GCPAUSE_Handler 0x204408]. Drawn over the paused frame.
fn pause_page(h: &mut Hud, fe: &FrontEnd, font: &nf_formats::hud::Font, lang: Option<&Lang>, textures: &[(u32, crate::scene::TextureImage)], cream: [f32; 4], bright: [f32; 4], dim: [f32; 4]) {
    let bind = |id: u32| -> String { lang.and_then(|l| l.bind(id)).unwrap_or("").to_string() };
    let lbl = |id: u32, fb: &str| -> String { let s = bind(id); if s.is_empty() { fb.into() } else { s } };
    // The backdrop plate (45,107,550×266) TEX 0x03000070 [L the page's 0x10000001 control].
    tex_quad_or_plate(h, textures, 0x0300_0070, 45.0, 107.0, 550.0, 266.0, [0.0, 0.0, 512.0, 256.0], gs(0x7f7f7f, 0xff));
    // THE FIGURE: control 0x10000184 draws texture 0x030000db, whose disc texels are only a placeholder (palette
    // blobs and a basketball player) — the game overwrites them every other paused frame with the burning woman
    // (`psiDecompressWoman` 0x1202a8, crate::woman: the archive's "woman" mask filled from the fire texture 0x030000da,
    // through 0x030000da's CLUT). The loader seeds the HUD texture with the first frame and the frame loop advances
    // it while the page shows. The control carries msg 0x6c = 0x100 [M P_PAUSE_Handler 0x203c28] and psiDrawSprites
    // draws flags 0x100 with ALPHA_1 = 0x48 = (Cs−0)·As + Cd [M 0x120e68:56-68]: additive, the black around her adds
    // nothing. PCSX2 (07000005 fail menu, 2026-10-15): the fiery woman with a pistol on the panel's right.
    {
        h.quad(Anchor::Centre, 0, 0x0300_00db, 1, mx(385.0), my(121.0), mx(202.0), my(218.0), [0.0, 0.0, 128.0, 128.0], (false, false), gs(0x7f7f7f, 0x50));
    }
    // The four tabs [L the page's four type-1 controls 0x10000028 at (84/199/339/465,120,107/132/118/90×16),
    // LBL 0x167 MISSION / 0x176 OBJECTIVES / 0x168 CONTROLS / 0x169 SCORE; base colour 0x7d6d59ff →
    // 0x645a49ff [M 0x21b908:238-243], the selected tab's 0x1c colour 0x201707ff].
    let tabs = [(0x167u32, 84.0, 107.0, "MISSION"), (0x176, 199.0, 132.0, "OBJECTIVES"), (0x168, 339.0, 118.0, "CONTROLS"), (0x169, 465.0, 90.0, "SCORE")];
    let tab = fe.pause_tab.min(3);
    // The selected tab is the LIGHT one and the rest dark brown (PCSX2 07000005 pause, MISSION/OBJECTIVES tabs) — the
    // controls' 0x1b colour 0x7d6d59 vs 0x1c 0x201707; each centred in its control.
    for (i, &(id, x, w, fb)) in tabs.iter().enumerate() {
        let c = if i == tab && fe.pause_hint.is_none() { gs(0x7d6d59, 0xff) } else { gs(0x201707, 0xff) };
        label(h, font, &lbl(id, fb), x, 120.0, w, 16.0, c, false, 1.0);
    }
    match tab {
        // fix-pause-menu2: the CONTROLS tab. The d1=0xa list (94,185,465×153) is the controller-
        // style page: the style name row ("Classic Bond", the wheel's up/down marker) then the
        // per-style action rows as "<glyph> <label>" pairs [M Menu_DisplayControllerStyleList
        // 0x1f44d8 case 0; the glyph strings are ACTION.ELF .data 0x30d1c8-0x30d228, the label ids
        // 0x8f/0x8c, 0x8b/0x8d, 0x84/0x89, 0x85/0x8a, 0x88/0x90, 0x87/0x86 bind from USATxt.dat;
        // row geometry from the d1=0xa control's 0x28 message 0x34 = 52-px rows [L]]. The style
        // name is the port's only style (the others' labels are the game's, unported) [S].
        2 => {
            // The CONTROLS tab, from `Menu_DisplayControllerStyleList` 0x1f44d8 for the selected style. PCSX2's
            // default (and the port's: mouse+keyboard has no pad styles) is style 7 "Classic Bond" 0x100019a [M
            // P_PAUSE_Handler 0x203c28 binds the 8 style names 0x82/0x91/0xa0/0xaf/0xbe/0xcd/0x100018b/0x100019a].
            // Style 7's rows [M 0x1f44d8 case 7]: each row is "%s %s" of a fixed button token (.data 0x30d1c8..
            // 0x30d228: ~A ~B / ~Y ~X / ~C ~D / ~L ~R / ~F ~E / ~H ~V / ~T) and that style's label.
            // The header band (88,156,465×27) — a solid texel of 0x03000042 in 0x07020280 [L the control's m0x2d uv
            // (19,38,1×1)]; the style spinner (84,152,24×34); the style name in the list (113,156,286×28); the Y-Axis
            // label (400,160) and its value (463,160) — 0x3bd "Normal" in 0x694646 (PlayerSetting 0) [M 0x203c28].
            {
                let (a, b) = (h.ndc(Anchor::Centre, mx(88.0), my(156.0)), h.ndc(Anchor::Centre, mx(88.0 + 465.0), my(156.0 + 27.0)));
                let q = |p: [f32; 2]| HudVertex { p, uv: [0.0, 0.0], c: [0.0; 4] };
                let v = [q([a[0], a[1]]), q([b[0], a[1]]), q([b[0], b[1]]), q([a[0], a[1]]), q([b[0], b[1]]), q([a[0], b[1]])];
                // Behind the labels (a higher layer draws first); a translucent dark band in the capture.
                h.ndc_solid(-1, v, [0.06, 0.02, 0.02, 0.5]);
            }
            // PC port: the tab lists the port's keyboard + mouse bindings (the keys lib.rs reads) under the game's own
            // action labels, instead of the PlayStation pad styles (a PC port). The game's style spinner and Y-Axis row have no
            // keyboard meaning and are not drawn.
            let left_label = |h: &mut Hud, s: &str, x: f32, yc: f32, c: [f32; 4]| h.text(Anchor::Centre, font, -2, s, mx(x), my(yc + 6.0), false, c, false);
            left_label(h, "Keyboard & Mouse", 104.0, 169.0, bright);
            for (i, (key, label, fb)) in PC_CONTROLS.iter().enumerate() {
                let (col, row) = (i / 7, i % 7);
                let x = if col == 0 { 98.0 } else { 329.0 };
                let yc = 199.0 + row as f32 * 21.0;
                draw_keycap(h, font, KeyCap::Text(key), mx(x), my(yc), cream);
                let kw = keycap_w(font, KeyCap::Text(key));
                let name = if *label == 0 { fb.to_string() } else { lbl(*label, fb) };
                h.text(Anchor::Centre, font, -2, &name, mx(x) + kw + mx(6.0), my(yc + 6.0), false, cream, false);
            }
        }
        // fix-pause-menu2: the SCORE tab — the stats list box (98,147,445×190) [L the d1=8 control]
        // filled exactly as the game's msg-0x4e case-3 arm does [M 0x204408:447-498]: the
        // Category/Current/Target header (0x1000204/0x10001e1/0x10001e2), then Bond Moves, the
        // indented Opponents trio, Accuracy Rating, Health Remaining, Time, 007 Bonus. Current =
        // the port's tracked stats (time, accuracy) + bonus-007's live progress counters (Bond
        // Moves, Dispatched, Subdued, Surrendered, 007 Bonus — host-synced `pause_stats`);
        // shots/accuracy/time still fill 0. Targets = SCORE_TARGETS for the campaign row.
        3 => {
            // The d1=8 list (98,147,445×190): two right-aligned value columns [M 0x204408:447-498 — msg 0x59 (1,2) and
            // (2,2) right-align columns 1 and 2]. PCSX2 07000005 (2026-10-15): the Current column ends at x 421, the
            // Target column at 548; rows from y 157 at a 16.7 pitch — header, a blank row (0x30d2d8), Bond Moves,
            // Opponents (no values), the indented Dispatched/Subdued/Surrendered ("  %s" 0x30d2f8), Accuracy Rating,
            // Health Remaining (the literal 100), Time ("%s" of Timer_Seconds2String), 007 Bonus. Values print "%d"
            // (0x30d2f0) — no % sign. No backing plate (the page plate shows through).
            let st = &fe.stats;
            let row = score_row_for_level(fe.flow.current_level).unwrap_or(fe.mission);
            let t = SCORE_TARGETS[row.min(11)];
            let time_s = |s: u32| format!("{:02}:{:02}", s / 60, s % 60);
            let (cx1, cx2) = (421.0f32, 548.0f32);
            let row_y = |k: usize| 157.0 + k as f32 * 16.7;
            let put = |h: &mut Hud, k: usize, name: &str, cur: &str, tgt: &str, c: [f32; 4]| {
                let y = my(row_y(k) + 6.0);
                h.text(Anchor::Centre, font, -2, name, mx(100.0), y, false, c, false);
                if !cur.is_empty() { h.text(Anchor::Centre, font, -2, cur, mx(cx1), y, true, c, false); }
                if !tgt.is_empty() { h.text(Anchor::Centre, font, -2, tgt, mx(cx2), y, true, c, false); }
            };
            // menu-stats-page: the header ids are 0x01000204/0x010001e1/0x010001e2 — bank 1 of
            // USATxt.dat [L ee_snapshot Bank[1516]/[1481]/[1482]; M 0x204408:447-498's binds].
            // The old 0x1000_0204… read bank 0x10 (a transcription slip) and always missed, so
            // these fallbacks were the only thing on screen; now the bank's own strings bind.
            put(h, 0, &lbl(0x0100_0204, "Category"), &lbl(0x0100_01e1, "Current"), &lbl(0x0100_01e2, "Target"), cream);
            let rows: [(u32, bool, String, String); 9] = [
                // bonus-007: the counters read the LIVE progress layer (host-synced into fe.stats) —
                // the port's old hardcoded "0"s hid every award the sim made.
                (0x165, false, st.bond_moves.to_string(), t[0].to_string()),      // Bond Moves
                (0x15a, false, String::new(), String::new()),                     // Opponents (no values)
                (0x15b, true, st.dispatched.to_string(), t[1].to_string()),       // Dispatched
                (0x15c, true, st.subdued.to_string(), t[2].to_string()),          // Subdued
                (0x16e, true, st.surrendered.to_string(), t[3].to_string()),      // Surrendered
                (0x15e, false, st.accuracy_pct.to_string(), t[5].to_string()),   // Accuracy Rating
                (0x15f, false, st.health.to_string(), "100".into()),              // Health Remaining [M row+0x80 / the literal 100 target]
                (0x160, false, time_s(st.time_s), time_s(t[7])),                 // Time
                (0x161, false, st.bonus_pickups.to_string(), t[8].to_string()),   // 007 Bonus
            ];
            for (k, (id, indent, cur, tgt)) in rows.iter().enumerate() {
                let name = if *indent { format!("  {}", lbl(*id, "")) } else { lbl(*id, "") };
                put(h, k + 2, &name, cur, tgt, cream);
            }
        }
        // fix-pause-menu2: the OBJECTIVES tab — one row per objective, a ~J (done, state 4) or
        // ~I (pending) marker then the objective's name [M C_GCPAUSE_Handler 0x204408:251-271 —
        // the rows are Mission_ObjectiveState + Txt_BindLabel(state label); the markers are
        // ACTION.ELF .data 0x30d2e0 "~J" / 0x30d2e8 "~I"; the specialchar 'J'/'I' glyphs draw
        // them [L]]. The host fills fe.pause_objectives from the sim's mission states.
        1 => {
            // The list (98,147,445×190) [L page 0x4000004b d1=8]: rows from its top, the marker column then the label
            // (PCSX2 m22, 2026-10-15: "• Breach the castle walls", the bullet at x 137, the text at 149, middle y 159);
            // the list's selection starts on the LAST row [M :271 msg 0x1d = count−1] and moves with ~V — the
            // yellow arrow follows fe.pause_objectives_sel (objective-hints).
            // pause-hint: the hint box hides the list (control 8 msg 0x2b 1 before the box opens
            // [M 0x204408 0x205bf0]; msg 0x50 re-shows it after the close [M 0x203c28:19-24]).
            let n = if fe.pause_hint.is_some() { 0 } else { fe.pause_objectives.len().min(OBJECTIVE_ROWS) };
            // A row too long for the list wraps under its text, the selected row bright and the
            // rest dim (PCSX2 07000012, 2026-11-05: lines at y 159/177/196/216, 18 lines of 448).
            // The list shows nine lines and scrolls by row to keep the selection in view; the
            // last row is cut at the ninth line (PCSX2 0700000b, 2026-11-05).
            if n > 0 {
                let sel = fe.pause_objectives_sel.min(n - 1);
                let rows: Vec<Vec<String>> = fe.pause_objectives.iter().take(n)
                    .map(|o| wrap_px(&lbl(o.text, "(objective)"), font, mx(OBJECTIVE_TEXT_W))).collect();
                let mut lines = [1u8; OBJECTIVE_ROWS];
                for (l, r) in lines.iter_mut().zip(&rows) { *l = r.len() as u8; }
                let top = pause_objective_top(&lines, fe.pause_objective_top.get(), sel);
                fe.pause_objective_lines.set(lines);
                fe.pause_objective_top.set(top);
                let mut used = 0;
                for i in top..n {
                    if used >= OBJECTIVE_VIEW { break; }
                    let y = pause_objective_y(&lines, top, i);
                    let c = if i == sel { bright } else { gs(CREAM, 0xff) };
                    let marker = if fe.pause_objectives[i].done { "~J" } else { "~I" };
                    glyph_row(h, font, &format!("{marker} {}", rows[i][0]), 135.0, y - 9.0, c);
                    for (k, l) in rows[i].iter().enumerate().skip(1).take(OBJECTIVE_VIEW - used - 1) {
                        glyph_row(h, font, l, 151.0, y - 9.0 + k as f32 * OBJECTIVE_LINE, c);
                    }
                    used += rows[i].len();
                }
                pause_cursor(h, 107.0, pause_objective_y(&lines, top, sel), cursor_pulse(fe));
            }
        }
        // The MISSION tab (default [L the page's initial state — the d1=6 list is the enabled one]).
        _ => {
            // The rows [L the d1=6 list (153,183,334×120) m0x11 labels 0x16a CONTINUE / 0x16b RESTART /
            // 0x16c QUIT; the row colour 0x7d6d5980 — the selected row at full alpha [S, the wheel's
            // pattern]].
            let rows = [0x16au32, 0x16b, 0x16c];
            let fallback = ["CONTINUE", "RESTART", "QUIT"];
            // Centred on the list; PCSX2 07000005: row centres at y 209 / 242 / 276, the arrow at the list's x + 8
            // (the fail list's arrow sits at its x + 8 too).
            // The confirm hides the list (PCSX2 m27: only the question and YES/NO show).
            let confirming = fe.confirming_restart || fe.confirming_quit;
            for (i, (&id, fb)) in rows.iter().zip(fallback).enumerate().filter(|_| !confirming) {
                let c = if i == fe.cursor { bright } else { dim };
                label(h, font, &lbl(id, fb), 153.0, 209.0 - 8.0 + i as f32 * 33.5, 334.0, 16.0, c, false, 1.0);
            }
            // fix-pause-menu2: the yellow arrow cursor left of the selected row [L
            // PCSX2 captures — the game's list cursor; the port had none]. Drawn as a
            // small yellow triangle at the list's cursor column (the port's stand-in sprite; the
            // disc's own cursor texture was not identified — live check).
            if !confirming { pause_cursor(h, 153.0 + 9.0, 209.0 + fe.cursor.min(2) as f32 * 33.5, cursor_pulse(fe)); }
        }
    }
    // The YES/NO confirm box over the rows [L the d1=0xc text (187,188,266×16) and the d1=0xd list
    // (238,210,165×86) m0x11 rows 0x5df YES / 0x5e0 NO; the text is 0x1ff "RESTART: ARE YOU SURE?" or
    // 0x200 "QUIT: ARE YOU SURE?" [M 0x204408's msg-0x4b d1=6 cases]; the selection opens on NO
    // [L m0x1d:1; M :181/204 re-sends msg 0x1d=1].]
    if fe.confirming_restart || fe.confirming_quit {
        let text = if fe.confirming_quit { lbl(0x200, "QUIT: ARE YOU SURE?") } else { lbl(0x1ff, "RESTART: ARE YOU SURE?") };
        // Each centred in its control (PCSX2 m27, 2026-10-15: the question's middle y 197, YES 237, NO 270, the
        // arrow at the list's x + 9 like the MISSION list).
        label(h, font, &text, 187.0, 188.0, 266.0, 16.0, bright, false, 1.0);
        let yn = [0x5dfu32, 0x5e0];
        for (i, &id) in yn.iter().enumerate() {
            let c = if i == fe.confirm_sel { bright } else { dim };
            label(h, font, &lbl(id, if i == 0 { "YES" } else { "NO" }), 238.0, 237.0 - 8.0 + i as f32 * 33.5, 165.0, 16.0, c, false, 1.0);
        }
        pause_cursor(h, 238.0 + 9.0, 237.0 + fe.confirm_sel.min(1) as f32 * 33.5, cursor_pulse(fe));
    }
    // The hint bar (45,341,550×18) — the TAB's own label [M C_GCPAUSE_Handler 0x204408 swaps the
    // hint per tab on entry: MISSION 0x201 (:275), OBJECTIVES 0x202 (:239), CONTROLS 0x204 (:501),
    // SCORE 0x205 (:288); the confirm swaps it to 0x1000323 [M :160/175/198]]. The fallbacks are
    // the captures' footers [L PCSX2 captures].
    let hint_id = if fe.confirming_restart || fe.confirming_quit { 0x100_0323 } else {
        [0x201u32, 0x202, 0x204, 0x205][tab]
    };
    let hint_fb = match (tab, fe.confirming_restart || fe.confirming_quit) {
        (_, true) => "~A Select  ~B Back  ~V Scroll",
        (1, false) => "~A Hint  ~V Scroll  ~H Next",
        (2, false) => "~A Invert  ~V Scroll  ~H Next",
        _ => "~A Select  ~V Scroll  ~H Next",
    };
    // Dark words without a shadow on the bright bar (PCSX2 m21–m24, 2026-10-15).
    // PC: the CONTROLS tab's hint is the keyboard's (the pad's "○ Invert" has no meaning here).
    let hint_text = if tab == 2 && !(fe.confirming_restart || fe.confirming_quit) { "~H Next  ~B Back".to_string() } else { hint_wrap(lang, hint_id, hint_fb) };
    hint_row_s(h, font, &hint_text, 45.0, 341.0 + 2.5, gs(0x0d0904, 0xff), None, false); // middle 352 (m21–m27)
    // pause-hint: the objective-hint option box over the page (fe_pages::hintbox_elems).
    if let Some(view) = pause_hint_view(fe, font, lang) {
        draw_hint_box(h, &crate::fe_pages::hintbox_elems(&view), font, textures);
    }
}

/// pause-hint: the hint box's view this frame — [`hint_box_view`] over the open hint's text and
/// the OK row (Txt 0x266). None while no box is up.
pub fn pause_hint_view(fe: &FrontEnd, font: &nf_formats::hud::Font, lang: Option<&Lang>) -> Option<crate::fe_pages::HintBoxView> {
    let hint = fe.pause_hint?;
    let bind = |id: u32| -> String { lang.and_then(|l| l.bind(id)).unwrap_or("").to_string() };
    Some(hint_box_view(&bind(hint), &bind(crate::fe_pages::HINTBOX_OK_LABEL), font))
}

/// pause-hint: the option box's view for `text` — wrapped at memo w − 16 in FONTSerpLight (the
/// pause page's `font`) by [`font_word_wrap`], the box sized for those same lines, the two
/// pitches from the face's extent height and the OK row `ok`.
///
/// The size count is the box's OWN text, the first box of a pause included [M]:
/// `Menu_CreateOptionBox` 0x1f9608 sends the memo its text (msg 0x18 stores +0x1dc whether or not
/// it re-lays the memo [M Memo_SendMessage 0x21e108 case 0x18]), then pushes the box page with
/// msg 0x44 (jal 0x21c858 at 0x1f9770). The 0x44 clears the new page's +0x7a and, after its
/// page loop, runs `Page_Update(manager, manager+0x1bc, 0)` on it unconditionally [M
/// Manager_SendMessage 0x21c858: jal 0x21edc8 at 0x21cf30, a1 = +0x1bc in the delay slot
/// 0x21cf34, reached when the loop exits at 0x21cf20]. Page_Update's control walk (the manager is
/// live, +0x1d1 = 1 [M MenuManager_Create 0x21b908:132]) calls `Menu_Update` (jal 0x1f1dc0 at
/// 0x21f028) → `Memo_Update` 0x21e490 with the page visible, which wraps +0x1dc and counts
/// +0x281 [M :154-220]. The msg 0x65 that sizes the box (jal 0x1f1c18 at 0x1f980c) comes after.
/// [L the 07000005 pause: the first box, the reopened box and the second pause's first box
/// are identical and fit their text.]
pub fn hint_box_view(text: &str, ok: &str, font: &nf_formats::hud::Font) -> crate::fe_pages::HintBoxView {
    use crate::fe_pages::{hintbox_list_stride, hintbox_memo_stride, HintBoxView, HINTBOX_MEMO};
    let m = crate::fe_pages::control_rect(HINTBOX_MEMO.0, 200, HINTBOX_MEMO.1, HINTBOX_MEMO.2, HINTBOX_MEMO.3, HINTBOX_MEMO.4);
    // The memo's wrap width: w − (the SET 2 insets 0 + 0x10) − 0 [M Memo_Update 0x21e490:174-177].
    let lines: Vec<(String, f32)> = font_word_wrap(text, font, (m[2] - 16) as f32)
        .into_iter().map(|l| { let w = font.layout(&l, 0.0, 0.0).1; (l, w) }).collect();
    let size_lines = lines.len() as u32;
    let okw = font.layout(ok, 0.0, 0.0).1;
    let fh = font.line_height();
    HintBoxView { lines, size_lines, memo_stride: hintbox_memo_stride(fh), list_stride: hintbox_list_stride(fh), ok: (ok.to_string(), okw) }
}

/// `Font_WordWrapString` 0x1ef178 at scale 1, called until the text runs out (Memo_Update's loop
/// [M 0x21e490:166-224]). Each call takes one line:
/// - Before each character it stops once the running measure has reached `max_w`
///   (`if (width <= acc) break`), so the character that crosses the width is still counted and
///   the stop lands on the next one.
/// - A space or tab sets the break point (just after it) and adds nothing to the measure.
/// - Every other character adds w + pre + post + kern(prev, c) + 1 for its glyph (+4, +0xa, +0xc
///   of the 0x18-byte record) [M :129-146]. 0x92 measures as 0x27.
/// - A newline ends the line there.
/// - Stopping cuts the line back to the last break point. With none, it cuts one character
///   short of the stop.
/// - Running off the end of the text keeps it all: the width is not checked after the last
///   character.
///
/// The returned lines drop the break's trailing space (the drawn extent is the port's
/// `Font::layout`; the PS2 frames show the broken lines centred like the last one).
///
/// The game's measure differs from `Font::layout`, which charges spaces 1.25 × the space advance
/// and has no +1 per glyph. On 07000005's first hint, "...through the front door," is 370 by
/// this measure, over the memo's 368, and 357 by `layout`. [L the PS2 breaks after "front".]
pub fn font_word_wrap(s: &str, font: &nf_formats::hud::Font, max_w: f32) -> Vec<String> {
    let chars: Vec<char> = s.chars().collect();
    let mut out = Vec::new();
    let mut start = 0usize;
    // Font_WordWrapString returns no line for an empty string [M :101-103].
    while start < chars.len() {
        let rest = &chars[start..];
        let (mut acc, mut brk, mut prev, mut i) = (0.0f32, 0usize, 0u32, 0usize);
        let mut stopped = false;
        let mut newline = false;
        while i < rest.len() {
            if max_w <= acc { stopped = true; break; }
            let c = rest[i];
            i += 1;
            let code = nf_formats::hud::Lang::cp1252_code(c);
            match c {
                '\t' | ' ' => brk = i,
                '\n' => { brk = i; newline = true; break; }
                _ => if let Some(g) = game_glyph(font, code) {
                    acc += game_kern(font, code, prev) + g.pre as f32 + g.post as f32 + g.w as f32 + 1.0;
                },
            }
            prev = code;
        }
        let end = if newline || stopped {
            if brk == 0 { if stopped { i.saturating_sub(1) } else { brk } } else { brk }
        } else { rest.len() };
        if end == 0 { break; } // the game returns no line and Memo_Update stops [M :167]
        let line: String = rest[..end].iter().collect();
        out.push(line.trim_end_matches(['\n', ' ', '\t']).to_string());
        start += end;
    }
    out
}

/// The glyph `Font_WordWrapString` / `Font_GetKernAdjust` look up for `code`: none outside the
/// font's first..last, else the binary search over the code-sorted table — an exact hit, or the
/// record the search ends on [M 0x1ef178:116-139].
fn game_glyph(font: &nf_formats::hud::Font, code: u32) -> Option<&nf_formats::hud::Glyph> {
    if code < font.first as u32 || code > font.last as u32 { return None; }
    let (mut lo, mut hi) = (0i32, font.glyphs.len() as i32);
    let mut mid = hi;
    while lo <= hi {
        mid >>= 1;
        let g = font.glyphs.get(mid as usize)?;
        if code < g.code as u32 { hi = mid - 1; } else if code == g.code as u32 { return Some(g); } else { lo = mid + 1; }
        mid = lo + hi;
    }
    if hi < 0 { None } else { font.glyphs.get(hi as usize) }
}

/// `Font_GetKernAdjust` 0x1ee298(c, prev): prev's glyph's kern pairs, walked in order — the
/// first pair whose character is below `c` ends the walk with 0, a match returns its signed
/// adjustment. `c` is a signed char: 0x80 and above get 0.
fn game_kern(font: &nf_formats::hud::Font, c: u32, prev: u32) -> f32 {
    if c >= 0x80 || (c as u16) < font.first || (c as u16) > font.last { return 0.0; }
    let Some(g) = game_glyph(font, prev & 0xff) else { return 0.0 };
    for &(k, adj) in &g.kerns {
        if (k as u32) < c { return 0.0; }
        if k as u32 == c { return adj as f32; }
    }
    0.0
}

/// pause-hint: draws the box's elements above the pause page — the game pushes the box page at
/// layer 5 and parks the pause page at −5 [M Manager_SendMessage 0x21c858 case 0x44: the new
/// page's +0x78 = 5, the old one's 0xfffb], so the whole box is on top: the fill under its own
/// text, both under nothing of the pause page's (lower HUD layers draw later).
fn draw_hint_box(h: &mut Hud, elems: &[crate::fe_pages::PageElem], font: &nf_formats::hud::Font, textures: &[(u32, crate::scene::TextureImage)]) {
    use crate::fe_pages::ElemWhat;
    for e in elems {
        let [x, y, w, hh] = e.rect.map(|v| v as f32);
        let c = word_colour(e.colour);
        if c[3] <= 0.0 { continue; }
        match &e.what {
            ElemWhat::Tex { tex, uv } => {
                let c = sprite_colour(e.colour);
                if textures.iter().any(|(t, _)| t == tex) {
                    h.quad(Anchor::Centre, -6, *tex, 0, x, y, w, hh, *uv, (false, false), c);
                } else {
                    let (a, b) = (h.ndc(Anchor::Centre, x, y), h.ndc(Anchor::Centre, x + w, y + hh));
                    let p = |q: [f32; 2]| HudVertex { p: q, uv: [0.0, 0.0], c };
                    h.ndc_solid(-6, [p([a[0], a[1]]), p([b[0], a[1]]), p([b[0], b[1]]), p([a[0], a[1]]), p([b[0], b[1]]), p([a[0], b[1]])], c);
                }
            }
            ElemWhat::Pen { s, shadow, .. } if s.contains('~') => {
                // A line with a button token (the OK row's Txt 0x266 "Press ~A to Continue"): the
                // menu text renderer draws the token through `specialchar` [M Font_DrawText's ~
                // codes]; the port's hint-row path shows the PC key for it (`pc_key`). Centred on the
                // line's own centre; its quads move under the box's layers.
                let n0 = h.quads.len();
                hint_row_s(h, font, s, (x + w * 0.5) * MW / SW - 270.0, y * MH / SH - 15.0, c, None, *shadow);
                for q in &mut h.quads[n0..] { q.layer -= 6; }
            }
            ElemWhat::Pen { s, shadow, .. } => {
                if s.trim().is_empty() { continue; }
                let x0 = font.layout(s, 0.0, 0.0).0.first().map(|p| p.x).unwrap_or(0.0);
                h.text_scaled_tex(Anchor::Centre, font, -7, 0x0300_0003, s, x - x0, y, false, c, *shadow, 1.0);
            }
            _ => {}
        }
    }
}

/// fix-pause-menu2: a menu-space text row with the specialchar glyphs inline (the "~A Label" rows of
/// the CONTROLS/OBJECTIVES tabs). The game's list rows ARE menu text: `sprintf("%s %s", glyph, label)`
/// [M 0x1f44d8] rendered through the same text path as the hint bars — so the port reuses hint_bar's
/// tokenizer at a row pen (hint_bar already walks ~tokens with the SPECIALCHAR table).
fn glyph_row(h: &mut Hud, font: &nf_formats::hud::Font, text: &str, x640: f32, y640: f32, c: [f32; 4]) {
    hint_row(h, font, text, x640, y640, c, Some(x640));
}

/// The MISSION tab's row cursor: a small filled triangle pointing right at (x, y centre) [L the
/// captures' yellow arrow; the disc's own cursor sprite was not identified — the port's stand-in,
/// colour the title's yellow 0xfec43e [M page 0x40000009's 0x1b colour]].
/// The list cursor's colour: the list's highlight 0x7f7f7f plus the menu alpha pulse byte-wise
/// (`List_Update` 0x21a598:441-447 adds `Menu_AlphaGet` to each of r, g, b when +0x568 is set; `Menu_AlphaUpdate`
/// 0x1f3170: alpha = sin(counter)·64, counter += 0.2 per frame). PCSX2 11-19 (pause and fail lists): the arrow swings
/// from (128,66,10) to (238,165,26) — 0x7f−64 .. 0x7f+64 on the orange texel [L audits/pulse-1119, pulse-pause-1119].
fn cursor_pulse(fe: &FrontEnd) -> [f32; 4] {
    let v = (0x7f + fe.menu_alpha_get() as i32).clamp(0, 0xff) as u32;
    gs(v << 16 | v << 8 | v, 0xff)
}

fn pause_cursor(h: &mut Hud, x: f32, y: f32, c: [f32; 4]) {
    // The button atlas's ▶ cell (48,16), orange: PCSX2's pause cursor measures (249,128,19), x 154.5-169.8,
    // y 202.5-216.7 for the MISSION list's first row (07000005, 2026-11-19 [L audits/pause-1119]) — 7.5 left of
    // the yellow stand-in triangle's 162-177. `x` stays the list's cursor column.
    h.quad(Anchor::Centre, -3, crate::fe_pages::ATLAS_BUTTONS, 0, mx(x - 7.5), my(y - 7.5), mx(15.5), my(15.0), [48.5, 16.5, 15.0, 15.0], (false, false), c);
}

/// The mission-end pages. Outcome::Failed = the fail/death menu, menu-def page 0x40000042 [M
/// Mission_Update 0x182c60:78 creates it on death; handler P_ENDMISSION_Handler 0x216618].
/// Outcome::Complete = the results page 0x40000036 [M Mission_Update 0x182c60:74 sets +0x28;
/// P_NFRESULTS 0x208e78 fills it].
fn results_page(h: &mut Hud, fe: &FrontEnd, font: &nf_formats::hud::Font, hfont: &nf_formats::hud::Font, mfont: Option<&nf_formats::hud::Font>, lang: Option<&Lang>, textures: &[(u32, crate::scene::TextureImage)], cream: [f32; 4], bright: [f32; 4], dim: [f32; 4]) {
    let bind = |id: u32| -> String { lang.and_then(|l| l.bind(id)).unwrap_or("").to_string() };
    let lbl = |id: u32, fb: &str| -> String { let s = bind(id); if s.is_empty() { fb.into() } else { s } };
    match fe.outcome {
        Outcome::Failed => {
            // The fail menu's art [L page 0x40000042's controls: the plate 0x10000001 (45,107,550×266)
            // TEX 0x03000070, the Bond image 0x10000184 (385,121,202×218) TEX 0x030000db].
            tex_quad_or_plate(h, textures, 0x0300_0070, 45.0, 107.0, 550.0, 266.0, [0.0, 0.0, 512.0, 256.0], gs(0x7f7f7f, 0xff));
            // The burning woman, as on the pause page (crate::woman; flags 0x100 additive) at the control's colour
            // 0x7f7f7f50 [L the 0x10000184 control's m0x1b/0x1c] — dimmer than full.
            h.quad(Anchor::Centre, 0, 0x0300_00db, 1, mx(385.0), my(121.0), mx(202.0), my(218.0), [0.0, 0.0, 128.0, 128.0], (false, false), gs(0x7f7f7f, 0x50));
            // The header (105,120,431×16) LBL 0x2fd "Mission Failed", colour 0x7d6d59 [L the page's 0x10000001 control
            // m0x18/0x1b], centred in the control (Label_Update puts the label at ctrl.x + w/2 [M 0x218cb8:177-182])
            // in the same face size as the hint bar (PCSX2 07000005: the header's glyphs match the hint's).
            // Its format is "ff 03 fe 03" — face 3 FONTMedium, centred — in cream 0x645a49 [D 07000005 08000001, page
            // 0x40000042 control 0x10000001]; PCSX2 11-19 shows the spaced tan Medium letters (audits/fail-1119), the port
            // drew the body face.
            match mfont {
                Some(mf) => centred_tex(h, mf, 0x0300_00d8, -2, &lbl(0x2fd, "MISSION FAILED"), mx(105.0 + 215.5), my(138.0), gs(0x645a49, 0xff), true, 1.0),
                None => centred(h, font, -2, &lbl(0x2fd, "MISSION FAILED"), mx(105.0 + 215.5), my(134.0), gs(0x645a49, 0xff), true, 1.25),
            }
            // The rows: the 0x100001a4 list (197,186,246×115) holds exactly TWO items — m0x11 0x5bc "R E P L A Y"
            // (value 0) and 0x16c "Q U I T" (value 2) [L the mission menu-def, page 0x40000042]; the handler reads
            // the chosen item's VALUE (msg 0x35) [M P_ENDMISSION_Handler 0x216618:12-26], so the BaseMap arm 1 is
            // unreachable from this page. PCSX2 (07000005, 2026-10-15): REPLAY / QUIT, the yellow arrow left of the
            // selected row. Row pitch 40 like the pause list (the capture's two rows).
            let rows = [(0x5bcu32, "REPLAY"), (0x16c, "QUIT")];
            for (i, (id, fb)) in rows.iter().enumerate() {
                // The unselected row stays bright cream here (PCSX2 07000005 fail: REPLAY #dfe3e4, QUIT #e1dcc1), unlike
                // the pause list's dimmed rows.
                let c = if i == fe.cursor { bright } else { gs(0x7d6d59, 0xff) };
                // Centred on the list (Label_Update ctrl.x + w/2 [M 0x218cb8:177-182]); PCSX2 07000005: the row centres
                // at y 216 / 254 of 480, the arrow at x 205.
                centred(h, font, -2, &lbl(*id, fb), mx(197.0 + 123.0), my(223.0 + i as f32 * 38.0), c, false, 1.0);
            }
            pause_cursor(h, 205.0, 216.0 + fe.cursor.min(1) as f32 * 38.0, cursor_pulse(fe));
            // The hint (97,341,446×18) LBL 0x5c8 [L the page's 0x1000006f].
            // The hint control (97,341,446×18) is centred on x = 320 like the 540-wide bars hint_bar assumes [L]:
            // hint_bar takes the 540-bar's left edge.
            // Dark words on the bright bar like the pause page's, middle y 352 (PCSX2 07000005 fail, 2026-10-15).
            hint_row_s(h, font, &hint_wrap(lang, 0x5c8, "~A Select  ~V Scroll"), 320.0 - 270.0, 341.0 + 2.5, gs(0x0d0904, 0xff), None, false);
        }
        Outcome::Complete => {
            // The results page, drawn from its own page data [D page 0x40000036 — RESULTS_PAGE_ELEMENTS]
            // and P_NFRESULTS 0x208e78's fills [M :96-167]; compared with a PCSX2 capture of the same
            // page (Double Cross 07000004 finish, 2026-10-31). The backdrop is the page's aux movie
            // 0x07350048 (aux_movie_for); the furniture: the corner stamp, the header 0x2c5 in the header
            // face ("\xff\x01" NAME), the logo, the hint 0x2d0. The focus box 0x10000165 draws nothing
            // in the capture.
            corner_stamp(h);
            page_header(h, hfont, &lbl(0x2c5, "Results"));
            logo_stamp(h);
            // The score lines' face: "\xff\x03" = FONTMedium [D the NAME tags; M Font_ParseFormat case 5].
            let (mf, mtex) = match mfont { Some(m) => (m, MEDIUM_FONT_TEX), None => (font, 0x0300_0003) };
            let text = gs(CREAM, 0xff);
            // The medal emblem 0x10000166 [M :166-167 — the medal's texture at runtime; the static
            // 0x03000140 until the enter built the fields].
            let emblem = fe.results.as_ref().map_or(0x0300_0140, |rf| rf.emblem);
            tex_quad_or_plate(h, textures, emblem, 135.0, 80.0, 370.0, 186.0, [0.0, 0.0, 256.0, 128.0], gs(0x7f7f7f, 0xff));
            let (score, target_label, target) = match &fe.results {
                Some(rf) => {
                    // The medal text box 0x100001d1 (49,264,541×37): format "\xff\x03" [M :159], the
                    // composed "Congratulations!\nYou won a … Medal." [M :146-161]; each line centred on
                    // the box [L capture: both lines centred on x 320, middles 274 / 304 of 480].
                    let lines: Vec<&str> = rf.medal_text.lines().filter(|l| !l.trim().is_empty()).collect();
                    for (k, l) in lines.iter().enumerate() {
                        let mid = my(264.0) + RESULTS_MEDAL_FIRST_MID + k as f32 * RESULTS_MEDAL_PITCH;
                        medium_text(h, mf, mtex, l.trim(), mx(49.0 + 541.0 / 2.0), mid, 0, text);
                    }
                    (separate_number(rf.score), rf.target_label, separate_number(rf.target))
                }
                None => ("\u{2014}".to_string(), 0x2cd, "\u{2014}".to_string()),
            };
            // "Total Score:" 0x2cb (48,336,264×16) and the target line 0x1000002b (47,360,266×16): right-aligned
            // in their boxes ("\xfe\x02"), the numbers 0x10000167/0x10000168 (320,336/360,248×16) left-aligned
            // [D the NAME tags; M Label_Update 0x218cb8 — x = ctrl.x (+ w when right-aligned), y = ctrl.y + h/2
            // + font height/2 − 1]. The target label is the medal's own [M :163-164: 0x2cc..0x2cf].
            let target_fb = match target_label { 0x2cc => "Platinum Medal Target:", 0x2cd => "Gold Medal Target:",
                0x2ce => "Silver Medal Target:", _ => "Bronze Medal Target:" };
            medium_label(h, mf, mtex, &lbl(0x2cb, "Total Score:"), (48.0, 336.0, 264.0, 16.0), 2, text);
            medium_label(h, mf, mtex, &score, (320.0, 336.0, 248.0, 16.0), 0, text);
            medium_label(h, mf, mtex, &lbl(target_label, target_fb), (47.0, 360.0, 266.0, 16.0), 2, text);
            medium_label(h, mf, mtex, &target, (320.0, 360.0, 248.0, 16.0), 0, text);
            let _ = (bright, dim);
            // The hint (50,419,540×21) LBL 0x2d0 [L the page's control #2] — the page's own action.
            hint_bar(h, font, &hint_wrap(lang, 0x2d0, "~A Continue  ~X Stats  ~Y Dossier"), 50.0, 419.0, cream);
        }
    }
}

/// The third menu face's atlas: FontTable 0x2dd8b0[2] = {tex 0x030000d8, FONTMedium 0x305a78} [L read
/// live 2026-10-31]; 512×128 in the front-end archive [L nf-extract tex-list 07000048.bin].
pub const MEDIUM_FONT_TEX: u32 = 0x0300_00d8;

/// One control of a menu-def page as the port draws it: the control id, its authored rect (640×480),
/// the bound label / texture, and the font + alignment its NAME format string selects (the "\xff n" /
/// "\xfe n" codes `Font_ParseFormat` 0x1ee3e0 reads [M]; None = no NAME tag). The page's header
/// container (b 13) is not an element.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PageElement {
    pub id: u32,
    pub rect: (i16, i16, i16, i16),
    pub label: Option<u32>,
    pub texture: Option<u32>,
    pub font: Option<u8>,
    pub align: Option<u8>,
}

const fn pe(id: u32, rect: (i16, i16, i16, i16), label: Option<u32>, texture: Option<u32>, font: Option<u8>, align: Option<u8>) -> PageElement {
    PageElement { id, rect, label, texture, font, align }
}

/// The Mission Stats page 0x40000037's controls, in the page data's order [D 08000002; pinned by
/// tests/stats_page_elements.rs against the disc]: the list 0x10000022, the header, the hint, the
/// corner stamp, the logo.
pub const STATS_PAGE_ELEMENTS: [PageElement; 5] = [
    pe(0x1000_0022, (60, 78, 520, 324), None, None, None, None),
    pe(0x1000_0001, (50, 40, 376, 17), Some(0x2d1), None, Some(1), None),
    pe(0x1000_0001, (50, 419, 540, 21), Some(0x49d), None, Some(2), Some(3)),
    pe(0x1000_0224, (340, 198, 255, 255), None, Some(0x0300_014c), Some(2), Some(3)),
    pe(0x1000_0001, (434, 38, 156, 43), None, Some(0x0300_016d), Some(2), Some(3)),
];

/// The results page 0x40000036's controls, in the page data's order [D 08000002; pinned by
/// tests/stats_page_elements.rs]: header, hint, the two score labels (FONTMedium, right-aligned),
/// the focus box, the medal emblem, the two numbers (FONTMedium), the medal text box, the corner
/// stamp, the logo.
pub const RESULTS_PAGE_ELEMENTS: [PageElement; 11] = [
    pe(0x1000_0001, (50, 40, 376, 17), Some(0x2c5), None, Some(1), None),
    pe(0x1000_0001, (50, 419, 540, 21), Some(0x2d0), None, Some(2), Some(3)),
    pe(0x1000_0001, (48, 336, 264, 16), Some(0x2cb), None, Some(3), Some(2)),
    pe(0x1000_002b, (47, 360, 266, 16), Some(0x2cd), None, Some(3), Some(2)),
    pe(0x1000_0165, (63, 389, 51, 44), Some(2), None, Some(2), Some(3)),
    pe(0x1000_0166, (135, 80, 370, 186), None, Some(0x0300_0140), Some(2), Some(3)),
    pe(0x1000_0167, (320, 336, 248, 16), Some(2), None, Some(3), None),
    pe(0x1000_0168, (320, 360, 248, 16), Some(2), None, Some(3), None),
    pe(0x1000_01d1, (49, 264, 541, 37), Some(0xffff_ffff), None, None, None),
    pe(0x1000_0224, (340, 198, 255, 255), None, Some(0x0300_014c), Some(2), Some(3)),
    pe(0x1000_0001, (434, 38, 156, 43), None, Some(0x0300_016d), Some(2), Some(3)),
];

/// The font + alignment codes of a control's NAME tag (`ControlDef::name_raw`): the tag is a wide
/// string (one u16 per char, the high byte 0 — the parse's "wide→narrow" note), read until the first
/// NUL char; 0xff n selects FontTable[n − 1], 0xfe n the alignment [M Font_ParseFormat 0x1ee3e0].
pub fn name_format(raw: &[u8]) -> (Option<u8>, Option<u8>) {
    let chars: Vec<u16> = raw.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|&c| c != 0).collect();
    let (mut font, mut align) = (None, None);
    let mut i = 0;
    while i < chars.len() {
        match chars[i] {
            0xff => { font = chars.get(i + 1).map(|&c| c as u8); i += 2; }
            0xfe => { align = chars.get(i + 1).map(|&c| c as u8); i += 2; }
            0xfb | 0xfc => i += 2,
            _ => i += 1,
        }
    }
    (font, align)
}

/// The authored 640×480 rect in the menu's 512×448 screen space — the controls' rects are scaled on
/// creation: the stats list 0x10000022 (60,78,520×324) runs at (48,73,416×302) [L the live control's
/// +0x70..+0x76, 2026-10-31] (rounded).
fn hud_rect(r: (i16, i16, i16, i16)) -> (f32, f32, f32, f32) {
    let sx = |v: i16| (v as f32 * SW / MW).round();
    let sy = |v: i16| (v as f32 * SH / MH).round();
    (sx(r.0), sy(r.1), sx(r.2), sy(r.3))
}

/// The stats list's row stride — the list font's height × 1.1 [M List_Init 0x219488:75] = 19.8 [L the
/// live control's +0x530, 2026-10-31].
pub const STATS_LIST_STRIDE: f32 = 19.8;
/// The four columns' widths (percent) and alignments (1 left, 2 right) [M P_NFSTATS 0x209938:50-53;
/// L the live +0x508/+0x51c = 35/21/21/24, 1/2/2/2].
pub const STATS_LIST_WIDTHS: [u32; 4] = [35, 21, 21, 24];
pub const STATS_LIST_ALIGN: [u32; 4] = [1, 2, 2, 2];
/// The striped rows' plate: the colour arm 0x73 stores at +0x548 [M 0x209938:49 — 0x0f050580] and
/// List_Update passes as the sprite colour, over the single atlas texel (38,19) of 0x03000042 [M
/// 0x21a598:271-287; disasm 0x21a98c-0x21aa30: uv args 38, 19, 1, 1, colour = +0x548]. The texel is
/// white [D tex-export 07000048 entry 5 #0].
pub const STATS_PLATE_COLOUR: u32 = 0x0f05_0580;
/// The highlighted row: the list's cursor row is row 0 (the header) [L the live +0x560 = the first
/// row, 2026-10-31] and the capture shows the row after it — "Bond Moves" — in the highlight colour
/// 0x7f7f7f (+0x540 [M List_Init 0x219488:88]), every other row in 0x645a49 (+0x53c, set by the
/// page's msg 0x1b [L the live +0x53c]).
pub const STATS_HIGHLIGHT_ROW: usize = 1;

/// The Mission Stats list [M List_Update 0x21a598, the game's own coordinates in the 512×448 screen]:
/// - row k's text sprite sits at y = list.y + k·stride + stride (+ the component offset, 0 [L]) and
///   x = list.x + 2 + Σ widths[j<k]·(w − 16)·0.01, right-aligned cells moved by boxW − extent with
///   boxW = w·0.01·width [M :300-415];
/// - even rows get the plate at y = list.y + k·stride + 3, the list's full width, stride tall
///   [M :271-287];
/// - only the rows that fit are drawn: visible = h / stride [M :175].
fn stats_list(h: &mut Hud, font: &nf_formats::hud::Font, rows: &[(String, String, String, String)]) {
    let (lx, ly, lw, lh) = hud_rect(STATS_PAGE_ELEMENTS[0].rect);
    let stride = STATS_LIST_STRIDE;
    let visible = (lh / stride) as usize;
    let plate_c = gs(STATS_PLATE_COLOUR >> 8, STATS_PLATE_COLOUR & 0xff);
    let mut offs = [0.0f32; 4];
    let mut acc = 0u32;
    for (j, o) in offs.iter_mut().enumerate() {
        *o = acc as f32;
        acc = ((acc as f32 + STATS_LIST_WIDTHS[j] as f32 * (lw - 16.0) * 0.01) as u32) & 0xffff;
    }
    for (k, r) in rows.iter().enumerate().take(visible) {
        let top = k as f32 * stride + ly;
        if k % 2 == 0 {
            h.quad(Anchor::Centre, 2, 0x0300_0042, 0, lx, (top + 3.0).trunc(), lw, stride.trunc(), [38.25, 19.25, 0.5, 0.5], (false, false), plate_c);
        }
        let y = (top + stride).trunc();
        let c = if k == STATS_HIGHLIGHT_ROW { gs(0x7f7f7f, 0xff) } else { gs(CREAM, 0xff) };
        for (j, cell) in [&r.0, &r.1, &r.2, &r.3].into_iter().enumerate() {
            if cell.is_empty() { continue; }
            let x0 = (offs[j] + lx + 2.0).trunc();
            let x = if STATS_LIST_ALIGN[j] == 2 {
                let boxw = (lw * 0.01 * STATS_LIST_WIDTHS[j] as f32).trunc();
                (x0 + boxw - font.layout(cell, 0.0, 0.0).1).trunc()
            } else { x0 };
            h.text(Anchor::Centre, font, -2, cell, x, y, false, c, false);
        }
    }
}

/// The corner stamp 0x10000224 (TEX 0x0300014c, uv (1,1)+(255,255) from its msg 0x2d [D]): the black
/// corner with the orange edge at the bottom right of the results/stats pages. Its rect (340,198,255×255)
/// lands UNSCALED in the 512×448 screen: the capture's edge points (500,412)…(630,376) of 640×480
/// fit the texture's curve drawn 1:1 at (340,198) of 512×448 within ±3 units [L PCSX2 07000004 finish,
/// 2026-10-31], and the list pages' (539,393) copy is off-screen there — PCSX2 shows nothing on those
/// pages [L m06/m10/m12]. It skips the 640→512 scale because `MenuManager_Create`'s placement arms
/// are an if / else-if chain: the id-0x10000224 arm writes (0x154, 0xc6) and so never reaches the
/// `FixupResolution` arm, and its 255×255 size stays authored [M 0x21b908:305-314] (U-052, settled).
/// The results/stats pages and the 007 Bonus page (same control, same data) share this draw.
/// Layer f1 0x2d: behind the list plates (0x28) and the text.
/// Only the part inside the 512-wide screen is drawn: on PS2 the rest is off-screen, and the wide
/// window would otherwise show the curve running on past the backdrop's right edge.
/// Every page of the front end's menu def (07000048 08000002) whose control list carries the corner
/// stamp 0x10000224 shown (msg 0x2b 6) [D; pinned by fe_corner_stamp_pages.rs].
pub const CORNER_STAMP_PAGES: [u32; 22] = [
    0x4000_0012, 0x4000_0013, 0x4000_0014, 0x4000_0017, 0x4000_001a, 0x4000_001b, 0x4000_001c, 0x4000_001d,
    0x4000_0022, 0x4000_0023, 0x4000_0025, 0x4000_0027, 0x4000_0028, 0x4000_002c, 0x4000_002d, 0x4000_002e,
    0x4000_0031, 0x4000_0036, 0x4000_0037, 0x4000_0038, 0x4000_003e, 0x4000_003f,
];

fn corner_stamp(h: &mut Hud) {
    let w = SW - 340.0; // 172 of the 255 texels
    h.quad(Anchor::Centre, 3, 0x0300_014c, 0, 340.0, 198.0, w, 255.0, [1.0, 1.0, w, 255.0], (false, false), gs(0x7f7f7f, 0xff));
}

/// The medal text box's line layout [L PCSX2 07000004 finish: line middles 274 / 304 of 480 = 9.3 below
/// the box top and 28 apart in the 512×448 screen].
const RESULTS_MEDAL_FIRST_MID: f32 = 9.3;
const RESULTS_MEDAL_PITCH: f32 = 28.0;

/// `Font_GetTextExtent`'s height for a one-line string: the face's line advance, glyph 0's h + the
/// font's gap + 1 [M __Font_DrawText 0x1ee598:65-71; `Font::line_height`] — SerpLight's 12 + 5 + 1 = 18,
/// × 1.1 = the stats list's live stride 19.8 [L] (tests/stats_page_elements.rs pins it).
fn font_height(font: &nf_formats::hud::Font) -> f32 {
    font.line_height()
}

/// A label control's text in a given face [M Label_Update 0x218cb8:173-206]: x = ctrl.x, + w when
/// right-aligned (align 2), + w/2 when centred (3), the draw then moving the text left by its extent
/// (or half) [M Font_DrawText 0x1eee48]; y = ctrl.y + h/2 + font height/2 − 1 (truncated).
#[allow(clippy::too_many_arguments)]
fn medium_label(h: &mut Hud, font: &nf_formats::hud::Font, tex: u32, s: &str, rect: (f32, f32, f32, f32), align: u8, c: [f32; 4]) {
    if s.is_empty() { return; }
    let (bx, by, bw, bh) = hud_rect((rect.0 as i16, rect.1 as i16, rect.2 as i16, rect.3 as i16));
    let ext = font.layout(s, 0.0, 0.0).1;
    let x = match align { 2 => bx + bw - ext, 3 => bx + (bw / 2.0).trunc() - ext * 0.5, _ => bx };
    let y = (by + ((bh as i32) >> 1) as f32 + font_height(font) * 0.5 - 1.0).trunc();
    h.text_scaled_tex(Anchor::Centre, font, -2, tex, s, x.trunc(), y, false, c, false, 1.0);
}

/// One centred text line whose ink middle sits at `mid` (512×448 screen).
#[allow(clippy::too_many_arguments)]
fn medium_text(h: &mut Hud, font: &nf_formats::hud::Font, tex: u32, s: &str, xc: f32, mid: f32, layer: i32, c: [f32; 4]) {
    let (placed, ext) = font.layout(s, 0.0, 0.0);
    let (mut lo, mut hi) = (f32::MAX, f32::MIN);
    for p in &placed {
        lo = lo.min(p.y);
        hi = hi.max(p.y + font.glyphs[p.glyph].h as f32);
    }
    let off = if placed.is_empty() { 0.0 } else { (lo + hi) * 0.5 };
    h.text_scaled_tex(Anchor::Centre, font, layer - 2, tex, s, (xc - ext * 0.5).trunc(), (mid - off).trunc(), false, c, false, 1.0);
}

/// `SeparateNumber` 0x1dec78 — the score texts' comma grouping: "%d" under 1000, "%d,%.3d" under
/// a million, "%d,%.3d,%.3d" above [M the sprintf formats at 0x30d098/0x30d090; the third arm's
/// dropped args are the decompiler's — the groups are thousands/hundreds-of-thousands/millions].
pub fn separate_number(v: u32) -> String {
    let thousands = (v / 1000) % 1000;
    if v / 1_000_000 == 0 {
        if thousands == 0 { format!("{}", v % 1000) }
        else { format!("{},{}", thousands, v % 1000) }
    } else {
        format!("{},{:03},{:03}", v / 1_000_000, thousands, v % 1000)
    }
}

/// `hint`-style fallback for the menu_overlay-external drawers (a bound hint or the literal).
fn hint_wrap(lang: Option<&Lang>, id: u32, fallback: &str) -> String {
    let s = lang.and_then(|l| l.bind(id)).unwrap_or("").to_string();
    if s.is_empty() { fallback.into() } else { s }
}

/// The five-slot wheel the list pages draw [M the rows' CONTROL records on pages 0x40000025/
/// 0x40000023/0x4000001c/0x4000002b (parsed 2026-10-14): slot 0 (323,123,317×17), slot 1 (333,152,307×17),
/// slot 2 (304,182,336×17), slot 3 (333,211,307×17), slot 4 (323,241,317×17); the static colours are
/// 0x7d6d59xx with alpha 0x40/0x80/0xff (slot 2 selected)]. `Label_Update` 0x218cb8:177-182 centres a
/// label's sprite at ctrl.x + ctrl.w/2 (the default label format DAT_003096c0 = ff 02 fe 03 — SerpLight
/// + centre [M Label_Init 0x218638:53]), and :202-206 centres it vertically.
const WHEEL_Y: [f32; 5] = [123.0, 152.0, 182.0, 211.0, 241.0];
const WHEEL_X: [f32; 5] = [323.0, 333.0, 304.0, 333.0, 323.0];
const WHEEL_W: [f32; 5] = [317.0, 307.0, 336.0, 307.0, 317.0];

fn wheel(h: &mut Hud, fe: &FrontEnd, font: &nf_formats::hud::Font, lang: Option<&Lang>, label: impl Fn(&FrontEnd, usize) -> String, base: [f32; 4]) {
    wheel_dim(h, fe, font, lang, label, |_, _| false, base);
}

/// The multiplayer wheels' preview textures, loaded after MENU_TEXTURES so the fixed indices stay put [L the MP
/// row tables' +0x00 hashes].
pub fn mp_textures() -> &'static [u32] {
    static T: std::sync::OnceLock<Vec<u32>> = std::sync::OnceLock::new();
    T.get_or_init(|| {
        let mut v: Vec<u32> = MP_SCENARIO_ROWS.iter().map(|r| r.0).chain(MP_MAP_ROWS.iter().map(|r| r.0))
            .chain(MP_CHARACTERS.iter().map(|r| r.0)).chain(MP_OPTIONS_ROWS.iter().map(|r| r.0)).chain(MP_BOTS_ROWS.iter().map(|r| r.0))
            .chain([0x0300_0199u32, 0x0300_0159, 0x0300_015c, 0x0300_0169, 0x0300_01a0])   // the Join Game panels + slot images [L page 0x40000019]
            // The Setup page's prompt images: team Phoenix/MI6 and the handicap cross [M C_RBMPSETUP 0x20de58].
            .chain([0x0300_01a1u32, 0x0300_01a2, 0x0300_01a3])
            // mp-hud-real: the debriefing's portraits (`mp_characters_small` @0x2df8f8 +0x00, the
            // handler's msg-0x24 sends [M 0x212198:159-166]) and its placeholders [L page 0x40000033].
            .chain(MP_CHARACTERS_SMALL.iter().map(|r| r.0))
            .chain([0x0300_015du32, 0x0300_0156, 0x0300_016b])
            // The 007 Bonus page's reward pictures (REWARD_TEXT's tier textures, msg 0x24 into
            // 0x100001cf [M P_NFBONUS 0x209670:23]) — never loaded before, so the page drew no card.
            .chain(nf_game::progress::REWARD_TEXT.iter().flat_map(|r| r.iter().map(|t| t.1)))
            // The FONTMedium atlas (face 3 [L FontTable 0x2dd8b0[2]]) and the credits' background
            // label TEX 0x03000129 [D page 0x40000030 control 0x1000023c].
            .chain([0x0300_00d8u32, crate::fe_pages::CREDITS_BG_TEX])
            // The card box's frame atlas (SET 0xe [D 08000002]) — P_PARISENUM's box.
            .chain([crate::fe_pages::ATLAS_BOX])
            // SET 0xc's atlas — the Records / Controls title band [D 08000002].
            .chain([crate::fe_pages::ATLAS_SETC])
            .filter(|h| *h != 0 && !MENU_TEXTURES.contains(h)).collect();
        v.sort_unstable(); v.dedup(); v
    })
}

/// A wheel over `n` rows centred on `cursor` (the MP pages keep their own row counters).
#[allow(clippy::too_many_arguments)]
fn wheel_at(h: &mut Hud, font: &nf_formats::hud::Font, n: usize, cursor: usize, label: impl Fn(usize) -> String, locked: impl Fn(usize) -> bool, base: [f32; 4]) {
    for d in -2i32..=2 {
        let r = cursor as i32 + d;
        if r < 0 || r >= n as i32 { continue; }
        let row = r as usize;
        let slot = (d + 2) as usize;
        let (mut c, scale) = match d { 0 => (base, 1.25), -1 | 1 => (dimmed(base, 0x80), 1.0), _ => (dimmed(base, 0x40), 1.0) };
        if locked(row) { c = gs(0x484848, match d { 0 => 0x80, -1 | 1 => 0x40, _ => 0x20 }); }
        left_text(h, font, &label(row), mx(WHEEL_X[slot]), my(WHEEL_Y[slot] + 8.5 + 6.0), c, true, scale);
    }
}

fn wheel_dim(h: &mut Hud, fe: &FrontEnd, font: &nf_formats::hud::Font, _lang: Option<&Lang>, label: impl Fn(&FrontEnd, usize) -> String, locked: impl Fn(&FrontEnd, usize) -> bool, base: [f32; 4]) {
    for (row, d) in fe.wheel() {
        let slot = (d + 2) as usize;
        let (mut c, scale) = match d {
            0 => (base, 1.25),
            -1 | 1 => (dimmed(base, 0x80), 1.0),
            _ => (dimmed(base, 0x40), 1.0),
        };
        // Locked rows go grey at half the slot's alpha [M Menu_UpdateWheel 0x1f8388:210-234: 0x48484880 selected,
        // 0x48484840 the neighbours, 0x48484820 the outer rows].
        if locked(fe, row) { c = gs(0x484848, match d { 0 => 0x80, -1 | 1 => 0x40, _ => 0x20 }); }
        let s = label(fe, row);
        // The label sprite centres in its control: x = ctrl.x + ctrl.w/2, y = ctrl.y + ctrl.h/2
        // [M Label_Update 0x218cb8:177-182 (x), :202-206 (y); the default format's fe 03].
        // Left-aligned at the control's x, vertically centred (PCSX2 07000048 codename/difficulty/missions,
        // 2026-10-15: the selected row's ink starts at x 303, the neighbours' at 331, middles at 162/193/221).
        let _ = WHEEL_W;
        left_text(h, font, &s, mx(WHEEL_X[slot]), my(WHEEL_Y[slot] + 8.5 + 6.0), c, true, scale);
    }
}

fn dimmed(mut c: [f32; 4], a: u32) -> [f32; 4] { c[3] = gs(0, a)[3]; c }

/// A wheel page's description, wrapped to 500 units and centred in its plate (50,301,540×113): the lines' middles at
/// pitch 28 around y 366 (PCSX2 07000048 codename/difficulty/missions, 2026-10-15: two lines at 352/380, one at 366).
fn desc_block(h: &mut Hud, font: &nf_formats::hud::Font, text: &str, c: [f32; 4]) {
    // The wrap width is 505 640-space units: PCSX2 keeps the 502-unit codename line ("…not be able to") and breaks the
    // 509-unit Skyrail line before "deserted" (m06, m47).
    let lines = wrap_px(text, font, mx(505.0));
    let n = lines.len().min(4);
    for (i, line) in lines.iter().take(4).enumerate() {
        let mid = 366.0 + (i as f32 - (n as f32 - 1.0) / 2.0) * 28.0;
        centred(h, font, -2, line, mx(320.0), my(mid + 6.0), c, true, 1.0);
    }
}

/// The codename option pages' rows [L pages 0x4000002d / 2e / 31: the label controls at x 54-57 (301 wide, 16
/// tall), the value controls at x 348-351 (219 wide; the sliders' bars (365,86/114,187×16)), the description plate
/// (50,355,540×40); the selected row 0x7d6d59ff, the others 0x73330fc0 (the controls' msg 0x1b / 0x1c)]. PCSX2
/// m32/m38/m40 (2026-10-15): the ◀ ▶ arrows at x 357 / 555 around the selected row's value.
/// The Controller Setup page's two controls side by side, at the page data's own rects [L the
/// 0x40000022 dump, docs/systems/cn-controls-page.md]: the style list 0x10000025 (60,109,316,24)
/// showing the selected style's name, and the Y-Axis row — the label 1170 (0x492) at (376,113) and
/// the value control 0x100000c9 at (461,109,99,25) ("Normal"/"Inverted"). The generic `opt_list`
/// stacks rows in one label/value column pair, which drew these two on top of each other.
fn cn_controls_rows(h: &mut Hud, fe: &FrontEnd, font: &nf_formats::hud::Font, lang: Option<&Lang>) {
    let bind = |id: u32| -> String { lang.and_then(|l| l.bind(id)).unwrap_or("").to_string() };
    let on = gs(CREAM, 0xff);
    let off = gs(0x73330f, 0xc0);
    let sc = 1.3;
    // The style list's ◀ ▶: the atlas arrows, bright and larger than the option rows' (PCSX2 11-19: ~27×24 of
    // 640, (240,130,19) [L audits/cn2-1119]).
    let arrow = |h: &mut Hud, cx: f32, cy: f32, left: bool| atlas_arrow_sized(h, cx, cy, left, 22.0, [1.0, 1.0, 1.0, 1.0]);
    let rows = fe.opt_rows();
    let value_txt = |i: usize| -> String {
        let Some(r) = rows.get(i) else { return String::new() };
        let v = fe.opt_value(r.ctrl);
        r.items.iter().find(|it| it.2 == v).or(r.items.first()).map_or(String::new(), |it| if it.0 != 0 { bind(it.0) } else { it.1.to_string() })
    };
    // The style list: the name centred in its 316×24 box.
    let (sel0, sel1) = (fe.cursor == 0, fe.cursor == 1);
    let mid0 = 109.0 + 12.0;
    centred(h, font, -2, &value_txt(0), mx(60.0 + 158.0), my(mid0 + 6.0), if sel0 { on } else { off }, true, sc);
    if sel0 { arrow(h, 75.0, mid0, true); arrow(h, 357.0, mid0, false); } // PCSX2 11-19: x 61-88 and 345-370
    // The Y-Axis label and its value control. Both are cream whatever the focus: the label
    // 0x10000001 LBL 0x492 (376,113,83×16) and the button 0x100000c9's label carry 0x645a49ff in
    // both msg 0x1b and 0x1c [D page 0x40000022], and P_CNCONTROLS_Handler sends them no colour
    // [M 0x213cd0 — only the value text (0x3bd / 0x206) via msg 0x18]. The option-row pair
    // (cream / 0x73330fc0) is the style list 0x10000025's own [D its msg 0x1b / 0x1c].
    let mid1 = 109.0 + 12.5;
    let c1 = on;
    // The Y-Axis pair at the base face size: PCSX2 draws it smaller than the style name (11-19,
    // "Y-Axis" ~39 units wide on 640 [L audits/cn2-1119]); the port drew it at the rows' 1.3.
    let sc1 = 1.0;
    if let Some(r) = rows.get(1) { left_text(h, font, &bind(r.label), mx(376.0), my(mid1 + 5.0), c1, true, sc1); }
    let value1 = value_txt(1);
    centred(h, font, -2, &value1, mx(461.0 + 49.5), my(mid1 + 5.0), c1, true, sc1);
    // The arrows clear the word: "Inverted" runs wider than the fixed 55.5 either side.
    let (placed, _) = font.layout(&value1, 0.0, 0.0);
    let ink = placed.first().zip(placed.last()).map_or(0.0, |(p0, pl)| pl.x + font.glyphs[pl.glyph].w as f32 - p0.x);
    let half = (ink * sc1 / (mx(1.0) - mx(0.0)) / 2.0 + 12.0).max(55.5);
    if sel1 { arrow(h, 510.5 - half, mid1, true); arrow(h, 510.5 + half, mid1, false); }
}

fn opt_list(h: &mut Hud, fe: &FrontEnd, font: &nf_formats::hud::Font, lang: Option<&Lang>) {
    let bind = |id: u32| -> String { lang.and_then(|l| l.bind(id)).unwrap_or("").to_string() };
    let rows = fe.opt_rows();
    let (lx, sc) = match fe.page { Page::CnAv => (56.0, 1.22), _ => (54.0, 1.3) };
    let on = gs(CREAM, 0xff);
    let off = gs(0x73330f, 0xc0);
    // The selected row's ◀ ▶: the atlas arrows with the menu alpha pulse (PCSX2 11-19: dim in the Advanced /
    // Multiplayer Options frames, bright in Bot Setup's — the same pulse [L audits/cn2-1119, pulse-env-1119]).
    let arrow = |h: &mut Hud, cx: f32, cy: f32, left: bool| atlas_arrow_c(h, cx, cy, left, cursor_pulse(fe));
    let rect = |h: &mut Hud, x0: f32, y0: f32, x1: f32, y1: f32, c: [f32; 4]| {
        let (a, b) = (h.ndc(Anchor::Centre, mx(x0), my(y0)), h.ndc(Anchor::Centre, mx(x1), my(y1)));
        let q = |p: [f32; 2]| HudVertex { p, uv: [0.0, 0.0], c };
        h.ndc_solid(-2, [q([a[0], a[1]]), q([b[0], a[1]]), q([b[0], b[1]]), q([a[0], a[1]]), q([b[0], b[1]]), q([a[0], b[1]])], c);
    };
    for (i, r) in rows.iter().enumerate() {
        let sel = i == fe.cursor;
        let c = if sel { on } else { off };
        let mid = r.y + 8.0;
        left_text(h, font, &bind(r.label), mx(lx), my(mid + 6.0), c, true, sc);
        let v = fe.opt_value(r.ctrl);
        match r.kind {
            OptKind::List => {
                let it = r.items.iter().find(|it| it.2 == v).or(r.items.first());
                if let Some(it) = it {
                    let txt = if it.0 != 0 { bind(it.0) } else { it.1.to_string() };
                    centred(h, font, -2, &txt, mx(457.0), my(mid + 6.0), c, true, sc);
                }
                if sel { arrow(h, 357.0, mid, true); arrow(h, 555.0, mid, false); }
            }
            OptKind::Slider => {
                // The bar: a pale track with the yellow fill to the value (PCSX2 m38).
                let (x0, x1) = (365.0, 552.0);
                // PCSX2 11-19 AV Options (audits/av-1119): track (172,169,172), fill (255,137,22) — the atlas orange at
                // full — 14 tall; the older m38 read (#c8c8c8 / #d4952b) was through the CRT filter's tint.
                rect(h, x0, mid - 7.0, x1, mid + 7.0, gs(0x565456, 0xff));
                rect(h, x0, mid - 7.0, x0 + (x1 - x0) * v as f32 / 100.0, mid + 7.0, gs(0x80450b, 0xff));
                if sel { arrow(h, 357.0, mid, true); arrow(h, 560.0, mid, false); }
            }
            OptKind::Action => {}
        }
    }
    // The description of the selected row at its current value [L table 0x2e4a18], centred in the plate.
    if let Some(r) = rows.get(fe.cursor) {
        if let Some(d) = opt_desc(r.ctrl, fe.opt_value(r.ctrl)) {
            centred(h, font, -2, &bind(d), mx(320.0), my(375.0 + 6.0), gs(CREAM, 0xff), true, 1.0);
        }
    }
}

/// Left-aligned text: the first glyph's ink starts at screen x `x`.
fn left_text(h: &mut Hud, font: &nf_formats::hud::Font, s: &str, x: f32, y: f32, c: [f32; 4], shadow: bool, scale: f32) {
    let x0 = font.layout(s, 0.0, 0.0).0.first().map(|p| p.x).unwrap_or(0.0) * scale;
    h.text_scaled(Anchor::Centre, font, -2, s, x - x0, y, false, c, shadow, scale);
}

/// Centre one text row at 640-space x `xc` [M `__Font_DrawText` 0x1eee48:69-71 — the format's fe 03
/// flag 2 applies `x -= width * 0.5`; every menu label carries fe 03 (Label_Init 0x218638:53's
/// DAT_003096c0). The port's `text_scaled` pen starts at x, so the half-width shift lands here.]
/// A label centred in its control rect (640-space x, y, w, h) like `Label_Update` 0x218cb8 — horizontally at
/// x + w/2 (:177-182) and vertically on y + h/2 (:202-206). `centred`'s pen y sits ~6 units above the glyphs'
/// middle (measured against PCSX2's pause/fail captures, 2026-10-15).
fn label(h: &mut Hud, font: &nf_formats::hud::Font, s: &str, x: f32, y: f32, w: f32, hh: f32, c: [f32; 4], shadow: bool, scale: f32) {
    centred(h, font, -2, s, mx(x + w / 2.0), my(y + hh / 2.0 + 6.0), c, shadow, scale);
}

fn centred(h: &mut Hud, font: &nf_formats::hud::Font, layer: i32, s: &str, xc: f32, y: f32, c: [f32; 4], shadow: bool, scale: f32) {
    // The drawn ink of one row: the glyph quads span [gx, gx + gw] (quad() maps both corners, so
    // the anchor is only an origin shift — the glyphs are left-edged at their pen x), giving
    // [p0.x, plast.x + gwlast] · scale. Its centre goes to `xc` — the game's fe 03 centring
    // [M 0x1eee48:69-71 applies x -= width*0.5 to the same measure the draw uses].
    let ink_centre = || -> f32 {
        let (placed, _) = font.layout(s, 0.0, 0.0);
        match (placed.first(), placed.last()) {
            (Some(p0), Some(pl)) => ((p0.x + pl.x + font.glyphs[pl.glyph].w as f32) / 2.0) * scale,
            _ => 0.0,
        }
    };
    let mid = ink_centre();
    h.text_scaled(Anchor::Centre, font, layer, s, xc - mid, y, false, c, shadow, scale);
}

/// `centred` for a font with its own atlas texture (the header face 0x03000005 — see page_header).
fn centred_tex(h: &mut Hud, font: &nf_formats::hud::Font, tex: u32, layer: i32, s: &str, xc: f32, y: f32, c: [f32; 4], shadow: bool, scale: f32) {
    let ink_centre = || -> f32 {
        let (placed, _) = font.layout(s, 0.0, 0.0);
        match (placed.first(), placed.last()) {
            (Some(p0), Some(pl)) => ((p0.x + pl.x + font.glyphs[pl.glyph].w as f32) / 2.0) * scale,
            _ => 0.0,
        }
    };
    let mid = ink_centre();
    h.text_scaled_tex(Anchor::Centre, font, layer, tex, s, xc - mid, y, false, c, shadow, scale);
}

/// The page header: the header control's own band (50,40,376×17) with the label centred in it
/// [M every list page's header control (parsed 2026-10-14); Label_Update 0x218cb8:177-182 centres at
/// ctrl.x + ctrl.w/2 = 238, :202-206 vertically at 48.5; the label colour is the control's own
/// msg-0x1b 0x7d6d59ff → 0x645a49ff (MenuManager_Create 0x21b908:238-243's rewrite)].
/// The font is the control's own msg-0x23 (page-def NAME tag −8) format override: the header
/// controls carry "\xff\x01" (font select 1 = FONTNFont2, the bold-italic face, texture
/// 0x03000005) — Label_Init 0x218638 stamps the SerpLight default (DAT_003096c0 [L ee_snapshot
/// 0x3096c0 = ff 02 fe 03 …]) on every label, then MenuManager_Create 0x21b908:255-274 sends the
/// page's 32-byte (UTF-16, compacted) NAME string as msg 0x23 [M Label_SendMessage 0x218890:100-104
/// sprintf's it over label+0x94 and points label+0xc0 at it]; Font_ParseFormat 0x1ee3e0 stops at
/// the first NUL, so the effective format is the \xff\x01 font select [L the page dump: header
/// NAME = ff 00 01 00 00 00 …]. FontTable[0] = {tex 0x03000005, FONTNFont2 0x305a58} [L
/// ee_snapshot 0x2dd8b0].]
fn page_header(h: &mut Hud, hfont: &nf_formats::hud::Font, s: &str) {
    page_header_y(h, hfont, s, HEADER_RECT.1);
}

/// The header control's authored rect: (50,40,376×17) on every page that has one, bar the MP
/// Scenario Options page 0x40000012's y 39 and the 540-wide copies on 0x4000001d / 0x40000020
/// (same x, y and h, so the same pen) [D menu-def 08000002; tests/page_titles.rs pins it].
pub const HEADER_RECT: (i32, i32, i32, i32) = (50, 40, 376, 17);

/// The header's pen (x, baseline y) in the 512×448 screen for an authored header y:
/// `MenuManager_Create` puts the type-5 control through `FixupResolution` (50,40,376×17 → 40,37,
/// 300×15) [M 0x21b908:305-314, 0x21b610], then `Label_Update` (no `fe` tag → left, x = ctrl.x)
/// sets the sprite's y = (short)(ctrl.y + h/2 + extent_h·0.5 + page.y − 1), the extent height being
/// the face's line advance (FONTNFont2: 13 + 6 + 1 = 20) [M 0x218cb8:178-205; Font_GetTextExtent
/// 0x1ef588 → 0x1ee598:65-71]. With the page at 0: (40, 53) — the old fixed 54.5·448/480 = 50.9
/// drew every title about 2.5 units of 480 high against the PCSX2 stats/results captures.
pub fn page_header_pen(hfont: &nf_formats::hud::Font, y640: i32) -> (f32, f32) {
    let [x, y, _, hh] = crate::fe_pages::control_rect(0x1000_0001, 5, HEADER_RECT.0, y640, HEADER_RECT.2, HEADER_RECT.3);
    (x as f32, (y as f32 + (hh >> 1) as f32 + hfont.line_height() * 0.5 - 1.0).trunc())
}

/// `page_header` for a page whose header control sits at authored y `y640`.
fn page_header_y(h: &mut Hud, hfont: &nf_formats::hud::Font, s: &str, y640: i32) {
    // The pen at the control's x; the ink starts at the first glyph's own offset from it, as every
    // left-aligned label draws (draw_page_elems).
    let (px, py) = page_header_pen(hfont, y640);
    let x0 = hfont.layout(s, 0.0, 0.0).0.first().map(|p| p.x).unwrap_or(0.0);
    h.text_scaled_tex(Anchor::Centre, hfont, -1, 0x0300_0005, s, px - x0, py, false, gs(CREAM, 0xff), true, 1.0);
}

/// The panel behind the rows [M pages 0x40000025/0x40000023/0x4000001c/0x4000002b control (50,53,590×295)
/// TEX 0x030000b3].
fn panel(h: &mut Hud) {
    quad640(h, 0x0300_00b3, 50.0, 53.0, 590.0, 295.0, [0.0, 0.0, 512.0, 256.0], gs(0x7f7f7f, 0xff));
}

/// The ring emblem stack: the page's ring-masked preview UNDER the gold ring, both (114,118,150×150)
/// [M the emblem controls on pages 0x40000025/0x40000023/0x4000001c/0x4000002b; the ring's f1 layer
/// (0x1c) is below the preview's (0x1d/0x1e) and lower layers draw on top [M hud.rs finish]]. The
/// preview is clipped to the ring's circle — the game masks it (the port's square preview poked out
/// of the ring as a visible box [L render compare]).
fn emblem(h: &mut Hud, preview: u32, ring: u32) {
    emblem_col(h, preview, ring, gs(0x7f7f7f, 0xff), gs(0x7f7f7f, 0xff));
}

/// `emblem` with per-quad colours (the locked rows' preview dims to 0x60 [M 0x1f8388's 0x60606060]).
fn emblem_col(h: &mut Hud, preview: u32, ring: u32, c: [f32; 4], ring_c: [f32; 4]) {
    // The ring texture 0x030000bf only masks the preview to the disc: PCSX2 shows the preview filling the 150-unit
    // circle with no rim or square of its own (07000048 codename/difficulty/missions, 2026-10-15).
    let _ = (ring, ring_c);
    circle_clipped_quad(h, preview, 114.0, 118.0, 150.0, 150.0, [0.0, 0.0, 128.0, 128.0], c);
}

/// A textured quad clipped to the rect's inscribed circle: 24 vertical strips, each the chord of the
/// circle at that x range, UVs proportional. The game masks the preview to the ring (the emblem
/// draw order + the square-box render); a `HudFrame` has no per-pixel mask, so the port clips
/// geometrically — 24 strips' chord steps are under 0.1 px at the 150-px emblem.
fn circle_clipped_quad(h: &mut Hud, tex: u32, x: f32, y: f32, w: f32, hh: f32, uv: [f32; 4], c: [f32; 4]) {
    let n = 96;
    let (cx, cy, r) = (x + w / 2.0, y + hh / 2.0, w / 2.0);
    for k in 0..n {
        let sx0 = x + w * k as f32 / n as f32;
        let sx1 = x + w * (k + 1) as f32 / n as f32;
        // The chord at the strip's FAR edge: a rectangle's corners must stay inside the circle, so
        // the y range is clipped at the edge farther from the centre (the strip then sits a hair
        // inside the circle — under 0.1 px at the 150-px emblem — never poking out).
        let dx = (sx1 - cx).max(cx - sx0);
        let half = (r * r - dx * dx).max(0.0).sqrt();
        if half <= 0.0 { continue; }
        let (sy0, sy1) = (cy - half, cy + half);
        let u0 = uv[0] + (sx0 - x) / w * uv[2];
        let v0 = uv[1] + (sy0 - y) / hh * uv[3];
        quad_uv(h, tex, mx(sx0), my(sy0), mx(sx1 - sx0), my(sy1 - sy0), [u0, v0, (sx1 - sx0) / w * uv[2], (sy1 - sy0) / hh * uv[3]], c);
    }
}

/// The logo (434,38,156×43 TEX 0x0300016d) and the stamp (the 0x10000224 control, whose position
/// `MenuManager_Create` forces to (340,198) [M 0x21b908:305-314], 255×255 TEX 0x0300014c).
fn logo_stamp(h: &mut Hud) {
    quad640(h, 0x0300_016d, 434.0, 38.0, 156.0, 43.0, [0.0, 0.0, 256.0, 128.0], gs(0x7f7f7f, 0xff));
}

/// The "Play without saving" confirm box [M the pages' plate controls (50,301,540×113) LBL
/// runtime-filled; the text Txt 0x10000bb].
fn confirm_box(h: &mut Hud, font: &nf_formats::hud::Font, text: &str, opt: &str, c: [f32; 4]) {
    // PCSX2 m07 (2026-10-15): a translucent grey box (51..589 × 146..333) centred on y 240 over the page, the lines
    // centred on x 320 at pitch 19 (blank lines kept), wrapped near 470 units; then the option line (~A/~B glyphs
    // inline) 37 below the last [M Menu_CreateOptionBox 0x1f9608: ok-only box, option 0x10001d6; height = memo +
    // options·0x15 + 0x36, centred vertically: (448 − h)/2].
    let lines = wrap_px(text, font, mx(470.0));
    let n = lines.len().min(9) as f32;
    let hh = n * 19.0 + 18.0 + 55.0;
    let top = 240.0 - hh / 2.0;
    let (a, b) = (h.ndc(Anchor::Centre, mx(51.0), my(top)), h.ndc(Anchor::Centre, mx(589.0), my(top + hh)));
    let gc = [0.5, 0.5, 0.5, 0.45];
    let q = |p: [f32; 2]| HudVertex { p, uv: [0.0, 0.0], c: gc };
    h.ndc_solid(-1, [q([a[0], a[1]]), q([b[0], a[1]]), q([b[0], b[1]]), q([a[0], a[1]]), q([b[0], b[1]]), q([a[0], b[1]])], gc);
    for (i, line) in lines.iter().take(9).enumerate() {
        let mid = top + 22.0 + i as f32 * 19.0;
        hint_row(h, font, line, 50.0, mid - 9.0, c, None);
    }
    hint_row(h, font, opt, 50.0, top + 22.0 + (n - 1.0) * 19.0 + 37.0 - 9.0, c, None);
}

/// The hint bar with the game's button glyphs [M the bars at (50,419,540×21); the strings carry ~A/~B/
/// ~X/~Y/~V/~H/~S placeholders and the menu text renderer draws them through the `specialchar` table
/// 0x2dd8d8 — texture 0x03000075, per-token (u, v, w, h, advance) [M the table's bytes]. The port's
/// earlier 64×64-atlas 0x03000042 tiles were a guess, and ~A (the ✕) fell back to the font's letter X
/// — both wrong against the PCSX2 captures. fix-menus-real: the bar's label CENTRES in the bar [M
/// Label_Update 0x218cb8:177-182 sets the sprite x to ctrl.x + ctrl.w/2 = 320 (the default label
/// format's fe 03) — the PCSX2 captures show the footer hints centred; the port's old left edge at
/// x=50 was the control's x, not the text's anchor].]
fn hint_bar(h: &mut Hud, font: &nf_formats::hud::Font, text: &str, x640: f32, y640: f32, c: [f32; 4]) {
    // The words' middle sits at the bar's y + h/2 + 2.5 (PCSX2 m03/m05/m06/m10/m12/m15: 432 for the 21-tall bars at 419).
    hint_row(h, font, text, x640, y640 + 4.5, c, None);
}

/// One "~X label" row: centred on the 540-wide bar at `x640` (hint bars), or left-aligned with its first ink at
/// `left` (640-space; the controls list's columns).
fn hint_row(h: &mut Hud, font: &nf_formats::hud::Font, text: &str, x640: f32, y640: f32, c: [f32; 4], left: Option<f32>) {
    hint_row_s(h, font, text, x640, y640, c, left, true);
}

/// `hint_row` with the text shadow switchable (the pause bar's dark words have none).
#[allow(clippy::too_many_arguments)]
/// The port's keyboard + mouse bindings as the pause CONTROLS tab lists them: (key, the game's action label — 0 for a
/// port-only action, the fallback text). Keep in step with the key handling in lib.rs (`KeyCode::*` reads and the
/// mouse buttons) — W/S/A/D move, the mouse looks, left button fires, right button zooms, Space jumps, C/Ctrl
/// crouch, R reloads, E acts, B toggles the alt-fire mode, Q/the wheel cycle weapons, G cycles gadgets, V switches the
/// goggles' vision mode (the pad's action 13), Esc pauses. 14 rows fill the tab's two 7-row columns.
pub const PC_CONTROLS: [(&str, u32, &str); 14] = [
    ("W A S D", 0x100_01ad, "Move/Strafe"), ("Mouse", 0x100_01b9, "Look/Turn"), ("L Click", 0x100_01a2, "Fire"),
    ("R Click", 0, "Aim / Zoom"), ("Space", 0x100_01a4, "Jump"), ("C", 0x100_019c, "Crouch"), ("R", 0, "Reload"),
    ("E", 0, "Action"), ("B", 0x100_01a3, "Alt. Fire"), ("Wheel / Q", 0, "Cycle Weapon"),
    ("G", 0x100_019f, "Cycle Gadget"), ("V", 0x100_01b3, "Vision Mode"), ("1 2 3", 0, "Select Weapon"),
    ("Esc", 0x100_01aa, "Pause"),
];

/// The driving missions' keyboard + mouse bindings, the driving counterpart of `PC_CONTROLS`:
/// (key, the game's action label id from USATxt.dat, the fallback text). The driving labels are
/// the game's own controls vocabulary block, bank 0, ids 0x30a-0x315 [M USATxt.dat parsed with
/// Lang::parse; 0x30a Gas, 0x30b Brake, 0x30c Steer Left-Right, 0x30d Fire, 0x30e "Cycle Weapon ",
/// 0x30f Previous Weapon, 0x310 Next Weapon, 0x311 Use Gadget, 0x312 Look back, 0x313 Camera View,
/// 0x314 E-Brake, 0x315 Pause; bank 1: 0x100032a Brake/Reverse, 0x100032b Handbrake; no
/// secondary-fire or reload label exists — those two rows use id 0 + fallback like the on-foot
/// table's port-only rows]. The keys are the port's mapping onto the game's driving actions
/// [S docs/systems/driving-pc-input.md §3; the code is nf-game's
/// `input::driving::{KeyboardMouse, pc_driving_bindings, PcDrivingInput}` — steering rides the
/// analog axis because the game's digital steer actions are unconsumed, and the vehicle layer's
/// own ramp (move_toward, 0.25/tick after a ±0.2 dead zone) shapes the digital input].
pub const PC_DRIVING_CONTROLS: [(&str, u32, &str); 13] = [
    ("A D / ← →", 0x30c, "Steer Left-Right"), ("W", 0x30a, "Gas"), ("S", 0x100_032a, "Brake/Reverse"),
    ("Space", 0x314, "E-Brake"), ("L Click", 0x30d, "Fire"), ("B", 0, "Alt. Fire"),
    ("Wheel ↑ / Q", 0x310, "Next Weapon"), ("Wheel ↓", 0x30f, "Previous Weapon"),
    ("R Click / E", 0x311, "Use Gadget"), ("C", 0x313, "Camera View"), ("Tab / M3", 0x312, "Look back"),
    ("R", 0, "Reload"), ("Esc", 0x315, "Pause"),
];

/// The PC port's key for a menu hint token: the game's ~A/~B/... button glyphs are PlayStation pad buttons
/// (`specialchar` 0x2dd8d8); on PC the hint bars name the keyboard key `key_action` maps to that action instead (the
/// user, 2026-10-15: "the controller layout is for Playstation controllers. But this is a PC port"). The objective
/// bullets ~I/~J are not buttons and keep the game's glyphs.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum KeyCap { Text(&'static str), UpDown, LeftRight }
pub fn pc_key(token: char) -> Option<KeyCap> {
    Some(match token {
        'A' => KeyCap::Text("Enter"),     // ✕ — Action::Confirm (Enter / Space)
        'B' => KeyCap::Text("Esc"),       // △ — Action::Back (Esc / Backspace)
        'V' => KeyCap::UpDown,            // the D-pad scroll — the arrow keys / W S
        'H' => KeyCap::LeftRight,         // the D-pad left/right — change a value / next tab
        'Y' => KeyCap::Text("Tab"),       // □ — Action::Side (Tab / E)
        'X' => KeyCap::Text("Del"),       // ○ — delete / invert
        'S' => KeyCap::Text("Enter"),     // Start
        _ => return None,
    })
}
const KEYCAP_SCALE: f32 = 0.8;
fn keycap_w(font: &nf_formats::hud::Font, cap: KeyCap) -> f32 { keycap_w_k(font, cap, 1.0) }
fn keycap_w_k(font: &nf_formats::hud::Font, cap: KeyCap, k: f32) -> f32 {
    match cap {
        KeyCap::Text(t) => (font.layout(t, 0.0, 0.0).1 * KEYCAP_SCALE + mx(10.0)) * k,
        KeyCap::UpDown | KeyCap::LeftRight => mx(22.0) * k,
    }
}
/// A keyboard keycap at screen x `x` (its left edge), centred on screen y `ymid`: a dark key face with a light rim
/// and the key's name (or arrows) on it.
fn draw_keycap(h: &mut Hud, font: &nf_formats::hud::Font, cap: KeyCap, x: f32, ymid: f32, c: [f32; 4]) { draw_keycap_k(h, font, cap, x, ymid, c, 1.0) }
fn draw_keycap_k(h: &mut Hud, font: &nf_formats::hud::Font, cap: KeyCap, x: f32, ymid: f32, c: [f32; 4], k: f32) {
    let w = keycap_w_k(font, cap, k);
    let hh = my(18.0);
    let (x0, y0, x1, y1) = (x, ymid - hh / 2.0, x + w, ymid + hh / 2.0);
    let rect = |h: &mut Hud, a: (f32, f32), b: (f32, f32), col: [f32; 4]| {
        let (pa, pb) = (h.ndc(Anchor::Centre, a.0, a.1), h.ndc(Anchor::Centre, b.0, b.1));
        let q = |p: [f32; 2]| HudVertex { p, uv: [0.0, 0.0], c: col };
        h.ndc_solid(-2, [q([pa[0], pa[1]]), q([pb[0], pa[1]]), q([pb[0], pb[1]]), q([pa[0], pa[1]]), q([pb[0], pb[1]]), q([pa[0], pb[1]])], col);
    };
    // The key face is always dark with a cream label; the rim takes the row's colour (dark on the pause page's bright
    // bar, cream elsewhere).
    let rim = [c[0], c[1], c[2], c[3] * 0.85];
    let face = gs(0x0e0a08, 0xe0);
    let c = gs(CREAM, 0xff);
    let t = mx(1.2);
    rect(h, (x0, y0), (x1, y1), rim);
    rect(h, (x0 + t, y0 + t), (x1 - t, y1 - t), face);
    match cap {
        KeyCap::Text(label) => {
            let lw = font.layout(label, 0.0, 0.0).1 * KEYCAP_SCALE * k;
            h.text_scaled(Anchor::Centre, font, -2, label, x0 + (w - lw) / 2.0, ymid + my(7.5 * KEYCAP_SCALE), false, c, false, KEYCAP_SCALE * k);
        }
        KeyCap::UpDown | KeyCap::LeftRight => {
            let (cx, cy, a) = ((x0 + x1) / 2.0, ymid, my(4.0));
            let tri = |h: &mut Hud, p: [(f32, f32); 3]| {
                let q = |pt: (f32, f32), h: &Hud| HudVertex { p: h.ndc(Anchor::Centre, pt.0, pt.1), uv: [0.0, 0.0], c };
                let v = [q(p[0], h), q(p[1], h), q(p[2], h), q(p[0], h), q(p[2], h), q(p[2], h)];
                h.ndc_solid(-2, v, c);
            };
            if cap == KeyCap::UpDown {
                tri(h, [(cx - a, cy - my(1.0)), (cx + a, cy - my(1.0)), (cx, cy - my(1.0) - a)]);
                tri(h, [(cx - a, cy + my(1.0)), (cx + a, cy + my(1.0)), (cx, cy + my(1.0) + a)]);
            } else {
                tri(h, [(cx - mx(1.5), cy - a), (cx - mx(1.5), cy + a), (cx - mx(1.5) - a, cy)]);
                tri(h, [(cx + mx(1.5), cy - a), (cx + mx(1.5), cy + a), (cx + mx(1.5) + a, cy)]);
            }
        }
    }
}

fn hint_row_s(h: &mut Hud, font: &nf_formats::hud::Font, text: &str, x640: f32, y640: f32, c: [f32; 4], left: Option<f32>, shadow: bool) {
    // One pass collects each item's ink span relative to the row's pen origin (text glyphs sit at
    // [p0.x − gw0/2, plast.x + gwlast/2] — the per-glyph quads centre at their pen x — and an icon's
    // quad centres at its pen x, so [−iw/2, +iw/2]); the row's ink centre then goes to the bar's
    // centre [M Label_Update 0x218cb8:177-182 puts the label sprite at ctrl.x + ctrl.w/2].
    enum Item { Text { x: f32, ink: (f32, f32) }, Icon { tex: u32, uv: [f32; 4], w: f32, hh: f32, ink: (f32, f32) } }
    let mut items: Vec<Item> = Vec::new();
    let mut adv_sum = 0.0f32;
    // A word that follows an icon starts ~6 units after the icon's ink (PCSX2 m03/m06/m23, 2026-10-15: 6–8 units).
    let mut after_icon: Option<f32> = None;
    let mut rest = text;
    while let Some(t) = rest.find('~') {
        let (before, after) = rest.split_at(t);
        if !before.is_empty() {
            let (placed, nat) = font.layout(before, 0.0, 0.0);
            let (a, b) = match (placed.first(), placed.last()) {
                (Some(p0), Some(pl)) => (p0.x, pl.x + font.glyphs[pl.glyph].w as f32),
                _ => (0.0, nat),
            };
            if let Some(e) = after_icon.take() { adv_sum = e + mx(6.0) - a; }
            items.push(Item::Text { x: adv_sum, ink: (adv_sum + a, adv_sum + b) });
            // A word's trailing spaces don't advance the pen far enough before the next icon: PCSX2 leaves ~10 units
            // from the word's last ink to the icon (07000005 fail menu, 2026-10-15).
            adv_sum = (adv_sum + nat).max(adv_sum + b + mx(10.0));
        }
        let tok = after.chars().nth(1).unwrap_or(' ');
        if let Some(cap) = pc_key(tok) {
            let iw = keycap_w(font, cap);
            items.push(Item::Icon { tex: 0, uv: [0.0; 4], w: iw, hh: my(18.0), ink: (adv_sum, adv_sum + iw) });
            after_icon = Some(adv_sum + iw);
            adv_sum += iw + mx(6.0);
            rest = &after[2.min(after.len())..];
            if rest.starts_with(' ') { rest = &rest[1..]; adv_sum += 4.0; }
            continue;
        }
        match after.chars().nth(1).and_then(|t| SPECIALCHAR.iter().find(|s| s.0 == t)) {
            Some(&(_, tex, u, v, w, hh, adv)) => {
                let (iw, ih) = (mx(w * ICON_SCALE), my(hh * ICON_SCALE));
                // The icon occupies [pen, pen + iw] and its word follows ~6 units after (PCSX2 07000005 fail
                // menu 2026-10-15: "✕ Select" — a 6-unit gap; the table's advance alone overlapped the next word).
                let _ = adv;
                items.push(Item::Icon { tex, uv: [u, v, w, hh], w: iw, hh: ih, ink: (adv_sum, adv_sum + iw) });
                after_icon = Some(adv_sum + iw);
                adv_sum += iw + mx(6.0);
            }
            _ => { adv_sum += mx(16.0); }
        }
        rest = &after[2.min(after.len())..];
        if rest.starts_with(' ') { rest = &rest[1..]; adv_sum += 4.0; }
    }
    if !rest.is_empty() {
        let (placed, nat) = font.layout(rest, 0.0, 0.0);
        let (a, b) = match (placed.first(), placed.last()) {
            (Some(p0), Some(pl)) => (p0.x, pl.x + font.glyphs[pl.glyph].w as f32),
            _ => (0.0, nat),
        };
        if let Some(e) = after_icon.take() { adv_sum = e + mx(6.0) - a; }
        items.push(Item::Text { x: adv_sum, ink: (adv_sum + a, adv_sum + b) });
    }
    let ink_lo = items.iter().map(|i| match i { Item::Text { ink, .. } | Item::Icon { ink, .. } => ink.0 }).fold(f32::MAX, f32::min);
    let ink_hi = items.iter().map(|i| match i { Item::Text { ink, .. } | Item::Icon { ink, .. } => ink.1 }).fold(f32::MIN, f32::max);
    // The bar's centre: ctrl.x + ctrl.w/2 = 50 + 540/2 = 320 in 640-space [L the parsed bars].
    let bar_c = mx(x640 + 270.0);
    // A centred row wider than its 540-unit bar shrinks to fit (the PC keycaps are wider than the pad icons).
    let k = if left.is_none() && ink_hi - ink_lo > mx(530.0) { mx(530.0) / (ink_hi - ink_lo) } else { 1.0 };
    let pen0 = match left { Some(lx) => mx(lx) - ink_lo, None => bar_c - (ink_lo + ink_hi) * k / 2.0 };
    if std::env::var_os("NF_DEBUG_HINT").is_some() { eprintln!("[hint] text={text:?} items={} ink=({ink_lo},{ink_hi}) bar_c={bar_c} pen0={pen0}", items.len()); }
    // Label_Update centres the label vertically in its 18-px control [M 0x218cb8:202-206]: PCSX2 puts every hint
    // row's centre ~y + 9 (main menu 430, pause/fail 350 of 480 — 2026-10-13/15 captures); the port's text pen
    // drew it ~16 higher.
    let y = my(y640 + 15.0);
    // Draw from the collected items: each text segment re-lays-out at its absolute pen (the ink
    // spans land where the measure put them), the icons at theirs.
    let mut rest = text;
    let mut ti = 0usize;
    let mut pen_at = |items: &Vec<Item>, i: usize| match &items[i] { Item::Text { x, .. } => *x, Item::Icon { .. } => 0.0 };
    let _ = &mut pen_at;
    let mut seg_pen = 0.0f32;
    while let Some(t) = rest.find('~') {
        let (before, after) = rest.split_at(t);
        if !before.is_empty() {
            if let Item::Text { x, .. } = &items[ti.min(items.len() - 1)] { seg_pen = *x; }
            let x = pen0 + seg_pen * k;
            h.text_scaled(Anchor::Centre, font, -2, before, x, y, false, c, shadow, k);
            let (placed, nat) = font.layout(before, 0.0, 0.0);
            let ink_end = placed.last().map_or(nat, |pl| pl.x + font.glyphs[pl.glyph].w as f32);
            seg_pen = (seg_pen + nat).max(seg_pen + ink_end + mx(10.0));
            ti += 1;
        }
        let tok = after.chars().nth(1).unwrap_or(' ');
        if let Some(cap) = pc_key(tok) {
            if let Item::Icon { ink, .. } = &items[ti.min(items.len() - 1)] { seg_pen = ink.0; }
            draw_keycap_k(h, font, cap, pen0 + seg_pen * k, y - my(6.5), c, k);
            seg_pen += keycap_w(font, cap) + mx(6.0);
            ti += 1;
            rest = &after[2.min(after.len())..];
            if rest.starts_with(' ') { rest = &rest[1..]; seg_pen += 4.0; }
            continue;
        }
        match after.chars().nth(1).and_then(|t| SPECIALCHAR.iter().find(|s| s.0 == t)) {
            Some(&(_, tex, u, v, w, hh, adv)) => {
                if let Item::Icon { ink, .. } = &items[ti.min(items.len() - 1)] {
                    let (lo, hi) = (ink.0, ink.1);
                    let _ = (lo, hi);
                }
                let iw = mx(w * ICON_SCALE);
                let ih = my(hh * ICON_SCALE);
                // The icon's ink [pen − iw/2, pen + iw/2] — same anchor as the measure pass.
                // Level with the text's middle (PCSX2: the ✕/scroll icons sit level with their words; drawn from
                // y − ih + 12 they hung ~8 low).
                // The icons keep their own colours when the words are dark (the pause bar).
                let ic = if shadow { c } else { gs(0x7f7f7f, 0xff) };
                // Centred on the words' middle (the pen y sits ~6.5 below it): the 20-unit buttons land where they did, the small
                // objective bullets level with their text (PCSX2 m22).
                h.quad(Anchor::Centre, -2, tex, 0, pen0 + seg_pen * k, y - my(6.5) - ih * k / 2.0, iw * k, ih * k, [u, v, w, hh], (false, false), ic);
                let _ = adv;
                seg_pen += iw + mx(6.0);
                ti += 1;
            }
            _ => { seg_pen += mx(16.0); }
        }
        rest = &after[2.min(after.len())..];
        if rest.starts_with(' ') { rest = &rest[1..]; seg_pen += 4.0; }
    }
    if !rest.is_empty() {
        if let Some(Item::Text { x, .. }) = items.last() { seg_pen = *x; }
        h.text_scaled(Anchor::Centre, font, -2, rest, pen0 + seg_pen * k, y, false, c, shadow, k);
    }
}

/// A textured quad in the menu's 640 × 480 space. Anchor::Centre keeps every quad inside the centred
/// 4:3 picture: the game draws the 640×480 menu space as a centred 4:3 image with black bars at the
/// sides [L PCSX2 captures; the port's Anchor::Stretch quads filled the
/// whole 16:9 window]. At a 4:3 window Centre ≡ Stretch, so 4:3 renders are unchanged.
#[allow(clippy::too_many_arguments)]
/// The ◀ / ▶ of the MP pick and value rows: the button atlas's 16×16 arrow cells (48,0) ◀ / (48,16) ▶ — orange
/// triangles (236,122,20) [D 0x03000042, SET 3 COMPONENT 6's uv] — at full colour 0x7f7f7fff, 16×16 of the 512×448
/// screen centred on (cx, cy) of 640×480. PCSX2 draws them orange, ~18×14 on 640 with soft edges (Join Game,
/// Bot Setup) [L 2026-11-19, audits/mpmenus-1119]; the port's flat yellow triangles were a stand-in.
/// The Dossier spinners' arrows (Records, Rewards): the same atlas cells, dim — PCSX2 measures (148,75,10), ~0.6 of
/// the bright arrows' orange [L 2026-11-19, audits/list2-1119; the CRT filter makes the level approximate].
const SPINNER_ARROW: [f32; 4] = [0.6, 0.6, 0.6, 1.0];

fn atlas_arrow_sized(h: &mut Hud, cx: f32, cy: f32, left: bool, size: f32, c: [f32; 4]) {
    let (w, hh) = (size * MW / SW, size * MH / SH);
    // Layer -3, in front of the row plates and box frames (the triangles' layer) — at 0 the style box's edge cut the ◀'s tip.
    h.quad(Anchor::Centre, -3, crate::fe_pages::ATLAS_BUTTONS, 0, mx(cx - w / 2.0), my(cy - hh / 2.0), mx(w), my(hh), [48.5, if left { 0.5 } else { 16.5 }, 15.0, 15.0], (false, false), c);
}

fn atlas_arrow_c(h: &mut Hud, cx: f32, cy: f32, left: bool, c: [f32; 4]) {
    let (w, hh) = (16.0 * MW / SW, 16.0 * MH / SH);
    // Layer -3, in front of the row plates and box frames (the triangles' layer) — at 0 the style box's edge cut the ◀'s tip.
    h.quad(Anchor::Centre, -3, crate::fe_pages::ATLAS_BUTTONS, 0, mx(cx - w / 2.0), my(cy - hh / 2.0), mx(w), my(hh), [48.5, if left { 0.5 } else { 16.5 }, 15.0, 15.0], (false, false), c);
}

fn atlas_arrow(h: &mut Hud, cx: f32, cy: f32, left: bool) {
    let (w, hh) = (16.0 * MW / SW, 16.0 * MH / SH);
    h.quad(Anchor::Centre, -3, crate::fe_pages::ATLAS_BUTTONS, 0, mx(cx - w / 2.0), my(cy - hh / 2.0), mx(w), my(hh), [48.5, if left { 0.5 } else { 16.5 }, 15.0, 15.0], (false, false), gs(0x7f7f7f, 0xff));
}

fn quad640(h: &mut Hud, tex: u32, x: f32, y: f32, w: f32, hh: f32, uv: [f32; 4], c: [f32; 4]) {
    quad_uv(h, tex, mx(x), my(y), mx(w), my(hh), uv, c);
}

/// A textured quad at screen-pixel coords with the quad's own uv rect (the circle strips need it).
#[allow(clippy::too_many_arguments)]
fn quad_uv(h: &mut Hud, tex: u32, x: f32, y: f32, w: f32, hh: f32, uv: [f32; 4], c: [f32; 4]) {
    h.quad(Anchor::Centre, 0, tex, 0, x, y, w, hh, uv, (false, false), c);
}

/// A flat coloured plate (the menu backdrop / the confirm box), inside the centred 4:3 band — see
/// `quad640` [L PCSX2 captures].
fn plate(h: &mut Hud, x: f32, y: f32, w: f32, hh: f32, c: [f32; 4]) {
    let (a, b) = (h.ndc(Anchor::Centre, x, y), h.ndc(Anchor::Centre, x + w, y + hh));
    let p = |q: [f32; 2]| HudVertex { p: q, uv: [0.03, 0.03], c };
    let v = [p([a[0], a[1]]), p([b[0], a[1]]), p([b[0], b[1]]), p([a[0], a[1]]), p([b[0], b[1]]), p([a[0], b[1]])];
    h.ndc_quad(-5, v, c);
}

/// Greedy word wrap to a pixel width, measured with the real font (the game's text renderer wraps
/// inside its control's width [M the plates; `Font::layout` measures one line]). The port's earlier
/// char-count wrap (`wrap`) overfilled the plates and its mission-description call even re-joined
/// the lines back into one unwrapped string.
/// The OBJECTIVES text column: the list's 445 less its 88 offset (PCSX2 0700000b: 342 fits, 384 wraps).
const OBJECTIVE_TEXT_W: f32 = 357.0;
/// The list's line pitch in the page's 480 lines: 18 of the game's 448.
const OBJECTIVE_LINE: f32 = 18.0 * 480.0 / 448.0;

/// The most OBJECTIVES rows the list keeps; a mission announces at most 11.
pub const OBJECTIVE_ROWS: usize = 16;
/// The lines the OBJECTIVES list shows at once.
const OBJECTIVE_VIEW: usize = 9;

/// The middle of row `i`'s first line with row `top` first in view.
fn pause_objective_y(lines: &[u8; OBJECTIVE_ROWS], top: usize, i: usize) -> f32 {
    159.0 + lines[top..i].iter().map(|&l| l as f32).sum::<f32>() * OBJECTIVE_LINE
}

/// The row first in view: `top` moved just far enough to show the whole of row `sel`.
pub fn pause_objective_top(lines: &[u8; OBJECTIVE_ROWS], top: usize, sel: usize) -> usize {
    let mut top = top.min(sel);
    while top < sel && lines[top..=sel].iter().map(|&l| l as usize).sum::<usize>() > OBJECTIVE_VIEW { top += 1; }
    top
}

fn wrap_px(s: &str, font: &nf_formats::hud::Font, max_w: f32) -> Vec<String> {
    let mut out = Vec::new();
    for para in s.split('\n') {
        let mut line = String::new();
        for w in para.split_whitespace() {
            let cand = if line.is_empty() { w.to_string() } else { format!("{line} {w}") };
            if !line.is_empty() && font.layout(&cand, 0.0, 0.0).1 > max_w {
                out.push(std::mem::take(&mut line));
                line = w.to_string();
            } else { line = cand; }
        }
        out.push(line);
    }
    out
}

/// `wrap_px` for the tests (the draw path keeps it private).
pub fn wrap_px_for_test(s: &str, font: &nf_formats::hud::Font, max_w: f32) -> Vec<String> { wrap_px(s, font, max_w) }

fn page_rows(h: &mut Hud, fe: &FrontEnd, font: &nf_formats::hud::Font, head: &str, row_c: [f32; 4], sel_c: [f32; 4]) {
    h.text(Anchor::Centre, font, -4, head, SW / 2.0, my(80.0), false, sel_c, true);
    page_rows_no_head(h, fe, font, my(140.0), row_c, sel_c);
}

fn page_rows_no_head(h: &mut Hud, fe: &FrontEnd, font: &nf_formats::hud::Font, y0: f32, row_c: [f32; 4], sel_c: [f32; 4]) {
    for row in 0..fe.rows() {
        let label = fe.row_label(None, row);
        let y = y0 + row as f32 * 26.0;
        if row == fe.cursor { h.text(Anchor::Centre, font, -2, &format!("> {}", label), SW / 2.0, y, false, sel_c, true); }
        else { h.text(Anchor::Centre, font, -2, &label, SW / 2.0, y, false, row_c, true); }
    }
    // The quit confirm swaps in a confirm line [M 0x204408: label 0x200 replaces the quit row's text].
    if fe.page == Page::Pause && fe.confirming_quit {
        h.text(Anchor::Centre, font, -2, "QUIT TO MENU — CONFIRM?", SW / 2.0, SH - 40.0, false, sel_c, true);
    }
}

/// The keyboard mapping the host uses. The game's menu engine walks cursors with the d-pad and
/// confirms with the action buttons [M 0x21c3d8's per-controller action loop]; the port adds keyboard
/// per the task ("mouse and keyboard work everywhere") [S].
pub fn key_action(key: winit::keyboard::KeyCode) -> Option<Action> {
    use winit::keyboard::KeyCode;
    Some(match key {
        KeyCode::ArrowUp | KeyCode::KeyW => Action::Up,
        KeyCode::ArrowDown | KeyCode::KeyS => Action::Down,
        KeyCode::Enter | KeyCode::Space => Action::Confirm,
        // ◀ / ▶: the option pages change values with them; every other page reads them as Back / Confirm (action()).
        KeyCode::ArrowRight | KeyCode::KeyD => Action::Right,
        KeyCode::ArrowLeft | KeyCode::KeyA => Action::Left,
        KeyCode::Escape | KeyCode::Backspace => Action::Back,
        KeyCode::Tab | KeyCode::KeyE => Action::Side,
        // ~Y/Triangle: the debriefing's Replay (C_MPDBG msg 0x5d) [M 0x217860:12-16]; a PC stand-in [S].
        KeyCode::KeyQ => Action::Extra,
        // results-stats-key: Delete is the hint's own key for the ○ arm — the results page's hint is
        // the game's text "~A Continue  ~X Stats  ~Y Dossier" [D USATxt.dat Txt 0x2d0], ~X is the pad's
        // ○ (action 0x21 — [M psiInput_MapInputs 0x10cd80:412 default arm: action 0x21 ← pad & 0x20;
        // [L docs/systems/input.md §2/§3, WORKLOG 0006: pad 0x20 = ○] — and Button_Update sends its
        // msg 0x5e on the 0x21 edge [M 0x1ef948:84-88,116-121], which P_NFRESULTS routes to the
        // Mission Stats page [M 0x208e78:225-230]), and the port's hint keycap for ~X reads "Del"
        // (`pc_key` below). Bind Del so the keycap names a key that works: Del = the keyboard's ○.
        KeyCode::Delete => Action::Extra,
        _ => return None,
    })
}

/// The pad's menu vocabulary (results-stats-key): the game's menu actions are STYLE-INDEPENDENT —
/// the default arm of `psiInput_MapInputs` 0x10cd80 (lines 377-424) fills actions 0x1a-0x22 from the
/// buttons word for every controller style, and the menu widgets read their edges [M Button_Update
/// 0x1ef948:74-91 (✕ 0x1f → msg 0x4b confirm, □ 0x20 → 0x5d, ○ 0x21 → 0x5e); Scroll_Update
/// 0x221b20:111-114 (the d-pad 0x1a-0x1d drive the list); MenuManager_Update 0x21c3d8:77-105 (△ =
/// action 0x22 is the page pop, msg 0x5f)]. The bits are the game's own pad layout [L
/// docs/systems/input.md §2, WORKLOG 0006 measured live]: △ 0x10, ○ 0x20, ✕ 0x40, □ 0x80, Start
/// 0x800, Up 0x1000, Right 0x2000, Down 0x4000, Left 0x8000. The port maps each edge onto the menu
/// Action the keyboard's stand-in key produces for the same arm (Confirm=Enter, Side=Tab, Extra=Q/Del,
/// Back=Esc). Start has no menu arm in the handlers that read these edges, so it maps to nothing
/// here [M the call sites above; in-mission Start is the pause — the App's own key, not a menu action].
/// Returns at most ONE action per call — several edges in one frame queue over the next frames, the
/// keyboard's one-event-per-action shape [S]. `prev` carries the last word so a held button does not
/// repeat (the game re-arms on the same edge masks, 4 = newly pressed).
pub fn pad_menu_action(buttons: u16, prev: &mut u16) -> Option<Action> {
    let new = buttons & !*prev;
    *prev = buttons;
    let has = |b: u16| new & b != 0;
    Some(match () {
        _ if has(0x40) => Action::Confirm,    // ✕ [M Button_Update 0x1ef948:74,105-107]
        _ if has(0x80) => Action::Side,       // □ [M :80-83,123-127 — msg 0x5d]
        _ if has(0x20) => Action::Extra,      // ○ [M :84-88,116-121 — msg 0x5e]
        _ if has(0x10) => Action::Back,       // △ [M MenuManager_Update 0x21c3d8:78-105 — msg 0x5f]
        _ if has(0x1000) => Action::Up,       // d-pad [M 0x10cd80:410-413 + Scroll_Update 0x221b20:111-114]
        _ if has(0x4000) => Action::Down,
        _ if has(0x8000) => Action::Left,
        _ if has(0x2000) => Action::Right,
        _ => return None,
    })
}

/// The keypad page's pad lanes as held levels, (directions, ✕, △). The directions are actions
/// 0x1a-0x1d: the d-pad bits, or the left stick past half on either axis, the game's own test
/// `(byte − 127) · 0.0078125` [M psiInput_MapInputs 0x10cd80:380-410].
pub fn pad_keypad_lanes(buttons: u16, lx: u8, ly: u8) -> (u8, bool, bool) {
    let axis = |b: u8| (b as f32 - 127.0) * 0.0078125;
    let mut nav = 0;
    if buttons & 0x1000 != 0 || axis(ly) < -0.5 { nav |= 1; }
    if buttons & 0x4000 != 0 || axis(ly) > 0.5 { nav |= 2; }
    if buttons & 0x8000 != 0 || axis(lx) < -0.5 { nav |= 4; }
    if buttons & 0x2000 != 0 || axis(lx) > 0.5 { nav |= 8; }
    (nav, buttons & 0x40 != 0, buttons & 0x10 != 0)
}

/// menu-mouse-parity: the host's right-button mapping for the menu — a right PRESS is the pad's
/// △ = Back [M lib.rs's `MouseButton::Right` arm feeds `menu_input`; the game's △ rides
/// MenuManager_Update 0x21c3d8:78-105]. The LEFT button is the row hit-test (`mouse_click`), not
/// an Action; releases do nothing.
pub const MOUSE_RIGHT_ACTION: Action = Action::Back;

/// create-save: the name page's typed-key → grid-cell mapping — the window's CnName branch.
/// The game's own path sends every key through the grid control's msg 0x4b [M C_KEYBOARD
/// 0x213a98:15-85]: a letter/digit cell types the first byte of its own text [M :79-85], so
/// the typed key maps to the CELL ID (the byte) and goes through the same `cn_press` —
/// `del_when_keypressed`'s first-press clear (the proposal "BOND" clears, the pressed letter
/// appends; only the space CELL is swallowed [M :18-27]) and the 8-char cap [M :75-77] stay
/// in one place. Uppercase: the grid's cells are uppercase, and the buffer is what the draw
/// code shows. The port's PC stand-in [S]; the grid stays the reference
/// (docs/systems/codename-entry.md). `None` keeps the key on `key_action` — the space bar
/// stays Confirm (the game's X presses the focused cell), and Backspace maps to the ← cell
/// 1000 by the caller [M :39-42, the erase].
pub fn cnname_char_key(key: winit::keyboard::KeyCode) -> Option<u32> {
    use winit::keyboard::KeyCode;
    let c = match key {
        KeyCode::KeyA => 'A',
        KeyCode::KeyB => 'B',
        KeyCode::KeyC => 'C',
        KeyCode::KeyD => 'D',
        KeyCode::KeyE => 'E',
        KeyCode::KeyF => 'F',
        KeyCode::KeyG => 'G',
        KeyCode::KeyH => 'H',
        KeyCode::KeyI => 'I',
        KeyCode::KeyJ => 'J',
        KeyCode::KeyK => 'K',
        KeyCode::KeyL => 'L',
        KeyCode::KeyM => 'M',
        KeyCode::KeyN => 'N',
        KeyCode::KeyO => 'O',
        KeyCode::KeyP => 'P',
        KeyCode::KeyQ => 'Q',
        KeyCode::KeyR => 'R',
        KeyCode::KeyS => 'S',
        KeyCode::KeyT => 'T',
        KeyCode::KeyU => 'U',
        KeyCode::KeyV => 'V',
        KeyCode::KeyW => 'W',
        KeyCode::KeyX => 'X',
        KeyCode::KeyY => 'Y',
        KeyCode::KeyZ => 'Z',
        KeyCode::Digit0 | KeyCode::Numpad0 => '0',
        KeyCode::Digit1 | KeyCode::Numpad1 => '1',
        KeyCode::Digit2 | KeyCode::Numpad2 => '2',
        KeyCode::Digit3 | KeyCode::Numpad3 => '3',
        KeyCode::Digit4 | KeyCode::Numpad4 => '4',
        KeyCode::Digit5 | KeyCode::Numpad5 => '5',
        KeyCode::Digit6 | KeyCode::Numpad6 => '6',
        KeyCode::Digit7 | KeyCode::Numpad7 => '7',
        KeyCode::Digit8 | KeyCode::Numpad8 => '8',
        KeyCode::Digit9 | KeyCode::Numpad9 => '9',
        _ => return None,
    };
    Some(c as u32)
}

/// menu-mouse-parity: the scroll wheel's notch → Action — up = Up (previous row), down = Down,
/// the same Actions the d-pad sends [M lib.rs's `DeviceEvent::MouseWheel` arm; the weapon-cycle
/// mapping's up = previous direction]. A zero delta (some pads' free-spinning wheels report one)
/// is no action.
pub fn wheel_scroll_action(y: f32) -> Option<Action> {
    if y > 0.0 { Some(Action::Up) } else if y < 0.0 { Some(Action::Down) } else { None }
}

/// net-online-lobby: the join address page's typing keys — the digits, the dot and the colon
/// (a colon is Shift+Semicolon on the US layout, and the physical key is what arrives) [S §2.2;
/// the task's typed set is digits, dots, colon]. Numpad digits and the numpad decimal point
/// count too.
pub fn net_char_key(key: winit::keyboard::KeyCode) -> Option<char> {
    use winit::keyboard::KeyCode;
    Some(match key {
        KeyCode::Digit0 | KeyCode::Numpad0 => '0',
        KeyCode::Digit1 | KeyCode::Numpad1 => '1',
        KeyCode::Digit2 | KeyCode::Numpad2 => '2',
        KeyCode::Digit3 | KeyCode::Numpad3 => '3',
        KeyCode::Digit4 | KeyCode::Numpad4 => '4',
        KeyCode::Digit5 | KeyCode::Numpad5 => '5',
        KeyCode::Digit6 | KeyCode::Numpad6 => '6',
        KeyCode::Digit7 | KeyCode::Numpad7 => '7',
        KeyCode::Digit8 | KeyCode::Numpad8 => '8',
        KeyCode::Digit9 | KeyCode::Numpad9 => '9',
        KeyCode::Period | KeyCode::NumpadDecimal => '.',
        KeyCode::Semicolon => ':',
        // net-p2p: the join code's letters and dashes [S net-p2p §2].
        KeyCode::Minus | KeyCode::NumpadSubtract => '-',
        KeyCode::KeyA => 'A', KeyCode::KeyB => 'B', KeyCode::KeyC => 'C', KeyCode::KeyD => 'D', KeyCode::KeyE => 'E',
        KeyCode::KeyF => 'F', KeyCode::KeyG => 'G', KeyCode::KeyH => 'H', KeyCode::KeyI => 'I', KeyCode::KeyJ => 'J',
        KeyCode::KeyK => 'K', KeyCode::KeyL => 'L', KeyCode::KeyM => 'M', KeyCode::KeyN => 'N', KeyCode::KeyO => 'O',
        KeyCode::KeyP => 'P', KeyCode::KeyQ => 'Q', KeyCode::KeyR => 'R', KeyCode::KeyS => 'S', KeyCode::KeyT => 'T',
        KeyCode::KeyU => 'U', KeyCode::KeyV => 'V', KeyCode::KeyW => 'W', KeyCode::KeyX => 'X', KeyCode::KeyY => 'Y',
        KeyCode::KeyZ => 'Z',
        _ => return None,
    })
}

/// The level loading screen's text and dots over its picture (the picture itself goes on the movie plane) [M
/// `ResetMap_GenLoadScreen` 0x1d5de0 — see crate::loading]. Positions measured on PCSX2 07000005 (m18, 2026-10-15)
/// agree with the game's 512×448 sprite coordinates: LOADING centred on x 310 (248·1.25), middle y 339; OBJECTIVE
/// from x 35 (28·1.25), middle y 371; the hint 20 below at pitch 16, wrapped to 570 (456·1.25); six dots from x 69
/// (55·1.25) at pitch 20, middle y 339.
pub fn loading_overlay(font: &nf_formats::hud::Font, lang: Option<&Lang>, textures: &[(u32, crate::scene::TextureImage)], aspect: f32, level: u32, hint: Option<u32>, lit: u32) -> HudFrame {
    let mut h = Hud { quads: Vec::new(), aspect, textures };
    let bind = |id: u32| -> String { lang.and_then(|l| l.bind(id)).unwrap_or("").to_string() };
    let cream = gs(CREAM, 0xff);
    let gold = gs(0x785a14, 0xff);
    centred(&mut h, font, -2, &bind(0x3c1), mx(310.0), my(339.0 + 6.0), cream, false, 1.0);
    // "\xBA label \xBA text": the label in gold, a space, the text in cream; wrapped lines continue at x 35.
    let mut y = 371.0f32;
    let mut line = |h: &mut Hud, label: &str, text: &str, y: &mut f32| {
        let first = format!("{label} {text}");
        // PCSX2 draws these lines ~5% wider than the port's face at 1.0 ("OBJECTIVE Breach the castle walls" 311 vs
        // 295 units) and breaks the level-05 hint after "objective,".
        const SC: f32 = 1.05;
        for (i, l) in wrap_px(&first, font, mx(545.0) / SC).iter().enumerate() {
            let pen = my(*y + 6.0);
            if i == 0 && l.starts_with(label) {
                h.text_scaled(Anchor::Centre, font, -2, label, mx(35.0), pen, false, gold, false, SC);
                let lw = font.layout(&format!("{label} "), 0.0, 0.0).1 * SC;
                h.text_scaled(Anchor::Centre, font, -2, l[label.len()..].trim_start(), mx(35.0) + lw, pen, false, cream, false, SC);
            } else {
                h.text_scaled(Anchor::Centre, font, -2, l, mx(35.0), pen, false, cream, false, SC);
            }
            *y += 16.0;
        }
    };
    if let Some(o) = crate::loading::objective_for(level) {
        line(&mut h, &bind(0x200_0054), &bind(o), &mut y);
        y += 4.0;
    }
    if let Some(hi) = hint {
        let s = bind(hi);
        line(&mut h, &bind(0x200_0055), crate::loading::strip_hint(&s), &mut y);
    }
    // The dots: the disc texture tinted (0xee,0xa0,0x29) for the first `lit`, (0x5c,0x31,0x0c) for the rest [M
    // `CreateLoadingBlob` 0x11bf70]; drawn as discs the colours PCSX2 shows (m18: lit #cfcf50, dim #924c10, ~12 units
    // across, centres from x 77 at pitch 20).
    for i in 0..6u32 {
        let c = if i < lit { gs(0x676728, 0xff) } else { gs(0x492608, 0xff) };
        let (cx, cy, r) = (77.0 + 20.0 * i as f32, 338.5, 6.0);
        let centre = h.ndc(Anchor::Centre, mx(cx), my(cy));
        let n = 16;
        for k in 0..n {
            let a0 = k as f32 / n as f32 * std::f32::consts::TAU;
            let a1 = (k + 1) as f32 / n as f32 * std::f32::consts::TAU;
            let p = |a: f32, h: &Hud| h.ndc(Anchor::Centre, mx(cx + r * a.cos()), my(cy + r * a.sin()));
            let q = |p: [f32; 2]| HudVertex { p, uv: [0.0, 0.0], c };
            let (p0, p1) = (p(a0, &h), p(a1, &h));
            h.ndc_solid(-2, [q(centre), q(p0), q(p1), q(centre), q(p1), q(p1)], c);
        }
    }
    h.finish()
}

#[cfg(test)]
mod secret_grid_tests {
    use super::*;

    /// The grid flow: type BOWLER through the cells, submit, and the unlock lands in the
    /// progress's bonus[0] bit 38 (the sister: a miss leaves it zero [M 0x213a98:67-73]).
    #[test]
    fn grid_types_and_submits_a_code() {
        let mut fe = FrontEnd::new();
        fe.page = Page::CnName;
        let mut p = nf_game::progress::Progress::default();
        // The cursor walks to B (cell 10), presses, and the letter appends.
        for (want, cell) in [('B', 11), ('O', 24), ('W', 32), ('L', 21), ('E', 14), ('R', 27)] {
            fe.secret.cursor = cell;
            assert!(matches!(SECRET_GRID[cell], SecretKey::Char(c) if c == want));
            assert!(fe.secret_press());
        }
        assert_eq!(fe.secret.typed, "BOWLER");
        fe.secret.cursor = 38; // the Submit cell [M 0x213a98:45-74]
        assert!(fe.secret_press());
        assert!(fe.secret.pending_submit);
        assert!(fe.secret_submit(&mut p));
        assert!(fe.secret.accepted);
        assert_eq!(p.bonus[0], 1 << 38);
        // The miss path: a wrong string drains silently and unlocks nothing.
        let mut q = nf_game::progress::Progress::default();
        fe.secret = SecretEntry::default();
        fe.page = Page::CnName;
        fe.secret.cursor = 10; // 'B'
        fe.secret_press();
        fe.secret.cursor = 38;
        fe.secret_press();
        assert!(fe.secret_submit(&mut q) == false);
        assert!(!fe.secret.accepted);
        assert_eq!(q.bonus[0], 0);
    }

    /// The 8-char cap [M 0x213a98:29-31] and the Delete cell [M :39-43].
    #[test]
    fn grid_caps_and_deletes() {
        let mut fe = FrontEnd::new();
        fe.secret.cursor = 10;
        for _ in 0..9 { fe.secret_press(); }
        assert_eq!(fe.secret.typed.chars().count(), 8);
        fe.secret.cursor = 36; // Delete
        assert!(fe.secret_press());
        assert_eq!(fe.secret.typed.chars().count(), 7);
        fe.secret.cursor = 37; // Space
        assert!(fe.secret_press());
        assert_eq!(fe.secret.typed.chars().count(), 8);
    }

    /// The wheel routes row 0 to the grid page [M C_SBCNOPTIONS 0x213528 case 0] and Back
    /// returns to it.
    #[test]
    fn cnmenu_row0_opens_the_grid() {
        let mut fe = FrontEnd::new();
        fe.page = Page::CnMenu;
        fe.cursor = 0;
        assert!(fe.action(Action::Confirm));
        assert_eq!(fe.page, Page::CnName);
        assert_eq!(fe.page_id(), PAGE_CN_NAME);
        assert!(fe.action(Action::Back));
        assert_eq!(fe.page, Page::CnMenu);
    }
}

/// The app arms the online name's profile scan (`FrontEnd::mp_save_name`) at startup.
pub static SAVE_NAMES_FROM_DISK: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// An online agent's lobby name: the codename it sent, or "Player N" by its slot when it has no
/// profile (the host's own profile-less default is "Player 1"). nf-net's session keeps its own
/// "player" when given an empty name, so that reads as no name too [S].
fn mp_slot_name(sent: &str, slot: usize) -> String {
    let s = sent.trim();
    if s.is_empty() || s == "player" { format!("Player {}", slot + 1) } else { sent.to_string() }
}

#[cfg(test)]
mod unported_menus5_tests {
    use super::*;

    /// The alpha pulse [M Menu_AlphaUpdate 0x1f3170]: phase +0.2 per tick, alpha = sin·64, wrap
    /// at 2π; `Menu_AlphaReset` 0x1f31e0 zeroes the COUNTER only (alpha rides the next tick to
    /// sin(0)·64 = 0). Sister: the un-reset phase keeps climbing (the reset demonstrably
    /// changes the state).
    #[test]
    fn alpha_pulse_runs_wraps_and_resets() {
        let mut fe = FrontEnd::new();
        assert_eq!(fe.menu_alpha_get(), 0);
        for _ in 0..5 { fe.menu_alpha_tick(); }
        assert!((fe.alpha_phase - 1.0).abs() < 1e-4, "5 ticks of +0.2 = phase 1.0");
        let rising = fe.menu_alpha_get();
        assert!(rising > 0, "sin(1.0)·64 > 0, got {rising}");
        let before = fe.alpha_phase;
        fe.menu_alpha_reset();
        assert_eq!(fe.alpha_phase, 0.0);
        assert_eq!(fe.menu_alpha_get(), rising, "the reset does not write alpha [M 0x1f31e0]");
        fe.menu_alpha_tick();
        assert_eq!(fe.menu_alpha_get(), (0.2f32.sin() * 64.0) as i16, "sin(0.2)·64 ≈ 12.7 — the reset+tick landed on the fresh phase");
        assert_ne!(fe.alpha_phase, before);
        // The wrap: 32 more ticks cross 2π (32·0.2 = 6.4 > 6.2831855).
        for _ in 0..32 { fe.menu_alpha_tick(); }
        assert!(fe.alpha_phase >= 0.0 && fe.alpha_phase < 6.283_185_5);
    }

    /// The text-format phase [M Menu_UpdateTextFmt 0x1f3328]: count +0.1 per tick and the throb
    /// is 1.0 ± 1/32 — but WRITE-ONLY in retail, so only the phase is observable; the label
    /// scales stay 1.0 [M Menu_GetNormalTextFmt 0x1f3398]. Sister: the phase demonstrably
    /// advances and the throb demonstrably differs from 1.0 while written.
    #[test]
    fn text_fmt_phase_runs_and_labels_scale_1() {
        let mut fe = FrontEnd::new();
        fe.menu_update_text_fmt();
        fe.menu_update_text_fmt();
        assert!((fe.text_fmt_count - 0.2).abs() < 1e-6);
        let throb = fe.text_throb;
        assert!(throb > 1.0 && throb < 1.03126, "sin(0.2)·0.03125+1 = 1.0062, got {throb}");
        let (sx, sy) = fe.menu_get_normal_text_fmt();
        assert_eq!((sx, sy), (1.0, 1.0), "[M 0x1f3398 — the sprite scales are 1.0 constants]");
    }

    /// `Menu_ClearDelayedMessages` 0x1f3508 drops every pending delayed message. The port
    /// models the queue as `delayed_page`/`delayed_block`. Sister: a queue left intact still
    /// fires (the clear demonstrably changed the state).
    #[test]
    fn clear_delayed_messages_drops_the_pending_page_and_block() {
        let mut fe = FrontEnd::new();
        fe.delayed_page = Some((3, Page::Main, 0));
        fe.delayed_block = Some(2);
        fe.menu_clear_delayed_messages();
        assert!(fe.delayed_page.is_none() && fe.delayed_block.is_none());
        // The sister: without the clear the delayed page still lands (delayed_tick consumes it).
        let mut fe2 = FrontEnd::new();
        fe2.delayed_page = Some((1, Page::Main, 0));
        fe2.delayed_tick();
        assert_eq!(fe2.page, Page::Main);
    }

    /// `Menu_SelectCodenameInControl` 0x2028d8 on the codename pages' 0x4c open: the active
    /// name's row is highlighted (2 default rows, then saves), a miss = the row count ("no
    /// row"), an empty name = row 0. Sister: a name that is NOT in the list demonstrably lands
    /// on the no-row index, not a save row.
    #[test]
    fn codename_pages_open_on_the_active_profile_row() {
        let mut fe = FrontEnd::new();
        fe.profiles = vec!["BOND".into(), "OO7".into()];
        fe.cn_name = "OO7".into();
        fe.enter_page(Page::CnSelect);
        assert_eq!(fe.cursor, 3, "slot 0/1 defaults + save 1 = row 3");
        fe.page = Page::Start; // re-open through the same 0x4c path
        fe.enter_page(Page::Codename);
        assert_eq!(fe.cursor, 3);
        // The miss path: after the strcmp walk the game sends msg 0x2e with a3 = 0 [disasm 0x2029a0-0x2029b0]
        // — row 0 (review 2026-10-21: this used to pin `count`, the "no row" index).
        fe.cn_name = "GHOST".into();
        fe.enter_page(Page::CnSelect);
        assert_eq!(fe.cursor, 0, "a missed codename highlights row 0");
        // The empty-name path [M the count-0/empty arm]: row 0.
        fe.cn_name = String::new();
        fe.enter_page(Page::Codename);
        assert_eq!(fe.cursor, 0);
        // Other pages are untouched by the sync.
        fe.cn_name = "OO7".into();
        fe.cursor = 2;
        fe.enter_page(Page::Main);
        assert_eq!(fe.cursor, 2);
    }

    /// `C_LANGUAGE_Handler` 0x208c68's data: the LanguageToLoad table, the VO map and the
    /// accept's next page. Sister: a value outside the flag slots demonstrably differs from the
    /// in-range rows (EN fallback) and the VO map is not the identity.
    #[test]
    fn language_flag_maps_to_tlanguage_and_accept_advances() {
        assert_eq!(language_flag_to_load(0), 0); // EN [M 0x30d2ac row 0]
        assert_eq!(language_flag_to_load(1), 2); // DE
        assert_eq!(language_flag_to_load(2), 1); // FR
        assert_eq!(language_flag_to_load(3), 4); // IT
        assert_eq!(language_flag_to_load(4), 5); // NL
        assert_eq!(language_flag_to_load(5), 3); // ES
        assert_eq!(language_flag_to_load(6), 8); // SV
        assert_eq!(language_flag_to_load(7), 0, "out of range stays EN [S]");
        assert_eq!(language_sfx_vo(2), 2, "DE → VO 2 [M the accept arm]");
        assert_eq!(language_sfx_vo(1), 1, "FR → VO 1");
        assert_eq!(language_sfx_vo(3), 3, "ES → VO 3");
        assert_eq!(language_sfx_vo(0), 0, "EN → VO 0");
        assert_eq!(language_sfx_vo(8), 0, "SV → VO 0 (not its tLANGUAGE id)");
        assert_eq!(LANGUAGE_ACCEPT_NEXT_PAGE, 0x40000048, "[M the 0x44 send]");
        assert_eq!(LANGUAGE_TO_LOAD.len(), LANGUAGE_PROMPT_STRINGS.len());
    }

    /// The string-pool stubs [M 0x1f3540/0x1f3548 are `jr ra; nop`]: callable no-ops. Sister:
    /// the companion asserts that the calls compile AND return nothing (a real body would make
    /// the parity observable — the stub is the parity).
    #[test]
    fn string_init_and_kill_are_retail_stubs() {
        let fe = FrontEnd::new();
        fe.menu_string_init();
        fe.menu_string_kill();
    }
}

/// The in-game keypad page 0x40000021 over the view (`crate::fe_pages::keypad_elems`): the
/// frame, the display plate and text, the focused key's highlight and the ten digit glyphs. The
/// page's layer words map onto HUD layers below every pane (layer − 0x30), so it sits over the
/// HUD; the text uses `font`, face 2 FONTSerpLight (the display label's `ff 02` tag [D]).
/// Component sprites take the sprite pass's halved alpha (`sprite_colour`, as the hint box);
/// labels clamp their alpha at 0x80 (`word_colour` [M Label_Update 0x218cb8:116-121]).
pub(crate) fn draw_keypad_page(h: &mut Hud, kp: &nf_game::lock::Keypad, font: &nf_formats::hud::Font) {
    use crate::fe_pages::ElemWhat;
    if !kp.open { return; }
    for (layer, sprite, e) in crate::fe_pages::keypad_elems(&kp.display(), kp.focus, kp.confirm_held()) {
        let layer = layer as i32 - 0x30;
        let [x, y, w, hh] = e.rect.map(|v| v as f32);
        match &e.what {
            ElemWhat::Tex { tex, uv } => {
                let c = if sprite { sprite_colour(e.colour) } else { word_colour(e.colour) };
                if c[3] <= 0.0 { continue; }
                h.quad(Anchor::Centre, layer, *tex, 0, x, y, w, hh, *uv, (false, false), c);
            }
            ElemWhat::Text { s, .. } => {
                let c = word_colour(e.colour);
                if s.trim().is_empty() || c[3] <= 0.0 { continue; }
                let lh = font.line_height();
                let pen_y = (y + (e.rect[3] >> 1) as f32 + lh * 0.5 - 1.0).trunc();
                for line in clip_lines(s, font, w).iter().filter(|l| !l.is_empty()) {
                    centred_tex(h, font, 0x0300_0003, layer, line, x + w / 2.0, pen_y, c, false, 1.0);
                }
            }
            _ => {}
        }
    }
}

/// The developer switch for the unfinished driving missions (`NF_DRIVING=1`).
pub fn driving_enabled() -> bool { std::env::var("NF_DRIVING").is_ok_and(|v| v == "1") }
