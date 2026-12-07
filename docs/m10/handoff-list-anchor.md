# Handoff: LIST-ANCHOR

This is an engine-lane task with a cap of 3 rounds. It covers issues 676, 680 and 681, and it unblocks SELECT-WINDOW
(D253).

## Canonical design

The canonical design is **D253** with docs/m10/design-2026-12-07-select-window.md for the Select contract. For issue
681, the canonical design is the "681 placement design" section below, which the architect writes before the engineer
starts on 681.

## Issues

### 676: a splice above the viewport during a gesture jumps one row

- **Bug:** a splice above the viewport moves the anchor from 500 to 499 (virtual_list.rs, `splice`). Layout then picks
  500 again (anchor selection), and the visible row lands at −36 px instead of −12 px.
- **Status:** this predates the task. The unpinned control fails the same way.
- **Rule:** the anchor stays on the same item identity across a splice, and its screen offset is preserved exactly.
  Layout must not re-pick the anchor from stale geometry after a splice moved it.

### 680: set size and rank are not recomputed when a dormant list wakes

- **Bug:** a dormant `virtual_each_in` wakes, and the virtual wrapper keeps the ListItem role and rank it was given
  while dormant. The result is that `size_of_set` is None on the active descendant.
- **Repro:** `cargo test -p shadcn --lib a_large_select_reveals_unmounted_options_and_tells_the_whole_set`. It is
  `#[ignore]`d in the tree by SELECT-WINDOW, so run it with `--ignored`.
- **Rule:** waking re-resolves row roles, set size and rank (layout/write.rs `resolve_row_roles`), without rebinding
  or remounting any item. Set size and rank count the full n, not the window.

### 681: item-aligned placement misses row 9000

- **Bug:** at row 9000 the trigger centre lands at y=138 while the label centre lands at y=96.
- **Repro:** `cargo test -p shadcn --lib item_aligned_select_lines_up_row_nine_thousand`, also `#[ignore]`d.
- **Cause:** `Positioning::Over` (placement.rs, layout/layers.rs) reads the row's unscrolled bounds and writes the
  scroll handle. ListState also owns that handle and rebases it, so the two writers race. GUI reports "scroll layout
  written during layout after layout read it".
- **Next step:** this needs a coordinated placement design (see below) before any fix.

## 681 placement design

Architect, 2026-12-08, **D254**. This section supersedes the item-aligned sentences of D253 §1: Select no longer
places the list a second time with `offset_of`.

