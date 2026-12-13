# SELECT-OPEN-ALLOC handoff (#1134)

Engine lane, cap 3. Owner of the budget: performance-dx-lead (D114, D443 style budgets).

## Goal
An item-aligned Select that opens for the first time in release, with 1k and 10k rows, costs at most 2029 and 2027
frame allocations: 5% above the 1933 and 1931 measured before L2F-BASELINE. The alternative is that
performance-dx-lead explicitly accepts each remaining cost, with that cost attributed to a site.
`setups`, `unmounts` and `bindings` stay at their current counts. The current count is 9 bindings.

## Starting point (docs/m10/list-alloc-slug-handoff.md:19, :66)
- At e1d9451f, the first-option release Select costs 2,344 frame allocations at 1k rows and 2,342 at 10k.
- A first-open DHAT trace at 1k found 2,292 to 2,300 allocations on the fixture thread, outside the headless commit.
  These are the sites, by total cost (not by change since any earlier commit):
  - TextSystem::shape: 526
  - Painter::blank: 246
  - break_fit: 234
  - piece_as: 179
  - properties: 174
  - draw_with_marks: 167
  - break_piece: 130
  - ListState::plan option keys: 109
  - collect_row_roles: 59
  - Union::edit: 18

## Round 1

The release fixture at `dd146806` opens a fresh item-aligned Select at row zero after settling it closed. At 1,000 options the measured UI frame went from **2,344 to 1,879** allocations. At 10,000 it went from **2,342 to 1,877**. Each size has 150 allocations of headroom and ran nine bindings with zero setups or unmounts. The test checks the presented layer opened and enforces the release ceilings. The existing slice harness in `tools/measures.txt:5` picks up both `SLICE-MEASURE select first-open budget` cases.

### Why the frame allocates

DHAT profiled the 1k fixture from immediately before the opening frame. Grouping fixture-thread stacks outside headless commit by their nearest GUI function gives 2,365 allocations before and 1,900 after. This interval also contains the frame report. The uninstrumented UI frame counter above is the budget. Both intervals fell by exactly 465. The local profiles are `docs/m10/select-open-{before,after}.output`.

| First-open site | Before → after | Frequency and origin |
|---|---:|---|
| Text style properties | 174 → 0 | Three temporary vectors per newly shaped label across 58 shapes. The original shaper dates to `61dfc5f2`. Parley resolves each property immediately, so the text system can reuse its family-name buffer and borrow the property arrays. |
| Shaping and piece creation | 526 → 526 and 179 → 179 | Per newly shaped text piece. Parley builds glyph and run storage. The GUI keeps the shaped text and layout and grows its piece cache as needed. `TextSystem::shape` dates to `61dfc5f2` and `piece_as` to `a3478f99`. |
| Line breaking | 234 → 234 and 130 → 130 | `break_fit` builds per-line state and metrics. `break_piece` stores the width-dependent result. The fixture measures its newly visible labels on open. The current fit path includes `dd695dfe`; width breaking dates to `61dfc5f2`. |
| Paint recording | blank 246 → 128, glyph drawing 167 → 1, chunk 66 → 64, fill/box/content 5 → 0 | Per recorded chunk. A previous zero-item recording predicted a zero-capacity destination (`a3478f99`). New glyphs grew the vector as they were appended. Previously empty chunks now record in painter scratch. A still-empty chunk keeps its immutable display when the attribution site matches. Others take room for the actual item count. |
| List window and row roles | plan 109 → 109 and roles 59 → 59 | One window-key vector plus 108 allocations constructing 54 option values in the fixture. Role traversal scales with built rows. `8ebd2053` windowed the Select and `92662a7f` put item alignment on its opening frame. Row-role collection dates to `e6930963`. |
| Retained layout | jobs 108 → 108, preliminary stack 38 → 38, typed run 30 → 30, block 21 → 21, overflow union 18 → 18 | Per visited node, layout job or changed child during placement. Jobs date to `61dfc5f2`; overflow maintenance to `1b473264`. |

The recorded SCROLL-OUTPUTS measurement also included L2F-BASELINE work. The historical records leave the introducing commit unresolved. The site counts and independent reversals above attribute this round's savings on the current tree.

### Verification

| Release implementation | 1k / 10k frame allocations | Result plain and with `GUI_COLD_CHECK=1` |
|---|---:|---|
| Original tree, new budget test | 2,344 / 2,342 | Both sizes over budget |
| Restore owned text-property vectors only | 2,053 / 2,051 | Both sizes over budget |
| Restore direct recording into a predicted empty display only | 2,170 / 2,168 | Both sizes over budget |
| Both fixes | 1,879 / 1,877 | Pass |

