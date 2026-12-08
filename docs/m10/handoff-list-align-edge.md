# Handoff: LIST-ALIGN-EDGE

This is an engine-lane task with a cap of 3 rounds. It covers issues 700, 703, 708 and 709. Read their full text
with `python3 .claude/guard/guard.py issues LIST-ALIGN-EDGE`.

## Canonical design

The design is D254 to D257, written up in two handoffs:

- docs/m10/handoff-list-anchor.md: "681 placement design" and "681 bounded alignment";
- docs/m10/handoff-list-align.md: "D256 amendment (D257)".

The engine base is in commits ee70c450 and 6c55c9c8. The Select port (SELECT-ALIGN) runs in parallel in primitives
and shadcn. Do not edit those crates.

## Rules for each issue

- **708: a scroll after alignment supersedes it.** Any reader or programmatic scroll ends the "aligned" state.
  Programmatic scrolls include `scroll_to_fraction`, `scroll_by`, `scroll_to_row`, `scroll_to_row_bottom` and wheel.
  The list must then use the new anchor and offset, never the old aligned offset.
- **709: one canonical anchor for `scroll_to_row_bottom`.** The request must fold its offset into the anchor before
  it is cleared, the same way the centring branch does. Live and cold must then agree. Add an engine-local cold repro
  that uses the public API.
- **703: the first open keeps the window it already built.** Opening must not dispose of rows it prepared for the
  open (the dormant window around k). When `scroll_to_row_centred` targets a window that the prepared one already
  covers, keep it. Otherwise retain the outgoing rows through the opening frame. The opening frame must show
  0 unmounts at row 0, 900 and 9000. Window work must stay bounded: no more than one viewport plus the margin per
  side.
- **700: overlay-aware edge clamp.** `Positioning::Over` takes a small engine input: the insets of the viewport
  overlays (top and bottom). Only the final edge clamp uses them, so the part is never hidden under a visible
  overlay.
  - The room and branch decision and the chrome must not depend on whether the overlay is visible (D255).
  - Keep the API minimal, for example an `overlay_insets` field on the Over request, or something the owner reports.
  - Choose the simplest design that meets the rule and document it in your report. Do not stop for a design
    decision unless the rule is impossible to meet.

## Process

1. Write the red tests first. Use the repros named in each issue, plus an engine-only repro for each issue, because
   the Select repros live in shadcn.
2. Extend the "open at random k" generator with these:
   - a reader scroll after the open;
   - a `scroll_to_row_bottom` jump;
   - prepared windows;
   - overlay insets.
3. Run every cargo command with `SHADCN_RS_AGENT=LIST-ALIGN-EDGE`. Run filtered tests only, both plain and with
   `GUI_COLD_CHECK=1`, then `tools/check.sh <paths>`.
4. Append an "r1 engineering report" to this file. Do not commit.

## r1 engineering report

The first presented frame keeps the selected part visible and keeps prepared
row identities. The next scroll takes over from that placement. `ListState`
owns both the viewport anchor and the retained rows. The workload is a popup
over a virtual list of 1,000 or 10,000 options with the same viewport at the
start and deep in the list. A remount during open, a scroll that restores the
opening offset, or a change to the layer box when only overlay depth changes
would disprove the implementation.

The prior-art basis is [LIST-ANCHOR research](../research-2026-12-07-list-anchor.md).
Reka derives vertical branch and shape from content room
(`references/reka-ui/packages/core/src/Select/SelectItemAlignedPosition.vue:132-185`)
and repositions after an in-flow button mounts (`:211-217`). D255 uses
overlays and fixes the layer box before adjusting the scroll target. Flutter
corrects the scroll offset when the laid-out children cannot reach the old
anchor (`references/flutter/packages/flutter/lib/src/rendering/sliver_list.dart:135-167`).
Here the existing list-owner hook commits the measured request before
reporting the layout to its caller.

- **708.** Reader motion and explicit jumps release the aligned offset.
  The room saved at open still gives placement the same layer geometry.
- **709.** Window planning and request settlement share the conversion from
  a bottom or centred request to a row-relative offset. The layout hook
  reports the committed anchor before any subsequent layout can replace it.
- **703.** A prepared window that covers the new request stays in use.
  Otherwise the existing keyed list keeps the outgoing prepared rows as
  off-window pins, without building the gap. A later scroll releases those
  pins. The disjoint engine case committed 37 new rows and zero unmounts in
  the opening frame.
