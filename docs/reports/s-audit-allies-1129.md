# Audit: allies and civilians (s/audit-allies-1129)

Scope: the ally and civilian drone states of `NDrone2_StateFuncs` (0x29b300): AllyLead*, AllyFollow*,
AllyGoToGoalPosition, Civilian*, PartyGirl*, the CivilianScared talk, the protected-actor mission
fail, and the DMODE civilian inits. Every function below was read in the decompile and against its
port arm in `crates/nf-game/src/drone.rs` / `ally.rs`.

**Walk note:** the AllyLeadInit fix changes the result of `walkreal_07000002_live::walk_the_castle_all_objectives_real_health_00agent`.
It passes on master and fails on this branch at the west-wing armour check (armour 44.6, health 34.2,
line 1174). #463 no longer runs into AllyLead when Bond passes him, so the walk's fights play out
differently. The walk has not been re-tuned here.

**RNG note:** the Civilian fix sends 07000007's arrived mission walkers back to PartyGirl, whose
stand-idle draws `Rand` (prop 0x47). That shifts the shared random stream on 07000007 after the
first walker arrives (about 886 ticks after the level starts, with Bond at the start).

## Fixed

1. **Route-less escorts stay put** (`NDrone2_DSTATE_AllyLeadInit` 0x15e4f0 case 3) [M]. The game goes to
   AllyLeadWait (0x20) only when Bond is within 3.0 (`Vec_Dist2D`) AND the drone has a mission route
   (`+0x9F2 != 0`). The port had no route gate and used the 3-D opponent distance. The type-0x0c actors
   with no route, 07000002 #463 and 07000016 #287 [D placement census], went Init → Wait → Lead
   when Bond came near. In the port, #463 moved 1.51 u on the run anim, then stood in AllyLead,
   where the cover-run arm could fire. Now he stands idle in the init state, as in the game.
   Test: `drone::timer_units_tests::ally_lead_init_without_a_route_stays_put`.
2. **Party guests who finish their walk are party guests again** (`NDrone2_DSTATE_Civilian` 0x15d118
   case 1) [M]. ENTER sends voice set 0xd to PartyGirl 0x2f and voice set 0xf to TruckDriverIdle 0x34.
   The 07000007 mission walkers (PartyGirlInit → CivilianMission, voice 0xd) land in Civilian when
   they arrive [M 0x15d860 case 3]. In the port they stayed Civilian: no random party idles, and
   no prop-0x52 mission-fail reason 0xb when the guest saw Bond armed [M 0x160140 case 3]. Now they
   go back to PartyGirl. A probe shows #8 (pl 402) arriving at tick 886 → 0x2f.
   Test: `drone::timer_units_tests::civilian_enter_sends_party_voices_back_to_party_girl`.

## Divergence table

