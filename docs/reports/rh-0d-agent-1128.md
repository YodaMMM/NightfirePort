# rh-0d-agent-1128: 0700000d Agent and 00 Agent real-damage walks

Tests only. No game code changed; nothing moves the shared random stream outside the Agent walk.

## Agent (difficulty 2) - still red, moved forward

- origin/master 13531b226: dies t5425 at the ladder #435 top (#11 38.0, #20 28.0, #32 28.0, #15 6.0).
  Every single stop 200-4800 dies at the ladder top (t2570-7165). Stops after ~5150 never fire on
  that route: the ladder-top acts step the sim directly, outside the walker's pause hook.
- Port vs game: the guards' hit chance matches `DroneWeap_DoBulletAccuracy` 0x179740 (no range
  term beyond TooClose and the NewSighting gate); the 28.0 rounds are 40 x the 0x0C/0x0D Normal
  factor 0.7 [M `damage_factor`]. No port difference found.
- New Agent-only route levers (gated `difficulty == 2 && real_damage`): crouch at the ladder top,
  stand for the bay duo act and crouch again, one-tick ground-band passes, no #19 pre-ride act,
  stand before the wire grab; walk stop 3000/15 (was 11000/45).
- Result: the walk now reaches the yard landing. Ladder top 62, 11.2 more non-guard damage before
  the annex, annex armour 50 at 26.8 health, the crouched gantry ride's 0x12 chips eat 39.6 armour,
  the west-apex drop 18.2 (fall). Lands t18205 at 8.6 health + 7.3 armour, dies t18755.
- 72 second stops 9000-17750 die at the same landing (t18144-19269). Next lever: ~+40 at the
  landing (armour through the ride, skip the apex fall, or cut the ladder-top pair's 2 x 28.0).

## 00 Agent (difficulty 3) - still red, not worked

- origin/master 13531b226 now dies t4205 at the ladder top: the deck guard #20 lands 46.0 + 48.0,
  #11 6.0. The Agent ladder-top crouch is the untried lever there. Ledger in the ignore message.

## Tests

- walkreal_0700000d_live, whole binary: 2 passed, 2 ignored (both real-damage sisters above).
