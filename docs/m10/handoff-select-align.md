# Handoff: SELECT-ALIGN

This is a port-lane task with a cap of 2 rounds: port it, run the scenarios cold, keep the score from getting worse,
and get one Codex review.

## Canonical design

The design is D254, D255, D256 and D257, read in docs/m10/handoff-list-anchor.md (sections "681 placement design" and
"681 bounded alignment") and docs/m10/handoff-list-align.md ("D256 amendment (D257)"). The engine side landed in
ee70c450 and 6c55c9c8.

## Task

1. At open, item-aligned Select calls `ListState::scroll_to_row_centred(k)`, where k is the selected row, already
   pinned through `active_from`.
2. Delete the `offset_of` compensation in primitives/src/select.rs: `placed` and the second placement.
3. Move the Select scroll buttons into an overlay over the viewport (D255). Without this, the space the buttons take
   depends on the alignment result. Record the deliberate difference from React in
   crates/shadcn/verdict/better.tsv if verdict shows one.
4. Un-ignore `item_aligned_select_lines_up_row_nine_thousand`, and add the frame-0 case at k=0, k=n-1 and a mixed
   height list. Each must pass plain and with `GUI_COLD_CHECK=1`.
5. Measure: open and close stay at 3 bindings each. Opening at row 9000 costs the same as opening at row 0. Use
   slice_measure at n=1k and n=10k.
6. Run verdict on the three Select demos. They must stay at 100, or have a row in better.tsv.

An engine change is filed with `guard.py issue`, not patched.

Use `SHADCN_RS_AGENT=SELECT-ALIGN` for every cargo command, then run `tools/check.sh <paths>`. Append an
"r1 report" to this file. Do not commit.

## r1 report

Item-aligned Select prepares the dormant window around the initial value after its first layout. On open it pins the anchor, calls `scroll_to_row_centred`, and keeps the opening alignment target until the next open. The port removed `placed` and the second placement. Retained scroll buttons overlay the viewport edges and a drag release over a button leaves the covered option unselected.

### Verification

- 52 filtered cases passed plain and 52 passed with `GUI_COLD_CHECK=1`. They cover row 0, the final row, row 9,000 with and without a heading, and the mixed 2/24/48 px list at scales 0.75, 1 and 2. The row 9,000 test is enabled. The tests check the first presented frame and check a new value on the next open.
- All six filtered release `slice_measure` cases passed. Popper open and close were 3 bindings each at 1,000 and 10,000 options. Option mounting was 537 bindings at both sizes. Warm Popper close unmounts fell from one in SELECT-WINDOW r2 to zero. The first-open read cases remained flat at 107 availability and 115 value reads. Disabled-prefix and far-selection bindings were 492 and 493 respectively, up from 474 and 475 in SELECT-WINDOW r2.
- The Select-only Vega verdict scored 100/100 for SelectDemo, SelectMultipleDemo and SelectScrollable, with zero pixel difference. The Vite listener closed afterward.
- Scoped `tools/check.sh` exited 1. GUI-TEXT-RANGE fixed the initial compile blockers 701 and 704. The retry passed the motion referee, doctests, formatting, strict Clippy for the touched crates and the scoreboard ratchets. The primitives API snapshot now matches pinned rustdoc, including the auto-trait bounds for the stored alignment value. The retry's workspace check was blocked by ChatCN issues 705 and 706 in `widget_skeletons.rs` and `stock_quote.rs`.

| Options | Anchor row | First open bindings / setups / unmounts | Warm open / close bindings | First open allocations | Warm open / close allocations |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 1,000 | 0 | 9 / 0 / 34 | 3 / 3 | 3,354 | 2,068 / 395 |
| 1,000 | 900 | 9 / 0 / 32 | 3 / 3 | 4,093 | 2,658 / 409 |
| 10,000 | 0 | 9 / 0 / 34 | 3 / 3 | 3,309 | 2,067 / 397 |
| 10,000 | 9,000 | 9 / 0 / 32 | 3 / 3 | 4,230 | 2,656 / 407 |

