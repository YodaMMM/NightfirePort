# WORKLOG

## walk-06-00agent (2026-11-22, s/walk-06-00agent)

Task: branch s/walk-06-00agent from origin/master 2bd059afe. Make
walk_the_castle_interior_to_the_party_real_damage_00agent in walkreal_07000006_live green
on real input; read the ignore-message ledger, skip measured-dead levers, take the next
untried one; keep the Operative and Agent sisters green; helpers gated to level+difficulty.
Remove the ignore when green; otherwise push the refreshed ledger. Progress appended below.

### walk-06-00agent progress (2026-11-22, round 1)

Branch from origin/master 2bd059afe. The ignore's stop/timing ledger taken as dead; round 1 landed
two levers, both file-local and gated `difficulty >= 3 && !w.tops_up()` (the d1/d2 sisters'
timelines untouched — the gates verified by their unchanged paths):

1. **The guardroom's BodyArmour #755 fetch** (36.06, 40.67, −22.21 [D census]) — kind-armour pool
   flat 50.0 [M Pickup_Handler 0x18e650:220-224]; the walk-over take proven by
   interact_07000006_live::walking_over_the_body_armour_takes_it. The 0.6-arrive wedged on the
   pickup's own prop (d 1.75, 3000-tick cap) — refetched at arrive 1.8 with a bounded nudge; the
   take fires from the band. PROVEN the margin: the dealer sums show 150 incoming against a
   122.5 pool without it.
2. **The muzzle-flash duel** (`duel_the_muzzle_flashes`): the strict-ray stands cannot take the
   pair fairly (their rays open only inside the 12 u sight [L runs 10-12]), so the duel aims at
   the measured position, fires through the game's symmetric hit model, locks the target until
   he drops, and swaps to a y>44 shooter mid-fight. Measured facts landed as comments: the torso
   grind 2.2 a tap every 8 ticks (game fire-state gated), head boxes carry only ≤6 u (21 head
   taps, 0 damage at d 26 — the walker's own 6 u spread note), the strip strict-ray stands
   measured NEGATIVE at 00 (9 landed vs 38 taken standing — skipped there now), #24's solo-spot
   stand VANISHED him at +99 after the duel left him at hp 2. The duel grinds #20 20→13 and
   swaps to the tower #11 13→2.

State: Bond dies t7212 at (5.97, 42.04, −32.77) ONE-TO-TWO TAPS short — pool 0 against
#11 40.0 + #20 32.5 + the court's 27.5. The refreshed ledger + the next levers (the fixed-target
tower duel at the sight edge; the mouth-phase stream hunt; the corner #25 duel + the tunnel
phases) are in the test's ignore message. The d3 walk stays ignored.

## walk-06-00agent-2 (2026-11-22, s/walk-06-00agent-2)

Branch from origin/master 7562f1e70; origin/s/walk-06-00agent merged in first (three conflicts:
README + the gadget census taken from master's newer side, the walk's ignore message keeps both
the master sweep text and the round-1 ledger). Goal: round 2 of the 06 castle-interior→party 00
Agent real-damage walk — take the next untried levers from the round-1 ledger, judge each on its
own real run, keep the Operative and Agent sisters green, helpers gated to level+difficulty.
Progress appended below.

### walk-06-00agent-2 progress (2026-11-22, round 2)

Merged origin/master 7562f1e70 + origin/s/walk-06-00agent (three conflicts resolved: README and
the gadget census from master's newer side, the walk's ignore keeps both sweep texts + the round-1
ledger). The baseline reproduced exactly (death t7212, #11 at hp 2.4, the whole 150 pool). The
NF_DMG_TRACE run split the pool: 27.5 pre-fetch, 50 armour soaked by 9 un-answered mouth/balcony
hits, then the strip duel's 72.5. Round 2 landed four file-local levers (each judged on its own
real run, all gated difficulty>=3 && !tops_up()):

1. duel_target's fixed arm drops `enabled` — #11 stands dormant (en0) through the balcony phase;
   the enabled-gated fixed duel bailed 0 taps.
2. The blocked-line early-out (25 tapless taps): the first balcony tower duel burned 206 taps for
   ZERO damage and emptied the load; the 40-tick window then measured premature (bail at hp 9.0 /
   6.8); the tap-count window holds the peeks and still caps a blocked line at ~25 rounds.
