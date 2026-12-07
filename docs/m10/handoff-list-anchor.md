# Handoff: LIST-ANCHOR

This is an engine-lane task with a cap of 3 rounds. It covers issues 676, 680 and 681, and it unblocks SELECT-WINDOW
(D253).

## Canonical design

The canonical design is **D253** with docs/m10/design-2026-12-07-select-window.md for the Select contract. For issue
681, the canonical design is the "681 placement design" section below (D254), as amended by the "681 bounded
alignment" section (D255), which replaces its room, clamp decision and sequence, and by its "D255 amendment"
(D256), which bounds the 0.5 px tolerance.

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

**Partly superseded by D255 ("681 bounded alignment", below).** The one-writer rule, the anchor write, the deferred
owner hooks, the API and the failure cases for estimated heights, the viewport, reduced motion and the cold check
still stand. These parts are replaced and no longer apply: the `Room.exact` meaning, sequence steps 2 to 5 (room read
from the estimate-built window, "at most one correction" on a later frame, the `Pending`/`Widened` widening), the
failure case "Row near the ends", and the revisit condition about the centred window.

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

## 681 bounded alignment

Architect, 2026-12-08, **D255**. This supersedes the correction step of D254: the room, the clamp decision and the
sequence. It does not change the one-writer rule or the anchor write.

**Why D254 failed.** D254 read the room from the window built by the height estimate. It then allowed one
correction on a later pass, which was a later presented frame. The r2 repro (1M rows, k = 9 000, 150 rows of 2 px
above k, 24 px row k, 48 px elsewhere) presents y = −67 on frame 0 and y = 138 only on frame 2. The r2 claim that
"no bounded correction exists" is correct for D254's question: what is the exact content above row k. That question
does need the whole prefix. The clamp never asks it.

**The product rule.** The first presented frame of an open shows the selected part's middle on the trigger's middle
within 0.5 px. The only exception is reka's own edge clamp (`placement::over` "keep the part whole"), where the
trigger sits closer to the window edge than the part's half height plus chrome. In that case the expected y is
`over`'s `part_y`, not the trigger middle.

**The hypothesis holds, with two corrections.** I checked it against `placement::over`
(`crates/gui/src/placement.rs:265-325`) and reka (`SelectItemAlignedPosition.vue:132-185`).
- `over` branches on `top < margin`, where `top = middle − above`. That is the comparison `above > need_up`. In
  the branch where `above` is used exactly (`part_y = above`, layer top `= middle − above`), `above ≤ need_up`
  holds. In the other branch, `above` feeds only `scroll`, which an owned list does not write (`align` uses
  `part_y`). The layer height uses `below` only through `min(full − scroll, limit − y)`, so `below` is needed only
  up to one window height. The output of `over` is therefore a function of `min(above, need_up)` and
  `min(below, need_down)`, with "≥ need" marked as a flag.
- More importantly, the rows the scan builds are exactly the rows the frame paints above and below k. In the
  overflow branch, rows from the viewport top to k are visible. In the short branch, every row above k is visible.
  So the scan costs no rows beyond the frame's own paint. The window has to build those rows anyway, and today it
  sizes them by the estimate, which is the bug.
- **Correction 1: rows of zero height.** The extent tree allows rows of 0 px (r2), so "viewport / min row height"
  has no bound. The scan therefore counts each row as `max(h, 1 px)` against its budget. It stops when the counted
  sum reaches `need`, even if the real sum is still short. That case is resolved as "short at the measured sum",
  which still aligns (see the rule).
- **Correction 2: the rounds must not be frames.** Building and measuring more rows is a build pass followed by a
  layout pass. D254 let that happen on the next frame (`extend_alignment_window` → `bump()`,
  `virtual_list.rs:2876-2893`). D255 runs those passes inside the opening frame, before paint, under a fixed cap.

