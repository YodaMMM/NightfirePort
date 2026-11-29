# Guard and civilian voice lines: line-by-line audit (s/audit-barks-1129)

STREAM: yes. Two of the three fixes move the shared random stream (DeathTalk's new `Rand(2)` on
0700000c/0d plus the LocationDeathAnim draw order, and the busy test that now skips the draws the game
skips). Walks were not re-tuned; see "Walks run" below.

Functions read in full against the port: `NDrone2_PainTalk` 0x13eeb8, `NDrone2_HitTalkExtra` 0x13ed38,
`NDrone2_DeathTalk` 0x13eff8, `NDrone2_AttackTalk` 0x13eac0, `NDrone2_SeenPlayerTalk` 0x13f1d0,
`NDrone2_PatrolTalk` 0x13e988, `DroneFunc_NewSightTalk` 0x13f420, `DroneFunc_LostSightTalk` 0x13f550,
`DroneFunc_HeardNoiseTalk` 0x149920, `NDrone2_CivilianScaredTalk` 0x13f900, `NDrone2_HandleTalking`
0x13f688, `NDrone2_BondTalk` 0x1446b0, `DroneFunc_DoBondTalk` 0x144488, `Drone_MayhewTalk` 0x149818,
`Drone_IsTalking` 0x149798, `DroneFunc_ChooseSFX` 0x1497e8, `NDrone2_SpeechSFX` 0x141b00 (via
speech.md and the port's `speech` / `speech_request`), the PainTalk / DeathTalk / AttackTalk /
SeenPlayerTalk call sites (HitDamage, PunchImpact, ExplosiveImpact, Surrender_Anim, Surrendered,
Stunned, StunGrenadeLoop, StunDartLoop, LocationDeathAnim, OnInitDeath, RunAwayFromObject,
FirstAttack, FirstSightState, SniperAim/Fire, CombatNoMove, AimStandFire, AbseilSlide/Hang,
UnderCoverFire, CombatNewSighting), and the direct PlaySFX/SpeechSFX states (CivilianPatrol,
CivilianChallenge, SeenSurrenderedDrone, HostageDie, DroneSpawner_Control).

Census [D, `nf_view::load` over `dev::LEVELS`]: loaded facial scripts exist only on 07000007 (lines
0x4F..0x9A); voice 6 guards: 0700000c 20, 0700000d 19 (plus voice 4); the lines the useFacial=1
callers ask for (0x26, 0x48, 0x9F..0xA1, 0x9B..0x9D) carry no facial id.

| function | addr | port | difference | visible? | fixed? |
|---|---|---|---|---|---|
| NDrone2_DeathTalk | 0x13eff8 | `Drone::death_talk` | voice 5/6 on 0700000c/0d: game skips while saying 0xCD/0xD2, else `Rand(2)` → 0xCD / 0xD2; port always line 1 (sfx 139) | yes: every voice-6 guard on Chain 0c/0d screams the wrong death line | yes |
| DroneAnim_LocationDeathAnim | 0x13c780 | `location_death_anim` | `Rand(4)` variant is drawn before DeathTalk [M :36-40]; port talked first | stream only (matters once DeathTalk draws) | yes |
| DSTATE_Surrender_Anim / Surrendered case 6 | 0x1626a0 / 0x162950 | `on_punch` | game: PainTalk + KnockedOut_Anim 0x42, no HandleImpact; port ran punch damage and resumed into Death_Anim 0x44 | yes: a punched surrendered guard died instead of being knocked out | yes |
| DSTATE_StunGrenadeLoop case 6 | 0x1631c0 | `on_impact` | game: PainTalk + KO 0x42; port dropped the punch (comment said no case 6) | yes: punching a flashed guard did nothing | yes |
| DSTATE_Stunned / StunDartLoop case 6 | 0x162eb0 / 0x163570 | `on_impact` | both return 1; port returned unhandled, so the GLOBAL arm also ran `punch_impact` (hit effects, hurt broadcast, a second pain request) | partly (hit stats, hurt broadcast) | yes |
| busy test (`+0x4D0` set inline) | 0x141b00 DIRECT | `voice_busy` / `current_line` | the game stores the handle at once, so a talk call after a spoken line in the same update returns before its draws (punch → PainTalk → Attack ENTER → AttackTalk; SeenPlayerTalk → AttackTalk in FirstAttack); the port only saw the voice after the post-walk speech pass and drew | stream (and the double pain request below) | yes (`line_open`) |
| PainTalk double call | 0x145558 + 0x145f28 / 0x146480 / ninja | `pain_talk` | game's second PainTalk sees its own line and is silent; port pushed the forced line twice (two plays the same tick; the audio max-voices rule collapses them) | barely | yes (via the busy fix) |
| SpeechSFX useFacial=1 callers folded to the DIRECT path | 0x141b00 | `speech` | differs only for lines with a loaded facial script; no useFacial=1/facialOnly=0 caller asks for one [D census] | no | n/a |
| PowerstationTalk refused-first-record | 0x13e770 | `powerstation_talk` | already documented in code: with two eligible records and the first repeat-gated, the game plays the later one | audible corner | no |
| Drone_MayhewTalk | 0x149818 | `route_reached_special` | game speaks from the mode-0xC drone (and returns if any mode-0xC drone is disabled/dead); port speaks from the node reacher. Same on 07000001 where Mayhew walks his own route; 07000002 also places a mode-0xC voice-9 drone, not checked for 0x10000..0x80000 nodes | unproven | no |
| AttackTalk / NewSightTalk / LostSightTalk tail | 0x13eac0 / 0x13f420 / 0x13f550 | talk fns | `DroneFunc_TargetSeen` after a spoken line; port folds it into its sight bookkeeping (not re-traced here) | unproven | no |
| Surrender case 6 vs `+0x1B` | 0x1626a0 | `handle` | the game's case 6 never reaches HandleImpact's `+0x1B` gate; the port's `no_impact` gate returns first | only for a `+0x1B` drone that surrenders | no |
| `line_open` view | port only | `fill_line_open` | taken at the tick head: a line another drone starts earlier in the same tick (global repeat) still reads open | rare corner [S] | n/a |

Matched with no difference: PainTalk table, HitTalkExtra (gate, `Rand(5)` only inside 3 s, sets),
AttackTalk (every set, odds, the type-3 ever-sighted return, the 0c/0d window), SeenPlayerTalk (all
levels, second voice +2), PatrolTalk (global 5 s / 10 s), HeardNoiseTalk, CivilianScaredTalk (levels,
both lines), HandleTalking (08 approach cycle 0x9B/0x9C/0x9D and 0x9E, throttle 30), BondTalk (sets
9/0xD/0xE/0x10/0x11/0x12, the 0xFF tails, the jump table), DoBondTalk, CivilianChallenge
`0xC3 + Rand(9)`, the spawner stinger `0xD6 + Rand(2)`.

Tests (nf-game lib, each fails on the old code and passes on the new):
`death_talk_powerhouse_pair_draws_its_own_lines`,
`punch_on_surrendered_or_flashed_guard_knocks_out_with_a_pain_line`,
`a_line_started_this_update_makes_the_drone_busy`.

Walks run (stream moved, not re-tuned):
- walkreal_07000005_live: 17/17 green.
- walkreal_07000007_live: 6/6 green.
- walkreal_0700000c_live: 5/6; red `walk_the_whole_mission_from_the_start_to_the_0d_handoff_real_damage_00agent` (walker_b2.rs:363).
- walkreal_0700000d_live: 1 green, 1 ignored; red `walk_arrival_to_the_c5_door_real_damage` (:1285) and `walk_arrival_to_the_c5_door_real_damage_agent` (walker_b2.rs:363 / :405).
The 0c/0d reds are the expected re-roll: those levels carry the new DeathTalk draw (voice-6 guards) on top of the busy-test change.
