# The Q-Claw as the game runs it (s/qclaw-bolt-1129)

**This change moves the shared random stream.** Every offline claw shot is now a real bolt, and
its first flight tick draws `Rand_FRand(0.5)` [M Bullet_update 0x12e7b0:116-120]. The old instant
latch drew nothing.

## What changed (offline play: single player and the offline bot matches)

| Rule | Game | Port before | Port now |
|---|---|---|---|
| The bolt | The claw fires a round (`Bullet_init` 0x12c5a0) that moves `record+0x20` a tick: 0.6667 for 0x50 and 1.3333 for 0x51 [L]. Its first tick moves (0.5 + FRand 0.5) of that [M 0x12e7b0:116-120, :378-387, :470-475]. | A press latched at once and swallowed the fire. | The claw fires through the normal gun path. The bullet pass's claw arm (`+0x70 & 0x40`) tests each tick's pick segment against the hooks. |
| The latch | `Bullet_Delete` 0x12e660:50-55: a bolt dying in state 2 on a class-'Q' hook plays 0x28D and calls `Player_SetGrapplePoint(BL, bullet+0xC0, hook)`. | At the press. | On the tick after the bolt's stop (`Sim::claw_latch_lag`; the delete pass's exact tick is [S]). |
| The freeze | `Player_Move` 0x191dd0:78-83 zeroes the turn, strafe and forward while BL+0x160 is set: from `Bullet_init` 0x12c5a0:257-260 (a player's `+0x6C & 0x4000` round) to `Bullet_Delete` 0x12e660:38. | None. | `Sim::claw_bolt_live`: any live claw bolt of Bond's zeroes those three inputs. The fire gate also refuses a second shot while one flies [M 0x1a5460:520]. |
| The hook test | `Collide_PickObj` 0x1eae80:91-107 (the 0x200/0x201 arm): the closest point of the tick's segment to the hook's world-sphere centre, inside the hook's own radius (obj+0x8C). | The hook radius + 1.0 (the bolt's obj+0xE8). | The hook radius only (`gadget::claw_hook_contact`; `pick_grapple_point` uses the same window). |
| The hang point | BL+0x140 = the bolt's position when it stops, `bullet+0xC0` [M 0x195da0:16-20]. | The hook's centre. | The bolt's stop. A centre aim stops 0.3 to 1.0 short of the hook's centre. |
| The feet exit | Phase 1 ends (phase 4, then the walk next tick) when the feet flag is set and the 15-tick hold BL+0x15E has run out [M 0x192860:51-52, :85-90, :65, :68-72]. | None. | `GrappleState::{timer, feet}`. The reel tick runs `Player_FeetOnPoint`'s down-ray band after its move. The HITTEST walkable half of the flag is not read [S]. |

Online play keeps the instant latch at the hook's centre. Every machine's replica of a body runs
that same latch (`step_net_remotes`) and has no bolt of its own to fly; the online bolt flight is
not ported. The multiplayer reel cap (0.5) and the multiplayer line-of-sight drop stay on
s/audit-gadgets-1129.

## Routes re-planned
- **07000014, the shaft entry at #626.** The vertical reel now leaves Bond's root at y about 2.8
  on most bolt draws and 2.25 to 2.30 on the rest. A sweep of ten draws from the stance gave six
  high and four low. A low hang sits under the 2.40 lane. The walk now does what a player would:
  a low hang lets go, lands back in the arm and fires again, up to eight tries. A re-walk ends
  within 0.06 of the stance, because a landing at z 43.00 put a grating slat in every shot's path.
  The other type-2 arms do not reach #626.
- **0700000d, the gantry boarding at pulley #370.** The hang now sits about 1.6 east of the old
  centre hang (x 180.4), and the old drop landed on the trolley's raised side. The walk drifts
  west on the rope (fire held, stick forward with the look west) to (178.6, -296.0), then drops
  straight. A landing sweep at x 178.0 to 179.0 and z -295 to -297 boards at y 14.58 and rides.
  At x 179.5 Bond lands on the raised side, and from 180.4 east he misses the gantry.
- **07000012, the icon-gate press.** The old stance (44.37, 62.84) reached the SkyBridge point
  only through the +1.0 window. The test now fires from under the icon's centre (45.27, 62.94).
- Test updates for the bolt's flight and the bolt-stop hang:
  - gadget_grapple_live now pins the flight, the freeze and the latch delay.
  - gadget_grapple_user_spot, qclaw_live, qclaw_ride_07000012_live and
    grapple_skybridge_07000012_live widen their latch windows. The hang is measured from
    `GrappleState::point`.

## Live check
`C:/Users/Yoda/NightfirePort-work/audits/live-1129-qclaw/check.md` and `check.py`: the game's
version of the 14 shot (flight frames, the freeze, BL+0x140, the hang height). No spot in the
claw's firing area lets the default aim cover #626, so the script raises the view with the right
stick and only reads BL+0x8A8.

## Tests
- nf-game lib (`grapple`, `reel_dragged`, `hook`): 11/11.
- Green:
  - gadget_grapple_live 1/1, gadget_grapple_user_spot 2/2, qclaw_live 3/3, qclaw_icon_gate_live 2/2,
    qclaw_ride_07000012_live 1/1 and qclaw_vent_0a_live 2/2.
  - grapple_skybridge_07000012_live 1/1, grapple_hook_live 3/3, grapple_reel_survey_live 1/1 and
    fix_wallhug_prompt_live 2/2.
  - interact_07000005_live 11/11 and interact_0700000c_live 10/10.
  - walkreal_0700000c_live 6/6, walkreal_0700000d_live 2/2 (2 ignored), walkreal_07000011_live 4/4
    and walkreal_07000012_live 4/4.
- Red from the stream and timeline shift (not re-tuned):
  - walkreal_07000005_live 16/17: `the_door_band_exit_chains_to_07000006_walked_real_damage`. Bond
    dies at tick 11110 to drone #13's 0x16 fire.
  - walkreal_07000014_live 7/9 (1 ignored):
    - `walk_the_tripbomb_route_pick_up_place_and_shoot_it`: drone #9 (state 0x69) stands in the room's
      south gap (node 130) at (34.74, 32.09) and the walk hits its 6000-tick cap.
    - `walk_the_infiltration_to_the_delta_exit_real_damage`: death at tick 33857 to drone #25's 39.3
      hit at (-49.8, 40.3).
  - All three passed on s/audit-gadgets-1129, which has no bolt.
