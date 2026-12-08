# Handoff: SCROLL-SPACE

This is an engine-lane task with a cap of 3 rounds. It covers issue 730. It starts after LIST-COORDS commits, and it
blocks RELEASE.

## Canonical design

- **ADR-0048** (`docs/adr/0048-boxes-under-a-scroller-stay-in-its-content-space.md`, D272).
  - Boxes under a scroller stay in its content space.
  - The offset lives only on the scroller's scroll entry and on its content transform's `scroll` field.
  - The render thread resolves the on-screen offsets on commit apply.
  - Pointer hits, AccessKit, anchors, the caret and sticky read through that transform.
  - `Frame::to_window` is the single UI-side conversion.
- **Earlier decisions:** D270 split this out of LIST-COORDS, and D271 moved D267(c) here.
- **D273** gives the performance-dx-lead's conditions, which are acceptance criteria. All gates are FRAME_EXACT, with
  accessibility on.

## D273 gates

1. `wheel_in_window_visible`, `wheel_plain` and `wheel_nested_outer` must give:
   - `placed` == 1, `offset_writes` == 1, `access_sent` == 1, `rebases` == 0;
   - `prop_writes` == 1 with the thumb hidden (a thumb-shown case gives 2);
   - `chunks_recorded` == 0, `table_walks` == 0, `interest_moves` == 0.
2. `scroll_through_plain`: `interest_moves` <= ceil(travel/4000) + 1, and `placed` == 1 per step.
3. `wheel_anchored_popover`: `anchored_placed` equals the layer subtree size when the anchor's scroller moved, and 0
   otherwise. The one-commit lag is ungated.
4. `resolve_visits` is EXACT. It equals the transform entries in the moved scroller's subtree, found through the
   children index. It matches at 1e3 and 1e6 rows. A `wheel_plain_10k` case stays at or below the entries inside the
   interest band. `totals()` (`compose.rs:296`) must not run on commit apply.
5. `resolve_us` is recorded with a target of 0.5 ms or less at 1e4 entries. A miss, or a rise above 20%, is filed.

## Process (engine lane)

1. Use the ADR's peer section, adding to it in `docs/research-2026-12-09-scroll-space.md` if needed.
2. Write red failure-class tests first, for the classes the ADR lists. Extend the layout and list-window generators
   with scroll steps, including nested scrollers, so that every step matches a cold rebuild through both referees.
3. Prefix cargo with `SHADCN_RS_AGENT=SCROLL-SPACE`. Run only filtered tests, plain and with `GUI_COLD_CHECK=1`. Then
   run `tools/check.sh <paths>`.
4. Append an "r1 engineering report" to this file. Do not commit.
