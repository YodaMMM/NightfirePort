# Ally follow states 0x24..0x27: who enters them (s/ally-follow-1129)

STREAM: no. No game code changed; one disc census test added.

## Question

The allies audit (s/audit-allies-1129) found the port's AllyFollowInit / AllyFollow / AllyFollowWait /
AllyFollowDone (0x15f3c8 / 0x15f4e0 / 0x15f6a0 / 0x15f858) differ from the game, but found no caller
of 0x24/0x25 outside the chain. Open item: a mission script, drone message or level script that
forces the state.

## Every way into a drone state in the game [M]

| Path | Where | Can it give 0x24..0x27? |
|---|---|---|
| Start state `+0x5A2` (entered by `DSTATE_Global` 0x15b830 msg 1) | `DroneTypeSettings[mode].start`, `GetDroneTypeAttackTypeFriend` 0x14cbd8, `DoTypeSettingsOLD` 0x14d2e8 | no: the 85 rows of the table at 0x29aee8 hold no 0x24..0x27 in either column [D ELF]; the −1 arms give 4/6/8/0x29/0x2a/0x30/0x31/0x36/0x37/0x85; the alert folds give 0x12/0x2a/0x56/0xa7 |
| Switch state `+0x5A4` (entered by `PreDroneControl` 0x148db0:62-86 on the switch channel) | `DroneTypeSettings[alt mode].switch`, else the mode's; HandleImpact writes 0x89 | no (same table) |
| `DefaultInit` 0x14b300 overrides | :724 0xbd, :764 0x8e | no |
| Coder event (cutscene script) | `Script_EventHandler` 0x1d94c0 case 8 → `Drone_CoderCreate` 0x13a108, state 4 | no |
| Route node | `ReachedDestNode` 0x153358 → 0x21 / 0x83 / 0x84 | no |
| Anim end state `+0x596` | `CallAnim` / `SetScript` 4th/5th arg | no call site passes 0x24..0x27 [M grep] |
| `DSTATE_Global` msg 0x1D → state msg[6] | the only data-driven state set | no sender: every `Drone_Message` / `SendMsgSelf` / `BroadcastMsg` / `SendMsg` site sends a fixed or computed type, none 0x1D [M decompile + a jal/li scan of ACTION.ELF] |
| MP bots | `BOTSTATE_gotoGoal` 0x1278a8 / `setStateChange` 0x129ce8 | bot states 0xf7/0xf9/table, MP only |

A scan of every `jal Drone_SM_SetState` in ACTION.ELF for a `li a1` of 0x24..0x27 finds only the
three follow-chain sites (0x15f464 → 0x25, 0x15f5bc / 0x15f61c → 0x26, 0x15f7d4 → 0x25). No `sh`
to `+0x5A2/+0x5A4/+0x596/+0x5A6` stores 0x24..0x27.

Result: the follow chain is dead code in the shipped game. AllyFollowInit itself is never entered,
so Follow / FollowWait / FollowDone are never reached either.

## Allies on the disc [D census, `ally_follow_entry_census`, 474 drones over `nf_view::dev::LEVELS`]

| Level | Drone | Who | Mode | Start | Switch |
|---|---|---|---|---|---|
| 07000001 | #1 skin 0x0500004F | Mayhew (escort lead) | 0xC | 0x1C AllyLeadInit | 0 |
| 07000002 | #21 skin 0x0500004F | Mayhew | 0xC | 0x1C AllyLeadInit | 0 |
| 07000004 | #0 skin 0x0500001E | Kiko (ninja) | 0xD | 0xA6 NinjaStand | 0 |
| 07000008 | #21 skin 0x0500003B | Zoe (cable car) | 0x11 | 0x04 Idle | 0x56 |
| 07000016 | #9, #12 skin 0x0500001E | Kiko (ninja) | 0xD | 0xA6 | 0 |
| 07000016 | #11 skin 0x0500005E | Kiko (voice 0x13, escort) | 0xC | 0x1C AllyLeadInit | 0 |

Rook (07000014, kind 0x10) is an enemy drone. No placed drone with the Alura or Dominique role was
identified as an AI drone on any level (no further team-2 drone exists); they are not drones in an
on-foot map the census loads. No drone's start, switch or current state is 0x24..0x27.

## Port

Nothing to port: no player can see the follow-state divergences listed in the allies audit. The
port's FOLLOW_* arms stay unreachable, as the game's are. The census test pins that no placement
reaches them, so a future change to the start-state table or the mode mapping that does would fail.

Test: `crates/nf-view/tests/ally_follow_entry_census.rs` (NF_ISO, ~56 s): passes on master. It is
a pin, not a fix test; there is no old/new behaviour to compare.

## Unproven

- Drones created later by spawners are not in the census list; they go through the same
  `DoTypeSettings` / table path, so the [M] table result covers them, but the spawned set itself was
  not enumerated.
- Which skins are Alura and Dominique was not settled from the disc.
