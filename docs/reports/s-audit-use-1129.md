# Audit: the use key and its prompts (s/audit-use-1129)

Scope: `Player_Activate` 0x1a5170, its caller's gates in `Player_WeaponFiring` 0x1a5460 and
`Player_Update` 0x193600, and every activate handler it reaches: `SP_Activate` 0x1dc338,
`Switch_Activate` 0x1b02a8 (with `Switch_Create` 0x1adcc0 / `Switch_Update` 0x1adea8),
`Monitor_Activate` 0x1b0058, `GT_Activate` 0x1816f0, `SS_Activate` 0x1a9ea8,
`PCQWorm_Activate` 0x1b0840, `GunImp_Activate` 0x132f00, `Lock_Activate` 0x1aed00 (the facing
gate), `Trigger_Activate` 0x1b2318, the creepwall arm, and the prompt side `ThirdIcon_Update`
0x196e80 / `HUD_UpdateHealthPane` 0x19b9c8's context icon. Doors (`Door_Activate`) and the
keypad entry were audited separately and are skipped. `Car_Activate` is driving and skipped.

Ladders and wires are not taken with the use key: `Player_CollLadder` 0x196118,
`Player_CollWire` 0x197130, `Player_Wire` 0x197658 and `Player_Zipline` 0x197f50 read no
action 0xE (the wire exit is action 7). `Player_Activate` plays no sound of its own; the use
sounds come from the door, lock and SimpleScript arms.

## Fixed

1. **E while firing.** `Player_WeaponFiring` 0x1a5460:393-397 reads the use press only inside
   `if (Input_Action(slot, 9, 1) == 0)` (fire held). The port read E whatever the fire button
   did, so holding fire and pressing E still opened doors, pressed panels and started crawls.
2. **E during a cut-scene.** `Player_Update` 0x193600:80-87 returns before any input arm while
   `BLData+0x94A != 1`; a script's `Player_Disable(player, 0)` writes it 0 [M 0x195f70:16]. The
   port zeroed fire and reload while `disabled` but passed the use key through, so E pressed
   during a scene opened the door or pressed the panel in front of the parked Bond.

Both gates sit on the one use edge in `Sim::run` (crates/nf-view/src/scene.rs). The test
binary `use_fire_gate_live` pins both on 07000001's slide door; both cases fail on the old
code (the door opens) and pass on the new. No random stream change.

