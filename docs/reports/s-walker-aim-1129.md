# s/walker-aim-1129: opt-in chest-box aim for the test walkers

Test infrastructure only; no game code change. Off by default, so every walk's stream is unchanged.
With it on, every fight's aim moves, so a walk that opts in re-rolls its fights (treat it like a lever).

## What it does
`with_chest_box_aim(f)` (or NF_CHEST_BOX_AIM=1 for a sweep run) makes the shared fights aim at the
target guard's torso box (part 4) as he is posed now, read from `Drone::hit_boxes` (the sim's
`AnimGetCollData` boxes), instead of the fixed standing anchor root + 0.3. The game ray-tests a
round against the posed boxes [M Collide_Jointy 0x1ec180:97-150], so a crouched guard (AIM_CROUCH_FIRE
0x70) carries them low and the standing anchor passes over him. Root + 0.3 stays the fallback when a
skin has no part 4.

Covered: `aim_anchor` in damage_log.rs, used by the exposed-part pick's preference anchor and the
blind-fire fallback in `stand_and_fire`, walker.rs `exposed_aim` and its `shoot_bounded` fallback,
walker_b2.rs `shoot`/`shoot_bounded`/`shoot_loose` (the full chest point, x/z included), and the 13
file's `aimed_stand` fallback. With the flag off each site computes the old value exactly.

## Sweep on the B2 reds (flag on; each green one re-run with it off and still red)
- Turned green: 13 warm chain real_damage_operative, 02 all objectives real_health_agent,
  03 full route real_damage, 03 full route real_damage_agent, 0c start to the 0d hand-off real_damage,
  15 omega exit agent.
- Still red: 13 warm chain real_damage (death t4532, was t4215), 14 infiltration real_damage (dies at the
  machine-room half wall, t5887), 14 tripbomb route (now the pit-band jump assert), the three 1b console
  walks (console results identical on and off), 04 00agent, 06 interior agent and 00agent,
  08 real_damage, 0d c5 real_damage, 11 lower floor 00agent, 15 omega real_damage_00agent,
  16 chasers agent and 00agent.
- Flag off, whole binaries: 13 3 ok / 2 red, 14 7 ok / 2 red / 1 ignored, 1b 16 ok / 3 red: the base's red list exactly.

## Unproven
Whether each green walk is green because crouched guards now take hits or because the stream
re-rolled. Not separated fight by fight. 
## Wired (second commit)
The six green walks take the opt-in, each gated to its own test (`with_chest_box_aim` wraps the
test body): 13 warm chain real_damage_operative, 02 real_health_agent, 03 real_damage and
real_damage_agent, 0c real_damage, 15 omega agent. Whole binaries, no env var: 02 4 ok / 1 ignored,
03 6 ok / 4 ignored, 0c 6 ok, 13 4 ok / 1 red (warm chain real_damage), 15 8 ok / 1 red
(omega real_damage_00agent). Those two reds and the other still-red walks (14 x2, 04, 06 x2, 08,
0d, 11, 16 x2) are already green on the b2-repin-13-14 / 04-06 / 08-0a / 0d-11 / 15-16 branches,
so no stop sweeps ran here.

Overlap: b2-real-1b-13-15 re-pins 13 _operative (1000/30) and 15 _agent (2000/30) with a stop.
Merge one of the two answers per walk, not both.
