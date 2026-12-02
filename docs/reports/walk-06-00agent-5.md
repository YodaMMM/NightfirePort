# walk-06-00agent-5 — the 06 castle-interior-to-the-party 00 Agent real-damage walk, round 5

Branch `s/walk-06-00agent-5`, from origin/master 06b147924 with origin/s/walk-06-00agent-4 merged
in first. **Still red** — the walk stays ignored — but the round produced the decisive round-6
lever: on the merged tree the walks-1201 guard stream re-deals every fight and the COURT TRIO
(#3/#4/#2) becomes the dominant killer, 82.5 of the 100.0, exactly where round 4's lever (a)
pointed. The tree ends comments + ignore-message only: no code changed, every walk byte-identical.

## What the round did

- Sandbox reset: full setup from scratch (clone, token remote, work-slim + the ISO — size
  verified 369823203 before extraction — the queue worktree, rustup stable, the ALSA headers in
  a user prefix from the surviving debs, cargo fetch). Branch created, WORKLOG opened and pushed
  as the first checkpoint (~9 min in).
- **Merge of round 4**: one conflict, the 00 walk's `#[ignore]` — master's side said walks-1201
  (the guards' head-bone sight eye and the not-drawn rules) re-broke the walk on master itself
  with a nav wedge at `the 00 clear resupply 0 nav 1` (10.20, 39.13, 6.05) and no stop of 64
  completing; branch-4's side carried the rounds-1-4 ledger. Resolved by keeping BOTH: master's
  walks-1201 line first, then the ledger marked PRE-1201 (its numbers must be re-judged on this
  stream before reuse).
- **The round-5 opener, judged on its own real run** [L this tree, `NF_DMG_TRACE` off, the plain
  death summary; 8.3 s wall]: the rounds-1-4 fight plan (gated `difficulty>=3 && !tops_up()`)
  CARRIES the walk past master's resupply wedge — no nav wedge reproduces on this tree — and the
  1201 stream re-deals every fight: **death t7932, 37 hits for 100.0**, dealers:
  - #3 49.5 in 9 hits (weapon 0x0, at (29.9, 41.0, -17.9), d 25.6, hp 0 at trace time)
  - #4 19.2 in 7 (35.2, 41.0, -14.9) d 31.5
  - #2 13.8 in 5 (30.0, 39.0, -10.4) d 31.1
  - #15 11.0 in 4 (31.5, 39.1, 21.6) d 59.9
  - #25 6.5 in 3 (weapon 0x16, (30.2, 42.0, -35.1) d 19.7, hp 7 — the closing stream)
  The court trio alone is 82.5 — the tower-duel-era dealers (#11/#20/#22) do not even appear in
  the top-five any more. 5 return-fire fights ran.
- **Sisters green**: the whole `walkreal_07000006_live` binary on the final tree: **7 passed /
  0 failed / 2 ignored** (the ignored are this walk and master's own walks-1201 ignore; the
  second ignore is master's, not this branch's). 48.9 s wall.
- The refreshed ledger and the round-6 lever are pushed in the ignore message.

## The round-6 lever (in the ignore message)

The court trio pre-clear (round-4 lever (a), now measured dominant ON THIS STREAM): sweep the
#3/#4/#2 stand/duel placement in the guardhouse court BEFORE the #755 fetch; their 0x0 full-auto
at d 25-31 is the whole margin. Secondary reads worth one run each: whether #15's 11.0 (d 59.9)
is answerable by the existing duel passes, and whether #25's closing 0x16 stream (hp 7 at the
end) meets an existing stand.

## How it was verified

- The opener ran on the real input path (the load -> the truck spawn -> the walked route; no
  teleports, no top-ups, no health/ammo writes), the whole binary confirms the sisters.
- `tests/common/` and `crates/*/src/` untouched this round (only the test file's comments/ignore
  message and WORKLOG changed).
- **The fast suite (`tools/test/suite.py`) did NOT run**: this sandbox kills background jobs
  between tool calls (verified again this round — a `setsid nohup` detached build died at the
  first call boundary), so the runner's nohup launch cannot survive, and the suite's full build
  does not fit a ~50-minute cold-sandbox window (the single test binary's build alone took three
  9-minute foreground slices). The touched-binary runs above are the verification set.
- Build notes for the next round: the link needs `PKG_CONFIG_PATH` AND
  `LIBRARY_PATH=/tmp/alsa-prefix/usr/lib/x86_64-linux-gnu` (pkg-config finds alsa.pc but the
  linker otherwise cannot resolve `-lasound`; `LIBRARY_PATH` is linker-only, so no rebuild
  churn). Run the binary with `NF_ISO` set.

## What's left

- Round 6: run the court-trio pre-clear lever (sweep stand/duel placements before the #755
  fetch), each variant on its own real run; then re-measure the tail against whatever the court
  answer leaves.
- Optionally pin the identity questions the round-4 ledger left open (lever gamma) once the
  court phases stop dominating.

## Live checks for the main agent

- The court trio's sight lines from the guardhouse court anchors: can Bond stand where #3
  (weapon 0x0, d 25.6) cannot open on him while his own ray stays clear? #3 dealt 49.5 in 9 at
  00 Agent on this stream — the largest single dealer in any round so far.
- `drones.list` corpse semantics (carried from round 4): do dead drones shift indices on this
  stream?

## Usage

- Input/output tokens, context used, cost: not visible to me. The session's environment shows no
  token or cost figures anywhere; the WORKLOG entries for this task are the progress record.
