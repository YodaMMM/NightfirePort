# Special enemy states: line-by-line pass (s/guard-special-1129)

STREAM: yes. The AstronautCombatMove bullet no longer draws the location-flinch `Rand(8)` and no
longer stamps the shared 2 s flinch; AmbushWait hits now enter Attack / the blast stagger. Walks
were not re-tuned.

Scope: the ninja chain (0xa6-0xb3, 04's assassin and 16's chaser), the astronauts (0xbd-0xc1),
SpaceDrake 0xc2, KikoMission / KikoMissionRun (0x19/0x1a), the abseil family and ElevatorJumper
(0x8d-0x92), the ambush pair (0x37/0x38). No dog or animal state exists in the DSTATE symbol list.
State ids come from `NDrone2_StateFuncs` 0x29b300; bodies from the decompile; port in
`crates/nf-game/src/drone.rs`.

## Fixed

| State | Address | Port | Difference | Visible | Fix |
|---|---|---|---|---|---|
| AmbushWait 0x38 | 0x161560 | `impact_args`, `on_explosion` allow list | Cases 6/8 → `HandleImpact(0x56, 0)`, 7/9/0x17-0x19 → `(0x56, 1)` [M :46-59]. The port had no arm: a shot fell to GLOBAL's resume 0 (the crouched guard kept waiting) and a blast was dropped (GLOBAL has no case 9). | yes: shooting a crouched ambusher from outside his view or throwing a grenade at him did not wake him (07000014's ambush trio) | `AMBUSH_WAIT => (ATTACK, false)` + the group allow; test `a_shot_or_blast_wakes_a_crouched_ambusher` |
| AstronautCombatMove 0xc1 | 0x174550 | `impact_args` | Case 8/9 → `HandleImpact(0xBE, 0)`; allow 0 reaches BulletImpact in a3 (no write between 0x1469bc and the `jal 0x1461c8` at 0x146ca8 [M-dis]). The port passed allow 1: the bullet took the location flinch and the shared 2 s flinch stamp; a surviving blast entered 0x54, whose mode-0x1D gate returns before any anim, so the astronaut stayed in 0x54. | yes: an astronaut caught by a blast while strafing froze; other guards' flinches were suppressed 2 s after each astronaut hit | `(ASTRONAUT_HIT, false)`; test `a_strafing_astronaut_takes_hits_into_astronaut_hit` |

## Not fixed (for the queue)

| State | Address | Port | Difference | Visible |
|---|---|---|---|---|
| NinjaAttackMidRange 0xa9 TIMER_C, NinjaNoRoute 0xb3, AstronautCombat pick (0x154618:78), AbseilSlide 0x8f / AbseilHang 0x90 UPDATE | 0x16c248, 0x16d878, 0x154618, 0x169730, 0x169940 | `self.los` | The game reads `+0x228 & 4` (set by `HaveOpponentSight` 0x175ef0 only after the reaction gate) = the port's `seen`; the port reads `los` (`+0x228 & 2`). Differs only inside the reaction window (10 ticks off the listed levels, 0 once alert ≥ 1 or prop-0x3c sighted). MidRange also draws its `Rand(3)` in that window. | barely: up to 10 ticks earlier fire on a first sighting |
| AbseilHang 0x90 ENTER | 0x169940:19-20 | `hang_rand = 0` | The game draws `Rand_FRand(1.0)` (truncated to 0); the port draws nothing. | no (stream only) |
| AstronautLaunch 0xbd ENTER | 0x16dd28:24-26 | no `fire` | The game calls `DroneWeap_Fire(1)` (primes burst size + burst delay, RNG) then clears +0x3B; the port never primes, so the first burst uses stale timing. | low: first burst size/delay |
| AstronautLaunch 0xbd EXIT | 0x16dd28 case 2 | none | `+0x4F8 |= 0x20` on leaving. Reader not traced. | unknown |
| AstronautLaunch 0xbd UPDATE | 0x16dd28:37-54 | always arrived | No flying AI-path follow (documented stand-in; the port's comment says the path nodes sit within 0.3 of the spawn). +0x3B mirror while on the route is skipped. | low |
| AbseilSlide 0x8f UPDATE | 0x169730:29-66 | early `return` on landing | The game keeps going after the landing block (firing mirror, SetAngleToObj) the same tick. | no (one tick) |
| AbseilHang 0x90 UPDATE | 0x169940:39-41 | rope tracking under `opp_ptr()` | The game tracks the rope point unconditionally from +0x184. | no |
| KikoMission 0x19 UPDATE / msg 0x1f | 0x15df28:22-31, :69-74 | no `EnemyLookForOpponent` arm; 0x1f off-16 unhandled | Off 0x07000016 the game goes to KikoMissionRun on a sighting or msg 0x1f. The docs place Kiko (voice 0x13, skin 0x0500005e) only on 0x07000016; not re-counted with `Level::parse`, so "unreachable" is unproven. | no |
| KikoMission / KikoMissionRun impacts | 0x15df28, 0x15e0d8 | no `impact_args` arm | `(0, 0)` / `(0, 1)`. Kiko carries `+0x1B` (no impacts) on 0x07000016. | no |
| NinjaStand 0xa6 UPDATE | 0x16b990 case 3 | none | `+0x228 & 4` → 0xa7; the ENTER always leaves for 0xa7 (BLIND_DRONES cheat not modelled), so unreachable. | no |
| ElevatorJumper 0x8d, AbseilStepOff 0x91 | 0x169488, 0x1738e0 | ported | No decompile writer reaches them. | no |

Checked and matching: NinjaAttack ENTER/UPDATE routing and Rand order, LongRange, MidRange (apart
from the bit above), ShortRange (incl. the TIMER_C chain), GetCloseToPlayer, Sword, Somersault,
Backflip, Sideflip router, SideflipLeft/Right variants and EXIT, StandFire, NoRoute TIMER_C, the
0.5 hit scale of the flip/sword states, the ninja case 9 arms; AstronautCombat/Hit/Death timers and
the Rand(2) death variant; SpaceDrake all cases; AbseilInit/Slide/Hang/Death bodies; AmbushInit;
AmbushWait UPDATE (uses `seen`, correct).

## Tests

- `cargo test -p nf-game --lib`: 1108 passed (both new tests fail on the old code, pass on the new).
- `-p nf-game --test ai_live --test attack_mode_c4_live --test vision_bit_census --test astronaut_guards_live`: all pass.
  `astronaut_guards_live::astronaut_hit_and_death_variants_fire` returns early (no initially present
  astronaut in the fixture), so it pinned nothing; its stale `impact_resume` assert was removed.
- nf-view (movies): door_guards_locked_door_07000014_live 6/6, drake_fight_live 3/3,
  walkreal_07000011_live 4/4, walkreal_07000014_live 9/9 (1 ignored) pass.
- walkreal_0700001b_live: RED with this branch (16 pass, 3 fail: `walk_arrival_to_drakes_defeat_on_real_health`
  and its `_agent` / `_00agent` copies, "console 1 latched by the real shot" at :1994); the same
  binary is 19/19 on the parent commit. Stream shift from the astronaut hit change; not re-tuned.
