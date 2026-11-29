# s/stream-c-1129: the cylinder rounding and the Q-Claw bolt together

**This batch moves walk paths and the shared random stream.** It squash-merges
s/kerb-chop-1128 (identity cels; the cylinder push, fall and spine in the game's rounding) and
s/qclaw-bolt-1129 (the flying claw bolt, the freeze, the claw's grating stop, the hook-radius
latch, the bolt-stop hang, lid #274 before the 14 shaft shot). Both merged without conflicts.
Walks are not re-tuned here.

## Re-pin
load_scene_equality: the identity-cel change moves the hash on all five pinned levels with every
count unchanged. With the identity flag forced off, the old pins match exactly, so the move is
that change alone. Re-pinned.

## Runs (release, every walkreal_*_live, interactables_* and fix_* binary)
- Every interactables_* and fix_* binary is green.
- Red walks, all bisected against master (green), the kerb branch alone and the claw branch alone:
  - From the rounding branch (fight deaths): 06 interior real_damage_00agent, 0b real_damage_00agent,
    0d c5 real_damage, 11 lower floor real_damage_00agent, 13 warm chain real_damage,
    14 infiltration real_damage, 16 chasers real_damage_agent.
  - From the claw branch: 05 door band real_damage (walkway pair #12/#13 fight).
  - Both together only: 14 infiltration real_damage_agent, the walk reaches the machine room's south
    gap with an empty clip while two guards reload in the doorway, and it times out.
- None of the reds shows a rule or geometry change beyond what the two branches port.