**Fallback considered: keep the layer unpresented until it settles.** Rejected as the mechanism.
- Hiding across frames does not bound anything by itself. With D254's exact question, the wait is O(n) (r2).
- It adds one or two frames, 16 to 33 ms at 60 Hz, to the open's input-to-photon latency. That is the first
  target in AGENTS.md.
- With D255's question the hide is never needed. The cap resolution is aligned by construction, so no frame
  exists that would have to be hidden.

D255 keeps one piece of the fallback: the opening frame presents only after alignment is `Placed`. That holds by
construction, because the rounds are passes of the same frame.

**Terms.** All values are in layer pixels, in `f64` where they span the list.
- `middle`: the trigger middle. `margin`: `viewport.y + OVER_MARGIN`. `limit`: `viewport.bottom() − OVER_MARGIN`.
- `c_top`, `c_bot`: the layer chrome outside the list content (border, viewport padding, fixed chrome). These are
  measured in measure 1 and must not depend on the outcome of the decision (see "Scroll buttons").
- `p`: the part's middle inside row k (in-row y plus half the part height). `h_k`: row k's height.
- `need_up = middle − margin − c_top − p`, floored at 0. `need_down = limit − middle − c_bot − (h_k − p)`, floored
  at 0. Each is at most one window height.

**The rule.**
- **Scan up.** Starting from row k−1 and moving toward row 0, keep two sums over built and measured rows: the real
  sum `S_up = Σ h` and the counted sum `C_up = Σ max(h, 1 px)`. Stop at the first row where one of these holds:
  - `S_up ≥ need_up`: the result is `Enough`.
  - Row 0 has been added: the result is `End`, and `S_up` is the exact content above.
  - `C_up ≥ need_up` with `S_up < need_up`: the result is `Capped`.
- **Scan down.** The same, from k+1 toward n−1, against `need_down`.
- **Room.** `Room { above, below, up: Reach, down: Reach }`, where `Reach = Enough | End | Capped`. It replaces
  `exact: bool`. For `Enough` the value is any number ≥ need, and `over` must give the same output for all of
  them. For `End` and `Capped` the value is the measured sum.
- **Capped resolves as End at the measured sum.**
  - The layer edge sits at `middle − (c_top + S_up + p)`. That is inside the window because `S_up < need_up`.
  - The topmost scanned row is the first visible row, and the part is on the trigger.
  - Rows above it stay reachable by scrolling. The scroll position is relative to the anchor, so the list clamps
    only at row 0, never at a row that is not built.
  - The only difference from reka is a shorter layer, and it occurs only when the list holds more than about a
    viewport's worth of rows under 1 px. That is outside the visual reference: no shadcn demo has such rows.
- **The decision is made on built and measured rows only.** Estimates and the extent tree never feed `over`.
  They still feed the thumb and the prefetch margin, as before.

**Sequence within the opening frame.**
1. Open, before the first build: Select calls `list.scroll_to_row_centred(k)` (D254, unchanged). The first window
   is built around k from the estimate, with the prefetch margin.
2. **Pass 1, measure 1** (`place_layer`, natural size). This fixes the layer width `W = max(natural, min_width)`
   (`over`'s `min_width` depends only on the trigger and the part's x). It also measures `c_top`, `c_bot`, `p` and
   `h_k`, and computes `need_up` and `need_down`. The owner hook `fill(part, need_up, need_down, W)` scans the
   built rows at width W.
3. **If a side has no result yet,** the owner extends the window on that side and asks for another pass of this
   frame, not the next one. The extension per round:
   - Round 1 adds `ceil(d / h_min)` rows, where `d = need − S` and `h_min` is the smallest `max(h, 1 px)` measured
     so far on that side.
   - Round 2 adds `ceil(need − C)` rows. Every row counts at least 1 px, so round 2 always reaches a result on
     both sides.
   Both sides extend in the same pass. The rows are mounted by the normal window build, keyed and retained. Rows
   built in round 1 beyond the result stay as prefetch, and none is unmounted in the opening frame.
