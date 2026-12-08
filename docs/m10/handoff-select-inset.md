# Handoff: SELECT-INSET

This is a port-lane task with a cap of 2 rounds. It covers issues 700 and 708, the Select half. The engine half
landed in 5e23aba9 (LIST-ALIGN-EDGE). The canonical rule is LIST-ALIGN-EDGE's (docs/m10/handoff-list-align-edge.md,
which applies D254 through D257). An inset is the overlay depth that the aligned part must stay clear of. The
final target is clamped into the viewport, and the top inset wins when the two conflict. Any scroll after the
alignment supersedes it.

## Work

1. In `crates/shadcn/src/select.rs`, the item-aligned Select calls
   `ListState::set_alignment_overlay_insets(top, bottom)` with the depths of its scroll-up and scroll-down
   button overlays.
   - Use the real laid-out depths (the button heights), not a constant guessed from CSS.
   - When a button is hidden, its inset is 0.
2. Un-ignore the two tests at `select.rs`, around line 2038 (issue 708) and line 2053 (issue 700):
   - `item_aligned_select_keeps_the_anchor_clear_of_the_top_scroll_overlay`;
   - the hover auto-scroll test.

   Both must pass plain and with `GUI_COLD_CHECK=1`.
3. Do not change gui. If something in the engine blocks you, stop and file it with
   `python3 .claude/guard/guard.py issue`.
4. Prefix cargo with `SHADCN_RS_AGENT=SELECT-INSET`. Run only the filtered select tests. Then run
   `tools/check.sh crates/shadcn/src/select.rs`.
5. Append an "r1 engineering report" to this file. Do not commit.

## r1 engineering report

ItemAligned Select reports the laid-out heights of its two scroll buttons to
`ListState::set_alignment_overlay_insets`. Dormant overlays are measured
before opening. The final alignment clamp uses a zero inset at an edge
without scroll room.

Before wiring the heights, the top-edge test placed the option label at
y=10–30 and the up button at y=15–39. Hover auto-scroll already passed with
the engine fix. Both regressions are now enabled. A new bottom-edge test
checks that the selected label clears the down button on the opening frame.

All 21 filtered Select tests passed plain and with `GUI_COLD_CHECK=1`,
with zero ignored. Scoped `tools/check.sh` passed the motion checks, API
snapshots, doctests, workspace compilation, formatting and scoreboard
ratchets. It exited 1 because strict Clippy found unused FRAME-SLOT code in
`crates/gui/src/layout/identity.rs`. Filed issue 719 for FRAME-SLOT.

Changed `crates/shadcn/src/select.rs` and this handoff. Issue 719 was recorded
in `docs/issues.tsv` through guard.

## r2 engineering report

The new regression changes the popup's `icon_size` from 16 to 44 and opens
ItemAligned Select in the same turn. With row 9000 selected and the trigger
at the top, both plain and cold runs put the opening-frame label at y=39–59
under the up button at y=15–67. The test is ignored under issue 720.

The chevron gets its size from the resolved `ContentStyle`, which can
inherit from any ancestor. Select's `on_measured` callback sees the new
52 px depth after `place_layer` has already used the cached 24 px depth.
Filed issue 720 for LIST-ALIGN-EDGE. The proposed contract lets Select
register the two overlay `NodeRef`s so the engine can read their laid-out
depths in the same placement pass for inset-room planning and the final
clamp. Edges without scroll room still contribute zero.

The filtered Select run passed 21 tests with one ignored in each mode,
plain and `GUI_COLD_CHECK=1`. Scoped `tools/check.sh crates/shadcn/src/select.rs`
passed, including workspace compilation, strict Clippy and the scoreboard
ratchets. The scoreboard emitted its non-failing shared engine-debt warning.
