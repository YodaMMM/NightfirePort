# Audit: helicopters on foot levels (s/audit-copters-1129)

Scope: every `Copter_*` function in ACTION.ELF (the 0x2F placement class) against
`crates/nf-game/src/copter.rs` and its caller in `crates/nf-game/src/drone.rs` (the copter tick,
`spawn_copter_bullet`, the blast sweep). No code change: no divergence a player would notice was found.

## Where copters exist [D]

`Level::parse` over `nf_view::dev::LEVELS`, main maps only (the 0x2F records in non-main maps
are zeroed model-map rows, no params):

| level | placement | kind | gate | out (arrival ch) | +0x74 | route frames / rate | attacks? |
|---|---|---|---|---|---|---|---|
| 07000005 | #241 | 0 | 0 | 0x4b | 100 | 382 / 2000 | no (the +0x74 == 100 latch skips the spot test) |
| 07000005 | #242 | 0 | 0x42 | 0x4b | 100 | 273 / 1000 | no |
| 07000008 | #45 | 0 | 5 | 0x4b | 0 | 8606 / 17000, reset 684 | yes |
| 0700000b | #328 | 0 | 0x2a | 0x66 | 100 | 984 / 3500 | no |
| 07000012 | #707 | 0 | 0x25 | 0x65 | 0 | 673 / 3700, reset 217 | yes |

0700000c and 0700001b have no 0x2F placement. The 1b space weapons are
`SpaceMissile`/`SpaceLaser` (space_missile.rs, space_laser.rs), not copters. They are outside this audit.
No level has a kind-2 (arrival) path, so `rec+0x58` is always null.

## Live run (headless, gate opened, Bond held 25 units in front of the nose)

- 07000008: spot after 210 ticks, attack windows of 301 ticks (300·DiffMod), back to fly, re-spot
  240 ticks later. In 3000 ticks it fired 0x61 gun rounds and 0x62 missiles. Parts 0,1,2,3,5,6,7,8 were
  registered, and every part sphere kept a fixed offset from the flight matrix while it flew 22 u/s.
- 07000012: same cycle, 0x71 rounds and 0x6d missiles, parts 2,5,6,7,8.
- 05/0b patrols fly and never enter state 2.
- Route speeds (copter_paths_live, unchanged): 05 21.3 / 18.9 u/s, 08 22.5 u/s, 0b 1.1 u/s for its
  first 300 ticks, 12 10.7 u/s. Each tick t advances by count/scale [M 0x17d628:53, L ee_start_05].
  Every part rides the matrix, so the 08 craft does move along its route in the sim.

## Divergence table

| function | address | port | difference | visible? | fixed? |
|---|---|---|---|---|---|
| Copter_Create | 0x17d340 | copter.rs `CopterPath::create`, `Copter::create` | none: node fields, step, hp = DiffMod·299 (d3 → 598), gate hide | - | - |
| Copter_Move | 0x17d628 | `move_tick` | none: spline pose, t step, +0x74 == 100 latch, damage-weighted re-pick, first-match walk skipping kind 2 | - | - |
| Copter_Update head | 0x17dbb8:91-113 | `update` | gun B's +0xF4 / +0xF0 bit 0x10 show-hide after each shot is not modelled | draw only (gun B flash) | no (draw) |
| Copter_Update case 0/1 | :115-187 | `update` | timer only increments while a player exists (game: always) | no (a player always exists) | no |
| Copter_Update case 2 | :188-243 | `update` | none: music beat, missile/gun pick on attackmode_159 & 1, 300·DiffMod window, the rec+0x6c > 100 bail, the visibility keep | - | - |
| Copter_Update cases 4/5/6 | :244-275 | `update` | none | - | - |
| Copter_Update damage tail | :277-371 | `update` + drone.rs blast sweep | blast damage is added straight to rec+0x64/+0x6c in the blast pass, not as a hit entry the next walk scales. Slot 2 scale is 1.0, so the total is the same, but the blast path skips `PlrStat_LogShotHitEnemy` | no (the stat roll needs a class-5 bullet entry; whether a blast entry passes is unproven) | no |
| Copter_FireGun | 0x17d828 | `fire_gun_tick` | the aim origin and muzzle use gun A's part sphere centre, not obj+0xC0 / obj+0x30. The offset is under a unit and the round still aims at Bond | no | no |
| Copter_FireGun | 0x17d828:60-62 | - | `Mat_LookAt` on both gun barrels (the guns turn toward Bond) is not done | draw only | no (draw) |
| Copter_FireMissile | 0x17d9f0 | `fire_missile` | the 08 homing direction is taken from the pod sphere centre, not pod+0xC0 | no (sub-unit) | no |
| Copter_FireMissile | 0x17d9f0:58-64 | `fire_missile` | cadence uses the port frame counter for GameState+0x34; only the phase of the 60·DiffMod grid could differ | no | no |
| Copter_GetBody / Register / Delete / Init | 0x17e4b8 / 0x17e530 / 0x17e568 / 0x17e4f0 | `body`, `register`, `retain` on `landed`, create | none | - | - |

## Open (draw side, not touched here)

- The gun barrels should turn to face Bond while the copter attacks (`Mat_LookAt`, 0x17d828:60-62).
- Gun B shows for two ticks after each gun shot (0x17dbb8:104-113, 0x17d828:94-95).

## Unproven

- Whether the real game also reports a copter "flying in place" on 07000008. In the sim the matrix
  and every registered part move along the 8606-frame route. A drawn model that stays put while
  the sim moves would be a draw-side issue, and it needs a render check against the real game.