4. **Decide.** `placement::over(…, Room)` gives the origin, the cut height and `part_y`.
5. **Measure 2** at `(W, cut)`. Rows hug the main axis, so a row's height depends only on W, and every scanned
   height is a cache hit. `align(part, part_y)` writes `Anchor { row k, offset }` and the window-local offset in
   one `Move::Jump` (D254).
6. **`laid_out`.** The window covers the visible rows by construction: they are the scanned rows. Nothing rebases
   and nothing moves to the next frame. Owner hooks run after `place_layer`, as in D254.
7. **Paint and present** once. Frame 0 is aligned.

**The bound and the cap.**
- **Passes.** The opening frame runs at most 3 layout passes for the alignment: pass 1 and two extension rounds.
  These passes are reserved for an owned `Over` layer. They do not use the generic pass budget, so that budget
  cannot run out mid-alignment (r2).
  - A 4th request for the same open is a fault named `over-alignment-rounds`. It is unreachable by the round-2
    argument, so reaching it means an engine bug.
  - Round 2 is the hard cap, not a heuristic.
- **Rows.** Rows built for the alignment beyond the open window, per side, are at most `ceil(need)`, which is at
  most one window height in pixels. That is O(viewport), independent of n.
  - The typical count is `need / h_actual`. In the r2 repro, `need_up` is about 110 px over 2 px rows, which is
    about 55 rows, decided in round 1 (two passes).
  - The worst case is rows under 1 px: about 1 000 rows for a 1 000 px window.
- **Width.** If a row's height changes between the scan and measure 2 (it should not: rows hug the main axis),
  the owner re-runs the decision once on the measure-2 heights. That re-run stays within the pass cap, because no
  new rows are needed. It is a debug assertion with a test, not a loop.
- **Performance.** This is the open frame only. The steady frame does no work, so it is not a hot path for the
  steady state. The performance-dx-lead owns the open-frame budget. The worst case of round 2 with about 1 000
  sub-pixel rows needs a timing at RELEASE (D114), recorded with the workload.

**Scroll buttons.** The shadcn Select scroll buttons currently take flow space
(`crates/shadcn/src/select.rs:573-580`), and their visibility follows the scroll position. That makes `c_top`
depend on the outcome: overflow means scrolled, which shows the up button, which moves the list down. reka hides
the same loop with a single reposition when a button first mounts (`SelectItemAlignedPosition.vue:211-217`,
`shouldRepositionRef`). D255 decides:
- The scroll buttons overlay the viewport edges (`Lay` overlay slot), so the chrome is fixed for the open.
- The edge clamp ("keep the part whole") treats the viewport as inset by the buttons the outcome shows. That
  affects only `part_y` near the edges, never the branch.
- SELECT-WINDOW implements this in shadcn and records it in `better.tsv`: the value is kept, the in-flow CSS
  mechanics are dropped, and the content no longer jumps by a button height on the first scroll.

**Failure cases (each is a red test before the code; run plain and with `GUI_COLD_CHECK=1`).**
- **The r2 repro.** 1M rows, k = 9 000, 150 rows of 2 px above k, 24 px row k, 48 px elsewhere. The test asserts
  the part middle is at 138 ± 0.5 on the first presented frame (frame index 0, not after `settle`), one presented
  frame, at most 3 layout passes, and no unmount.
  Test: `list_anchor_short_run_before_deep_row_aligns_on_open_frame_zero`, un-ignored.
- **Short run that ends before need.** 40 rows of 2 px directly above k, then 48 px rows. The scan crosses from
  short to tall rows in round 1 or 2, and the result is `Enough` with an exact frame-0 alignment.
- **Real short prefix.** k = 3 with 2 px rows above it. The result is `End`, the layer top is at
  `middle − (c_top + 6 + p)`, and the list is at row 0 with no scroll.
- **Zero-height rows.** 5 000 rows of 0 px above k (and, separately, below k). The result is `Capped` after at
  most `ceil(need_up)` counted rows. The layer is shortened, the part is on the trigger at frame 0, scrolling up
  reveals the rows, and no fault is raised.
