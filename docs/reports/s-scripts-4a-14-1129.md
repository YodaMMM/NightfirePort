# Audit: level script data, 0700004a / 07000013 / 07000014 (s/scripts-4a-14-1129)

Result: **no record whose effect a player could notice differs.** No code change; no change to the
shared random stream. One pin test added (`script_records_4a_13_14_live`).

## Method

- Records [D]: every main-map placement of the script kinds (0xD9 script players, 0xE2 simple
  scripts, 0xE8/0xEA-0xEF triggers and mixers, 0xF9 sound triggers, 0x41 inverters; these levels
  carry no 0xDC raw triggers, 0xF4 movie triggers or 0xFB music triggers), plus every kind-7 script in
  the level archive and its packs (0780004a, 0790004a, 07800013, 07900013, 07800014, 07900014,
  07A00014) with every event op decoded and timed.
- Game side [M]: `SP_CreateScriptPlayer` 0x1db9a8, `SP_Update` 0x1dbda8, `SP_Hit` 0x1dc470,
  `Trigger_Touch`/`TouchOnce` 0x1b2aa8/0x1b2b88, `Trigger_Create` 0x1b1720, `Trigger_Update`
  0x1b1a78, `SoundTrigger_Create`/`_Update` 0x1b2628/0x1b2790, `InverterTrigger_Create`/`_Update`
  0x1b3040/0x1b30a8, re-read against the port (`nis.rs Player::from_placement`, `triggers.rs`
  `from_params`/`update`/`calc`, `sound.rs SoundTriggers`, `worldobj.rs Inverter`). Every param map
  and branch matches, including the sound trigger's global-voice kill and idle off-channel kill.
- Live [port, headless]: a probe loaded each level, decoded every record from the port's own lists,
  ran each trigger in isolation through the port's `calc`/`update` (player capsule on each plate,
  lock channel on and off, every mixer input pattern), raised each SP's arm (out channel for mask 1,
  the use bit for mask 4) and stepped until the script ended, logging every script-path channel write.
  The six walkreal/interactables binaries ran with the rising-edge channel log on, giving the set of
  channels the port raises on the real completion path.

## Per-record table

Reached = the record's output channel rose in the port's walkreal run. "Dead in game" = no writer
for its input anywhere in the level's data [D scan], so the game cannot reach it either.

### 0700004a

| Record | Data [D] | Port | Reached | Note |
|---|---|---|---|---|
| SP #42 lift | 06000571 mode 1 mask 1 out 0x22 stay | same | yes | plays at load; event 0xD [0x40,1] at t1610 lands |
| SP #289 | 060006cf mode 0 mask 1 arm 0x40 | same | yes | armed by the lift script's 0x40; event 0xD [0x22,1] at t575 lands |
| SP #276 | 060006d3 mode 0 mask 1 arm 0x84 | same | yes | plate #275 arms it; event 0x12 [0x0720004a] gives the port's level exit 0x0720004a |
| SP #273 | 060006cf mode 0 mask 1 arm 0x83 | same | no | dead in game: nothing writes 0x83 |
| TouchOnce #234 #241 #247 #254 #262 #263 #264 #270 #272 #275 #277 #279 #281 | outs 0x17 0x18 0x19 0x1a 0x1b 0x1c 0x3d 0x3f 0x3e 0x84 0x4d 0x45 0x4f, mask 8 | same | all yes | each fires under the player capsule in isolation |
| Scripts 0600006f 06000044 06000045 06000027 06000052 0600004f 060007c4 0600075d | shared prop scripts | lib | n/a | no SP on this map plays them |

### 07000013