The existing aligned open/close scenario also exercises selection at rows 900 and 9,000. Both deep openings took 1,892 allocations, nine bindings and zero setups or unmounts. Warm open and close ran three bindings each. The seeded text generator now varies the fallback list between a paragraph and its styled runs while judging grapheme cuts and rendered glyphs.

The first-open fixture also passed in debug with the cold rebuild active. The rebuild contributed to the debug frame totals of 19,979 and 37,982. Both size cases still presented an open layer with nine bindings and zero setups or unmounts. The allocation ceilings apply to release.

All three contract tests passed plain and with `GUI_COLD_CHECK=1`. Scoped `tools/check.sh` passed, including clippy on both touched crates and the scoreboard ratchets. Guard issue #1134 is resolved.

Merge paths: `crates/gui/src/text/mod.rs`, `crates/gui/src/text/tests/cluster.rs`, `crates/gui/src/paint.rs`, `crates/shadcn/tests/slice_measure.rs`, `docs/research-2026-12-13-select-open-alloc.md`, `docs/m10/select-open-alloc-handoff.md`

contract-tests: slice_select_first_open_allocations, slice_item_aligned_select_open_close, a_cut_never_falls_inside_a_grapheme_a_style_run_splits

## r2

The painter takes the input out of the retained chunk before recording. It reuses the input's existing buffers and installs the candidate input and display together after drawing returns. If a picture panics, its partial recording drops and the old display has no matching input. The painter marks its target current only after a successful frame, so an ordinary retry rebuilds from the frame even when the failed attempt consumed the change log.

The family-name buffer now uses the text system's existing scratch policy. Each use clears the previous family and records the peak stack length. At frame end an oversized buffer shrinks after eight frames of low use. The recovery test runs in its own integration binary to isolate process-wide live bytes.

| Font names in pulse | r1 live bytes after 64 ordinary frames | r2 live bytes after 64 ordinary frames |
|---|---:|---:|
| 1 (warm control) | 591,030 | 591,030 |
| 2,048 | 689,238 | 590,934 |
| 32,768 | 2,163,798 | 590,934 |
| 1 (recovery) | 2,163,798 | 591,030 |

The two picture tests start with an empty picture on white. Its replacement appends a black rectangle and panics once. On r1, the ordinary retry left the center pixel white, the cold referee saw one chunk against two, and the forced resend produced zero black rectangles against one in a fresh recording. With the fix, the center pixel is opaque black and the forced resend agrees with the fresh painter.

The cluster generator now exercises Geist Mono in a run over Inter. A seeded ASCII probe swaps the paragraph and run families and compares the run's advance with the same face shaped alone in a fresh text system. Seed 1 measured 108.5625 px instead of 153.60938 px when the family scratch retained its previous contents.

Release first-open allocations stayed at **1,879 / 1,877** for 1k / 10k rows, plain and with `GUI_COLD_CHECK=1`. Both ran nine bindings and zero setups or unmounts. Deep openings remained at 1,892 allocations. The debug first-open test also passed with the cold rebuild active.

Four deliberate reversals were run plain and cold. Publishing the candidate input before drawing made both picture tests fail. Marking the frame target current before drawing, while keeping chunk publication correct, independently made the ordinary retry fail. Removing the family buffer's end-of-frame trim reproduced all four r1 heap readings. Skipping its clear caused the seeded advance comparison to fail.

All six contract tests passed plain and with `GUI_COLD_CHECK=1`. The final scoped `tools/check.sh` exited 1 at the public API snapshot. The workspace build, formatting, clippy on both crates, and scoreboard ratchets passed. The snapshot reports IMA-EDGE's new `saturated: u32` at three public paths: `gui::inspect::LayoutStats`, `gui::layout::Stats`, and `gui::layout::engine::Stats`. Running `tools/public_api.py` separately reproduced the same three additions. IMA-EDGE owns guard issue #1152 for the snapshot.

Merge paths: `crates/gui/src/paint.rs`, `crates/gui/src/text/mod.rs`, `crates/gui/src/text/tests/cluster.rs`, `crates/gui/tests/font_family_heap.rs`, `crates/shadcn/tests/slice_measure.rs`, `docs/research-2026-12-13-select-open-alloc.md`, `docs/m10/select-open-alloc-handoff.md`

contract-tests: recovered_picture_frame_shows_black_at_center, retry_after_picture_panic_matches_fresh_recording, one_large_family_stack_is_reclaimed_after_64_normal_frames, a_cut_never_falls_inside_a_grapheme_a_style_run_splits, slice_select_first_open_allocations, slice_item_aligned_select_open_close
