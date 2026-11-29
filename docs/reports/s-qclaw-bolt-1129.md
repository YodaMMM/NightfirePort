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
A ready PCSX2 check (kept outside the repository) measures the game's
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

## Pass 2: the live trench shot (2026-11-29)

The live check fired the claw from the 07000014 trench stance at #626 (crouched, pitch 0.9229). Results:
- The bolt rose 21 frames after the press.
- BL+0x140 read y 0.633, 1.009, 1.676, 2.342 frame by frame, then held 2.342.
- BL+0x160 dropped two frames later.
- There was no latch.

What this branch now ports from it:
- **The claw's own world stop** (`CollisionWorld::segment_claw_scoped`). `Bullet_CollisionHandler`
  0x12ce80:145-160 skips the surface-byte pass for the bases 0x50/0x51. The surface byte's
  0x40/0x80 never reach HITDATA+0x51 [M Collide_Intersect 0x1ebaa8:304-310]. So the claw stops on
  the pass-surface triangles every other round flies through. It still passes the node-flag
  pass (+0x51 bit 1) and glass.
- **The auto-aim target** is the hook's obj+0x30 (the placement translation), not its sphere
  centre [M Player_AutoAim 0x1a7c98:113-120]. The live bolt flew along spawn → #626's
  translation: dir (0.0138, 0.9993, -0.0141) against (0.0134, 0.9998, -0.0138) computed.
- **The hook's world-sphere centre** goes through the placement's View_RotTransMatrix
  [M Control_BuildWorldSph 0x133070; Grapple_Create 0x198298].
- **Pinned numbers:**
  - The bolt spawns on the fire script's frame +0x44 = 20 [L record 0x50]. The live 21 includes
    the pad read.
  - The first step is 0.376 = (FRand + 0.5)·0.6667 with FRand 0.064, then 0.6667 a frame.
  - The stop is the third move's end.
- **Test fixes:** several tests pressed the fire during the claw's raise. A press spent on a
  refused tick never re-fires while held [M 0x1a5460:601-629], so the old instant latch had hidden
  that. The tests now wait for the raise. Their latch windows cover the 20-frame release plus
  the flight.

## Pass 3: the lid, the feet exit and the census

- **07000014: the shaft entry, solved the lid way.** The route lid SP #274 "Vent_StoreRoom_Graphic"
  (kind 0xD9, script 0x06000A3B [D]) leaves its key-1 prop 0x02000750 across the shaft at
  y 2.35-2.40 (x 44.54-46.03, z 42.16-43.60). That prop is already in the port's dynamic collision
  set, and the claw's surface-pass skip stops the bolt on it, as the live shot stopped at 2.342.
  - The use key opens it [M SP_Activate 0x1dc338 → the SP_Update 0x1dbda8 replay]. The walk now
    stands under the lid, looks up and presses the use key. Then it fires at #626 through the open
    shaft.
  - The latch lands. The hang sits over the open shaft, so the walk drifts south on the rope to
    z 41.8 and lets go onto the vent lane at y 2.95. A drift sweep tried four targets: z 41.8 and
    z 44.0 land on the lane, x 44.2 and x 46.4 fall back into the trench.
  - The low-hang retry stays.
  - All nine walkreal_07000014 tests pass, the two real-damage walks included.
  - The live check for this route is `audits/live-1129-qclaw/check_lid.py`, outside the repo.
- **07000014: the SkyBridge point fired from under icon 2.** The lid SP #328 sits over that shaft.
  qclaw_icon_gate_live and the interactables_07000014 duct-wall test now open it with the use key
  first.
- **0700000d crane pulley #259.** The latch works. The reel then ends on the feet exit with Bond
  standing on the crane beside the pulley [M Player_SSGrapple 0x192860:51-52, :85-90 → :65,
  :68-72; the flag from Player_CollisionHandler 0x1949a8:75-77]. The test now pins that: Bond
  reaches within 3.5 of the pulley, above y 13.5, and stands grounded when the reel ends on the
  feet exit.
- **07000011 vent route.** From LEDGE_11 the reel ends on the feet exit on the bridge roof. The
  old step off the hang (south for 30 ticks) then put Bond on the grill's edge, and the opened grill
  swallowed him at y 51.98. The step now runs only after a hang.
- **Gadget census, 0700000c point 0.** A stance whose line to the hook meets solid geometry (the
  flight trace's non-pass hit, the kind every round stops on) short of the hook is listed as "not a
  claw spot". Both of that point's arms see the cel-77 ceiling at y 8.65 (surface 6, facing down).
- **walkreal_07000005 the_door_band_exit_chains_to_07000006_walked_real_damage.** A stream shift;
  left for the batch re-pin.

### Tests (pass 3)
- nf-game lib (`grapple`, `hook`, `reel_dragged`, `pass_surface`, `claw_bolt`): 13/13.
- Green:
  - gadget_grapple_live, gadget_grapple_user_spot, grapple_hook_live, grapple_reel_survey_live and
    grapple_skybridge_07000012_live.
  - qclaw_live, qclaw_icon_gate_live, qclaw_ride_07000012_live and qclaw_vent_0a_live.
  - fix_wallhug_prompt_live, interact_07000005_live and interact_0700000c_live.
  - interactables 0d (11/11), 11 (17/17), 14 (10/10) and 41 (18/18).
  - interactables_gadget_census_live (21/21) and panels_07000014_live (2/2).
  - walkreal 0c 6/6, 0d 2/2, 11 4/4, 12 4/4 and 14 9/9.
- Red: walkreal_07000005 16/17, the real-damage door-band exit death from the stream shift (left
  for the batch re-pin).
