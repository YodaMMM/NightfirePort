# Audit: weapon and impact sound selection (s/audit-weapon-sounds-1129)

Scope: which sound id plays, when, at what volume and pitch, for weapon fire, empty, reload and
switch, silenced variants, bullet impacts per surface, ricochets, explosions, and Bond's pain,
death and breathing. The mixer and shell casings are out of scope.

## Fixed

Grenade-family sounds now reach the guards' hearing list. Each is a default-arm `Sound_Play3D`
(`param_8 == 0` takes the bank row's inner, outer and weight [M Sound_Play3D 0x1dd548:27-52,
:96-98]), so `Sound_Alertness` 0x1ddc48 counts it. The port played them on the audio pool only.
Now a grenade bouncing or going off near an unaware guard raises his alertness and sends him
toward the noise, as the game does.

| Sound | Site | Bank row [D SFXOutputData] |
|---|---|---|
| 0x51c bounce (frag and the rest, even counter < 0xF) | Bullet_CollisionHandler 0x12ce80:412-413 | inner 2, outer 20, weight 50 |
| 0x15 first bounce, flash grenade | 0x12ce80:428-432 | inner 2, outer 15, weight 50 |
| 0x13 first bounce, smoke grenade | 0x12ce80:422-432 | inner 2, outer 15, weight 50 |
| 0x16 flash bang | Bullet_DoTrails 0x12d890:292 | inner 15, outer 45, weight 100 |
| 0x14 smoke pop | Bullet_DoTrails 0x12d890:411 | inner 5, outer 30, weight 75 |

Tests: `crates/nf-game/tests/grenade_rattle_live.rs` `frag_bounce_is_heard_by_the_guards`,
`smoke_bounce_and_pop_are_heard_by_the_guards`, `flash_bounce_and_bang_are_heard_by_the_guards`.
All three fail on the old code and pass on the new.

This moves the shared random stream wherever a guard hears one of these sounds, because the
hearing message runs the guard's message handlers.

## Divergence table

| Function | Address | Port location | Difference | Visible? | Fixed? |
|---|---|---|---|---|---|
| Bullet_CollisionHandler (bounce sounds) | 0x12ce80 | nf-game drone.rs, grenade Bounce arm | 0x51c/0x15/0x13 not added to the hearing list | yes, guards ignore a bouncing grenade | yes |
| Bullet_DoTrails (flash bang) | 0x12d890:292 | drone.rs, grenade Explode flash branch | 0x16 not added to the hearing list | yes, guards' reaction | yes |
| Bullet_DoTrails (smoke pop) | 0x12d890:411 | drone.rs, grenade Explode smoke branch | 0x14 not added to the hearing list | yes, guards' reaction | yes |
| AnimProcessScriptCmds op 1 (Bond's first-person gun scripts) | 0x1c1b38:319-322 | nf-view scene.rs, gun script op-1 dispatch | the game draws `Rand_Rand(500)` (pitch) for every op-1 sound, including Bond's fire and reload sounds; the port's player dispatch draws nothing (the drone and script dispatches do) | not audible (the pitch never reaches the driver [M sound.rs header]); shifts the shared random stream on every Bond shot | no: moves the stream on every level, needs a re-pin batch |
| DroneWeap_FireWeapon | 0x178f68:275-279 | drone.rs fire path (`id != 0x5ef && id != 0`) | the port also skips a record id of 0; the game would play id 0 | unproven reachable (no census of guard weapons with +0x60 == 0 run) | no |
| Player_MonitorAir (dive loop / gasp) | 0x191a70:57-60, :98-124 | scene.rs swim sound edge on `bond.underwater` | the game treats zero-g substates 8/9 as surfaced for the 0x27 loop and the 0x60c gasp; the port keys the sound edge on the head test alone | only if a zero-g area has a water cel; unproven | no |
| Player_MonitorAir (no cel) | 0x191a70:53-55 | player.rs monitor_air | the game returns before any air or sound logic when the player has no cel; the port runs the refill against the -500 default | no audible effect found | no |
| Player_SetWeaponAnimObj | 0x1a2e38:226-230, :291-295 | scene.rs weapon switch states 1 and 3 | code matches (gadgets 0x280/0x281, weapons 0x283/0x282); the comments at the two sites name the pair the wrong way round | no (comment only) | no |
| Player_MonitorAir drown hit | 0x191a70:136-143 | scene.rs drown comment | code applies 2.0 damage as the game does; one comment still says 0.5 | no (comment only) | no |

## Checked and matching

Switch sounds 0x280-0x283; the refused-switch click 0x1db (Player_WeaponChange 0x1a6f80:127-129);
the camera shutter 0xec (0x1a4bf0:261-262); the per-weapon op-1 remap (0x1c1b38:253-276, silenced
P2K 3/5 and the others); Bullet_init's 0x10e rocket whoosh and 0x5ef hat loop (0x12c5a0:268-290);
the impact sound gate (effect flag 0x40 only with weapon_data+0x70 & 2, none for the laser,
Effect_Bullet 0x1ce8a8:86-90); Effect_Body's half-weight body sound (0x1cf400); the ricochet roll
(Effect_RicochetProb 0x1cf290); the fly-by 0x1dc (0x12d890:240-251); the satchel beeps 0x447, the
stick sounds 0x4a7/0x446, the tripbomb arm 0x27c and the Q-Claw latch 0x28d; the guard hit sounds
0x601/0x413 (NDrone2_DoHitEffects 0x1458e0); the guard fire sound weapon_data+0x60 with its
`Rand_Rand(500)` draw; Bond's pain grunt 0x88 on the 1-in-4 roll (0x1902c8:110-119); the hit
sounds on Bond 0x412 and the melee 0x171 (0x194458:229-256; the 0x600 arm is multiplayer only);
the death sound 0x89 (0x190810); the drown tick 0x60b, the surface gasp 0x60c and the dive loop
0x27 (0x191a70). Explosions pick no sound by size in code: Explode_Create 0x17cbd0 plays nothing;
the blast sound comes from the explosion object's script.

## Unproven

- Whether any guard weapon record has +0x60 == 0 (the `id != 0` skip).
- Whether any zero-g area overlaps a water cel (the MonitorAir substate gate).