| Function | Address | Port location | Difference | Visible? | Fixed? |
|---|---|---|---|---|---|
| AllyLeadInit | 0x15e4f0 | drone.rs ALLY_LEAD_INIT | case 3: no `+0x9F2` route gate, 3-D dist instead of Dist2D | yes (02 #463, 16 #287 run off their spot) | yes |
| AllyLeadInit | 0x15e4f0 | drone.rs ALLY_LEAD_INIT ENTER | no-route arm clears prop 0x1D in the game; the port leaves it set | no (nothing reads it in the init state) | no |
| Civilian | 0x15d118 | drone.rs CIVILIAN ENTER | voice 0xd → 0x2f / voice 0xf → 0x34 redirect missing | yes (07 arrived walkers: idles, prop-0x52 fail) | yes |
| AllyLead | 0x15e698 | drone.rs ALLY_LEAD | ENTER `AlertStatusSet(1)` and the `+0x854` route-slot write not modelled | no (`+0x51C` has no reader in the decompile) | no |
| AllyLead | 0x15e698 | `update_mission_route` | creep 9/0xC: the game always plays 0x21, the port plays 0x21 at alert ≥ 0.66 and stand idle below it | anim only (visual, off limits) | no |
| AllyLead | 0x15e698 | drone.rs ALLY_LEAD | msg 0x1B → Wait (0x20) not modelled; no sender of 0x1B to a drone was found | unknown | no |
| AllyLeadWait / PlayerInWay / BondCombat / Hide / MissionWait | 0x15eda8 / 0x15ea28 / 0x15f120 / 0x15ec08 / 0x15efc8 | drone.rs | ENTER `AlertStatusSet(2)` missing (Hide, MissionWait and the rest) | no (no reader) | no |
| AllyLeadMissionWait | 0x15efc8 | drone.rs LEAD_MISSION_WAIT | ENTER `MoveTo_RouteNode(1)` folded (already documented) | probably not | no |
| AllyLeadDone | 0x15f2e8 | drone.rs ALLY_LEAD_DONE | `AlertStatusSet(1)` missing | no | no |
| AllyFollowInit/Follow/FollowWait/FollowDone | 0x15f3c8 / 0x15f4e0 / 0x15f6a0 / 0x15f858 | drone.rs FOLLOW* | Follow: face Bond, MoveToObject(2.0), < 4 → FollowWait; FollowWait: stay < 8, else move and resume Follow. Port: walk > 8 / stand inside 8, FollowWait resumes at ≤ 6 (backwards). ENTER anims differ (0x1E vs walk; FollowWait 0x21 + alert 2 missing) | no: no DroneTypeSettings row starts at 0x24 and the only SetState(0x24/0x25) callers are the chain itself [M grep]. A mission-script forced state was not checked | no |
| AllyGoToGoalPosition | 0x15f938 | drone.rs GO_TO_GOAL_ALLY | msg 0x1B → return state not modelled | unknown (as above) | no |
| CivilianScared | 0x15d3a0 | drone.rs CIVILIAN_SCARED | matches (FirstAttack, talk, run-to-point on mode 7) | n/a | n/a |
| CivilianScaredTalk | 0x13f900 | drone.rs `civilian_scared_talk` | matches (level gate, 0x9F+Rand(3), 0x48) | n/a | n/a |
| CivilianHiding | 0x15d520 | drone.rs CIVILIAN_HIDING | matches | n/a | n/a |
| CivilianPatrol | 0x15d610 | drone.rs CIVILIAN_PATROL | prop-0x33 arm: `+0x4FC |= 1` not set (no reader in the port) | no | no |
| CivilianInit | 0x172730 | drone.rs CIVILIAN_INIT | matches | n/a | n/a |
| CivilianMission / MissionWait | 0x15d860 / 0x15dbb0 | drone.rs | matches (already audited) | n/a | n/a |
| PartyGirlInit / PartyGirl | 0x1728c0 / 0x160140 | drone.rs | matches | n/a | n/a |
| CivilianDoorGuard | 0x160648 | drone.rs `handle_door_guard` | EXIT and the near-armed arm `+0x44 = 1` not written | no (every door guard is team 1 already [D census]) | no |
| CivilianChallenge | 0x162558 | drone.rs CIVILIAN_CHALLENGE | case 2 `DroneVision_EndInterogate` (clears `+0x4FC & 0x20`, sets 0x10, `DAT_0029aa86 = 0` off 07) missing | unknown, belongs to the interrogation system | no |
| init_DMODE_Civilian / CivilianScared / CivDoorGuard | 0x14dd28 / 0x14de48 / 0x14e258 | `type_setup` note + docs/systems/ai-dmode-inits.md | the placement props come from DoModeSettingsNEW; no port gap found | n/a | n/a |
| IsCivilian | 0x14aae0 | drone.rs (team form) | matches | n/a | n/a |
| OnInitDeath (mission fail) | 0x145bd0 | ally.rs `on_init_death` | matches | n/a | n/a |

## Unproven

- Whether 07000016 #287 (switch channel 0x50) enables in normal play was not checked. 07000002 #463
  is enabled at the start.
- The FollowWait inversion only matters if a mission script forces state 0x24..0x27. No such
  writer was found in the decompiled state code. Script opcodes were not checked.
