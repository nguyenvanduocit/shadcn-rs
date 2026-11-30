# LAY-DIRTY round 1

The initial one-row fixture scanned 101, 1,001 and 10,001 slots. All three initial failure-class tests failed on discovery cost. The panic and reorder fixtures already recovered cold geometry on the baseline. The broken generator variant now reports a post-reorder edit at the old slot. The live/cold referee rejects it.

The indexed path updates subtree count, float, positioned and height-read summaries from changed child slots. Structural settlement rebuilds the indices in current order. Relayout borrows the indexed children as disjoint jobs and consumes their results at the same slots. Mounted bindings under an unchanged declaration use the parent’s patch slots. Full reconciliation still handles a new declaration, a changed home or an inherited style change.

The original positioned-column workload changes the width of all its rows. Independent cold layouts confirmed 100, 1,000 and 10,000 changed row boxes. Its regression test compares the same column with one unrelated sibling and with N siblings, checks equal costs and compares every box with cold. The scoreboard case measures a shrinking, childless positioned leaf among N unrelated siblings. Its previous border box held the overflow maximum with no content escaping.

Release measurements at 100, 1,000 and 10,000 rows:

| Edit | Calls | Misses | Overflow walk | Scanned |
| --- | ---: | ---: | ---: | ---: |
| In-box rename | 4 | 2 | 0 | 4 |
| Equal-width rename | 2 | 1 | 0 | 4 |
| Escaping shrink | 4 | 2 | 1 | 4 |
| Positioned leaf shrink | 2 | 1 | 1 | 4 |
| Hoisted shrink | 4 | 2 | 2 | 8 |
| Adorned equal-width rename | 2 | 1 | 0 | 8 |
| Adorned in-box rename | 2 | 1 | 0 | 8 |
| Initial containing block rename | 1 | 1 | 0 | 4 |

The static-position fixture moves the cut between two in-flow spacers while preserving the source block's outer geometry and baselines. The hoisted box moves from y = 11 to y = 30. The test forces the containing block to recompute, verifies the intermediate wrapper answers from cache, and compares every box with cold again.

Issue 151 remains open. The extra cache hit from parent verification still fits D128's 4/2 budget. The indexed discovery change does not supply a fused answer handoff.

Local verification passed plain and with `GUI_COLD_CHECK=1` for the layout library (174 passed, one ignored in each run), the five dirty-child cases, the typed GATE rename, and the seeded positioned generator including its stale-slot variant. The mounted case changes a real binding and checks both the resulting frame width and equality of all four counters across N. All-target gui Clippy passed with warnings denied.

The complete release overflow harness passed all eight cases plain and cold. The first `python3 tools/score.py --measure` run completed all 45 cases and reported one regression, the PORT-overlay dialog's 8 to 12 bindings. D139 approves 12. The second run exited zero with 45 cases, zero regressions and zero failed commands. The slice's 10,000-option mount still recorded 60,002 bindings and zero setups or unmounts. Its raw allocated bytes were about 721 MB versus 714 MB at 17:23 in the shared checkout. That comparison includes concurrent work.

## Round 2

Both review findings reproduced plain and cold before the fixes. The first grid edit put the live child at x = 0 and the fresh child at x = 50. With one offstage sibling, scans rose from 303 at 100 rows to 3,003 at 1,000.

The grid generates the static rectangle using the child's full row and column placements, both grid self-alignments and direction (Taffy 0.15.1, `src/compute/grid/mod.rs:779–849,971–983`). The snapshot now includes both ends of each grid line, including named placements and spans, both grid alignments and box generation. It already checked display, direction and the flex/block self-alignments. The candidate checks the positioning scheme separately. The containing block supplies the track geometry. Single-box placement reads current insets, margins, padding, border and sizing inputs directly (`src/compute/oof.rs:465–535`). The grid test moves line 1 to line 2, then updates rows and columns from a seeded sequence, comparing the full child layout with fresh geometry after each edit.

The mounted index keeps declaration order. A parent with mixed visibility maps each declaration to its retained shown or offstage slot. With all children shown, the declaration index is the shown slot. An offstage child's own resolve can wake it. Its descendants continue to wait while it is hidden. A visibility transition rebuilds the mapping after rehoming. An edit with one unchanged offstage sibling measured **6 scans, 3 calls, 2 misses and 0 overflow visits** at 100, 1,000 and 10,000 rows.

The mounted generator runs 48 steps on each of 16 seeds. It edits width bindings while reordering keyed rows, toggling visibility and inserting or removing rows. After each step it compares frame order, paths, border boxes and content boxes with a fresh declaration in a fresh LayoutTree. Dropping a queued slot on a retained frame after a structural edit produces a mismatch on every seed, plain and cold.

The `positioned_size_change` score row was redefined to measure a childless positioned leaf shrinking among unrelated siblings. The positioned-column resize still checks cold geometry and bounds work against the rows whose own geometry changes. The optional typed fill-row 5/3 optimization remains deferred.

Plain and cold verification each passed six `lay_dirty` tests, 65 `typed_layout` tests, 175 layout library tests (one ignored), and all eight release `overflow_measure` tests. Changed-file formatting and all-target gui Clippy passed. The first scoreboard run reported 48 cases, zero regressions and one failed harness command in the shared checkout. The retry ran 52 cases with zero regressions and zero failed commands.
