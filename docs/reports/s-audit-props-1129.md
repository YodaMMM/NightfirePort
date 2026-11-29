# Audit: scripted props and the SSYS security system (s/audit-props-1129)

**Random stream:** fix 1 can move it, but only on a tick where a monitor console is shot out
(0700000a, 07000001, 07000002 carry shootable consoles [D]): the console blast no longer
reaches guards or Bond, so their impact handlers (and their draws) no longer run. No walk was
re-tuned.

Scope: the destroyable props (`Destroy_*`, class 0x21: generators, computers, boxes, the 0d C5
doors), the monitor consoles (`Monitor_*`, class 0x38), the fuseboxes and their wires
(`FuseBox_*`, class 0x3C), the security-system alarm items (`SSys_*`), the security cameras'
damage path (`Sensor_ApplyDamage`), and the switch lookup helpers. Logic only; no draw code was
touched. Builds on s/audit-blast-1129 (blast reach, `Destroy_Smash` blast origin) and
s/audit-scripts-1129 (the script players).

Entry points read in the decompile: `Destroy_Create` 0x12c318, `Destroy_Update` 0x12c4f8,
`Destroy_CollisionHandler` 0x12bd48, `Destroy_Smash` 0x12bb60, `Monitor_Create` 0x1b08b0,
`Monitor_Activate` 0x1b0058, `Monitor_Update` 0x1afcc8, `Monitor_ApplyDamage` 0x1b0968,
`FuseBox_Create` 0x1b0448, `FuseBox_Register` 0x1b0970, `FuseBox_Update` 0x1adfe8,
`SSys_Init` 0x1b01b0, `SSys_RamLoad` 0x1b0208, `SSys_Monitor` 0x1ad998, `SSys_Msg` 0x1ad878,
`Sensor_Update` 0x1af618 (its damage and disable arms), `Sensor_ApplyDamage` 0x1b08a8,
`Switch_GetNearest` 0x1b0398, `Switch_GetSwitchChannel` 0x1b0430, `Control_NextLOD` 0x1349b0,
`Effect_RemoveSObjs` 0x1cf360, `Explode_Create` 0x17cbd0, `Explode_Propagate` 0x17c518
(cases 0x37, 0x38).

## Fixed

