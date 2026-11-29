# Level script data: 0700000d, 07000011, 07000012 (s/scripts-0d-12-1129)

Scope: every script player (0xD9), simple script (0xE2), trigger (0xEA TouchOnce, 0xEB Touch,
0xEC AND, 0xED SEQ-AND, 0xE8 load level), inverter (0x41), sound trigger (0xF9) and music trigger
(0xFB) on the three levels' main maps (0d map 49, 11 map 43, 12 map 38), every kind-7 script in
the level archives and their loadable packs (0780000d, 0790000d, 07800011), and every scripted
event in them. Source data: `nf-extract placements-all / triggers / nis` [D]. Runtime decode:
`SP_CreateScriptPlayer` 0x1db9a8, `SP_LoadScript` 0x1dbc08, `SP_Update` 0x1dbda8, `SP_Hit`
0x1dc470, `SP_Activate` 0x1dc338, `Script_EventHandler` 0x1d94c0, `Script_CreateEntity` 0x1d8968,
`Trigger_Create` 0x1b1720, `Trigger_Calc` 0x1b1900, `Trigger_Update` 0x1b1a78, `SS_Update`
0x1a9948, `SoundTrigger_Create/_Update` 0x1b2628/0x1b2790, `MusicTrigger_Create/_Update`
0x1b30e0/0x1b31a0, `InverterTrigger_Update` 0x1b30a8 [M].

The fix does not touch the shared random stream.

## Fix

