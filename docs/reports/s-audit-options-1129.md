# Options audit (s/audit-options-1129)

Scope: the codename option pages (Advanced, Multiplayer, AV, Controls), the in-game pause
Controls tab, and every game reader of the option bytes (`PlayerSetting[slot]` 0x2a38c8,
stride 0x158; `MPSettings` 0x2a47a0; the AV globals). Gamepad internals, draw code and motion
feel were out of scope and are only recorded.

Nothing here moves the shared random stream.

## Fixed

1. **Fresh profile music volume 80, game 70.** Both shipped codename templates carry music 0x46
   = 70 and sfx 0x64 = 100 [D def_codename 0x2e1b18 +0x10/+0x14, both records], applied by
   `Menu_MapDefaultCodename` 0x1f7fa8:73-74 [M]; the AV page's Defaults row writes slider 0xe,
   i.e. 70 [M P_CNAVOPTIONS_Handler 0x214818:97]. `menu::default_opts` booted music at 80.
   Now 70. Saved settings files keep their stored value.
2. **Volume sliders stepped by 10 (11 positions), game by 5 (21 positions).** The AV sliders
   are scrolls ranged 0..0x14 [M 0x214818:25/28 msg 0x27; Scroll_SendMessage 0x221810 case
   0x27], one press moves the index by 1 [M Scroll_Update 0x221b20:186-208], and the page
   applies index·5 [M 0x214818:72-75]. `opt_step` now uses `SLIDER_STEP = 5`.

Tests: `options_census` gains `a_fresh_profile_boots_the_music_at_the_games_70` and
`the_volume_sliders_step_by_five`; both fail on the old values (80 / step 10) and pass now.

## Divergence table

| Function | Address | Port location | Difference | Visible? | Fixed? |
|---|---|---|---|---|---|
| def_codename template / Menu_MapDefaultCodename | 0x2e1b18 / 0x1f7fa8 | menu.rs `default_opts` | music default 80 vs 70 | yes, louder music on a fresh install | yes |
| P_CNAVOPTIONS_Handler + Scroll_Update | 0x214818 / 0x221b20 | menu.rs `opt_step` | slider step 10 vs 5 | yes, the 5-unit levels were unreachable | yes |
| C_GCPAUSE_Handler / P_PAUSE_Handler | 0x204408:521-535 / 0x203c28:80-88 | menu.rs pause tab 2 | the game's in-mission pause Controls tab shows Y-Axis Normal/Inverted and toggles PlayerSetting+0x00 on msg 0x5e (control 9); the port's tab draws neither row, so inversion can only be changed from the codename Controls page | yes | no (needs a draw change) |
| P_CNAVOPTIONS_Handler Defaults row | 0x214818:99-103 | menu.rs 0x1000_01a3 arm | subtitles default On when LanguageToLoad < 0 or in 4..5 / > 6; the port always writes Off | no (NTSC-U ships English only) | no |
| Input_Update | 0x17ee88:31-35 | none | pad mapping style comes from MPSettings+0x1ac, forced to 4 on level 0x07000048; the shipped templates set style 7 (+0x20) | gamepad, out of scope | no |
| Input_RumbleStart / Stop | 0x17f6b8 / 0x17f748 | census NoPortReader | no haptics output | gamepad, out of scope | no |
| Player_Weapon (manual aim Toggle/Hold) | 0x1a24c8:45-63 | census NoPortReader | the mouse aims directly (design decision D-002) | by design | no |
| SFXSetMode / Camera_CreateCameras | 0x117078 / 0x1bb2b8 | census NoPortReader | speaker mode and split screen have no PC reader | known | no |
| Camera_CalcViewAngles (widescreen) | 0x1baf70:29-32 | draw side | 4:3 vs 16:9 projection is draw code | draw, not audited | no |
| LS_MakePlrSettings / LS_LoadPlrSettings | 0x1cd418 / 0x1cd5b8 | nf-game profile.rs `PlayerOptions::exists` | PlayerSetting+0x00 is the Y-axis invert byte (Input_Update 0x17ee88:50-52 negates actions 4/5 on it; the pause handlers bind Normal/Inverted from it), not a slot-exists flag; the field is misnamed | no (the struct has no runtime reader) | no |

## Checked, same as the game

- Auto aim: SP/MP byte pick on MPSettings+0x180, forced on for weapons 0x50/0x51, scan only
  with the aim bit clear, ease 0.5 toward the cursor while aiming, halving otherwise, cap 25 /
  the Q-Claw record's +0x1c, release only when the cap is still 25, difficulty multiplier
  (1 Easy, 3/4 Hard, else Normal), lock-on ×1.4, LOS mask 0xa [M 0x1a7c98, 0x1a73f8 vs
  drone.rs `auto_aim_view`, scene.rs aim branch].
- Look inversion: the game negates actions 4 and 5 (aim Y and look Y) only; the port negates
  the look delta, which feeds the pitch, the aim cursor and the mounted guns alike.
- Crosshair: the option hides the sprite only outside aim mode; non-scope aim mode always shows
  it [M 0x19e6d0:87-100 vs hud.rs:710].
- Health-pane fade: row values inverted (On = 0), 0 pins 1.0, non-zero decays twice per tick
  [M 0x193600:414-429 vs drone.rs].
- Subtitles: always-show bit, duration 0.92 · length · 60 [M 0x1dde58].
- Crouch Toggle/Hold: Hold stands on release of action 8, Toggle on the press of 8 or 7
  [M 0x1924c0:84-91 vs player.rs].
- Weapon auto switch, near-object flash (0 / 2, default 1, all non-zero alike), MP radar
  (MPSettings+0x28), health handicap.
- AV Back restores the volumes from the enter snapshot; confirm keeps them [M 0x214818:70-85].

## Unproven

- Nothing live was captured; the template values are read from the disc's ACTION.ELF .data.
