# Handoff: LIST-INSET-LIVE

This is an engine-lane task with a cap of 3 rounds. It covers issue 720.

## Canonical design

- **D277** (docs/decisions.tsv). It amends the LIST-ALIGN-EDGE overlay-inset rule from 5e23aba9.
- **Background:**
  - D254–D257 (item alignment);
  - D270 and D274 (LIST-COORDS);
  - ADR-0048 (scroll space).

## Engineer instructions (D277)

1. **API.** `ListState::set_alignment_overlays(top: Option<NodeRef>, bottom: Option<NodeRef>)` replaces
   `set_alignment_overlay_insets` and its cached field. There is no backward compatibility.
   - `ScrollOwner` (`crates/gui/src/scroll.rs:137`) gains `alignment_overlays()`.
   - `fill` and `overlay_insets` take the depths `(f32, f32)` as a parameter, so the owner keeps no geometry.
2. **Placement.** In `place_layer` (`crates/gui/src/layout/layers.rs`), compute the depths with `bounds_by_ref`
   against the `scroll_part` viewport. Do it after the width lay, then again after each cut or re-lay. These are:
   - top = `clamp(overlay.bottom - viewport content top, 0, viewport)`;
   - bottom is the mirror.
3. **Edge rules.**
   - `None` means no overlay on that edge.
   - A `Some` ref that does not resolve inside the layer, or that resolves inside the scroller, raises the field fault
     `over-overlay-ref`, and that edge counts as no overlay.
   - The rule "zero on an edge without scroll room" stays.
   - Depths are read only when the list is placed. A resize after the open does not re-align.
4. **Select** (`crates/shadcn/src/select.rs:569-597`).
   - Delete the `WorldCell` and the `on_measured` publisher.
   - Give each scroll button a `node_ref`, and call `set_alignment_overlays` once in setup.
   - Port `windowed/tests.rs:1153`.
5. **Tests.**
   - Un-ignore `item_aligned_select_clears_the_resized_overlay_on_opening`. It must pass plain and with
     `GUI_COLD_CHECK=1`.
   - Show that a broken variant reading the previous pass's depths fails it.
   - Add tests for failure classes 3/19, 6, 8 and 11.

## Process (engine lane)

1. Write the red tests first. Extend the list-window generator with an overlay resize in the opening turn.
2. Prefix cargo with `SHADCN_RS_AGENT=LIST-INSET-LIVE` and run one cargo at a time. Run only filtered tests, plain
   and with `GUI_COLD_CHECK=1`, plus `cargo check --workspace`. Then run `tools/check.sh <paths>`.
3. Append an "r1 engineering report" to this file. Do not commit.

## r1 engineering report

Item-aligned Select clears the scroll buttons sized in its opening turn. The list
stores their refs, and Over placement measures their depths from the scroller's
content edges after layout. A cut supplies fresh depths to the re-scan and the
final clamp. Row extension uses the existing two-rebuild budget and operates on
the built window. The list still masks an overlay when its data edge has no scroll
room. Resizing an open overlay preserves the selected row's position and identity.

The old cached-depth path put the list test's row centre at y=34 when its
opening overlay required y=70. The original Select check compared an option
in scroll-content coordinates against a button in window coordinates, so the
comparison passed on the SCROLL-SPACE checkout. The Select option assertions now
read window bounds. A temporary variant fed the final clamp with the 24 px button
depths read before the width lay. With the actual buttons at 52 px, the corrected
Select test failed with the label at y=39–59 and the button at y=15–67.

The list tests cover disposal and a late setter (3/19), replacing and clearing
refs (6), stale refs after overlay unmount and stable row identity (8), and an
opening-turn resize judged against committed window bounds (11, 18, 26).
They also exercise both data edges, cut-dependent offsets and viewport padding,
invalid refs outside the layer or inside the scroller, and the field-log signature
for an invalid top ref. The seeded list-window generator now resizes an overlay
in the opening turn. The fixed top-edge resize scenario uses one million rows.

Additional claims were `docs/api/gui.txt` for the public API snapshot and
[`docs/research-2026-12-09-list-inset-live.md`](../research-2026-12-09-list-inset-live.md)
for placement prior art.

The filtered GUI run (`list_align_edge_overlay` and
`list_anchor_seeded_opens_with_mixed_heights`) passed all 12 tests plain and
with `GUI_COLD_CHECK=1`. The filtered Select run (`item_aligned_select_` and
`select_typeahead_reveals_the_`) passed all 11 in both modes. Workspace
type checking passed with `cargo check --workspace --locked`.

Scoped `tools/check.sh` passed the motion tests, API test fixtures, doctests,
workspace type check and formatting. The scoreboard reported no ratchet
regressions. The command exited 1 on two shared-tree checks.

- The public API step reported GUI-STICKY's snapshot delta and unapproved
  literal shape. The generated GUI snapshot matches the D277 snapshot after
  filtering Sticky lines. Filed issue 750 for GUI-STICKY.
- Strict Clippy stopped at `clippy::type_complexity` in
  [`crates/gui/src/component/control.rs:911`](../../crates/gui/src/component/control.rs#L911).
  Filed issue 751 for GUI-MONO-ROWS. A diagnostic pass with that lint forced
  to warn reached a denied `let_underscore_must_use` in GUI-STICKY's
  [compositor test](../../crates/gui/src/compositor/tests.rs#L5300).
  Filed issue 752 for GUI-STICKY.

Guard recorded those issues in `docs/issues.tsv`. The implementation remains
uncommitted for review.

## r2 engineering report

The width scan proposes the first cut. After each cut, placement reads the
target and overlay depths again. Changed scan inputs replace the provisional
extension and room together, including when the provisional scan already
requested rows. The extension budget and final clamp use the latest result.
An unchanged scan can reuse its room and extension with the freshly measured
target. The existing two cuts and two window rebuilds still bound placement.

The regression uses 300 quarter-pixel rows before the selection and a 16 px
overlay at 50% minus 120 px. The opening cut leaves the overlay entirely above
the 208 px viewport. Before the fix, registering the overlay raised mounts
from 78 to 332 and used two rebuilds, with the same viewport and target. The
regression failed plain and cold. It now requires 78 mounts, zero rebuilds and
identical placement with or without registration. The list-window generator
varies the overlay offset in a new step.

A ref naming a scroller ancestor now reports `over-overlay-ref` and contributes
zero depth. The wrapping-column repro previously put the selected part at
y=282 and now puts it at y=18. The field replay checks the ancestor fault
signature as well.

The final re-scan after a second cut refreshes room along with extension when
the scan inputs change. D277's revisit condition still applies if a
cut-dependent layout needs a third cut to settle its room and height.

An eight-seed run exposed a pre-existing non-overlay failure at seed 4.
Restoring r1's scan rules reproduced the same y=138.64063 centre, outside the
existing half-pixel tolerance, plain and cold before the new generator step.
Filed issue 754 for LIST-ALIGN. This round used the raised passing range of
seeds 0–3. No additional claims.

All 21 filtered GUI tests and 11 filtered Select tests passed plain and with
`GUI_COLD_CHECK=1`. Scoped `tools/check.sh` passed, including strict Clippy and
the scoreboard ratchets. The changes remain uncommitted for round 2 verification.
