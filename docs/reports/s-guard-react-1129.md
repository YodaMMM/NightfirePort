# Guard reaction states: line-by-line pass (s/guard-react-1129)

STREAM: yes. Fixes 1-3 change state choices (and drop draws on the old GLOBAL punch path), so the
shared random stream moves on any run that reaches them. Walks were not re-tuned.

Scope: `NDrone2_StateFuncs` 0x29b300 slots for take cover (0x8c RunForCover, 0x6e CrouchCover),
cover peek (0x93-0x9c UnderCover family), flee (0x86-0x88), hit reactions (0x53-0x55), stun and
sleep (0x4a-0x52), surrender (0x3f-0x41), knock-out (0x42/0x43), dying (0x44-0x46), dead (0x47)
and fade (0x48/0x49). Port: `crates/nf-game/src/drone.rs` (`handle_death`, `handle_knockout`,
`handle_blast_smoke`, `handle_stun`, `handle_taser`, `handle_dart`, `handle_scary`,
`handle_cover`, the surrender arms, `on_impact`/`on_punch`/`on_smoke`/`on_explosion`).

## Fixed

1. Punch arms of the surrender and stun states [M 0x1626a0, 0x162950, 0x162eb0, 0x1631c0,
   0x163570 case 6; 0x15b830]. A punched surrendering guard is now knocked out (PainTalk, then
   KnockedOut_Anim, no punch damage). The old route took the msg-8 resume 0x44 and played the
   death fall with the death line. The flashbanged guard on the floor (StunGrenadeLoop) is now
   knocked out by a punch like the tased and darted ones. The fall and get-up states (0x4a,
   0x4c, 0x4d, 0x4f, 0x50, 0x52) have no case 6, so the punch is dropped. Before, the arm
   returned false and the port's GLOBAL punch arm damaged the guard. The surrender pair also has
   no case 0x17: smoke no longer stamps resume 0x44 into a surrendered guard, which used to make
   him cough and then die.
2. RunAwayFromObject UPDATE result switch [M 0x168aa8 case 3]. Every MoveToGoalPosition result
   other than 0/1/2 (run), 9/0xC (crouch chain 0x11, 0x19, 0x21 by CanDoAnimState) and 10
   (nothing) enters the return state +0x5A2. Before, a guard with no route away from a grenade
   ran on the spot until the deadline. Now he goes straight to his return state (Hide by
   default). The crouch chain now checks the anim set instead of always playing 0x11.
3. RecoverFromScaryObject [M 0x173658:31-38]: `+0x5A0 == 0x89` goes to RunToAlarm. +0x5A0 is
   FindSafety's copy of +0x118 [M 0x152250:174], which ConsiderExplosive stamps with the caller's
   resume [M 0x1431c0:184-189]. CivilianChallenge passes 0x89 [M 0x162558:54]. A challenging guard
   who flees a grenade now runs for the alarm at the end of the flee instead of attacking. New
   field `scare_resume`.

Tests (crates/nf-game/src/drone.rs, `abseil_tests` module; each fails on the old code and passes
on the new): `a_punched_surrendered_guard_is_knocked_out_not_killed`,
`punches_on_stunned_guards_follow_the_states_own_arms`, `a_surrendered_guard_does_not_cough_in_smoke`,
`a_fleeing_guard_with_no_route_away_hides_at_once`, `a_challenging_guard_who_fled_a_grenade_runs_for_the_alarm`.

## Divergence table