1. **A shot-out console's blast is the console's own size.** `Monitor_Update` calls
   `Explode_Create(r·6, r, 0.5, obj, obj+0x80, …, 0x6000027, 200, 200, 0, 0)` with r = obj+0x8C,
   the glist sphere radius [M 0x1afcc8:44-46]; `Explode_Create` zeroes the damage and skips
   `Camera_Shake` under radius 0.5 [M 0x17cbd0:60-65]. The consoles' radii are 0.25 to 0.58
   [D every level's 0x30 placements: 0a #783 and 12 #526 0.254, 01 #105 0.583, 02 #323 0.486,
   14's twelve consoles 0.337 (immune, p1 = 1)]. The port used a fixed 3.0 radius at the bounds
   centre: shooting the 0a office computer or the 02 bunker radio shook the view by 3.0 and hurt
   Bond and guards within 3 u. Now `Monitor` carries obj+0x80 / obj+0x8C (`sph_c`, `radius`) and
   `Monitor::blast` hands the game's triple.
2. **Viewing a camera no longer writes channel 0.** `Monitor_Update` latches the watched camera's
   +0x5C channel only when the word is non-zero, as a bare store [M 0x1afcc8:150-153
   `if (uVar2 != 0) switch_channels[uVar2] = 1`]. Every disc camera carries p8 = 0 [D census], so
   the port set channel 0 on every viewed tick on 01, 02, 0a, 12 and 14. Channel 0 is a live
   channel in the port (the 0c vent and the movie trigger tests read it); whether a listener on
   one of these levels reacts to it is unproven. The old monitor unit test and the 01 live test
   had pinned the write; both now pin the guard.

Tests (each fails on the old code at its behavioural assert and passes on the new):
- `crates/nf-view/tests/monitor_blast_live.rs`: 0700000a's computer shot out with Bond's gun
  through the real sim gives no camera shake (old: 2.65 after the decay tick); 07000001's tv
  shakes by at most its radius 0.583 (old: 2.65).
- `crates/nf-view/tests/interact_07000001_live.rs::e_use_on_the_monitor_takes_the_camera_feed`:
  channel 0 stays off while viewing (old: on).
- `crates/nf-game/src/monitor.rs` unit test: a zero word writes nothing, a non-zero word latches
  without a time stamp.

Runs on the new code: nf-game lib `monitor` filter 8 passed; monitor_blast_live 2, hud2_live 5,
interact_07000001_live 10, interactables_07000002_live 18, interactables_07000012_live 12,
interactables_07000014_live 10, use_key_census_live 20; walkreal results below.

Walks (default set): walkreal_07000001 7 passed (1 ignored), walkreal_0700000a 15 passed, walkreal_07000014 9 passed (1 ignored). None of them shoots a console, so the random-stream note above does not reach them.

## Divergence table

| function | address | port location | difference | visible? | fixed? |
|---|---|---|---|---|---|
| Monitor_Update (death blast) | 0x1afcc8:44-46 | drone.rs bullet pass, monitor.rs `bullet_hit` | radius 3.0 / scale 3.0 at the bounds centre instead of r / r·6 at obj+0x80; the < 0.5 damage and shake gate never applied | yes: view shake and splash damage from a shot screen | yes |
| Monitor_Update (view latch) | 0x1afcc8:150-153 | monitor.rs `tick` | wrote channel 0 every viewed tick (no non-zero guard), stamped with a time | maybe: channel 0 listeners | yes |
| FuseBox_Update (wire death) | 0x1adfe8:89-97 | drone.rs `Cut::RemoveWire`, fusebox.rs | the game swaps the wire to its next LOD (`Control_NextLOD`: GreenWire1 → GreenWireBurned1, BlueWire1 → BlueWireBurned1 on 14, GreenWire/RedWire → *Burned on 06, GuardRoomDoor_PCB → PCB_Dest on 08 [D block 0x27]) and removes its sub-objects only when the swap happened; the port deletes the wire entity, so the cut wire vanishes instead of showing the burned model | yes: the burned wire is missing | no: the draw slot is keyed on the stream's original hash (scene.rs `ent_index`), so drawing the burned variant is draw work; the sim half alone changes nothing visible |
| FuseBox_Update (live wire) | 0x1adfe8:99-101 | drone.rs `Cut::LiveWireHurt` | `Player_Hurt(5.0, player, wire+0x80)` carries the wire position; the port's `pain_generic` drops it (no hit direction) | maybe: the damage direction cue | no |
| Monitor (bullet contact) | Bullet_CollisionHandler / Collide_Pick | monitor.rs `bullet_hit` | a 0.6 box around the bounds centre stands in for the glist contact, and the round is not consumed (it flies on through the screen) | maybe: a round through a console can still hit what is behind it | no: needs the console's collision proven solid to rounds |
| Monitor_Activate / Update (camera +0xF8) | 0x1b0058, 0x1afcc8:63-104 | monitor.rs | the old camera's +0xF8 set, the new one's cleared | draw (camera model hide) | no |
| Destroy_Smash (sub-objects) | 0x12bb60:23 | effect.rs `follow_hosts` | `Effect_RemoveSObjs` frees the smashed object's bullet holes at once; the port frees holes only when the host leaves the dynamic world. Whether destroy leaves host object decals in the port is unchecked | maybe: holes left floating on a wreck | no |
| Destroy_Create (wreck gate) | 0x12c318:54-56 | props.rs `create` | `obj+0xF0 & 0x10` (collision-only glist) clears tag[0], so such a leaf never swaps; the port takes the sibling hash regardless | unchecked: no census of 0xE1 targets with glist flag 0x10 | no |
| Destroy_Update (kill arm gate) | 0x12c4f8:30 | props.rs `channel_kills` | the game gates on `obj+0xD8 != tag[0]` (not yet swapped), the port on `dead`; equal unless tag[0] is 0 | no on disc data checked | no |
| SSys_Monitor / SSys_Msg | 0x1ad998, 0x1ad878 | drone.rs tick, ssys.rs | `switch_channels[0x76]` is read once before the pass, the game reads it per message; differs only if an item's own channel is 0x76 | no | no |
| Sensor_ApplyDamage | 0x1b08a8 | (none) | an empty stub: cameras cannot be shot out; the port has no camera damage path either | equal | - |
| Monitor_ApplyDamage | 0x1b0968 | (none) | an empty stub: blasts never damage a console (`Explode_Propagate` case 0x38 calls it); the port's blasts skip consoles too | equal | - |

Checked equal (no player-visible difference found): `SSys_Init` cold arm and warm skip,
`SSys_RamLoad` (the 0a item-2 skip, the 0b item-1 reset, the delay zero), `SSys_Monitor` (the
240 s arm, the 180/120/60/6 steps, the laser-2 8 s delay and its bare laser-1 store, the expiry's
channel clear), `SSys_Msg` gates and sound tables; `Monitor_Create` (health 1.0 or immune by
p1, group by p0), `Monitor_Activate` (class-3 activator, first listed same-group camera not in
state 3), the cycle walk without wrap, the lost-camera hand-over with wrap, the 9 → 4 → 0 exit
cooldown, the death's state 3; `FuseBox_Create` channel words, `FuseBox_Register` slot filing,
the 0xfffd filter, the group-1 hurt gate on +0x56 and the +0x5C cancel, the emptied-group
one-shot writes; `Destroy_Create` fields (health, kind, radius ×0.01, ~mask, countdown −30·p6,
the MP explosive-scenery gate in mp/mod.rs), `Destroy_CollisionHandler` (class-5 drain, the
death-time negate, the 0x67 colour step), `Destroy_Smash` (latch, the channel-0 arm, the
countdown deferral, the 02 stat compare, the kind → script and multiplier table, the damage
kind·10), `Destroy_Update` countdown write; `Light_FindMapLight` is a stub (no light goes out);
`Switch_GetNearest` / `Switch_GetSwitchChannel` (drone.rs nearest-switch lookup).

## Unproven / needs the real game

- Whether anything on 01, 02, 0a, 12 or 14 listens on channel 0 while a camera is viewed (fix 2's
  visible effect).
- Whether a pistol round stops on a monitor console or passes through it.
- The burned-wire models: the LOD chain is read from the disc; how the burned wire looks in the
  real game was not captured.
