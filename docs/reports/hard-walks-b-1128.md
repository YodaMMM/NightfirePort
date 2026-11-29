# hard-walks-b-1128: the 07000014 00 Agent real-damage walk

Scope: `walk_the_infiltration_to_the_delta_exit_real_damage_00agent` (crates/nf-view/tests/walkreal_07000014_live.rs).
The 13, 16 and 1b items of the task moved to other branches.

## Base run (master 13531b226)
Death t94732 at (-30.27,1.05,-20.81) on Rook's wake legs. 72000 of those ticks were twelve lenient
6000-tick caps. Ten were the south loop's dry-gun scoop on one 0x14 rifle drop at (27.11,0.03,-1.12):
Bond stood inside the touch radius (1.075 < 1.415, ray clear) and every take returned None
[L NF_PICKUPLOG]. An owned kind-0 drop is ammo only and Player_EquipAmmo refuses a pool at its cap
[M Pickup_Handler 0x18e650 case 0; Player_EquipAmmo 0x1a8d18]; the 0x14 pool was at 90 (its cap).
The scoop's dry test read the gun in hand: the 0x2 pistol, clip 6 spare 0, all the way round the loop.

No port divergence: the refusal is the game's rule. It was a test route issue.

## Route fix (00 Agent only, real input)
- When the gun in hand is dry and another owned gun holds 10+ rounds, the walk cycles the real weapon
  wheel (at most 8 draws) before scooping.
- A drop still lying after its scoop walk is skipped for the rest of the loop.

## Result
Still red. The walk now reaches the close-on-Rook legs by ~t37900 with 2.7 health; the deepest run is
t39053 at (29.04,1.03,-21.12) with the stops 3500/30, 12000/60, 29500/60, 36000/120, 37700/120
(126 sweep runs on this tree). The ignore message holds the ledger and the next levers: the Kiko
release walk home pressing door (-52.2,1.2,40.1) for 6000 ticks, the lenient east-lane cap, then the
node-26 fight (#39/#55, ~28 health).

## Tests
walkreal_07000014_live, whole binary: 9 passed, 1 ignored (this walk).