- **Tall row just past the scan.** A 10 000 px row at k − 60, beyond the point where `S_up ≥ need_up` is reached.
  The result is `Enough` before reaching it, and frame 0 is aligned. This is the r2 "one tall row at any unvisited
  index" case: it does not matter because it lies above the viewport.
- **Both ends.** k = 0, 1, n−2, n−1 with mixed heights (2, 24 and 48 px). The first and last item padding are
  included, as in reka.
- **Width changes heights.** Rows with wrapping text, and `min_width` from a wide trigger that widens the layer.
  The scan uses the heights at W, and measure 2 agrees with it (the assertion from "The bound and the cap" holds).
- **Output depends only on the saturated room.** A property test on `placement::over`: for random rooms marked
  `Enough`, the output is the same for `above = need_up` and for `above = need_up + x` with x in [0, 1e9]. The same
  holds for `below`.
- **Cap is a fault, not a loop.** A broken owner that never reports a result raises `over-alignment-rounds` on the
  4th request. The frame still presents with the last placement.
- **Seeded generator.** The list-window generator gains an "open at random k" step. Heights come from a seeded mix
  of 0, 1, 2, 24, 48 and 400 px runs, with k near both ends and deep. The referee is a cold rebuild that computes
  the expected `part_y` by summing heights directly from the data (no extent tree), saturated at need. It judges
  frame 0.
- **Broken variants the referee must catch.**
  - Deciding from the extent-tree room instead of the scan. This reproduces r2.
  - Moving round 1 to the next frame.
  - Treating `Capped` as `Enough`. This leaves a blank band above the first built row.

**Measure.** Opening at k costs the setups and bindings of the rows visible at k plus the prefetch margin. With
equal heights that matches opening at row 0 (slice_measure, n = 10 000 and 1M). The opening frame has no unmount
and presents once. The pass count of the opening frame (≤ 3) is added to the `LIST-ANCHOR-MEASURE` line.

**Who owns what (changes against D254).**
- `scroll.rs`: `Room` gains `Reach` and drops `exact`. `ScrollOwner` gains `fill(part, need_up, need_down,
  width) -> Option<Room>`, where `None` means "extend, pass again".
- `layout/layers.rs`: the Over branch runs measure 1, `fill`, the reserved in-frame passes and the cap fault.
- `list/virtual_list.rs`: the scan, the per-round extension, and the removal of `Alignment::Pending/Widened`
  widening and its `bump()`.
- `placement.rs`: `over` takes `Room` with `Reach`. The property test lives here.
- `shadcn/src/select.rs`: the scroll buttons become overlays (SELECT-WINDOW).

**Revisit if:**
- the open-frame timing at RELEASE puts round 2 over the performance-dx-lead's open budget, in which case round 2
  moves the extension off the main thread's pass and is measured;
- rows that read the viewport height (fill on the main axis) become legal in virtual lists, which would break the
  "height depends only on W" step;
- a non-list owner needs `Over`.

### D255 amendment (D256): the supported local extent

Architect, 2026-12-08, **D256**. This supersedes only D255's tolerance clause ("within 0.5 px" in the product rule).
The rule, the sequence, the passes cap and the failure cases all stand. The task is LIST-ALIGN (cap 3).

**The counterexample (r3, issue 697).** Row 8999 is 33,554,432 px tall. The scan finds `Enough` on that one row, and
`align` writes a window-local `f32` offset near 2^25 px, where `f32` steps by 4 px. The result is 1 px of error that no
extra pass can remove. The scan and the decision are correct. The limit is the precision of the coordinate that is
written.

