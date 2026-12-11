# L2-COUNTS-A r1: merged findings (Codex FAIL, Claude PASS)

Claude (repro over mixed CSS/typed trees on four schedules, fresh and resized, vs a cold rebuild with the path off:
every box equal, the path fired in 88 layouts; schedules do the same work) found no stale answer and confirmed the 91
flag per mode, referee independence and `has`/`get` agreement. Codex found one numeric stale answer.

L1 [IMPORTANT, Codex, run repro in docs/m10/review-l2-counts-a-r1-codex.md] cache.rs:962 with typed.rs:1274 and
   typed.rs:1758: a width-only probe of a typed row/stack subtracts and re-adds padding in f32, so an exact outer
   width 16_000_001.0 with padding-left 0.5 comes back 16_000_000.0; the new path copies it into the both-sizes
   answer and the root box is 1 px narrower than a cold rebuild (cold check flips). Fix: return the exact outer
   width (`f.w`) in both width-only branches when the width is given; the repro becomes a kept test, red first;
   add fractional padding with exact widths where subtract-and-restore is lossy to the question generator.
L2 [PLAUSIBLE, both] gate (5) and (3): "before" was this tree with the D372 call removed, so it still carries 91's
   `Reads::at(mode)` and the wider `Reads` on the hit path; x1.0043 bounds the probe only. HEAD cannot be built
   under the one-checkout rule. Take the whole-change cost by switching off both 91 and 92 in the before build if
   that is a small testing-only switch; otherwise record why and ask performance-dx-lead to accept the substitute.
L3 [PLAUSIBLE, Codex] gate (4): `layout_allocates_nothing_steady_and_a_constant_on_change` lays out first outside
   the counter, so cold allocations are not compared. Count allocations around the first layout of equal fresh trees
   with the path off and on (and report them).
L4 [NIT, Claude] docs/adr/0027-a-typed-container-lays-out-in-one-pass.md:346 states only the old rule; add a short
   amendment paragraph citing D372 (both sizes at a known height from the width entry) and issue 91 (flag per mode).
L5 [NIT, Claude] the handoff lacks merge paths and a `contract-tests:` line: add them.
N  [record, Claude] tree-level generators cannot see `Precision::Broken` (179 firings, no box differs); gate (1)'s
   class-11 proof is the engine-level question generator. Keep it so stated.
