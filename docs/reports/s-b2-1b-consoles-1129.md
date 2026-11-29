# s/b2-1b-consoles-1129

Base: s/b2-real-1b-13-15-1129 at 37cc7b604 (stream batch B2). Test-only branch: no game code
changes, no stream change. One file: `crates/nf-view/tests/walkreal_0700001b_live.rs`.

## Result

| Walk | Before | After |
|---|---|---|
| walk_arrival_to_drakes_defeat_on_real_health (Operative) | ignored, red on 87 stops | green at 2000/30, 39.2 health at the end (19 hits for 60.8) |
| walk_arrival_to_drakes_defeat_on_real_health_agent | ignored, red on 12 stops | green at 2000/30, 30.0 health at the end (27 hits for 70.0) |
| walk_arrival_to_drakes_defeat_on_real_health_00agent | ignored | still ignored, with a measured ledger |

## What was measured on the base

- Operative: Bond took no shots at the astronaut wave between consoles. The wave grew from 3 to 12
  live while he sheltered in the k3/k6 gaps, so his health was down to 54.9 by the k6 gap. Then the
  tail wave fight floated him to feet 6.86 at (20.3,6.9,0.3), and the beam band (hurt 1:
  x 8.5..81.4, y 9.0..9.9, z -0.4..0.4, damage 50, gate ch 18) took his last 61.4 in one tick.
- Agent: a laser lock on the x32 station at f2475 made the sidestep fly Bond 14 u away just before
  k5's screen went live. His k5 float then sat 0.4 u above its station height for 325 ticks without
  a tap. k5 latched 148 ticks past its read, and m5 launched with Bond still at 100 health.
- 00 Agent: k5's taps missed until the clip dried at 5 by 3600. Hold 3 only answered at 4467, and
  m5 launched (status 2 at 4664) with Bond at 100 health.
- Level 1b has no pickups of any kind (the pickup list is empty), so armour and ammo cannot help.

## The rework (Operative and Agent only; every change is gated off at 00 Agent)

- Idle-gap fight (IDLE_FIGHT_RAD 30, clip 36+, cap 400): Bond now fights between consoles. While a
  mid console's chain has not started and its screen is not live, he fights any astronaut within
  30 u, with calibrated taps and the cover floats. The fight ends when the screen goes live, the
  wave leaves the radius or the clip runs dry.
- Hurt-aware climb (HURT_AWARE, path_hurt_free): in those fights, hurt volumes cap the aim height
  instead of a fixed max_y. A gated volume counts even while its gate is low, because the beam's
  ch 18 toggles. The fight steps off the band's z range (|z| 1.6) before it climbs past it.
- Wave fight windows (WAVE_FIGHT_CAP 600): the tail wave fight uses the hurt-aware climb and runs
  in 600-tick windows instead of one 2800-tick fight.
- Agent only: the laser sidestep yields when the pending read is 1300 ticks out instead of 700
  (DODGE_RESERVE_AGENT). The aim-line replan (AIM_DEAD_TICKS) now runs at Agent too.

## Sweeps (final tree)

- Operative, 8 stops: 500/30, 2000/30, 3000/30, 4000/60 and 6000/30 are green. 1/1, 1000/30 and
  1500/60 finish the mission at 68.4/68.4/47.1 health but take only 13-14 hits, under the test's
  15-hit floor (the floor is kept). So every measured stop completes the mission.
- Agent, 16 stops: only 2000/30 is green. The reds latch k5/k4/k3/k6 with about 90 health, then
  die in the k8 chain at the x46 nest and in the k1 wave fight.
- Tried and dropped (all red or worse at Agent):
  - a kite or a hide-and-snipe in the tail's dead window;
  - laser-lock avoidance in the console navigation;
  - gating the calibrated taps on the round's line;
  - turning the dodge off during fights;
  - cover floats or calibrated taps in the wave fight;
  - keeping a 48-round clip reserve in the idle fights.

## 00 Agent ledger (still ignored)

All measured on this tree:
- Agent dodge reserve 1300 at hard: k5, k4, k3 and k8 latch, then Bond dies at 6984 (24 hits for
  100.0). The mid-phase defense fights kill 0-1 astronauts each.
- Hurt-aware climb at hard: only 1-3 consoles latch.
- Agent tactics at 00 Agent: 2-5 consoles latch, then Bond dies or misses a read.

Next lever: raise the hard defense fights' kill rate, then try the 1300 reserve at hard.

## Tests

- walkreal_0700001b_live (whole binary): 18 passed, 1 ignored (the 00 Agent walk).
- The ignored 00 Agent walk, run on its own: red, with the same k5 shape the ledger states.

## Unproven

- The Agent walk is green at one stop of 16. It is a one-lever walk again and is likely to move
  with the next stream shift.
- Whether the k8 channel can read on while m8 still launches. Seen once in an experiment
  (deploy[7] = 3 with ch 8 on at the STUCK print); not traced.