Several tests pressed E while an opening scene still held Bond (07000001, 02 and 03 open
on one; 07000014's starts a few seconds in) and relied on the old pass-through. They now skip
the scene with the game's own skip action first, or treat a stand that starts a scene as no
stand: fix_door_react_path_live, level_end_live (the 01 door), use_key_census_live,
use_pick_census_live, interactables_census_live, interactables_07000014_live,
walk_07000002_live, walk_07000007_live and doublecross_transitions_live (castle B/C now press
from a stand whose use point meets the exit, since a free Bond no longer hangs in the air
where the old stand put him). interactables_census_live's snapshot restore now keeps drones
spawned during a trial (a shorter restored list left the body map pointing past its end).

Tests run, all green: use_fire_gate_live, fix_door_react_path_live, level_end_live,
use_key_census_live, use_pick_census_live, interactables_census_live, bath_hatch_02_live,
interact_07000006/07/09_live, interactables_0700000a/0b/11/14/41_live, keypad_entry_live,
0700000d_gunimp_door/idle_live, gunimp_mounted_live, garage_lift_calls_live, fix_safe08_live,
movie_trigger_live, wire_live, ronin_live, fusebox_06_live, reported_spots_live,
walk_07000002/03/07/0a/11/12/13/14_live, campaign_flow_live, doublecross_transitions_live,
pickups08_live, decal_door_follow_07000011_live, destroy_wreck_07000014_live,
guard_leaf_contact_08_live, walkreal_07000001/02/05/07/09/0b/14_live. Other tests that press
E right after a load were not run and may need the same scene skip.

## Divergence table

| Function | Address | Port location | Difference | Visible? | Fixed? |
|---|---|---|---|---|---|
| Player_WeaponFiring | 0x1a5460:393-397 | scene.rs `run` use edge | Use press ignored while fire is held | Yes | Yes |
| Player_Update | 0x193600:80-87 | scene.rs `run` use edge | No use while a script holds the player (+0x94A != 1) | Yes | Yes |
| Player_Enable | 0x195498:51 | scene.rs PlayerEnable drain | +0x94A = 2 gives one more input-free update after the hand-back; port re-enables at once | Unproven (one tick) | No |
| Player_WeaponFiring | 0x1a5460:402-433 | lib.rs input lanes | Use press that activates no door falls through to a reload. Keyboard E never reloads (R is the port's own key); the pad's action button feeds both lanes, so a pad press that opens a door also reloads | Yes, pad only | No (gamepad is off limits) |
| net_use_pass | 0x1a5460:393-397 | scene.rs `net_use_pass` | Online rows have no fire-held gate | Online only | No (needs a two-instance check) |
| SP_Activate | 0x1dc338:72-89 | useobj.rs `player_activate` SP arm | Port refuses while the SP's param-9 gate (+0x32) is off; SP_Activate never reads +0x32, it latches +0x2C and SP_Update plays it once the gate opens | No: no mask-4 SP on the disc has a gate [D census of every level] | No |
| Switch_Create / Player_Activate | 0x1adcc0 (`obj+0xD8 = 0`), 0x1a5170:113-179 | useobj.rs direct switch walk | The switch object has no glist, so the only use route is SP_Activate's class-0x39 arm with its facing gate. The port also toggles any switch whose placement origin is within 1.0 of the use point, from any side | Only from behind a panel or through a thin wall | No (removing it needs every switch's SP route proven first; the 0b keycard test still leans on it) |
| Switch_Create | 0x1adcc0 | useobj.rs `create` | A switch with script param 0 is deleted (SP_Create fails); the port keeps it. Main maps carry none [D census] | No | No |
| Switch_Update | 0x1adea8:9-17 | useobj.rs `tick` | A busy switch whose latch moved returns before the mirror, the auto-return and `SP_UnPause`; the port keeps mirroring and re-unpausing the switch's script on later channel changes | Only if a busy switch's channel changes again; no such writer found | No |
| Switch_Update | 0x1adea8 auto-return block | useobj.rs `tick` | Auto-return counter is not reset when the channel returns to rest, and fires on the pre-increment count (one tick later than the port) | No: only 07000046 (multiplayer) sets a delay | No |
| Player_Activate lock arm | 0x1a5170:153-167 | drone.rs `player_use_doors` | Port stops after the first lock it handles; the game walks every hit | No known spot with two locks in one use sphere | No |
| Player_Activate gun-mount arm | 0x1a5170:168-171 | scene.rs gunimp pick | Port mounts the nearest only; the game calls GunImp_Activate on every hit, and its gates (the mount's obj+0xF4 == 0, the player not in substate 4) would pass for a second mount too | No known spot with two mounts in one use sphere | No |
| GT_Activate pick | 0x1a5170:146-148 | drone.rs `gt_activate_pick` | Sphere uses the model centre unrotated and no glist refine | Small reach difference | No |
| Monitor_Activate | 0x1b0058 (camera +0xF8 write) | monitor.rs `activate` | The found camera's +0xF8 is zeroed; the port does not | Unproven (field role not traced) | No |
| Trigger_Activate type 1 | 0x1b2318 type-1 arm | drone.rs `player_use_triggers` | Self-delete reads obj+0xF0 & 0x10; the port treats every trigger as carrying it (`glist_0x10` is always true) | Unproven (flag not read from disc) | No |
| SS_Activate, PCQWorm_Activate, GT_Activate, GunImp_Activate gates | 0x1a9ea8, 0x1b0840, 0x1816f0, 0x132f00 | ss.rs, useobj.rs, gt.rs, scene.rs | Match | - | - |
| Creepwall arm | 0x1a5170:66-97 | scene.rs `run` | Match (context 6 only, nearest class 0x2B within squared 1000). A second copy of the arm later in `run` can never fire once the first ran | No | No |
| ThirdIcon_Update, context icon | 0x196e80, 0x19b9c8:274-303 | scene.rs icon pass, hud.rs | Match (arm, the type-6 "Press Action" message and its 4-tick timer, the half-second fade). The icon draw was not checked: draw code is out of scope | - | - |

## Unproven

- The mask-1 bit of `Input_Action` is read here as "held"; the decompile of `Input_Update`
  0x17ee88 writes the held flag into that byte, and the port's existing reading of mask 4 as
  the press bit is kept.
- The fire gate uses `run`'s fire lane. On the tick the Q-Claw latches, that lane is cleared
  before `run`, so an E pressed on that exact tick is still read.
