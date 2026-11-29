# s/b2-barks-1129

Base: s/stream-b2-1129 (7b190bd83) + s/audit-barks-1129 (1b810547a). Moves the shared random stream.

## Merge
- Powerhouse death lines (0c/0d voice 5/6: `Rand(2)` picks 0xCD/0xD2 [M 0x13eff8]), the death variant
  draw ahead of DeathTalk [M 0x13c780], and the busy test that sees a line started earlier in the same
  update [M 0x141b00] come in from audit-barks.
- Punch knockout: one implementation. Surrender_Anim, Surrendered, Stunned, StunGrenadeLoop and
  StunDartLoop case 6 run PainTalk then SetState(0x42) and return 1 [M 0x1626a0, 0x162950, 0x162eb0,
  0x1631c0, 0x163570]. The falls and get-ups (Taser, Stunned_Recover, StunGrenadeImpact/Recover,
  StunDartImpact/Recover) have no case 6 and DSTATE_Global handles only 0/1/10/0x1d [M 0x162b98,
  0x15b830], so the punch is dropped there (no damage). The duplicate surrender arm is gone.

## Re-pins
The stream move re-dealt the real-damage walks. Each re-pin is the walker's one-shot stop picked from a
12-lever sweep on this tree; the binary was re-run whole after the change. ai_live's cover run moves
from seed 16 to 17 (16 now runs 224 ticks; most seeds match the live 198).

Rows still red and why: see the stop list in the batch notes (8 real-damage walks where no lever of 12
holds, the 1b console walks, and the rows already red on the base).