3. The #24 finder 3.0 -> 6.0 (patrol (29.2, -36.0) is 3.9 off; his 56.0 in 12 shredded the
   finder-missed run).
4. Lever (a) ANSWERED at the strip approach: the fixed tower duel (the only proven line to #11 —
   0.57 rad; the balcony 0.26 and the sight edge 0.51 measured 0/206 and 0/10). #11 dies mid-duel;
   the pick re-locks #20 and grinds him to 0.2; #24 VANISHED at +43; #25 VANISHED at +51.

State: death t8566 at the SE corner (12.97, 41.83, -36.04) — 27 hits for 100.0, the killing blow
#23's ONE grenade (20.75 splash at d 27.4, weapon 0x24). Next levers: the #23 grenade answer, #5's
blocked line, the tower duel's own 32.5 cost. The d3 walk stays ignored; the ledger is in the
ignore message.

### walk-06-00agent-2 progress (2026-11-22, round 2, the grenade answer)

Lever (a') ran three placements, each judged on its own real run: the east-floor anchor NEVER RAN
(the corner phases precede that leg — Bond died at the corner twice); the first corner-fixed
finder (8.0) matched #22 instead of #23 and displacing the #25 stand let his 0x16 stream deal
19.2 in 7; the landed order is #25 stand -> the #23 answer (finder tightened to 3.0, matched
(38.48, 51.0, −32.22) exactly) -> the corner duel — but Bond dies ~10 ticks into the #23 grind:
the pool is 20.8 at the corner and the grind needs 150+ ticks. The deciding lever is pool-trim
(the tower duel's 32.5 cost with the armour already 0.5 going in — round-1 lever (b)'s
un-answered mouth/balcony stream), or answering that stream so the 50 armour carries the grind.

Verification on the final tree: walkreal_07000006_live 8 passed / 0 failed / 1 ignored (the
ledgered 00 walk); interactables_07000006_live 5 passed / 0 failed. The background suite died
twice in this sandbox (pids 2265 and 6523 killed between tool calls) — the touched-binary runs
above are the round-2 verification set (only the one test file changed; no src/, no shared
helpers).

### walk-06-00agent-3 progress (2026-11-23, round 3, pool-trim)

Round 2's state: death t8566 at the SE corner, 27 hits for 100.0, the killing blow ONE #23
grenade, the pool 20.8 at the corner. This round attacks the ledgered DECIDING LEVER pool-trim,
first half: answer the un-answered mouth/balcony stream (round-1 lever (b)'s ~45-armour soak)
so the 50 armour carries the strip grind and the corner pool sits near ~70. Branch from origin
master 7562f1e70 with origin/s/walk-06-00agent-2 merged in first (clean). Work log and report
updates as the levers run; every lever judged on its own real run.

### walk-06-00agent-3 progress (2026-11-23, round 3, the pool-trim probes)

The pool split was re-measured with the armour-soak dealers NAMED (a temporary env-gated soak
print in the shared damage_log; reverted before the finish — common/ ends the round untouched):
the 9 zero-delta soaks (armour 50 -> 0.5, ticks 6826-6914) are ALL the ch-55 pair themselves at
the strip approach (#19 6 hits d 5.1-5.9, #20 3 hits d 7.5-7.9), during the fixed tower duel's
#11 grind — round 2's "un-answered mouth/balcony stream" was this strip pair, misattributed.
The final-tree grenade dealer is #22 at (38.4, 51.0, -37.6) (round 2's "#23" citation was the
lever-a5 run's timeline). Three pool-trim probes measured DEAD on their own real runs: (1) the
pair answer before the tower duel wakes #11 (4 soaks + health hits at d 23.6; the tower grind's
pain-stagger is what suppressed his volley in the baseline) and #19 charged to d 4.0 (death
t7198); (2) the strip stop 2 u east for the <=6 u head band rolls the pair's CHARGE (both to
d 3.7-3.8, death t7087); (3) the west BodyArmour #754 fetch wedges at the tunnel arch and the
return-fire-off crossing cost 24.8 health — net-negative. The tower-first order and the
(6.0,-34.0) posting distance are the proven strip optimum; the ledger and the round-4 levers
(the #754 fetch on a quieter lane; the 0.2-stall lock trim; the east-floor answer before the
corner) are in the ignore message.