- **700.** `ListState::set_alignment_overlay_insets(top, bottom)` takes
  logical distances inward from the scroll viewport's border box. Set them
  before opening. `Positioning::Over` uses a depth only when the aligned
  viewport has scroll room toward that edge. The input feeds only the final
  target passed to the owner, after the room scan, branch and cut. It creates
  no extra scan or pass. SELECT-INSET owns supplying Select's overlay
  dimensions.

The engine regressions were red before implementation. The first
`scroll_to_fraction` left the part stationary. The bottom jump's first
layout hook reported 216000 instead of 215768. The disjoint opening
unmounted 37 prepared rows. The top-overlay case reported part centre y=18
instead of y=42. The unchanged Select hover and overlay tests also
reproduced. The overlay repro put the label at y=10–30 under the button at
y=15–39.

The unpadded overlay case also rejected an intermediate implementation
that inferred button visibility from saturated room. The scan can stop at
zero need with more rows above the target. The final clamp reads the
measured window-local scroll range plus the extents outside that window.

The seeded opening generator now varies preparation, wheel displacement,
bottom offsets and overlay depths. Its room referee still sums the input
heights directly and compares the presented viewport. Wheel and bottom
assertions use presented part coordinates. The existing deliberately
realigning variant exercises the cold referee after a reader scroll.
Coverage includes failure classes 2 and 26 (settled anchor observed from
the callback), 6 and 9 (requests in program order), 7 and 8 (dormant layers
and retained keys), 11 and 12 (cold comparison), and 13 and 28 (bounded
opening and a red unmount count). The remaining classes concern mechanisms
outside this change.

The release Select slice measured initial unmounts of 34, 32, 34 and 32
at (1,000, 0), (1,000, 900), (10,000, 0) and (10,000, 9000). All four
are now zero. First-open bindings and setups stayed at 9 and 0. Warm
open/close stayed at 3 bindings and warm opens at zero unmounts.

The original Select hover repro and typeahead scenario pass plain and cold.
SELECT-ALIGN landed in `92662a7f`. SELECT-INSET owns the Select call to
`set_alignment_overlay_insets` and the shadcn overlay repro. That port starts
after LIST-ALIGN-EDGE passes review and commits, so it can use the reviewed
API. The engine-only overlay repro supplies both insets and checks both
edges and the unchanged layer box.

Final engine verification passed five filtered tests in each mode, plain and
`GUI_COLD_CHECK=1`. The filters were `list_align_edge_` and
`list_anchor_seeded_opens_with_mixed_heights`. The existing reader-scroll
cancellation and deliberate realignment referee scenarios also passed in
both modes during the round.

The scoped `tools/check.sh` passed the motion, API, doctest, formatting
and strict GUI Clippy checks. Its workspace compilation step reported
errors in concurrent Chatcn work, filed under CHATCN-B36 and CHATCN-B38
as issues 714 and 715.

## r2 engineering report

The engine repro with 300 preceding rows of 0.25 px failed before the
fix. The part centre was at y=27.5 and needed to reach y=42 to clear a
24 px top overlay. The oversized top inset put the centre at y=626 in
a viewport spanning y=10–290. GUI-INTRINSIC's in-progress
`width_rounds_up` change blocked the cold red run with E0027 in
`layout/leaf.rs`. That build error cleared before verification.

The original D255 scan still supplies the room and branch inputs. When
that measured room falls short of an inset target, a separate scan asks
for enough rows to reach the target. It spends at most the available
viewport plus the inset depth, with the depth capped at one viewport,
and counts every row as at least 1 px. Each pass takes the larger of the
two extension requests on each side. The two reserved extensions still
suffice. The extra room stays out of the layer box calculation.

The final target keeps the whole part inside the scroll viewport when
it fits. The top inset takes priority if the two insets conflict.
Nonfinite insets are omitted. Tests cover the subpixel prefix and suffix,
finite oversized insets at either edge, conflicting insets, infinity
and NaN. The seeded opening generator varies the subpixel prefix and
oversized insets. The overlay scenarios assert that the layer box is
independent of the insets, with zero opening unmounts and no budget fault.

All nine filtered engine tests passed plain and with `GUI_COLD_CHECK=1`.
The filters included the r1 regressions for 703, 708 and 709, the seeded
opening generator, and the existing round-cap fault control.

The scoped `tools/check.sh` passed motion checks, public API checks,
doctests, workspace compilation, formatting and scoreboard ratchets.
It exited 1 because strict GUI Clippy flagged
`clippy::arithmetic_side_effects` at `layout/engine/sizing.rs:97` in
the concurrent GUI-INTRINSIC changes. Filed as issue 718.
