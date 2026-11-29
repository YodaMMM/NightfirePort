# walk-0d-00agent-1129: 0700000d 00 Agent real-damage walk (on s/walk-0d-1129)

Tests only, ledger only. No code path changed. Still red.

All runs start from the s/walk-0d-1129 lever: deck guard #20 is killed from the blind strip east 4, then Bond waits 60 ticks, so the climb is clean.

- Bay duo from the strip before the climb: #11 dies, but #22 lands 46 + 48 on the strip; dead t3044-3886.
- Leaving the ladder top at once (with or without a quick south-roof sweep, standing or crouched): dead on the deck or the wire, t5098-5244.
- Fight throws: not possible. Bond carries no grenade or mine, and the level places none (only armour, 0x1f ammo, rifles).
- Yard armour before the strip shot: taken (50), but the detour wakes the west roof onto the climb.
  Dies t5534, the latest so far; adding the crouch, the cover sweep, no-wait or skip-top dies t5098-5305.
- Next lever: the west roof pair #32/#33, the constant killer once awake.

Tests: walkreal_0700000d_live whole binary, 3 passed, 1 ignored (00 Agent, fails t4205 with --ignored).
