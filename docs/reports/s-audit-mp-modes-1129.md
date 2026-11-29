# MP match rules audit (s/audit-mp-modes-1129)

Fixes on this branch (each needs its own check at merge):

1. GoldenEye Strike: a carrier killed while the strike is in flight no longer drops the item.
   `MP_PlayerKilled` 0x188f70 calls `MP_GoldenEyeUpdate(.., died=1)` for every object whose
   carrier word is the victim, and that update returns at once for state 3 [M 0x187568:256-259;
   disasm 0x187948 `beq s1,3 -> 0x1882a4`, the epilogue]. Only the explosive counter preload still
   runs (it sits before the type switch [M 0x188f70:283-286]). The port dropped the item: an extra
   "dropped" line and sound, the item re-spawned at a pool spot mid-flight, and with both carriers
   down no state-3 item was left, so the strike never landed (no kill, no team point).
   Code: `crates/nf-game/src/mp/rules.rs` `drop_carried`. Test:
   `crates/nf-game/tests/mp_match_rules.rs` `goldeneye_carrier_death_mid_strike_keeps_the_strike`
   (fails on the old code at the no-draw assert, passes now).
   Random stream: the old code drew one `Rand_Rand` per item in that case; the fix removes those
   draws, so a GoldenEye match where a carrier dies mid-strike now runs a different stream from
   that point (no other scenario is touched). MP change: needs the two-instance check before merge.

Scope: scoring and win conditions, time/frag limits, respawn and spawn choice, the scenario
object updates, the match options the rules read, team words. Bot AI skipped (separate audit).

## Divergence table

| Function | Address | Port location | Difference | Visible? | Fixed? |
|---|---|---|---|---|---|
| `MP_PlayerKilled` + `MP_GoldenEyeUpdate` | 0x188f70 / 0x187568 | `mp/rules.rs` `drop_carried` | State-3 (in flight) item dropped and re-picked on its carrier's death; the game ignores it | Yes: extra line/sound, item reappears mid-strike, strike lost if both carriers die | Yes (fix 1) |
| `MP_GetRadarObjects` | 0x189840 | `mp/hud.rs` `MpHudSnapshot::build` | The game hides a GoldenEye item only while obj+0xF0 bit 0x10 is set (set at launch [M 0x187568:380-382], cleared at completion [M :127-128], also set at create when the placement carries a script [M 0x185de8:183-184]); a carried item (state 1) is still listed. The port hides state 1 | Yes: radar blip of a carried item | No: radar draw data; the create-time bit depends on the placement's script word, not checked on the disc |
| `MP_RegisterBulletHit` | 0x1857c0 | `mp/rules.rs` `register_bullet_hit` | The game writes the victim's last-shooter word (+0x20) before the friendly-fire gate, so a blocked team hit still records the teammate; the port writes it only on allowed hits | Yes: the "killed by" name after a blocked team hit | No: the port also uses this word as kill credit, so recording blocked team hits would credit team-kills |
| Kill credit (`MP_PlayerKilled` HitByList walk) | 0x188f70:121-195 | `nf-view/src/scene.rs` `step_mp_death_respawn` | The game credits from the dying body's damage list (`Collide_GetDamageNObjects` on obj+0xD0, freed at the death [M 0x190810:95-96]); the port credits the local human's last shooter, bots in hurt volumes get none. A human who falls into a kill floor long after being shot credits the old shooter in the port | Maybe | No: the list's lifetime between hits is not traced [unproven] |
| `MP_HitBy` | 0x1830e0 | `mp/rules.rs` `hit_by` | The first matching contact decides: a body in the 4-frame spawn window or dead returns 0 for the whole call; the port skips it and keeps scanning | Rare | No: the HITDATA order is not modelled |
| `MP_RestartScenario` | 0x183fc0 | `mp/rules.rs` `restart_scenario` | The game zeroes MPGame+0x19C (elapsed); the port keeps it. Readers: bot pickup visit stamps (`MP_Pickup_Process` 0x18a168) and the KOTH entry sound (KOTH never restarts) | Bots only | No: bot audit |
| `MP_Update` | 0x184bd0 | `mp/mod.rs` `update` | The per-slot warn timers (+0x22/+0x24) count down only while unpaused; the port counts before the pause gate | No: the MP sim never pauses | No |
| `MP_EquipPlayer` | 0x1855f8 | `mp/equip.rs` `mp_equip_player` | Skin 0x05000085 (`MP_SKINS[26]`) also gets weapon 0x45 x1 on every spawn; not ported (already noted in the code) | Unknown: what 0x45 is for that character is not traced | No |
| `MP_BluePrintReachedBase` | 0x188970 | `mp/rules.rs` `blueprint_update` | Professional Mode weapon ladder on delivery not ported (already in docs/systems/mp-match-rules.md) | Yes | No: needs the host inventory path and a two-instance check |
| `MP_GetSpawnPoint` / `MP_RegisterSpawnPoint` | 0x185098 / 0x184f20 | `mp/mod.rs` `team_range` | Team word > 1 in a team game uses the whole table in the game (disasm 0x185140-0x185154); the port uses team 1's half | No: team words are 0/1 | No |

Checked and matching (no change): `MP_CheckForEndCondition` 0x184268 (both clocks, the demo/prot
state-6 arm, the shared frag latch, Top Agent elimination), `MP_SortOutWhoWon` 0x1848d0,
`MP_Init` 0x183438, `MP_Start` 0x183a50 (draw order, total players), `MP_PlayerKilled` scoring,
team effects and the assassin block (the symbol `Assasin` is the target, 0x30d774 the assassin, per
`MP_IsTarget`/`MP_IsAssasin`), `MP_assassinReset` 0x18aa70, `MP_GetTarget` 0x1832b8, `MP_ReSpawn`
0x185368 gates and health, `Player_HandleDeath` 0x190bb0 (5 s gate, out of lives),
`MP_GetSpawnPoint` policies (disasm: 0x108 = farthest for policy 1, 0x10c = nearest candidate over
2.0 for policy 0, random for 2), `MP_FlagUpdate` 0x1861a8, `MP_UplinkUpdate` 0x186d98,
`MP_KOHUpdate` 0x186ae0, `MP_DemolitionProtectionUpdate` 0x1870a0, `MP_BluePrintUpdate` 0x1882d8,
`MP_GoldenEyeUpdate` (launch, completion, 30 s re-pick), `MP_ObjectUpdate` 0x18b198 dispatch,
`MP_GetPlayerScore` 0x189730, `MP_GetTeamScore` 0x18b338, `MP_setPlayerStatus` 0x18a518 bits,
`MP_changeAssassinOrTarget` 0x18bd80 (net no-op for slot-keyed roles), the menu's time x60 and
the Player/Enviro mod words reaching `MpSettings`.

## Unproven

- Whether a human's damage list still holds an earlier shooter when the body dies in a kill
  floor (decides the kill-credit row above).
- Whether any arena's GoldenEye placements carry a script word (decides the radar row above).
