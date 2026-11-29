# s/stream2-1129: second shared-stream batch

This branch moves the shared random stream on purpose. Walks were not re-tuned.

## Items

1. **Guards hear grenade bounces, stun and smoke pops, and the 06 barrel traps.** Merged from
   s/audit-sound-1129 (7c3ebf709) unchanged [M 0x12d890:292/:411, 0x12ce80:412-432, 0x1a9948:86-88].
   See docs/reports/s-audit-sound-1129.md.
2. **Rope guard hang draw (11, 4a).** `NDrone2_DSTATE_AbseilHang` 0x169940 ENTER stores
   `(int)Rand_FRand(1.0)` at DCVars+0x1c [M :22-23], between the CallAnim and DroneWeap_Fire. The
   value is always 0; the port stored 0 without the draw. Now drawn. Test:
   `drone::abseil_tests::abseil_hang_enter_draws_one_frand` (fails on the old code: 0 draws).
3. **Hearing needs a room.** `DroneFunc_HandleSoundAlerts` 0x148a30 adds the alertness share
   [M :60-62], then calls `build_FindCel(loudest sound pos, glb_world)` and only with a cel does
   it store the sound, stamp the time/peak and send msg 0x14 [M :63-80]. The port had no cel
   test. Now `find_cel` gates the investigate. Test: crates/nf-view/tests/hearing_cel_gate_live.rs
   (07000005: a sound 5 u from guard 12 outside every cel is heard but not investigated; the same
   sound in his cel is; fails on the old code).
4. **The hurt scream bit on bullets and blasts.** `+0x4FC |= 2` (the port's `alert_bits & 2`):
   - `NDrone2_BulletImpact` 0x1461c8 calls `DroneFunc_SendHurtMessage` 0x145e28 after the hit
     damage and before the death test [M :30]; the port called it on punches only.
   - `NDrone2_ExplosiveImpact` 0x146480 runs the same arm inline on the survival path, with no
     +0xC5 gate [M :116-137]; the port had none (an old comment misread that block).
   - SendHurtMessage's third gate is the mode byte +0xC5 != 2 [M 0x145e28:12]; the port lacked
     it. The tase arm read `dtype` (+0xC7) for that byte and never set bit 2 [M 0x162b98:65-66];
     both fixed.
   Observers react: `DroneVision_DetermineAlertCheck` 0x1766f8 takes any enabled drone with
   +0x4FC != 0 as a source, and `ConsiderAlerted` 0x176250 accepts bit 2 through the observer's
   prop 0x27 and sends it the forced attack [M :119-208]. A shot guard already raises the attack
   bit 0x10, so the new bit changes what observers do mainly for civilians.
   Tests: crates/nf-view/tests/hurt_scream_bit_live.rs (bullet hurt and kill, the mode-2 sister,
   blast hurt, blast kill sister; fails on the old code at the bullet assertion; on 07000007 a
   prop-0x27 observer placed in front of a shot guest copies bit 2, and does not with the bit
   cleared).

## What a player notices

- Guards turn toward a bouncing grenade, a stun or smoke pop, or a barrel trap.
- A guard no longer walks off to investigate a noise that sits outside every room.
- Shooting or blasting a civilian in view of a guard now alerts that guard, as on the PS2.

## Walks

All 80 walkreal_*_live binaries run once on 7b5d6be19: 79 green, 1 red.
`walkreal_07000013_live::walk_the_warm_chain_to_the_front_entrance_and_out_real_damage` dies at
walk tick 4043 in the lobby (west mid). It is green on master and red with item 1 alone, at the
same tick: guards there now hear guard-thrown grenade bounces (0x15, 0x51c), which changes the
lobby fight. A real change from item 1, not a stream shift from items 2-4. Not re-tuned.

## Unproven

- How often a heard sound falls outside every room cel on the shipped maps (no census run).
- Which grenade bounce first diverges the 13 lobby fight.
