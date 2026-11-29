# audit-hazards-1129: laser beams, placed mines, lights, alarms and hurt volumes

Random stream: the fix can move it, but only on a level where a hide-flagged beam's lock lights
and later drops (0a, 0b, 14, 46 by the census below) and Bond then crosses that beam. Walks run
are listed at the end; none were re-tuned.

## Scope and method

Census: `Level::parse` over every archive in `nf_view::dev::LEVELS`, the main map's placements by
kind and by object name (laser/light/alarm/siren/steam/fire/spark/mine/trip/bomb/hurt/elec), and
`triggers::build` for every trigger with a lock channel [D]. The 0a ceiling guns and the #607 to
#640/#641 chain were audited in s-level-audit-0a0c-1129 and are not repeated.

What the levels carry [D]:

- Laser beams are 0xEB/0xEA touch triggers named `laserbeam` (0a #606-654, 0b dome fence #270-277,
  14 #315-322, 46 `Beam` #2-4). All are mask 8 (the player only), so guards and thrown objects
  never trip them [M Trigger_Hit 0x1b1fc8:56-58]. The 09 and 0a laser shows are script art on a
  0x29 switch (docs/systems/laser-scripts.md).
- Placed mines: 0xFE `Mine_Create` 0x17ce28, 15's nine `Tripbomb_3rd_*` (damage 80, radius 10/15)
  and 41's `Laser_Mine` (50, 10).
- Hurt volumes: 0xE4 on 02 (electrocute, 1 per tick, gate 141), 05, 06, 08, 0a, 11, 15, 16, 1b
  (`BigLaserBeamHURT` 50 per tick, gate 18; `OBJECT_MissileFlame` 50), 25, 26, 46, 4b.
- Lights: shootable fixtures are static 0x19 art or 0xE1 Destroy objects; 0xE3 Flicker on 29/41.
  Searchlights 0xDE on 05/06.
- Alarms: 0x29 `alarmswitchplayer` switches (09, 0a, 14, 46), 0xF9 sound triggers (06's siren),
  the SSys countdown (0a/0b).

## Table

| class | game function (address) | port location | difference | visible? | fixed? |
|---|---|---|---|---|---|
| laser beams (Touch/TouchOnce with hide) | `Trigger_Update` 0x1b1a78:46-57, `Control_SetEffectType` 0x134940, `Collide_PickObj` 0x1eae80:72-82 | triggers.rs `calc` / `Trigger::update` / `hit` | a lit lock with the hide word set ORs 0x30 into obj+0xF0, and nothing ever clears it; bit 0x20 is a pick veto, so the beam never gets a contact again. The port only parked the beam while the lock was on and re-armed it when the lock dropped. On 0a the door beams #610/#614/#625/#651-654 lock on the door muxes 0x14/0x16/0x1B/0x19 (OR of a drone plate and 0x37), so in the game a guard touching the drone plate beside a door beam kills that beam for good; in the port Bond still set off the alarm there later | yes: an alert from a beam the game had disarmed | **FIXED** (`Trigger::no_contacts`) |
| laser beams, who trips them | `Trigger_Hit` 0x1b1fc8 | triggers.rs `hit` | none (class 3 player → 8, class 2 drone → 0x10 with skin-hash filter, class 5 round → 2 with weapon-id filter) | - | - |
| laser beams, the 0x7D rule | `Trigger_Update` case 2 | triggers.rs build | the port drops 0x7D touch triggers at build on every level; the game exempts level id 0x07001500, which is not a level on the disc [D LEVELS] | no | no |
| Touch channel reset | `Trigger_Calc` 0x1b1900 | triggers.rs `calc` | none | - | - |
| placed mines / tripbombs | `Mine_Create` 0x17ce28, `Mine_Update` 0x17c930 | worldobj.rs `Mine`, drone.rs mine pass | none on disc data. The game zeroes the blast damage and skips the shake when radius < 0.5; no mine on the disc has that (10/15) [D] | no | no |
| mines, what sets them off | `Mine_Update` hit-list walk | drone.rs mine pass | the game fires on any object on the mine's hit list. The port feeds the player body, drone bodies, rounds and blasts; a thrown grenade or a pickup bumping a tripbomb is not fed. Not measured whether the game's grenade pick reaches the mine | unproven | no |
| hurt volumes | `Hurt_Create` 0x17e870, `Hurt_Update` 0x17e5d0, `Hurt_GetDamage` 0x17ea18, `Player_DealWithObjHit` 0x194458 | hurt.rs | none (damage per contact tick, the gate's live 0x20 bit, the one-shot retire through class 1; pinned by earlier passes) | - | - |
| hurt volume sound | `Hurt_Update` state 1 t=0 `Sound_Play3D` | hurt.rs | not played; every volume on the disc has sound 0xffff [D census] | no | no |
| shootable lights | `Destroy_Smash` 0x12bb60:21-22 → `Light_FindMapLight` 0x1cc3d0 | shatter.rs / breakable.rs | none. `Light_FindMapLight` is an 8-byte stub that returns 0, so shooting a fixture deletes no light | - | - |
| dark rooms and guard sight | `Drone_ProcessOpponents` 0x1390c0, `Drone_AIVolume_Create` 0x1376c0, `DroneVision_OpponentVisibility` 0x175af0 | aivolume.rs, drone.rs | none. Darkness for guards is only the static `AI_ShadowVolume` boxes (factor param 0 × 0.01, × 0.75 crouched); no light state feeds it, so a shot-out light does not change what a guard sees, in either | - | - |
| Flicker lights | `Flicker_Update` 0x1ab960 | world_fx.rs | none (the light-off spark path is dead because of the same stub) | - | - |
| alarm switches | `Switch_Activate` 0x1b02a8 | useobj.rs | none (pinned by the 0a pass) | - | - |
| sirens (sound triggers) | `SoundTrigger_Create` 0x1b2628, `SoundTrigger_Update` 0x1b2790 | sound.rs | none (on/off/one-shot/2-D/global voice/keep-on/difficulty gate all match) | - | - |
| SSys alarm countdown | `SSys_Monitor` 0x1ad998 | ssys.rs | none (docs/systems/security-alarm.md) | - | - |
| searchlights | `Searchlight_Update` 0x1cb900 | searchlight.rs | not re-read in full here (944-line port with its own audits) | - | - |

## The fix

`crates/nf-game/src/triggers.rs`: `Trigger::no_contacts` (new, the obj+0xF0 0x20 bit). `calc`
(the Touch path) and `Trigger::update` (the TouchOnce path) set it when the lock channel is on and
`hide` is set; `hit` returns false while it is set. The muxes are untouched (they read no
contacts).

Tests:
- `triggers::tests::hidden_lock_disarms_a_beam_for_good`: a hide beam trips, parks under the lock,
  and stays dead after the lock drops; sister with hide 0 trips again; the TouchOnce path the same.
  On the old code: `hide true: after the lock drops` fails.
- `interactables_0700000a_live::laser_web_stays_off_after_its_lock_lit_once`: ch 0x37 lit for 5
  ticks and dropped, then Bond walks through #607 on real input; ch 0x1F never fires. On the old
  code it fails with `on true, stamp 204`. The existing `laser_web_crossing_fires_the_alert_channel`
  is the sister (fresh boot, the beam fires).

## Unproven

- Live check for PCSX2: on 0700000a, let a guard cross the drone plate #613 beside beam #610
  (ch 0x13 → mux #632 → ch 0x14), then walk Bond through #610 and watch ch 0x21
  (`switch_channels` 0x26FC90 + 0x21) stay 0, and the #610 object's obj+0xF0 keep 0x30.
- Whether the beam art also vanishes when the latch sets (bit 0x10 is the draw veto). The
  `laserbeam` glists already carry flag 0x10 [D], and the visible `laser` triggers beside them have
  no lock, so the art likely stays; draw work, not touched.
- Grenades against tripbombs (table row above).

## Tests run (this branch, release, -j 3)

nf-game lib `triggers::` 32/32 (the new unit test included); interactables_0700000a_live 15/15
(the new live test included), interactables_0700000b_live 14/14, interactables_07000014_live
10/10, walkreal_0700000a_live 15/15, walkreal_0700000b_live 8/8, walkreal_07000014_live 9/9
(1 ignored, as on master).
