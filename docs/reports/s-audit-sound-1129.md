# s/audit-sound-1129: music and sound-event logic audit

Scope: the music board and section changes, sound triggers, guard barks and hearing, footsteps,
the pause / cut-scene / death rules. The mixer (crates/nf-audio) was not touched.

## Fixed

Guards could not hear four kinds of game sound. `Sound_Play3D` 0x1dd548's default arm
(`param_8 == 0`) takes the node's AI weight from `SFXOutputData[id]+0xc` [M 0x1dd548:96-98];
`Sound_Alertness` 0x1ddc48 sums every non-looped weighted node for each guard and
`DroneFunc_HandleSoundAlerts` 0x148a30 turns it into alertness plus the msg-0x14 investigate.
Only a `Sound_SetAlertness(0, h)` after the play keeps a sound from the AI. The four calls below
have none, but the port played them on the audio pool only, outside the hearing list:

| Sound | Game call | Bank row [D SFXOutputData] | Port before | Port now |
|---|---|---|---|---|
| Stun grenade bang 0x16 | `Bullet_DoTrails` 0x12d890:292 | weight 100, outer 45 | audio only (guards inside 20 u still got the flash msg 0x18) | heard |
| Smoke grenade pop 0x14 | 0x12d890:411 | weight 75, outer 30 | audio only | heard |
| Grenade bounce 0x15 / 0x13 / 0x51c | `Bullet_CollisionHandler` 0x12ce80:412-413, :430-432 | weight 50, outer 15 / 15 / 20 | audio only | heard |
| Barrel trap sample 0x11b (07000006 #353/#354/#389/#390) | `SS_Update` 0x1a9948:86-88 | weight 100, outer 40 | audio only | heard |

What a player notices: a guard near a bouncing grenade, a smoke or stun pop, or a barrel trap
now turns to investigate the noise, as on the PS2.

Test: crates/nf-view/tests/audit_sound_hearing_live.rs (3 tests; all 3 fail on the old code at
the hearing-list assertion, pass on the new).

## Divergence table

| Function | Address | Port location | Difference | Visible? | Fixed? |
|---|---|---|---|---|---|
| Bullet_DoTrails (flash) | 0x12d890:292 | drone.rs flash arm | bang 0x16 not entered in hearing | yes, guard reaction | yes |
| Bullet_DoTrails (smoke) | 0x12d890:411 | drone.rs smoke arm | pop 0x14 not entered in hearing | yes | yes |
| Bullet_CollisionHandler | 0x12ce80:412-432 | drone.rs grenade bounce | bounce ids not entered in hearing | yes | yes |
| SS_Update | 0x1a9948:86-88 | drone.rs sss.pending_sounds drain | trap sample not entered in hearing | yes (07000006) | yes |
| Break_Kill via the script DoBreak op | 0x12b970:66-75 | drone.rs `Request::DoBreak` | 0x2e glass (weight 100, outer 60) played without a hearing entry; the other Break_Kill sites do enter it | no: the arm is not exercised by any shipped script (the arm's own census note) | no |
| DroneFunc_HandleSoundAlerts | 0x148a30:57-59 | drone.rs hearing pass | game needs `build_FindCel(loudest sound pos)` non-null before msg 0x14; port has no cel test | rarely (a sound outside every cel) | no |
| Sound_ReqestPlaySfx (subtitle flag +0x52) | 0x1dcc68:83-99 | drone.rs subtitle drain | game measures from the listener (0x2d3600), port from the player position | no (first person: same point within the eye offset) | no |
| UpdateMusicalEvents | 0x114e70:17-64 | music.rs `update` | the restart and the 0x7000048 event jump past the `SFXPaused` return; the port returns while paused after a restart | no: a level restart never happens on a paused frame (unproven) | no |
| UpdateMusicalEvents | 0x114e70:20-26 | music.rs `update` | game stops at the first row of the level even when its track is 0; port searches on for a later row | unproven: needs a census of duplicate MapMusic rows | no |
| Drone_InitComms alarm resend | 0x139520:255-260 | drone.rs alarm | game's gate is `last + 30 < now` from a 0 start; port sends at once when none was sent | no (first 30 frames only; the reset of DAT_0029aa88 per load is unproven) | no |
| AnimObjectUpdate (player steps) | 0x1befd8:160-208 | scene.rs footsteps | port gathers stride distance only while grounded; game always gathers, the sound needs the cached floor hit | no | no |

Checked equal (no player-visible difference found): `Music_Event` 0x1de328, `Get_Music_Event`
0x1de350, the `UpdateMusicalEvents` attack gate, decay, death (e[6]) and fail (e[7]) arms,
`UpdateMFX_01CastleA` 0x112d78, `MusicTrigger_Create` / `_Update` 0x1b30e0 / 0x1b31a0,
`SoundTrigger_Create` / `_Update` 0x1b2628 / 0x1b2790 (incl. the global voice slot),
`Sound_Alertness` 0x1ddc48 (0x248 and 0x11c/0x11d special cases), `Sound_ZeroAlertness`
0x1de2a8 (folded as one hearing pass per frame), `Sound_UpdateSounds` 0x1dda70 and the 1.1 x
outer cull, `Effect_Player` 0x1cec48 footstep alertness 0, the climb rung step 0x286,
`DroneFunc_ChooseSFX` 0x1497e8 and its three callers, every `Music_Event` caller (25 sites),
`Drone_EnableAll` 0x1383e8 (its two hash extras are unreachable: neither script ships). Gun-mount
and turret fire sounds (0x10a, 0x4e7, 0x5e4-0x5e6, 1307) play unheard in the port but carry
weight 0 on the disc, so the game's guards do not hear them either.

## Random stream

The fix sends msg 0x14 to guards that now hear these sounds, which can change their states and
draws on any walk that throws a grenade or fires a barrel trap. See the walk results in the
branch report message.