**Decision: a stated bound, not f64 on this path.**
- **Inside the bound.** Let `L` be the window-local offset `align` writes: the distance from the window's local
  origin to the viewport top. The 0.5 px tolerance holds while `L < 2^22` px (4,194,304 px). Below that bound `f32`
  steps by at most 0.5 px, so each rounding is off by at most 0.25 px, and the two roundings (the offset and the
  part's local y) add up to at most 0.5 px.
- **Who stays inside it.** The 2, 24 and 48 px scenario stays far inside, with `L` around 2,000 px. So does every
  list whose built rows above the viewport sum to under about 4M px. In practice only a single built row of
  several million px exceeds it.
- **Beyond the bound, the result is degraded but bounded.**
  - Frame 0 still presents once, with the decision and the anchor both correct.
  - The error is at most one `f32` step at `L`.
  - The extent tree caps a row at 2^26 px (`u32` at 1/64 px), so the error is at most 8 px.
  - There is no fault and no later correction.
- **Removal belongs to P12 / issue 697.** P12 does ADR-0026's coordinate work: a placement origin as row key plus
  `f64` offset, a rebase past 2^16 px, and `f64` placement inside a row taller than 2^16 px. With it, `L` stays
  small by construction, and this bound and its tests go away.
- **Why not f64 here.** The window-local offset is `ScrollHandle`'s `f32` coordinate. Paint, hit testing, the
  scroll layout and the compositor all share it. Widening it on one path would mean either a second coordinate
  type through all of them or a partial copy of P12. Neither is small or contained, and the gain is limited to rows
  over 4M px.

**Tests (LIST-ALIGN).**
- `list_anchor_enough_room_after_a_very_tall_row_preserves_the_trigger_centre` stays, and its assertion becomes
  `|y − 138| ≤ ulp_f32(L)` (L ≈ 2^25, so ≤ 4 px). It also asserts one presented frame and the correct anchor row.
- A boundary test with a tall row sized so that `L` is just under 2^22 asserts 0.5 px. A broken variant that writes
  the offset after an extra `f32` sum must fail that test.
- The D255 failure cases keep 0.5 px, since all of them have `L < 2^22`.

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

## r3 engineering report

**D255 is blocked at the retained D254 coordinate write.** The counted scan
can bound how many rows it measures. It does not bound the local coordinate
of a visible row after one very tall preceding row.

- The counterexample opens row 9000 in a 10,000-row list. Row 8999 is
  33,554,432 px tall and the other rows are 24 px. The tall row fits in
  the extent tree's `u32` at 1/64 px resolution. It alone supplies
  `Enough` on the upper side. The trigger is at y=139 in a 300 px window,
  so the keep-the-part-whole edge clamp does not apply.
- Frame 0 shows the part at y=136, with the viewport at y=10 and local scroll
  at 33,555,212 px, plain and cold. The required local offset is 33,555,209
  px. `ListState::align` and `ScrollHandle::keep_at` use an `f32` local
  offset. The adjacent representable offsets are 33,555,208 and 33,555,212
  px. Even the nearest gives 1 px of error. Additional scan passes leave
  this precision limit in place. A separate test checks representability
  with the tall row as the entire local prefix, where the error is still
  greater than 0.5 px.
- ADR-0026 specifies placement with an `f64` offset inside tall rows.
  The coordinate prerequisite is filed with P12 as issue 697. D255 needs
  that precision guarantee or an explicit bound on the supported local
  extent for this alignment path.

The engine frame-0 reviewer repro still reports y=−67 at 1M rows. The
zero-height repro and the complete `over()` saturation property also
fail on D254, and the red tests remain ignored by default. The 40-short-row
transition, real short prefix, and tall row past the scan point are covered
by frame-0 tests. The seeded openings select rows near both ends and deep,
with 0, 1 and 2 px runs among taller rows. All 15 active filtered tests
pass plain and cold. Running the four ignored cases explicitly reproduced
all four failures in both modes.

The reserved-pass implementation, wrapping-width and broken-owner tests,
and D255 rows-built and pass counts at 10k and 1M are pending the coordinate
decision.

Scoped `tools/check.sh` passed, including the public API snapshots,
workspace compilation, GUI Clippy, and scoreboard ratchets.
