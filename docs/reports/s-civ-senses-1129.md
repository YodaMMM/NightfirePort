# s/civ-senses-1129: civilians' and party guests' senses and reactions

Line-by-line pass over the civilian / party-guest DSTATEs and their sense helpers against the
decompile (`work/decomp/ACTION.ELF/`). Escorts and the guest return to PartyGirl from the escort
side were covered by the allies audit and are skipped.

STREAM: yes. Both fixes change behaviour that feeds the shared random stream (07000007 walker
guests now draw PartyGirl's idle cycle `Rand(4)` + `Rand(5)`; shot prop-0x32 drones now become
`ConsiderAlerted` sources, so observers enter Attack earlier on every level).

## Fixed

1. `NDrone2_DSTATE_Civilian` 0x15d118 case 1: voice 0xd → SetState(0x2f PartyGirl), voice 0xf →
   SetState(0x34 TruckDriverIdle), before any flag/anim write [M 0x15d118:19-28]. The port only
   skipped the talk-counter reset for those voices. Reached on 07000007 by the kind-8 walker
   guests (#8, #20, #21, voice 0xd, prop 0x47 [D census]) when their walk ends
   (CivilianMission arrival → SetState(0x11) [M 0x15d860:47-66]); a live port run parks #8 in
   Civilian at t886 on one stand idle. In the game she goes back to PartyGirl: its UPDATE calls
   `SetStandIdleAnim(1)` every tick [M 0x160140:41-46], which with prop 0x47 cycles 0x24 + Rand(4)
   every 5..9 s [M 0x13ca68:31-42]. Test: `civilian_enter_hands_party_girls_and_the_driver_back_by_voice`.
2. `NDrone2_BulletImpact` 0x1461c8 calls `DroneFunc_SendHurtMessage` 0x145e28 on every hit,
   after DoHitEffects and before the death test [M 0x1461c8:29-30]. The port called it from the
   punch only. Without it a shot (or shot dead) drone with prop 0x32 never set `+0x4FC |= 2`
   [M 0x145e28:14], so it was never a source for `ConsiderAlerted` 0x176250, whose bit-2 accept
   arm hands the alert to watching observers with prop 0x27 [M 0x176250:119-193, port
   `Drones::tick` pair scan]. The port's own `DEAD` ENTER keeps the corpse enabled, so a shot
   body stays a source like the prop-0x31 bit-8 body. Also added the missing `+0xC5 != 2` gate
   [M 0x145e28:12] to `send_hurt_scream` (used by the punch too). Test:
   `a_shot_drone_with_the_scream_property_becomes_an_alert_source`.

Both tests fail with the code edits reverted and pass with them.

## Divergence table

| Function | Address | Port location | Difference | Visible? | Fixed? |
|---|---|---|---|---|---|
| DSTATE_Civilian ENTER | 0x15d118 | drone.rs `(CIVILIAN, ENTER)` | voice 0xd / 0xf redirects missing | yes (07 walker guests after their walk) | yes |
| BulletImpact | 0x1461c8 | drone.rs `bullet_impact` | no SendHurtMessage call | yes (observers ignore shot drones and their bodies) | yes |
| SendHurtMessage | 0x145e28 | drone.rs `send_hurt_scream` | `+0xC5 != 2` gate missing | rare (mode-2 drones) | yes |
| SendHurtMessage (taser copy) | 0x145e28 via 0x162b98 | drone.rs taser ENTER | gates on `dtype != 2` (+0xC7) where the hurt body reads `+0xC5`; the taser call site itself not re-read | unproven | no |
| DSTATE_PartyGirl UPDATE | 0x160140 | drone.rs `(PARTY_GIRL, UPDATE)` | scare arm sets `sighted` (0x4000000) not `own_sight` (0x8000000), omits `+0x4FC |= 1` | no: NearArmedPerson is 0 for voice 0xd and the disc's PartyGirl voice 0x12 guests leave for Civilian on ENTER [D census] | no |
| Civilian / CivilianPatrol / CivilianMission UPDATE | 0x15d118 / 0x15d610 / 0x15d860 | drone.rs | extra `sighted = true` the game does not write | no: CivilianScared/Attack's FirstAttack sets it on the same path | no |
| CivilianScared ENTER | 0x15d3a0:29 | drone.rs `(CIVILIAN_SCARED, ENTER)` | `+0x4F8 |= 0x800000` not modelled (EnemyAlerts returns 0 for every alert [M 0x177c18:21]) | no: set only after FirstAttack returns 0, and every follow-on state (Hiding 0x13, HostageGoToGoal 0x64) has no alert case | no |
| CivilianScared bullets | 0x15d3a0 case 8 | `impact_args` `CIVILIAN_SCARED => (0, false)` | game resumes `SM+4` (0x12) | no: the ENTER always leaves the state the same tick | no |
| CivilianGuard / CivilianDoorGuard shout | 0x1603a8 / 0x160648 | drone.rs | pending shout at own pos, game's source is Bond | no: ShoutFromOtherDrone returns 0, the broadcast moves nobody [port M-dis note 0x177a78] | no |
| CivilianDoorGuard EXIT / near-armed `+0x44 = 1` | 0x160648 case 2/3 | `handle_door_guard` | team write missing | no: all 07 door guards are team 1 already [D census] | no |
| Civilian ENTER `+0xCF8` radius | 0x15d118 | `scared_radius` | stored, unread | no: NearArmedPerson's float is dead [port M-dis note] | n/a |
| CivilianHiding, HostageGoToGoal, CivilianScaredTalk, NearArmedPerson, NearArmedBond, ObjectIsArmed, CivilianPatrol, CivilianGuard, TruckDriverIdle | various | drone.rs | matched line by line | - | - |

## Census (Level load over `nf_view::dev::LEVELS`)

07000007: 25 PartyGirlInit voice 0xd (3 with a kind-8 walk), 2 PartyGirlInit voice 0x12,
9 CivilianInit voice 0xe, 2 voice 0x10, 13 CivilianGuard, 6 CivilianDoorGuard. 09/0A: 26
voice-0x17 security guards (CivilianInit, team 3). 11/12: 7 voice-0x15 office workers.
06: the voice-0xf driver (TruckDriverInit). No civilian-family drone is placed on 08 at load.

## Unproven

- The visible size of fix 2 in play (how often a watching guard sees a shot colleague with LOS)
  has not been checked against PCSX2.
- Spawned drones (spawners) are not in the census.
