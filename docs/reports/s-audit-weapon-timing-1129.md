# Audit: Bond's weapon-handling timing (s/audit-weapon-timing-1129)

Scope: the timing and rules around a shot, not fire rate, damage, zoom or mode presses (the weapons
audit, s/audit-weapons-1129, covered those): switch time, reload length and when the rounds land,
reload cancel, fire-ready gates after a switch or reload, empty-clip reload and switch, dual wield,
melee. Entry points `Player_Weapon` 0x1a24c8, `Player_WeaponChange` 0x1a6f80, `Player_WeaponFiring`
0x1a5460 and the view-state machine `Player_SetWeaponAnimObj` 0x1a2e38 (called from
`Player_WeaponRecoil` 0x1a3de8), with `Player_ReloadAmmoType` 0x1a1988, `Player_RoundToFire`
0x1a18e0, `Player_WeaponSelect` 0x1a2cc0, `Player_HandleHasNoAmmo` 0x1a2ba8, `Player_EquipWeapon`
0x1a8a58, the per-tick regen in `Player_Update` 0x193600 and `Input_ClearAction` 0x17f400. The
weapon_data fields were read for all 115 records (+0x68, +0x6C, +0xA0-+0xDC).

**Walks moved, re-pinned.** Fix 3 changes when a weapon cycle pressed after a grenade throw lands.
The 07000015 real-damage walks `walk_spawn_to_the_omega_sector_exit_real_damage_agent` and
`..._real_damage_00agent` pull the AR right after the #526 frag lob, and died short of the exit.
Re-pin (those two walks only, the block is already d2/d3 real damage): after the lob, wait with no
input until the frag's follow-through and draw have finished, then press for the AR. No writes,
no assertion changed. Fix 1 also adds a draw (and
its counted `Player_SetWeaponAnim` step) after every satchel / tripbomb / Shaver placement.

## Fixed

1. **A satchel, tripbomb or Shaver placement went straight back to idle.** A record with
   `+0x6C & 0x400` and no +0xB4 script enters view state 0xc on the press
   [M 0x1a5460:676-685: `+0xB4 == 0 → +0xF4 = 0xc`], so its fire script's stop runs case 0xc's
   end: the probe, then view state 3, the draw at 1.25 with the 0x282 / 0x281 sound, or
   `Player_HandleHasNoAmmo` when the pool is dry [M 0x1a2e38 case 0xc :521-551]. The records:
   the tripbomb 0x3a, the satchel 0x3b-0x40 and 0x6c, the 0x45 belt, the Shaver 0x59 / 0x5b
   [D weapon_data +0x6C 0x0c08 / 0x20c08, +0xB4 = 0]. The port's stop check only knew the
   grenades' +0xB4 form, so these charges came back with no draw, and the next one was ready a
   draw's length early. Code: the case-0xc arm of the fire-script stop check in `Sim::run`
   (scene.rs). Test: `weapon_timing_live::the_satchel_comes_back_up_through_the_draw_after_a_placement`.
2. **The laser and stunner fired during their release script.** After the hold, case 9's 0x400
   arm sets view state 8 and queues +0xB4 [M 0x1a2e38]. State 8 is outside {0, 9, 0xB}, so the shot
   is refused and the press is spent: the held trigger takes no shot when the release ends
   [M 0x1a5460:601-648]. The port treated the release as the fire state and fired straight
   through it (the meter drained on a quick re-press). The same state is outside the regen's
   `+0xF4 != 9` gate [M 0x193600], so the stunner and laser meters now refill during the release
   instead of after it. Code: `Sim::fire_view_phase`, used by `refire_blocked` and the regen gate.
   Tests: `the_laser_refuses_a_press_during_its_release_script`,
   `the_stunner_meter_refills_during_its_release_script`.
3. **A weapon cycle pressed during a grenade's follow-through was dropped.** View state 0xc (the
   grenades' +0xB4, or the whole fire script of fix 1's records) is not in
   `Player_WeaponChange`'s refused set [M 0x1a6f80:30-47], so the press is taken. The switch then
   starts from case 0xc's draw, which reverses at once into the new weapon [M 0x1a2e38 case 4
   :309-315]. The port refused every cycle while any fire script played. It now takes the press in
   that phase and holds the holster start until the follow-through ends, so the existing draw-
   and-reverse path lands it. Test: `a_cycle_during_the_grenade_follow_through_is_taken`.

Each test fails on the old scene.rs and passes on the new one (all four checked both ways).

## Divergence table