Verification: walkreal_07000006_live 8 passed / 0 failed / 1 ignored, interactables_07000006_live
5 passed / 0 failed — the tree ends comments-only (every walk byte-identical to round 2's merge).

### walk-06-00agent-4 progress (2026-11-23, round 4, branch start)

Branch cut from origin/master 7562f1e70 with origin/s/walk-06-00agent-3 merged in first
(fast-forward, no conflicts). Sandbox was reset, so setup ran from scratch (repo, work-slim,
ISO, toolchain). Round-4 levers taken from the op-3 ignore message: (a) the west BodyArmour
#754 fetch on a quieter lane (after the descent's fight_through, east-first, or return-fire
ON), (b) trimming the #20 re-pick-grind exposure (the duel stalls ~100+ ticks at hp 0.2 while
#20 deals 32.5), (c) moving the east-floor grenade answer leg before the corner. None is
ledgered dead; the measured-dead round-3 probes stay skipped. Progress logged as the round
runs.

### walk-06-00agent-4 progress (2026-11-23, round 4, the levers measured dead)

All three round-4 levers from the op-3 ignore message ran on their own real runs and measured
DEAD; the probe code was removed and the tree ends comments-only (every walk byte-identical to
round 3's merge). (a1) the #754 quieter-lane fetch after the descent's fight_through: BOTH nav
legs wedged on the same wall face x ≈ −1.45 (give-ups d 14.40 / d 19.77, plus round-3's d 17.9) —
the courtyard floor band has no west exit toward the shelf; the run died t20693 mid-fetch.
(b)+(b2) the stall levers: the ledger's ~100-tick stall does not reproduce — the strip duel exits
~2 tapless taps after the 0.2 drop with #20 already dead by return fire, burst 2 (16.5) landed
mid-grind (the close print reads health 40.0), and both arms (a one-tap-stall bail, an
active-shooter re-engage) ran byte-identical-inert. (c) the east-floor detour died EARLIER
(t8211) on the corner-return leg. The margin is measured: strip exit 40.0/0.5 armour vs the tail
cost 40.05 — death by 0.05. Round-5 levers (the court trio's 27.5; #24 as an earlier re-pick;
pinning the grind-target identity) and three live-check requests are in the report and the ignore
message.

Verification: walkreal_07000006_live 8 passed / 0 failed / 1 ignored, interactables_07000006_live
5 passed / 0 failed on the final tree.

## walk-06-00agent-5 (2026-12-02)

Branch `s/walk-06-00agent-5`, from origin/master 06b147924 with origin/s/walk-06-00agent-4 merged
in first (one conflict: the 00 walk's `#[ignore]` — master's walks-1201 reason and the rounds-1-4
ledger both kept, the ledger marked PRE-1201). Round 4's verdict stands: all round-4 levers
measured dead on their own runs, the margin was death by 0.05. On the merged tree the walks-1201
guard stream (the head-bone sight eye and the not-drawn rules) re-deals every fight and master's
own ignore says the walker wedges at `the 00 clear resupply 0 nav 1` (10.20, 39.13, 6.05) — the
round-5 levers from the round-4 ledger are re-judged on THIS stream before reuse.

## walk-06-00agent-5 (2026-12-02) — round-5 opener measured

The merged tree (master's walks-1201 guard stream + the rounds-1-4 helpers) was built and the 00
walk run once on its own real path: NO resupply wedge reproduces (the merged fight plan carries
Bond past it) and the 1201 stream re-deals every fight — death t7932, 37 hits for 100.0, the
court trio now the dominant cost (82.5 of 100: #3 49.5, #4 19.2, #2 13.8; then #15 11.0, #25
6.5). Whole binary 7 passed / 0 failed / 2 ignored — sisters green. The refreshed ledger and the
round-6 lever (court-trio pre-clear) are in the ignore message. The suite runner could not run
(this sandbox kills background jobs between tool calls — setsid included; the build alone took
three foreground slices; the suite command is a build of every test binary, which does not fit).