Warm item-aligned opens and closes had zero setups and unmounts. First-open binding and setup counts match for shallow and deep rows. The first fit still trims prefetched rows and the deep row still uses more allocations. Issue 703 records the opening-frame unmounts for LIST-ALIGN.

Issue 700 records the remaining D255 edge-clamp gap for LIST-ALIGN. With a trigger at the top of the window, the row 9,000 label spans y=10–30 and the up overlay spans y=15–39. The repro failed plain and cold and is ignored with the issue number. `Positioning::Over` needs an overlay inset for the final clamp.

### Changed files

- `crates/primitives/src/select.rs`
- `crates/shadcn/src/select.rs`
- `crates/shadcn/tests/slice_measure.rs`
- `docs/api/primitives.txt`
- `docs/issues.tsv` through guard
- `docs/m10/handoff-select-align.md`

## r2 report

- ItemAligned resolves the alignment part from the selected key on each open. The regression first moves to End, confirms the selected row left the mounted window, then checks that its label lines up with the trigger on the first frame after reopening. Before the fix, the label centre was at y=234 and the trigger centre was at y=118 in the plain run. The cold referee also failed.
- Typeahead, ArrowUp/Down and PageUp/Down use the viewport area left after the visible ItemAligned overlays. Popper uses the viewport left by its in-flow buttons. Select rechecks the highlighted row after the buttons settle, since a newly visible in-flow button can shrink the viewport during a jump. The plain regression found Zebra's label under the down button in both modes before the fix. Both cold regressions also failed.
- Popper uses the same conditionally mounted, in-flow buttons as SELECT-WINDOW r2. The first-open budget test failed plain and cold at 492 bindings with a disabled prefix and 493 with a far selection. Restoring the in-flow layout recovered all 18 bindings in each case at 1,000 and 10,000 options.
- The ItemAligned hover repro is ignored under issue 708 (LIST-ALIGN-EDGE). The existing top-edge clamp repro remains ignored under issue 700. Issue 703 tracks the first-fit row unmounts. Issue 709 records a cold mismatch in the engine's `scroll_to_row_bottom`. Select uses an explicit row-relative anchor for keyboard reveal.

### Verification

| Filtered target | Plain passed | Cold passed |
| --- | ---: | ---: |
| shadcn Select units | 18 | 18 |
| shadcn `slice_measure` Select scenarios | 4 | 4 |
| primitives `select_lists` Select cases | 26 | 26 |
| shadcn `slice` Select cases | 8 | 8 |
| **Total** | **56** | **56** |

All four filtered release `slice_measure` cases passed. Counts below are identical at 1,000 and 10,000 options.

| Popper first-open case | r1 availability / value reads / bindings | r2 availability / value reads / bindings |
| --- | ---: | ---: |
| Disabled prefix | 107 / 115 / 492 | 104 / 113 / 474 |
| Far selection | 107 / 115 / 493 | 104 / 113 / 475 |

Warm opens and closes use 3 bindings each in both modes. Option mounting uses 537 bindings at both sizes. These operations have zero setups. Popper warm close unmounts the visible scroll button once, back to the SELECT-WINDOW scoreboard baseline after r1's zero. Warm opens, ItemAligned warm closes, and option mounting have zero unmounts. ItemAligned first opens still have 9 bindings and zero setups at shallow and deep rows, with 34 unmounts at row 0 and 32 at rows 900 and 9,000 (issue 703).

The Select-only Vega verdict passed at 100/100 with zero pixel difference for SelectDemo, SelectMultipleDemo and SelectScrollable.

Scoped `tools/check.sh` passed, including workspace compilation, the motion referee, API snapshots, doctests, formatting, strict Clippy and scoreboard ratchets. The scoreboard emitted its non-failing shared engine-debt warning.

### Changed files

- `crates/primitives/src/select.rs`
- `crates/shadcn/src/select.rs`
- `crates/shadcn/tests/slice_measure.rs`
- `docs/api/primitives.txt`
- `docs/issues.tsv` via guard (issue 709 is already in the shared history)
- `docs/m10/handoff-select-align.md`