| Record | Data [D] | Port | Reached | Note |
|---|---|---|---|---|
| SP #65 intro | 060006d7 mode 1 mask 0 stay | same | yes | events 4/5 at t0, 6/7 at t349, 0xB [0x10] |
| SP #161 elevator | 06000959 mode 0x40 mask 4 out 0x23 | same | yes | use starts it and writes 0x23 |
| SS #149 Shutters2 | ch 0x23 state 0x40 mask 1 | same | yes | driven by 0x23 |
| LoadLevel #72 | next 0x7300013 gate 0x4e | same | E path | gate 0x4e has no writer, same in game |
| TouchOnce #58 #73 #140 #141 #153 #156 #164 #165 | outs 0x28 0x64 0x56 0x56 0x4a 0x50 0x64 0x64 | same | all yes | |
| SoundTrigger #144 #145 | on 0x57 id 649 | same | no | dead in game: 0x57 is read by drone #60 (its p6 wake channel) and these two; nothing writes it |
| Script 06000646 (07800013) | camera scene | lib | n/a | only the debug cut-scene menu lists it (`C_NIS_Handler` 0x205f10) |

### 07000014

| Record | Data [D] | Port | Reached | Note |
|---|---|---|---|---|
| SP #276 | 06000833 mask 1 arm 0x7e (OR #302) | same | yes | writes 0x47 (objective 1) and 0x0e |
| SP #382 | 0600062f mask 1 arm 0x08 | same | yes | writes 0xb8=0, 0x48 (objective 2), 0x10 |
| SP #407 | 06000848 mask 1 arm 0x09 (SEQ #445) | same | yes | writes 0x4a (objective 3), 0x11 |
| SP #947 / #950 / #952 hatch lights | 06000708 mode 0x40 mask 1, arms 0x85 / 0x54 / 0x54 | same | yes | |
| SP #266 #274 #328 #329 #847-#851 vents | 06000a3b mode 0x40 mask 4 | same | yes (use) | |
| TouchOnce/Touch plates (42 + 13) | outs per the trigger dump | same | all yes | every plate fires under its toucher in isolation; locks 0x79 (#315-322, #744-750) and 0xd1 (#746, #781) park them |
| OR #302 [da, d9] → 7e | | same | yes | 0xda has no writer, same in game |
| OR #323 [4f, df, e5, 8c] → 96 (alarm) | | same | yes | |
| OR #783 / #784 camera ORs → e5 / df | | same | yes | some camera inputs not raised by the walk (optional) |
| OR #917 [d1, 85] → 78, #918 [22, 5b] → 79 | | same | yes | |
| AND #391 [87, 88] → 8c (sabotage) | | same | yes | |
| SEQ #393 #445 #474 #475 #679 #683 #1026 ([8c, x]) | | same | yes | |
| AND #777 [2c, 2d] → 2e | | same | yes | |
| SEQ #269 [5, 6] → 07 | | same | no | optional (inputs from the camera/alarm side, not on the walk) |
| AND #324 [d1, 22, 6f] → 65 | | same | no | optional: needs the three side fuseboxes cut |
| AND #334 [e, de] → dd, AND #336 [de, b8] → 61 | | same | no | optional: the alarm switch #279 (0xde); the walk never presses it |
| LoadLevel #944 | next 07000015, key 0x54, fallback 0xce | same | yes | |
| SoundTriggers (18) | params per `SoundTrigger_Create` | same | 14 of 18 on-channels rise | the four that do not (0x22, 0xd1, 0x65, 0xdb) sit on optional fusebox and generator paths |
| Inverters #337 [e → b8], #1023-1025 [85 → 6f / 22 / d1] | | same | yes | |
| Scripts 060008af, 06000886, 06000a1b | | lib | n/a | 06000a1b is the fusebox SP script; 060008af / 06000886 are not referenced by any main-map record |

## Not proven

- `SP_Update` case 0's loadable-pack latch (`isLoadable` + `+0x38`, a `GameFlow_PushState(20.0, 0xd)`
  before the first start) is not modelled; it touches the pack cut-scenes here (4a #276/#289,
  14 #276/#382/#407). Whether it delays the scene start by a visible amount needs the real game.
- The isolated runs use the port's own code with the game's rules re-read from the decompile;
  the walk coverage shows only that optional records are not exercised, not how they look.

## Tests run

- `script_records_4a_13_14_live` (new): 3 passed.
- `walkreal_0700004a_live` 4/4, `walkreal_07000013_live` 5/5, `walkreal_07000014_live` 10/10,
  `interactables_0700004a_live` 6/6, `interactables_07000013_live` 10/10,
  `interactables_07000014_live` 10/10, all green.
