# audit-hud-1129: HUD and pause menu logic

Scope: the values and states the HUD and the pause menu feed to their draw code. Draw and layout
code was not changed. No change touches the shared random stream.

## Fixed

1. **Fail notices played the wrong chime.** `HUD_UpdateStatusPane` 0x19c310 case 3 picks the
   flash branch on literal windows, `time + 60 > 300` for a "new" label and `> 180` for
   OBJECTIVE COMPLETE [M :206-207], not on the message's own life. A Fail notice has life 180
   [M `Mission_MonitorObjectives` 0x1827d8:75] and the "new" label, so it never reaches the
   flash window: the pane opens it in the steady branch and plays PlayMe2nd 469 alone
   [M :219-235]. The port compared against the node's life, so it played 1532 and then 469.
   Fix: `scene.rs` banner chime gate uses the literal windows (the same test
   `hud::objective_rows` already drew by).
2. **A long objective was one banner, not one per line.** `Text_AddMsg` 0x1b0c30 wraps the post
   with `Font_WordWrapString` 0x1ef178 one line at a time and queues each line as its own node
   [M :190-290]. Each line keeps the space it broke on (disasm 0x1ef364), and its life is
   `(short)(int)(life * line_len / total_len + 0.5)`, floored at 60 for every type but 4/5
   (disasm 0x1b1024-0x1b106c). Each node then opens the pane by itself: its own label flash
   window and chimes. The only shipped objective that wraps at 480 px is 07000007's
   "Rendezvous with undercover agents and maintain cover as party guest" (68 chars, break at
   57): nodes of 251 and 60 ticks. The game: 1532, an 11-tick label flash, the first line for
   240 ticks, 469; then "party guest" opens steady with its own 469 for 60 ticks. The port had
   one 300-tick node: a 60-tick flash, 1532 and 469 once, and the two lines shared the rest.
   Its Fail form ("Fail: ..." , 180) wraps too: 144 and 60 ticks, 469 per line.
   Fix: `scene::objective_parts`, used where the mission drain queues the notice; the HUD font
   is kept on `HudState::msg_font` from the scene build.

Tests: `crates/nf-view/tests/hud_audit_1129_live.rs` (both fail on the old code: 1532 + 469 on
the Fail notice; one 300-tick node). Updated for the split: `fix_objective_banner_live`,
`fix_objective_messages_live`, `objective_banner_timing_live` (469 now follows 1532 by the first
line's 11-tick window, was 60).

## Divergence table

| Function | Address | Port location | Difference | Visible? | Fixed? |
|---|---|---|---|---|---|
| HUD_UpdateStatusPane | 0x19c310 | scene.rs banner SFX | chime window from node life, not the literal 300/180 | yes (Fail notices: extra 1532, 469 late) | yes |
| Text_AddMsg | 0x1b0c30 | scene.rs mission drain | one node per wrapped line, life share, 60 floor | yes (07000007 opening objective) | yes (type 2) |
| Text_AddMsg | 0x1b0c30 | hud.rs `line_part` (INFO pane) | INFO/pickup posts still split at draw time; the 60-tick floor per line is not modelled | only for a wrapped INFO post with a short last line | no |
| Text_AddMsg | 0x1b0c30 | scene.rs `push_info` | MP type-1 posts divide the pending type-1 lives by their count [M :97-125]; not checked against `push_info` | MP only | not checked |
| Text_UpdateMsg / case 2 | 0x19c310 | scene.rs | the port ticks the head's timer on the case-2 (open) frame; the game's case 2 calls no `Text_UpdateMsg` | one tick per banner | no |
| HUD_UpdateAmmoPane | 0x19a7f0 | hud.rs ammo pane | the pane swaps weapon records whose id is 0x4b to record 0x4a and 0x4d to 0x4c (`weapon_data+0x4d78/0x4f90`) before reading the ammo kind and clip size; the port reads the held record directly | unproven: which held weapons carry id 0x4b/0x4d was not traced | no |
| HUD_UpdateCrossHair | 0x19e6d0 | hud.rs `crosshair_colour` | none: the cross is red, green only under night vision (viewer+0x236 == 1); there is no on-target colour in this function | - | - |
| HUD_UpdateHealthPane | 0x19b9c8 | hud.rs health pane | none found: armour pips 0.16/hp 0.07, alphas, low-health blink, the pane hide set, crouch and context icons, the Bond-moment flash all match | - | - |
| HUD_UpdateHealthPane | 0x19b9c8 | - | the `switch_SHOW_COORDS` debug text | dev switch only | no |
| HUD_RadarUpdate | 0x19f6e8 | nf-game mp/hud.rs | MP only (MPSettings radar option); not re-audited | MP | no |
| P_PAUSE_Handler | 0x203c28 | menu.rs | none found in the page build and the inversion row (labels 0x3bd/0x206, colours) | - | - |
| C_GCPAUSE_Handler | 0x204408 | menu.rs | inversion toggle (msg 0x5e on control 9 flips PlayerSetting+0) matches; the rest of the 6.9 KB handler was not re-read line by line | - | - |

## Unproven

- The 11-tick flash on the first "Rendezvous" line and the second 469 are traced from the
  decompile and disassembly only, not from a live capture.
