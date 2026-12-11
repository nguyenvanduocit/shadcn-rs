# L2-COUNTS-B r1: merged findings (Codex FAIL, Claude PASS)

Issue 95 holds:
- Claude repro: 600 seeds of block and flow-root trees under flex and grid, with live margin, padding, border,
  float, clear and structure edits, on three schedules: 0 wrong boxes. The drop variant does more work on 597 of 600
  seeds, so the trees do reach the new path.
- Codex repro: 64 margin edits gave 0 stale boxes.

Issue 99's evidence holds with both reviewers.

B1 [IMPORTANT, Codex, run repro in docs/m10/review-l2-counts-b-r1-codex.md] crates/gui/src/layout/engine/cache.rs:516
   (and the min-content probe path, :501): `Passes::record` stores `AtMost(h)` as `Exact(h)`. Two schedules that ran
   different questions, each answering h, then give equal `Passes`, and the four-schedule referee
   (typed_layout.rs:4243; ADR-0039 rule 3) accepts it. Within one trace the merged key still faults ("one run twice",
   as Claude confirms), but the false negative is between traces.
   Fix: keep the original height kind in the recorded questions and probe traces used for schedule equality and
   diagnostics, and apply `height_of` only when evaluating the per-height budget and the repeat rule. Codex's
   two-trace repro becomes a kept test, red first, next to the one-trace test.
B2 [NIT, Claude] cache.rs:641: the `Passes::repeated()` doc still says "ran twice at the same input (its answer was
   not kept)". Reword it to "one height asked twice".
B3 [NIT, Claude, class 11] typed_layout.rs:3570-3575: `blocks()` rewrites the trees of half the extended seeds with
   CSS, so old seed numbers no longer reproduce earlier reports. Draw the block seeds from a separate range (for
   example 300-600) so earlier seeds keep their trees.
B4 [NIT long-term, Claude] cache.rs:1055-1061: the known-height answer builds a size-only result. That is correct
   today, but build it from the stored `SizeAnswer` (or add a debug_assert that the width entry's margins are zero)
   so a future node kind cannot get zero margins.
B5 [NIT, Claude] mod.rs:2101: no test fails when `verify` compares sizes only. This is acceptable: the final-layout
   comparison backs it up.
