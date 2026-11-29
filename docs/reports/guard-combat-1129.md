# Guard combat states audit (s/guard-combat-1129)

STREAM: yes. Both fixes move the shared random stream (a sniper starts its shot schedule earlier;
an unarmed guard turning hostile now runs FirstAttack's talks and combat-move roll).

Scope: `NDrone2_StateFuncs` 0x29b300 combat group: Attack 0x56 (0x164210) with
`DroneFunc_FirstAttack` 0x148010 / `FirstSightState` 0x147c48 / `AttackNoWeapon` 0x14af80,
AimStand 0x67, AimStandFire 0x68, AimStandDiscard 0x6a, AimBackoff 0x6d, AimCrouch 0x6f,
AimCrouchFire 0x70 (UPDATE), AimCrouchReload 0x71, AltAttack 0x72 (+ `CanAltAttack` 0x1549e0),
StepAim 0x73/0x74, StrafeAim 0x75/0x76, StrafeDodge 0x77/0x78, Sniper 0x29-0x2c. Skipped per
brief: bullet accuracy, stand reload, AimCrouchFire ENTER, alarm broadcast, ally/civilian states,
grenade throw. CombatTooClose 0x5d / ProneFire 0x6c have no producer (existing port notes).

Census (`Level::parse`-backed sim load of every `dev::LEVELS` entry, 5 ticks in):
mode 2/0x19 snipers: 01:1 02:1 03:2 05:2 06:7 0c:5 11:1 16:3 4a:35. Unarmed team-1 guards
(weapon <= 1): 07:11 (door / civilian guards, swap 10, props 0x19/0x33/0x43, alt 0xB4 on 7 of
them), 16:1, 1b:1. Armed team-3 drones: none. Prop 0x4A carriers: none.

## Fixed

1. SniperFire 0x2b UPDATE never called `DroneWeap_Fire`. The game fires whenever the request is off
   or the burst is done [M-dis 0x15fed0-0x15ff20]; the ENTER clears the request, so the first seen
   UPDATE starts the schedule. The port waited for the 1 s timer C (which only set the flag). Timer C
   is now `DroneWeap_Fire(1)` too [M 0x15fd88 case 0xc]. Live 0700004a: snipers now fire 1 tick
   after entering 0x2b (was >= 60). Test `sniper_fire_starts_firing_on_the_first_seen_update`.
2. Attack 0x56 ENTER for an unarmed guard (weapon <= 1) bailed to DrawWeapon / CivilianScared ahead
   of `DroneFunc_FirstAttack`. In the game `AttackNoWeapon` is FirstAttack's own tail
   [M 0x148010:99-100] and Attack's fallback [M 0x164210:27-30], so the stamps, the combat sight
   widening (`+0xE8`/`+0xE4`), SeenPlayerTalk / AttackTalk, the prop-0x19 combat-move pick and the
   alt-state tail (second property block) all run first. Affects the 07 door / civilian guards when
   they turn hostile (they kept their view cone and first block, and said nothing). Test
   `unarmed_attack_runs_first_attack_before_drawing`. The Suspect test's sister lost its
   `!sighted` check (FirstAttack stamps 0x4000000 for every drone, [M 0x148010:36, 62-65]).

## Divergence table

| Function | Address | Port | Difference | Visible? | Fixed? |
|---|---|---|---|---|---|
| SniperFire UPDATE | 0x15fd88 c3 | drone.rs SNIPER_FIRE | no `DroneWeap_Fire` on the seen UPDATE; first shot waited 1 s | yes (snipers shoot sooner) | yes |
| SniperFire timer C | 0x15fd88 c0xc | SNIPER_FIRE TIMER_C | set the flag only, no NextBulletTime | stream only | yes |
| Attack ENTER / AttackNoWeapon | 0x164210 / 0x148010 / 0x14af80 | ATTACK ENTER unarmed arm | FirstAttack body skipped for unarmed guards | yes (07 guards) | yes |
| FirstSightState | 0x147c48:142-147 | `first_attack` | prop 0x19 clear + prop 0x4A → GrenadeThrow 0x2d missing | no carriers on disc | no (grenade owned elsewhere) |
| AttackNoWeapon | 0x14af80:22-26 | none | armed team-3 drone becomes team 1 | no armed team-3 drone at start | no |
| SniperAim / SniperFire UPDATE | 0x15fc18 c3 / 0x15fe78-94 | SNIPER_AIM/FIRE | `NDrone2_OpenDoor` on 0700004a missing | no: the 4a booth doors already open by tick 200 on master | no |
| SniperReload UPDATE | 0x15ff80 c3 | SNIPER_RELOAD | `NDrone2_OpenDoor` on every level missing | unproven | no |
| FindElevatorDoor | 0x14a940:22 | elevator_scan drain | closed-door gate `+0xF4 & 2` missing | unproven | no |
| AimStand ENTER | 0x166178:16-17 | AIM_STAND ENTER | `AlertStatusSet(1)` missing; vision bit after the armed test | no (status byte, no reader) | no |
| AimCrouch ENTER | 0x166f28:17 | AIM_CROUCH ENTER | `AlertStatusSet(1)` missing | no | no |
| AimStandFire ENTER | 0x166328:33-43 | AIM_STAND_FIRE ENTER | captain weapon 0x19 → 0x18 swap missing (Attack ENTER does it) | rare | no |
| AimStandFire / AimCrouchFire UPDATE | 0x166328 c3 / 0x167060 c3 | UPDATE arms | `HasOpponent` → NoOpponent 0x60 missing | only after the player dies | no |
| AimStandFire / AimCrouchFire UPDATE | same | UPDATE arms | the mid-burst `+0x3B = !+0x1E` refresh before the burst test missing | rare (buried muzzle) | no |
| AimBackoff UPDATE | 0x166b98 c3 | AIM_BACKOFF UPDATE | port fires every pass; game fires only with burst done and the request on | stream only | no |
| StrafeAim UPDATE | 0x1677b0 c3 | STRAFE UPDATE | port refires with the request off; game needs `+0x3B` | rare | no |
| StrafeDodge ENTER | 0x167b50:22 | STRAFE_DODGE ENTER | `+0x14C = 0` | no (reset on every state change already) | no |

## Tests

nf-game lib: all pass (1109). Fail-first shown for both new tests on the old code.
Targeted live binaries and walkreal results: see the final report.

Live binaries run (all green): attack_reentry_live, civilian_first_sighting_alert_live,
fix_party_mission_live, near_armed_person_07_live, walkreal_07000007_live (6/6),
walkreal_07000016_live (19/19), walkreal_0700004a_live (4/4).
Red (stream shift, not re-tuned): walkreal_07000006_live
`walk_the_castle_interior_to_the_party_real_damage_agent` and `..._00agent`;
walkreal_0700000c_live `walk_the_whole_mission_from_the_start_to_the_0d_handoff_real_damage`
and `..._00agent`. The non-real-damage walks of both levels stay green.