**No trigger writes channel 0.** `Trigger_Update` guards every channel write with `out != 0`
(case 2 disasm 0x1b1c0c, case 3 0x1b1d18, cases 4/0xC 0x1b1e58: `beqz t1` over the `sb`), and
`Trigger_Calc`'s zero pass skips out 0 (0x1b1900:31-35). The port wrote ch 0 for out-0 Touch,
TouchOnce, AND, OR and SEQ-AND records. Channel 0 is read: `SoundTrigger_Update`'s idle arm reads
`switch_channels[off]` unguarded (0x1b2790:15) and kills the trigger when it is on, and every sound
trigger on these levels has OFF word 0. The disc's out-0 Touch rows are the 0700000a laser beams
(#608..#662, player mask 8) and the 07000012 laser beams (#496..#511, bullet mask 2) [D]. On
0700000a, touching a beam killed all six of its not-yet-played sound triggers (the voice lines
1153, 1154, 1155, 1239, 1240 and the 333 jingle) [D #734/#737/#740/#751/#756/#781]. On 07000012 the
same would follow a round through a beam (#747 jingle, #750 line 1150).
Tests: `triggers::tests::out_zero_triggers_never_write_channel_zero` (fails on the old code: the
out-0 Touch wrote ch 0); `script_records_0d_11_12_live::a0_standing_in_a_laser_beam_keeps_the_voice_lines` (on the old code Bond next to a beam wrote ch 0 and line 1153 then never played).

## Per-record table

Columns: record, decode [M], port result, differs?, visible?. "live" = asserted in
`crates/nf-view/tests/script_records_0d_11_12_live.rs`; other test names are the existing
binaries that already drive the record.

### 0700000d (map 49)

| Record | Decode | Port | Differs | Visible |
|---|---|---|---|---|
| SP #377 0x0600068F (pack 0780000d) modes [1,0] p4 1 mask 0 | state 7, plays on the first update; events 4/5 at t0 (player and drones off), 0xB ×4 (weapon byte 0x1E), 6/7 at t800 (player back, drones back at `Script_Free`); p4 → state 5 | live: state 2 at tick 2, deleted by t1000, drones re-enabled | no | - |
| SP #492 0x06000A08 crane rotate, mode 0x40, p4 1, mask 1, ch 0x0A | primed state 1; ch 0x0A (use plate #450) plays it; event 0xC at t740; sounds 0x4B8/0x4B7; ends in state 5 | live: state 1, then 2 on ch 0x0A, deleted at the end | no | - |
| SP #115 0x060009EF shipping crane, modes [8,1], mask 1, ch 0x2B | looping, state 6, held at t0 by s3 event 3 (p0 0 → delay -1); ch 0x2B clears the delay; s2 spawns a TouchOnce entity (obj_type 0xEA, params [0x67, 8]) | live: held, clock frozen; delay 0 and clock runs on ch 0x2B. The entity trigger is built by drone.rs's script-trigger pass | no | - |
| SS #112 shipping handle, state 0x40, mask 1, ch 0x2B | mask bit 0 set: no channel write; operate = ch 0x2B; one sweep, p1 1 disarms | ss.rs `tick` matches line for line | no | - |
| TouchOnce #264/#265/#378/#436/#513 (outs 5, 1, 0x1D, 0x23, 0x2D, mask 8); #450/#460 (outs 0x0A/0x2B, mask 4 use) | case 1/2, `Trigger_Activate` type-1 arm for mask 4 | triggers.rs; #513 wiring pinned in audit_0700000d | no | - |
| TouchOnce #116 (by-hash, params empty: out 0) | writes nothing | wrote ch 0 on a hit before the fix (no reachable hit: its volume sits at the origin) | fixed | no |
| Touch #433 (out 0x28), #478/#496..#511/#554 (sound plates) | case 2 with the calc zero pass | live (#433 via the AND test) | no | - |
| AND #434 [0x1E, 0x1F, 0x28] → 0x64 | case 3 | live: off with two inputs, on with #433 held | no | - |
| Sound trigger #516 (on 0x67, one-shot, 333) | `SoundTrigger_Update` idle arm | live | no | - |
| Music trigger #512 (on 9, event 13) | `MusicTrigger_Update` 0x1E countdown | worldobj.rs unit tests | no | - |
| ThirdCam #273/#376/#486/#488, CamSubject #494/#495 | camera records | not audited (camera) | - | - |
| Scripts 0x06000A08, 0x060009EF, 0x060009E8, 0x0600006F and the shared 0x06000027/44/45/4F/52, 0x060007C4 | events: 3 (p0 0) ×8, 0xC ×1, 0xF ×3 (0x06000045, the fusebox script: needs the fusebox SP's callback) | `Script::event` covers every kind present | no | - |
| Pack 0790000d 0x0600073A | no SP, no script event and no ACTION.ELF code outside the NIS viewer page names it [M grep of the decompile: only `C_NIS_Handler` 0x205f10] | loaded by the pack path, never started | no | no |

### 07000011 (map 43)

| Record | Decode | Port | Differs | Visible |
|---|---|---|---|---|
| SP #263 0x060008C0 Q-worm computer, modes [8,1], mask 1, ch 0x38 | looping state 6, held at t0; ch 0x38 releases | live | no | - |
| SP #313 0x0600098A shaft fall, mode 0, mask 1, ch 0x7C | state 0; plunge plates #314-#318 (out 0x7C) start it; events 4, 5, 0xD (0x62 = 1) | live: ch 0x62 written | no | - |
| SEQ-AND #256 [0x38, 0x39] → 0x35 | case 4, `time[prev] - 4 <= time[cur]` | live: off with #257 alone, on after 0x38 | no | - |
| TouchOnce #173..#183, #235 (Bond moment 0x66), #236, #250..#253, #281..#285, #314..#318 | case 1/2 | triggers.rs; walkreal_07000011 | no | - |
| Touch #182 (0x15), #257 (0x39) | case 2 | live (#257) | no | - |
| Load level #158 (E-use, 0x07000012) / #193 (gate 0x1F) | case 10 + `Trigger_Activate` | walkreal_07000011 exit leg | no | - |
| SS #84/#312 vent grills, state 0x40, mask 4, ch 0 | E latch only (`SS_Activate`); ch 0 never written [M disasm 0x1a9988 `beqz`] | ss.rs skips ch 0 too | no | - |
| Sound triggers #279 (0x7E, 632), #286 (0x66, 331) | created at difficulty 1 | live; #282 (out 0x7E) sits on the start point, so 632 plays from the load in both | no | - |
| Sound triggers #231/#237/#238 (p6 7), #289 (p6 6) | difficulty-3 / difficulty-2 only [M 0x1b2628:24-40] | live: absent at difficulty 1 | no | - |
| Music trigger #232 (event 0xFF) | no object [M 0x1b30e0:12] | none | no | - |
| Scripts 0x0600098A, 0x060008C0 and shared | events 3, 4, 5, 0xD | covered | no | - |
| Pack 07800011 0x06000655 | as 0x0600073A: only the NIS viewer page names it | never started | no | no |

### 07000012 (map 38)

| Record | Decode | Port | Differs | Visible |
|---|---|---|---|---|
| SP #660 0x06000530 sky bridge, mode 0x40, mask 2, p7 120 | primed state 1 (not state 0: mode 0x40 loads at create [M 0x1db9a8:81-86]); a hit starts it; s8 writes 0x3C, s9 event 0xC | grapple_skybridge_07000012, scripts_07000012 | no (the scripts_07000012 doc comment says state 0; its assert holds either way) | - |
| SP #662 0x060005BB table fall, mode 0x40, p4 1, mask 4 | primed state 1; `SP_Activate` plays it | live | no | - |
| SP #765 0x06000958 Q-worm, modes [8,1], mask 1, ch 0x34 | looping state 6, held | interactables_07000012 (the hack computer) | no | - |
| SP #767 0x0600098A shaft fall, ch 0x7C | as 11 #313 | scripts_07000012 | no | - |
| SEQ-AND #686 [0x34, 0x42] → 0x41, #690 [0x34, 0x43] → 0x44 | case 4 | live (#690) | no | - |
| Inverter #751 (0x49 → clears 0x87) | `InverterTrigger_Update` | interactables_07000012 console test | no | - |
| SS #657/#676/#697/#698 (ch 0x58), #677/#678/#700/#701 (ch 0x59) | mask 1, operate on the channel, one sweep | interactables_07000012 shutter test | no | - |
| TouchOnce #26..#38, #644, #652/#653, #670/#781 (0x25), #679, #699/#702/#731 (use), #749/#773 (0x87), #788..#791 (0x7C) | case 1/2 | interactables/walkreal_07000012 | no | - |
| Touch #683 (0x1F), #687 (0x42), #689/#695 (0x43) | case 2 | live (#695) | no | - |
| Touch #496..#511 lasers (out 0, bullet mask 2) | write nothing | wrote ch 0 on a bullet contact; ch 0 then killed the idle #747/#750 | fixed | yes if a round crosses a beam emitter (not shown headlessly) |
| Load level #669 (gate 0x1F) | case 10 | walkreal_07000012 exit | no | - |
| Sound triggers #747 (0x65, 333), #750 (0x87, 1150, global) | idle arm | live | no | - |
| Scripts 0x06000530, 0x060005BB, 0x06000A25 (0x89 pulse), 0x0600098A, 0x060005BD (fusebox, events 0xF) and shared | events 3, 4, 5, 0xC, 0xD, 0xF | covered | no | - |

## Unproven

- Whether a round in play crosses a 07000012 laser emitter volume (they are 0.02 wide).
- The 0700000a beam contact is the port's toucher on the beam glist after a teleport next to it;
  the walk route to each beam was not walked.
- 0x0600073A and 0x06000655 are named only by the NIS viewer page in ACTION.ELF code; a data
  table naming them was not searched for.