| Function | Address | Port location | Difference | Visible? | Fixed? |
|---|---|---|---|---|---|
| Player_SetWeaponAnimObj case 0xc (+0xB4 == 0 records) | 0x1a2e38:521-551, 0x1a5460:676-685 | scene.rs fire-script stop check | the fire script's end went to idle, no draw | yes: no draw after a satchel / tripbomb / Shaver, next charge early | yes |
| Player_SetWeaponAnimObj case 9, 0x400 arm / case 8 | 0x1a2e38, 0x1a5460:631-648 | scene.rs `refire_blocked` | the release script (state 8) accepted shots | yes: laser / stunner fire on a re-press during the release | yes |
| Player_Update regen | 0x193600 | scene.rs regen gate | the regen waited through the release script and the 0xc phase (game gates on state 9 only) | yes, small: the stunner meter starts refilling ~26 ticks late | yes |
| Player_WeaponChange | 0x1a6f80:30-47 | scene.rs `can_request` | state 0xc (grenade follow-through) refused | yes: a cycle press after a throw is lost | yes |
| Player_SetWeaponAnimObj default case | 0x1a2e38:197-200 | scene.rs switch start | a switch request (a pickup's auto-switch, `Player_EquipWeapon` 0x1a8a58:72-75) starts at once in the port and cuts a playing fire script; the game starts `Player_WeaponSelect` only from view state 0 | rarely: an auto-switch from a pickup during a throw or a rocket's release frame loses that round in the port | no: the cycle is already refused in state 9, so only direct writes reach it; gating on `fire_state` risks wedging the switch machine. Queue with care |
| Player_SetWeaponAnimObj case 9 (0x400 hold) | 0x1a2e38, 0x1a6f80 | scene.rs `fire_busy` | `fire_busy` reads "script still advancing"; the held laser parks at its last frame, so a weapon cycle during the HOLD is accepted in the port (the game is in state 9 and refuses it) | yes, rare input: cycling while holding the laser | no |
| Player_SetWeaponAnimObj case 0xc | 0x1a2e38:521-523 | scene.rs `Gun::reload_one` | `Player_ReloadAmmoType(_, 1)` is the PROBE form (param 1 moves nothing, 0x1a1988:30-35). The game's clip refill comes from the auto-reload after the draw; the port refills at the follow-through end | no: the grenades and charges have no +0xA4 script, so the game's reload lands one tick after the draw, and the press during the draw is lost in both | no (the code comment's reading is wrong, the behaviour is within a tick) |
| Player_SetWeaponAnimObj default case, sub-states 0/3 | 0x1a2e38:79-190 | (not ported) | sub-state 3: the +0xD0 script once `+0x93E` has run down (1200 idle ticks), with the aim bit clear, `BL+0x120/+0x124` zero and no drone above 0.5 alert; the +0xD4 script at 1.25 when one of those changes; the +0xD8 holster from that pose (records 0x02-0x09 carry them). The scripts' look was not checked | likely visual only (an idle pose); state 0 still fires | no: animation look, out of scope |
| Player_SetWeaponAnimObj case 3 | 0x1a2e38:273-287 | scene.rs switch machine | the game queues the draw one tick after the holster's stop (state 2 → 3 → 4) and advances it once at the queue (`AnimObjectUpdate`); the port queues it on the stop tick | no: about one tick on the whole switch | no |
| Player_SetWeaponAnimObj case 0xc, dry onto 0x39 | 0x1a2e38:538-541 | scene.rs case-0xc end | the game swaps to 0x39 with no draw; the port draws the current weapon and reverses | not checked: when `Player_HandleHasNoAmmo` / `Player_GetBestWeapon` picks 0x39 was not traced | no |
| Player_SetWeaponAnimObj case 6 (+0xA4 == 0) | 0x1a2e38 case 6 | gun.rs `reload_tick` | the game credits and goes to 0 without `Input_ClearAction(9)`; the port clears `held` | no: these records (grenades, charges) refire on the 450 / 900-tick timer anyway | no |

Checked and matching (no player-visible difference): the reload states 5/6/7 (start +0xA8 at 1.0,
+0xA4 at 1.35 from frame 0 on the key and frame 6 on the auto-reload for 0x1000, the rounds landing
at the +0xA4 stop, `Player_ReloadAmmoType`'s fill = min(clip room, pool) and the one-shell form for
0x100), the shell loop's cancel on the trigger LEVEL at each shell's end and the +0xAC end, the
SPAS 0x1c / 0x1d being the only 0x100 records and no record carrying 0x200, `Input_ClearAction(9)`
at the reload end (a held trigger re-registers as a fresh press, since Input_Update's edge reads
the cleared byte), the refire timer freezing while the clip is empty and counting during a part-
clip reload, the auto-reload only on trigger release and only from view state 0, the key reload
only with the trigger up and from state 0, a press during the holster / draw / reload being spent
(the timer arms and the state gate refuses), the timer zeroed at the draw end and on the auto-
reload, the switch refused during the reload, the fire script, the aim raise / lower and the
holster's first tick, the retarget during the holster (case 2 takes the latest request) and the
reversed draw (case 4), the switch sounds 0x280 / 0x283 / 0x281 / 0x282, the holster / draw at
1.25 and the variant swap at 1.3, `Player_HandleHasNoAmmo` only from the released, empty, idle
gun, the scoped records dropping the aim for the reload states 6 / 7.

Dual wield: none. No weapon_data record drives a second first-person model; the twin byte (+0x05)
only links fire modes and variants. Melee: the fists 0x01 (+0x40 = 30, release frame +0x44 = 6, the
Rand(100) left / right pick) run the ordinary fire path; there is no separate melee action.

## Tests run

- `weapon_timing_live` (new, 4 tests): pass; all 4 fail on the old scene.rs.
- `fire_modes3_live` 11/11, `fix_player2_live` 5/5, `fix_switch_after_cold_load_live` 2/2,
  `fix_weapon_fire_modes_live` 5/5, `fix_weapon_sounds_live` 7/7: pass.
- `walkreal_07000005_live` 17/17, `walkreal_0700004a_satchel_live` 2/2, `walkreal_0700001b_live`
  19/19: pass.
- `walkreal_07000015_live` 9/9 after the re-pin (whole binary); 05 17/17, 4a satchel 2/2, 1b 19/19 re-run on the rebased tree.

## Unproven

- All three fixes follow the decompile [M] and the weapon_data dump [D]; none was checked against
  a live capture. The satchel's exact draw timing after a placement and the laser's release
  length were not measured in the real game.
