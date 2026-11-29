# walk-0d-00agent-1129b: 0700000d 00 Agent real-damage walk green

Tests only. No game code changed. The shared random stream is not touched by the port; the
walk's own route and shot order change only inside the 00 Agent real-damage run.

The ignored walk reproduced on origin/master: death t4205 at the ladder #435 top (deck guard
#20 94.0, bay captain #11 6.0).

What made it green (all gated to the 00 Agent real-damage run, the container roll):
- The west-roof pair #32/#33 dies from the blind strip stand 2 before it fires. Both wake with
  the platform drop and settle at (151.4, 22.7, -241.3) and (151.4, -248.5); from (194.3, 1.1,
  -228.4) both torso boxes read clear at d 45-48. Torso-aimed rounds stopped on the roof lip
  (x 152.72, y 22.3-22.4, the bullet audit), so the act aims at the highest clear box. The deck
  guard #20 follows from the same stand.
- The bay duo #11/#22 dies from the ladder base (+36, +149) and the clip is refilled there, so
  the ladder top's five rounds go to the south-roof team, taken as each reaches its post in fire
  order (#9, #19, #16, #15). Bond leaves the top at 100 health. The top's old acts that only
  added exposure (the #17 second pass and wait, the deck #16 act, the #19 pre-ride act) are
  skipped; the ground-band sweep stays.
- The corner crouch is dropped: crouched, the hang put Bond on the trolley's raised side
  (y 15.42) and ch 0x67 never fired.
- The ride breaks at beam x 162 (at 153.5 the hop now flies past the container to the floor).
- The yard sweeps aim at the chest: the head-box acts missed two rounds in 200 ticks at d 22.

Result: full mission 25012 ticks, end health 30.6, no health, armour or ammo writes.

Also on the branch: the opt-in chest-box aim (`with_chest_box_aim` / NF_CHEST_BOX_AIM) from
s/walker-aim-1129, ported to the shared walker. It is off by default and this walk does not
use it (measured: no change to the 0d yard sweep).

Tests: walkreal_0700000d_live whole binary, 4 passed (the 00 Agent walk now runs, no ignore).
walkreal_07000013_live run for the shared walker port.