| Function | Address | Port location | Difference | Visible? | Fixed? |
|---|---|---|---|---|---|
| Surrender_Anim / Surrendered case 6 | 0x1626a0 / 0x162950 | `on_impact` | punch took the msg-8 resume 0x44 (death) instead of PainTalk + 0x42 | yes | yes |
| Surrender_Anim / Surrendered (no 0x17) | 0x1626a0 / 0x162950 | `on_smoke` | smoke coughed him, then the follow-on 0x44 killed him | yes (smoke) | yes |
| StunGrenadeLoop case 6 | 0x1631c0 | `on_impact` | punch damaged the guard through GLOBAL instead of knocking him out | yes | yes |
| Taser/Stunned_Recover/StunGrenadeImpact/Recover/StunDartImpact/Recover (no case 6) | 0x162b98 0x1630b8 0x172bb0 0x163350 0x163430 0x163700 | `on_impact` | punch damaged through the port's GLOBAL arm; the game's Global 0x15b830 drops it | yes (repeated punches KO) | yes |
| Stunned / StunDartLoop case 6 | 0x162eb0 / 0x163570 | `on_impact` | KO was set, then GLOBAL ran a second punch (damage, hurt scream, a second PainTalk) | minor | yes |
| RunAwayFromObject case 3 | 0x168aa8 | `handle_scary` | route failures ran on the spot until the deadline; game enters +0x5A2 at once; result 10 ran instead of idling; crouch chain always 0x11 | yes | yes |
| RecoverFromScaryObject case 1 | 0x173658 | `handle_scary` | always Attack; the game takes RunToAlarm when +0x5A0 is 0x89 | yes (09/0a challengers) | yes |
| FindSafetyFromScaryPosition | 0x152250 | `find_safety_from_scary_object` | straight-line goal only, no emitter pick, no FurthestPosition clamp (already documented) | yes (flee paths) | no |
| RunAwayFromObject ENTER | 0x168aa8 | `handle_scary` | AlertStatusSet(1) not called (status byte has no port reader) | no | no |
| Death_Anim ENTER | 0x1637f8 | `handle_death` | AlertStatusSet(3) and the 0700004a `+0x4F8 |= 4` not modelled | no reader found | no |
| Dead case 0xd | 0x163fe8 | `handle_death` | timer-D re-alert (prop 0x31 bit 8 + msg 0x15 broadcast, re-arm 60) not ported; bit 8 is already set at ENTER and the broadcast moves nobody | no | no |
| Fade / FadeFast ENTER | 0x172cd8 / 0x172dd8 | `handle_death` | the alpha reload from obj+0x106 (FadeFast skips it when coming from Fade) is not modelled; the port keeps one alpha | draw-only, not changed | no |
| Surrender_Anim case 3 / Surrendered case 1 | 0x1626a0 / 0x162950 | surrender arms | no opponent (+0x170 == 0) → NoOpponent 0x60 not ported | rare in SP | no |
| Surrender_Anim case 0xc | 0x1626a0 | surrender arms | msg 0x13 broadcast (DroneAlertToObject) not sent; only the +0x4FC bit 4 | unproven | no |
| Surrender_Anim ENTER | 0x1626a0 | surrender arms | AlertStatusSet(2) not called | no | no |
| RunForCover case 3 result 0xC | 0x169150 | `face_and_aim` | seen with a buried muzzle: game plays aim anim 10 with no fire request; port plays ALERT_IDLE 0x21 | small | no |
| UnderCoverIdle ENTER | 0x169e58 | `handle_cover` | clip refill skipped for anim set 0x13 on 0700000c/0d; port always refills | maybe (0c/0d snipers) | no |
| UnderCoverIdle case 3 | 0x169e58 | `handle_cover` | `+0x538 != 0` (blend-out running) return before the cover checks not ported | small timing | no |
| UnderCoverAim / UnderCoverReturn ENTER | 0x16a2d0 / 0x16a9c0 | `handle_cover` | Aim: the port leaves to 0x9c when CoverAnim fails; the game ignores the result | only with a missing anim | no |
| UnderCoverLeaveNow ENTER | 0x16ab38 | `handle_cover` | the 0x87/0xab-anim variant CallAnim form is not ported | small | no |
| on_smoke on GLOBAL | 0x15b830 | `on_smoke` | the port smokes every state without its own impact row (Attack 0x56, Combat 0x58, ...); Global drops 0x17. Those states route at once, so the window is short | small | no |
| PunchImpact UPDATE | 0x172ee0 case 3 | `handle_knockout` | port turns to face the opponent; case 3 is SeenAndAttacking (music bookkeeping only [M 0x145150]) | yes (turn during the punch stagger) | no |
| CrouchCover | 0x166d90 | `handle_cover` | matches (Rand(FRAME_RATE_INT) timer, TurnToObj fold) | - | - |
| BulletImpact / ExplosiveImpact | 0x173098 / 0x172fb0 | `handle`/`handle_blast_smoke` | matches | - | - |
| KnockedOut_Anim / Knocked_Out | 0x172a30 / 0x172b48 | `handle_knockout` | matches (AlertStatusSet(3) not modelled) | - | - |
| Taser / Stunned / Stunned_Recover | 0x162b98 / 0x162eb0 / 0x1630b8 | `handle_taser` | match apart from the case-6 arms above | - | - |
| StunDart family | 0x163430 / 0x163570 / 0x163700 | `handle_dart` | match apart from the case-6 arms above | - | - |
| SpecialDeath / DeathByExplosion | 0x163c68 / 0x163a80 | `handle_death` / `handle_blast_smoke` | match | - | - |

## Unproven

- Reachability of fix 3: it needs a CivilianChallenge guard (07000009/0a) with fear prop
  0x34/0x3a/0x3b and a grenade nearby. Which 09/0a placements carry those props was not counted.
- The PunchImpact UPDATE turn (table row) was left alone: no live capture of the punch stagger.
- How often fix 2's route-failure case happens on each level was not measured.