**Rule.** There is one writer. When a scroll handle has a virtual owner (`ListState`), only that owner moves its
offset. `Positioning::Over` keeps the Radix geometry (`SelectItemAlignedPosition.vue:132-185`: the item's middle on
the trigger's middle, clamped to the window, with `scrollTop = contentTopToItemMiddle - topEdgeToTriggerMiddle`).
For an owned list it does not write a pixel offset. Instead it asks the owner to put "row k's part centre at y in
the viewport". The owner turns that into its own currency, an `Anchor { row: k, offset }`, and writes the anchor
and the window-local offset together in one write, as an assignment (`Move::Jump`, ADR-0032 I5). Radix can read
`offsetTop` because every item is mounted. We ask the owner for the same quantity, because only the owner knows
it. Estimates above row k never move row k on screen. They only decide whether the alignment clamps, and that
decision is made from measured rows wherever a clamp is possible (see the failure cases).

**Sequence, in one layout pass with two measures.**
1. Open, before the first render: in item-aligned mode Select calls `list.scroll_to_row_centred(k)`, where k is
   the selected row and is already pinned by `active_from`. The first window is built around row k, with the
   prefetch margin above and below it.
2. Measure 1 (`place_layer`, natural size). Over asks the owner for `room(part)`, which gives the content from
   the list top to the part, and from the part to the list end.
3. `placement::over` runs on that room, in `f64` where it spans the list, and gives the origin, the cut height and
   the part's target y.
4. Measure 2 (cut height, min width). Over calls `align(part, y)`. The owner reads row k and the part's position
   inside the row from the measure-2 layout, so a width change between the two measures is absorbed.
5. The list's `laid_out` then finds the request placed. The aligned viewport top moves less than half a viewport
   plus half a row from the centred one, because the part is shown whole. `scroll_to_row_centred` builds the open
   window with the prefetch margin plus one row height on each side. `compute_at` keeps a window that covers the
   need with half the margin, so the window does not move: no row is mounted or unmounted and no extra pass is
   needed.
6. Owner hooks of scroll handles inside a layer run after `place_layer` returns, not inside `lay()`. That ordering
   is what removes "scroll layout written during layout after layout read it".

**API (gui-internal except one method).**
```rust
// scroll.rs: one owner per handle; ListState registers itself when it is created.
pub(crate) trait ScrollOwner { fn room(&self, part: PartAt) -> Option<Room>; fn align(&self, part: PartAt, y: f32); }
pub(crate) struct Room { pub above: f64, pub below: f64, pub exact: bool } // part = (container child index, in-row y, height)
// virtual_list.rs, public:
pub fn scroll_to_row_centred(&self, row: u64)
```

**Who owns what.**
- `scroll.rs`: the owner slot. A write by a non-owner to an owned handle is a fault that names the writer.
- `placement.rs`: the pure `over()` math. It takes the content room as `f64` instead of the part's local y and
  the layer height, and returns the part's target y as well as `scroll`. It is unit-tested against the reka
  branches.
- `layout/layers.rs`: the Over branch. With an owner it calls `room`/`align`; without one it uses today's
  `scroll_to` path. It also defers owner hooks until placement is done.
- `list/virtual_list.rs`: `room` (built rows from the live layout, rows not built from the extent tree), `align`
  (anchor plus local offset in one write), `scroll_to_row_centred`, and a per-open "aligned" flag.
- `primitives/src/select.rs`: calls `scroll_to_row_centred` at open and deletes the `offset_of` compensation
  (`placed`, the second placement).

**Failure cases (each is a red test before the code).**
- **Estimated vs measured height.** Rows above k are estimated (24 px) and measure 48 px. Row k still lands on the
  trigger, because the anchor is row-relative. Only the thumb and `room.above` move. `room.above` takes the
  built rows from the live layout and adds `offset_of(w.first)` for the rest. `exact` is true when the window
  reaches row 0 (or the end, for `below`). Row k itself is measured, both as a window row and as a pin
  (LIST-PIN-MEASURE). Test: row 9000 with custom 48 px rows and a 24 px estimate. The trigger and label centres
  agree within 0.5 px.
- **Row near the ends: the alignment clamps.** A clamp is only possible when the room is shorter than the window,
  which lies inside the centred window, so the room is measured and exact. If a short-row run makes the window
  miss row 0 (`exact == false` and room < window), Over keeps the request pending, and the next pass (the list
  asks for it after it measures) aligns once more on the exact room. At most one correction. Tests: k = 0, 1,
  n−2, n−1, with the layer pinned top or bottom as reka does (first and last item padding included). A
  generator step opens at a random k, including k at the ends with mixed heights.
- **Viewport shorter than the list.** This is the normal case: the layer is cut to the window by `over`, and the
  list viewport is the cut height minus chrome. The anchor offset is less than one viewport, so all window-local
  `f32` values stay small at n = 1M. If the window cannot hold `min_height`, `over` keeps the part whole first;
  the offset follows `over`'s y. Test: 1M rows, k = 999 999 and k = 500 000, with a 300 px window.
- **Reduced motion.** Alignment is placement, never a scroll animation. It is a jump under every motion setting,
  and the open transition animates only the layer's transform. Reopening aligns afresh: the old anchor is
  replaced, not animated from. Test: the scroll offset is the same at frame 0 with reduced motion on and off.
- **Cold check agreeing.** The alignment is a function of the trigger bounds, the window, the measured heights
  and k. It has no history. The "aligned" flag lives in ListState for this open, so a cold rebuild lays out from
  the stored anchor and does not align again, which matches live. A reader's scroll after open is the anchor,
  and Over never re-aligns it. Detached (fork) layouts write nothing, as today. Broken-variant test: let Over
  write the pixel offset instead of `align`, or align at every layout. The cold referee must fail on the row
  9000 scenario. Run it with `GUI_COLD_CHECK=1`.

**Measure.** Opening at row 9000 costs the same setups and bindings as opening at row 0 (slice_measure, n = 10 000
and 1M), with no unmount in the opening frame and one layout pass.

**Revisit if** the centred window fails to cover the alignment move, for example when prefetch is set below a
viewport. In that case `scroll_to_row_centred` widens the margin for the open, and we measure it. Also revisit if
a second Over consumer needs a non-list owner.

## Process

1. **Research note.** Write `docs/research-2026-12-07-list-anchor.md` with peer citations. Use `refx peers` with area
   list, covering anchoring across splices (Chromium scroll anchoring, TanStack Virtual, Flutter slivers) and Radix
   item-aligned Select.
2. **Red tests first.** Write tests for 676 and 680, and for 681 once its design exists. Un-ignore the two SELECT-WINDOW
   repros when they pass.
3. **Generator.** Extend the seeded list-window generator with splices above the viewport during a gesture, and with
   dormant and wake cycles that check AccessKit set size and rank against a cold build.
4. **Measure.** Counts must not rise: a splice or a wake costs no per-row binding. Give numbers at 10k and 1M rows.
5. **Commands.**
   - Prefix cargo with `SHADCN_RS_AGENT=LIST-ANCHOR`.
   - Run only filtered tests, plain and with `GUI_COLD_CHECK=1`.
   - Run `tools/check.sh <paths>`.
6. **Report.** Append an "r1 engineering report" to this file. Do not commit.

## Rules

- Edit with Edit or Write only.
- Stay inside the claimed paths.
- Keep the tree compiling.
- File out-of-scope findings with `guard.py issue`.
- Do not write to /tmp.

## r1 engineering report

- **676.** Splice holds the mapped anchor until the new window settles. The
  offset remains −12 px across insertion and deletion above the visible row.
  With the hold disabled, the cold run picked row 500 instead of 501 after
  insertion. The seeded referee also failed at seed 0, step 0 (18 px
  instead of −6 px).
- **680.** A dormancy change now nominates retained rows through the existing
  row-role projection. The direct GUI test and the original Select repro
  reproduced missing set metadata before the fix. The original Select repro
  now passes plain and cold with `--ignored`. The seeded referee compares
  live AccessKit options after splices and wake cycles with a fresh,
  non-virtualized AccessKit tree whose ranks come directly from the data.
- **681, engine.** `Positioning::Over` gets logical room from the scroll
  owner, then hands back the second measurement for alignment before frame
  placement. The owner writes the row-relative anchor and the window-local
  offset together. Reader scrolling after alignment survives further layout,
  and opening again makes a fresh jump under either motion setting.
  Non-owner pixel writes report `scroll-owner-write` with the operation name.
  With owner alignment disabled, the cold run put the row 9000 part centre at
  y=150 instead of y=138. SELECT-WINDOW still owns the Select hookup and its
  ignored test attributes.

Public API added

```rust
impl ListState {
    pub fn scroll_to_row_centred(&self, row: u64)
}
```

Measured in the engine fixture at both 10,000 and 1,000,000 rows

| Interaction | Setups | Mounts | Unmounts | Bindings |
| --- | ---: | ---: | ---: | ---: |
| Splice above the viewport, including the changed window ranks | 0 | 1 | 1 | 144 |
| Wake a dormant list | 0 | 0 | 0 | 1 |
| Open at row 0 or deep in a 300 px window | 0 | 79 | 0 | 241 |
| Open on the last row | 0 | 78 | 0 | 238 |

The ordinary openings each report one settled layout. An unchanged fitted
height and a hidden scrollbar no longer request another pass. The short-row
fixture uses 2 px surrounding rows and publishes one additional settled
layout after widening its window so the clamp can use the measured start.
It keeps all rows from the first window. The peer note is
`docs/research-2026-12-07-list-anchor.md`.

The guard granted `layout/patch.rs` for the existing row nomination path.

The end-to-end placement check belongs to the SELECT-WINDOW hookup. Its
scroll buttons currently occupy flow space around the viewport
(`crates/shadcn/src/select.rs:573-580`), and the list's hook updates their
visibility after layout (`crates/primitives/src/select.rs:369-380`). The
engine fixture measures fixed chrome, including viewport padding. The
integrated row-9000 repro should cover the first frame with both scroll
buttons present.

The nine `list_anchor_` tests pass plain and with `GUI_COLD_CHECK=1`.
Scoped `tools/check.sh` passed motion, API snapshots, doctests, workspace
checking, formatting, GUI Clippy and the scoreboard ratchets. No commit
was made.

## r2 engineering report

- **681 remains open for the architect.** The first-frame test opens row
  9000 of one million. The 150 preceding rows measure 2 px, row 9000
  measures 24 px, and the other rows measure 48 px. The first presented
  centre is y=−67, with y=138 required. This reproduced plain and cold.
  The test is retained with an explicit ignore reason and runs with
  `--ignored`. The seeded openings also exercise runs of 2 px rows among
  24 and 48 px rows.
- **Bound on exact clamping.** The extent tree permits zero measured height
  and uses a mean for unmeasured rows. When the built prefix supplies less
  room than the clamp needs, the unseen prefix could consist entirely of
  zero-height rows or contain one tall row at any unvisited index. Both
  sources can give the same answers to every probe in a fixed budget while
  requiring different D254 placement. The missing extent can require
  measuring every preceding row, even with the layer hidden during that
  work. After one widening, `LayerScroll::apply` permits alignment with
  inexact room, and `ListState::laid_out` can then rebase to the next
  window. The layout pass budget can expire before that window aligns.
  A bounded guarantee needs verified off-window extent or a different
  clamping contract.
- **Removing the anchor.** The next surviving row takes over at its
  pre-splice screen position, subject to the scroll range. The regression
  observed y=0 for that row before the fix and requires y=12.
- **Reader scroll cancels pending alignment.** Wheel input cancels it even
  against a clamped edge. A compositor displacement cancels it when the
  list absorbs the delta. The test covers wheel, compositor displacement
  without a wheel notification, and a wheel against the top edge.

The retained red repro runs with
`SHADCN_RS_AGENT=LIST-ANCHOR cargo test -p gui --lib list_anchor_short_run_before_deep_row_aligns_on_open_frame_zero -- --ignored`.

The remaining 11 filtered tests pass plain and cold. The scoped check
found a shadcn API snapshot mismatch for the new `K: Hash` bounds on
`SelectSlots::dynamic` and `SelectSlots::each`. The GUI API matched. The
snapshot finding is filed with SELECT-WINDOW.
The scoped check completed with exit 1 for that mismatch. Overlay motion,
doctests, workspace compilation, formatting, GUI Clippy, and scoreboard
ratchets completed without errors.
