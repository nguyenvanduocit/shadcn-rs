# LIST-COORDS design: rows keep their box in list space (issue 721)

Owner: architect. Decision: D266 (architecture). Lane: engine (list window contract). Budget owner:
performance-dx-lead (D260, D263). Builds after FRAME-SLOT commits; FRAME-SLOT holds `crates/gui/src/list` and
`crates/gui/src/layout` until then. Must land before RELEASE (D263 (d), R6).

## 1. Goal, invariant, workload

**User-visible goal.** A virtual list scrolls at display rate with work proportional to what changed. A one-row
window shift writes the entering row, the leaving row and O(1) container state, whatever the window size, the
list length or the scroll distance.

**What happens now.** `virtual_each_in` makes the scroll container a CSS flex column of the window's rows
(`list/virtual_list/windowed.rs:326-336`). Each row is `Position::Relative` in that column
(`windowed.rs:390-397`). The scroll offset is local to the window: `Window.local` is the distance from the first
built row's top to the viewport's top (`virtual_list.rs:114-121`), and `place` writes it with
`keep_at((0, local))` (`virtual_list.rs:2450-2456`). When row 512 leaves, the column compacts. Each retained
row's box moves up by `h(512)`, and `local` falls by the same amount. Nothing moves on screen, but every retained
row's layout box changes, and `layout/place.rs:308-316,504-520` places each of them again. The fixture measures
17 placements (handoff-frame-slot.md, before table). The cost grows with window size, not with the change.

**Invariant (owner: `gui::list`, the list window).** *List space.* Each list has an integer coordinate space in
units of 1/64 px (`extent_tree::UNITS`). Every built, unpinned row `i` has its top at

```
y(i) = pivot.y + (ext.offset(i) - ext.offset(pivot.row))      (i64 units)
```

Here `pivot = Pivot { key, row, y: i64 }` is stored in the list's `State`, and `ext` is the list's extent tree.
Row `i`'s box in the scroll container's content is `pixels(y(i))` as `f32`. This value is exact, because
`|y| < 2^24` units. The scroll offset is the viewport top in list space,
`V = pixels(y(anchor.row)) + anchor.offset`. Consequences:

- **I1 (stability).** If a row stays built across a step, no rebase happens, and no row between it and the pivot
  changes its quantized height, then its box is bitwise unchanged. This holds because every term is an integer.
  There is no path-dependent float sum.
- **I2 (one quantizer).** The column advances each row by `units(h)`, the same function the extent tree stores
  (`extent_tree.rs:22-27`). After the layout hook runs, `ext.height(i) == units(laid-out h_i)` for every built
  row. Moving the pivot to another built row is therefore a pure re-description: the pivot's `y` comes from the
  extent tree, and no output changes.
- **I3 (bounds).** `0 <= y(first)` and `y(last) + units(h(last)) <= 2B`, where `B = 2^16 px` (2^22 units). If
  `first == 0`, then `y(0) == 0`. Only a single row taller than B can break the upper bound; that case falls under
  §5.4.
- **I4 (translation invariance).** On-screen boxes (content box minus V) do not depend on `pivot.y`.

**Target workload.** Lists of 10^6 to 10^7 rows of variable height. The window is about 2 viewports plus the
compositor's reach (5 to 500 rows). Wheel, fling and drag run at 120 Hz. Item-aligned Select opens. Sticky rows.
The fixture is the 1M-row interior shift 512..517 → 513..518 (FRAME-MEASURE).

## 2. Contract

1. **The window column is typed and pivot-anchored.** The scroll container (`virtual-list-viewport`) becomes a
   typed `column()` (ADR-0027) with a `pub(crate)` list mode: `column().list_space(move || state.pivot())`. In
   one pass the column does the following:
   - lays out each row at the final width (hug height; clean rows hit the measure cache);
   - finds the pivot child by key;
   - stacks rows after the pivot downward and rows before it upward, in i64 units, advancing by `units(h)`;
   - converts each position to `f32` once.

   Pinned rows sit in the column's `overlay` slot with their bottom on content y = 0. Since `V >= 0`, that is
   always above the viewport, as today. The End slot is the last ordinary child. This keeps the "at most two
   measures and one layout per node" bound. No CSS flex remains on the viewport. The `viewport` style closure
   keeps padding and fade, which apply outside list space.
2. **The plan owns the pivot.** `Plan` gains `pivot: Pivot`, and `Window.local` is replaced by `Window.top: i64`
   (`y(first)`). The source works out the window as today, then sets the pivot:
   - **Keep.** If the anchor row stays built, the pivot is re-pointed to the anchor row, with
     `y = old pivot.y + ext diff` (I2: no output change). Otherwise the pivot is re-pointed to the retained row
     nearest the anchor. The pivot is chosen by key, never by child position (class 24).
   - **Rebase**, when I3 would break, or when no row is retained (a jump, a data reset, the first window):
     `y(first) = min(ext.offset(first), B/2)` in units, so row 0 lands at 0. Every built row moves, and V is
     written once with `Move::Rebase`. Hysteresis: after a rebase the window sits at about B/2, so the next
     rebase needs about 32 768 px of travel up or about 98 000 px down. A rebase costs O(window) per about
     1 000 rows of 32 px scrolled.
   - `take` writes the pivot in the same step that writes `window` and `built` (`virtual_list.rs:2782-2826`). A
     cold frame keeps its own copy, as it does for the plan (ADR-0041).
3. **The scroll offset is V.** `place` writes `keep_at((0, V))`. On a non-rebasing window shift V does not
   change, so the shift writes no offset. A wheel scroll changes V as today. `Move::Rebase` keeps its meaning for
   a gesture or fling in flight, and it is now issued only at a rebase or a followed anchor.
4. **The target can lead the painted window (D270).** The owned list commits the drawn range
   `[y(first), y(end of built) - viewport]`. The compositor clamps the input target to the logical
   range from the start of the data to its end in band coordinates. The start can be negative
   after a rebase. The compositor clamps the drawn offset to the built range. Hit testing uses that same drawn
   offset. The list owner takes the target motion through ADR-0032 and plans from it, so the next
   commit can draw the newly built rows. An impulse after rest or a fling during a late commit can
   hold the old frame at a built edge while keeping the full input delta. Predicted reach still
   reduces those holds. A press on the held scroller stops the impulse at the drawn offset before
   dispatch refreshes the list. That press is consumed, and the next press can activate the painted
   row (D274). D254 continues to prevent generic writes from taking over the owned handle.
5. **Scope.** `virtual_each` and `virtual_each_in` only. The legacy virtual-list render path
   (`take` returns `Some(false)` for non-`Windowed` builds) keeps compacting under the bridge rule (owner K8).
   `columns.rs` rides on the rows and needs no change. Horizontal virtualization is not in the workspace and is
   not covered.

## 3. Interactions

- **Item alignment (LIST-ALIGN, D254–D257) and overlay insets.** `Room` is built from differences of
  built-row boxes and extent sums, so it is invariant under `pivot.y` (I4). `align(part, y)` writes the anchor
  and V (formerly "the window-local offset") in one `Move::Jump`. `scroll_to_row_centred(k)` at open is a fresh
  window, so a rebase places k's window at `min(ext.offset(first), B/2)`. V stays below 2^17 px plus the
  viewport, so the f32 step at V is at most 1/64 px. D257's one-device-pixel frame-0 bound holds with margin.
  D256's degraded branch past 2^22 can no longer be reached on this path, except inside one row taller than
  2^17 px (§5.4). Overlay insets (SELECT-INSET's scroll buttons, chrome `c_top`/`c_bot`) are layer chrome and
  are not in list space. Test: an aligned open whose first plan rebases puts the part middle at the same screen
  y as an open with no rebase, at scales 1, 0.75 and 2.
- **Sticky (ADR-0045).** The constraint records the sticky box and its containing block relative to the scroll
  container, which is now list space. `offset = clamp(V + inset - box.top, …)` is translation-invariant. On a
  shift, a sticky row that stays built keeps its box, and its constraint is not rewritten. A sticky row whose
  containing block is the column gets a rewrite when the column's height changes; ADR-0045 already bounds this
  by the number of sticky nodes. On a rebase, the boxes and V change in one commit, and the compositor applies
  both from the same commit (`property_tree.cc:513-516`), so a sticky header does not jump. Pinned section
  headers remain out of scope (ADR-0045 §6).
- **Hit testing.** Boxes and the scroll offset are in the same space. On a shift, the FRAME-SLOT hit table
  patches only the entering and leaving slots. The compositor's hit query with its newer scroll delta stays
  correct, because boxes do not move under it. `hit_visits` must not rise.
- **Accessibility bounds (ADR-0021).** Bounds are in parent space, with the scroll translation on the
  container's transform (`access.rs:296-298, 988-994`). Today a shift re-sends every retained row, because each
  row's bounds in its parent change. With list space, a shift sends the entering node, the leaving removal and
  the container (child list, size). `scroll_y` is unchanged. A rebase re-sends the window rows once, as a
  resize does.
- **Cold rebuild referee.** The pivot is list state, adopted by the cold frame (ADR-0041), so the cold layout
  reproduces the live boxes exactly. Because cold and live run the same column algorithm (class 11), the cold
  check is backed by referees that do not share that path (§6).
- **Variable heights and anchors.**
  - A new row is measured and positioned in the same pass. Rows beyond it in the window are new in that pass,
    or they shift by design.
  - If a retained row changes height above the pivot (the anchor row at the last plan), the rows from it up to
    the window top move up. The view stays still and V is not written. Today the same change writes V and moves
    every row below.
  - If the change is below the pivot, the rows below it move down.
  - A width change re-measures every row, while the pivot holds.
  - A splice above the window shifts indices but keeps keys and extent differences, so nothing in the window
    moves.
  - If the pivot row itself is removed, the plan re-points the pivot to the nearest retained row.
  - Row 0 entering at `y != 0` (estimates were off) rebases once to put it at 0, as Flutter corrects index 0
    (`sliver_list.dart:174-196`).
  - NaN or negative heights go through `units()` (`max(0)`, saturating).

## 4. Peers (targeted: Flutter, GPUI, Xilem; Chromium for the scroll node)

- **Flutter `RenderSliverList`.**
  - Children keep `layoutOffset` while they stay built.
  - A leading child is inserted at `earliest - paintExtent` (`flutter/packages/flutter/lib/src/rendering/
    sliver_list.dart:120-170`).
  - Paint subtracts the scroll offset (`sliver_multi_box_adaptor.dart:658-660, 726-732`), so a window shift
    re-places only the new child.

  This is the rule we adopt. Its failure modes:
  - Offsets are absolute f64 built by dead reckoning, so float error needs `precisionErrorTolerance`
    (`sliver_list.dart:154`).
  - Inconsistency is fixed by `scrollOffsetCorrection`, which re-runs layout (`sliver_list.dart:148, 158, 191`).

  We use integer units (I1, I2) so no tolerance is needed, a bounded rebase in the plan instead of a layout
  re-run, and a pivot instead of absolute offsets, so f32 stays exact at 10^7 rows.
- **GPUI `list`.** It is immediate mode. Every frame prepaints each visible item at
  `origin - offset_in_item + Σ heights` (`zed/crates/gpui/src/elements/list.rs:1302-1377`), and the anchor is
  `ListOffset { item_ix, offset_in_item }` (`list.rs:549-582`). Precision is local and good, but there is no
  retention: every scroll frame re-places every visible row. That is the cost this task removes.
- **Xilem `VirtualScroll`.** It re-lays out every child on each layout and places each at
  `offset_of(idx) - offset_of(anchor)`. It also resets the anchor to `viewport_range().start` on every layout
  (`xilem/masonry/src/widgets/virtual_scroll.rs:709-775`). Every child's position changes whenever the viewport
  crosses a row, which is the failure our pivot avoids: re-pointing is a pure re-description (I2).
- **Chromium.** The scroll offset lives on the scroll's transform node, and content boxes are not touched by
  scrolling (`chromium/cc/trees/property_tree.cc:672-690`, `ScrollTree::current_scroll_offset` at `:2044`). Blink
  scroll anchoring corrects the offset, not the content (`third_party/blink/renderer/core/layout/
  scroll_anchor.cc:662, 722`). This is where V lives.

**The gap prior art leaves.** We want retained, unchanged boxes as Flutter has them, plus f32 exactness at any
list length, plus moving the pivot with no output change. Integer list space with a pivot by key and a bounded
rebase gives all three.

## 5. Alternatives

1. **A leading spacer in the CSS flex column.** The spacer's height is `y(first)`. It is the cheapest edit, but
   Taffy sums f32 heights in order. Scrolling up computes `(s - h) + h`, which is not `s`, so retained rows move
   by an ulp and all of them are placed again. Rejected: it fails I1, and the referee could not tell an
   ulp-placement from a real one.
2. **Absolutely positioned rows with `top` bound to the extent tree.** A new row needs its own measured height
   before the rows after it can be placed. That costs a second pass per entering row and O(window) writes when a
   height changes. Rejected: it breaks the one-pass bound.
3. **Absolute f64 coordinates (Flutter).** This fits P12's deep-coordinates work but changes the f32 frame,
   paint and compositor representation everywhere. Rejected for this task; the pivot gives exactness inside f32.
   Revisit together with P12.
4. **Re-place every row each frame (GPUI).** Rejected: the cost is O(visible) per scroll frame.
5. **A pivot that follows the anchor with float positions (Xilem).** Rejected: re-pointing changes every box.
6. **Chosen: a typed column with integer list space, a pivot by key and a bounded rebase.** It costs one
   `pub(crate)` column mode and one state field, plus quantized advances. The quantized advance means a row
   advances by `round(h*64)/64`, so the gap or overlap between neighbours is at most 1/128 px. That is
   sub-visible (NIT rule) and deterministic, and it matches what the extent tree already stores.

**5.4 Rows taller than B.** One row can exceed 2^17 px (the extent tree caps a row at 2^26). Then I3's upper
bound cannot hold, positions past 2^18 px lose exactness, and D256's one-f32-step bound applies. P12 owns that
case.

## 6. Failure classes and tests (red first)

Classes touched, from docs/failure-classes.md:

| Class | Concern | Test |
|---|---|---|
| 1 | A row view panics while mounting during a shift | The pivot is never pointed at a row that failed to mount; the next frame equals cold. |
| 2 | Re-entry: an `on_layout` hook or a row binding calls `scroll_to` mid-pass | The request rev wins over the plan's pivot (existing `requests == p.rev`); no stale pivot is taken. |
| 3 | The list is disposed between plan and take | `take` returns `None`; no pivot write. |
| 8 | Identity across change: the pivot row is spliced, removed or reordered | Splice above, remove the pivot, move the pivot key: boxes of the other retained rows unchanged. |
| 9 | Introduced later: I3 breaks after a long scroll; row 0 enters at y≠0 | 1M-row scroll-through; scroll to the top with bad estimates. |
| 11 | The referee shares the path | The referees below. |
| 12 | Cold touches live | The cold frame keeps its own pivot; live `State` is bitwise unchanged after a cold check. |
| 13 | Growth per step | A shift's placements are independent of window size; rebases are amortized; coordinates stay bounded. |
| 24 | Target chosen by position | The pivot is found by key; a reorder that puts another row first leaves the pivot row's box unchanged. |
| 26 | A second path to one judgement | The column and the plan both use `extent_tree::units`; a 20.3 px row test pins I2. |

Red tests, which fail on today's code:
- **(a)** Interior shift 512..517 → 513..518: `placed == size(entering row) + c`, with `c <= 2` (column and
  scroll node). Today it is 17.
- **(b)** The same shift with windows of 5, 50 and 500 rows places the same count.
- **(c)** A one-row shift upward places the same count. A spacer variant fails this one.
- **(d)** A shift writes 0 scroll offsets, and its access delta is the entering node, the removal and the
  container.
- **(e)** A retained row above the anchor grows: no row at or below the anchor is placed, and V is not written.
- **(f)** 1M-row scroll-through: `rebases <= ceil(travel / (B/2)) + 1`, and I3 holds at every frame.

Referees, each independent of the column code and each paired with a broken variant it catches:
- **Extent referee.** For every pair of built rows, `box_y(i) - box_y(j) == pixels(ext diff)`, read from the
  extent tree. Broken variant: an f32-summed column.
- **Stability referee.** Every row retained across a step with no rebase and an unchanged quantized height has
  a bitwise-equal box (I1). Broken variant: the compact-from-first column, which is today's code.
- **Translation referee.** On-screen boxes equal those of a cold rebuild with a forced fresh rebase (I4).
  Broken variant: a pivot that leaks into screen positions.
- **Bound referee.** I3 holds. Broken variants: no rebase; row 0 not put at 0.

Generator (`crates/gui-pbt/tests/virtual_list.rs`, extended before review):
- ops: wheel by small and large deltas, `scroll_to` near and far, a compositor fling with a late commit,
  splices above, inside and below the window, removing the pivot row, a retained row's height change, a width
  resize, a prefetch change, top and bottom of a 1M-row list, and an item-aligned open;
- every step is judged by the cold rebuild plus the four referees above, plain and with `GUI_COLD_CHECK=1`.

## 7. Measure keys

`FRAME-MEASURE` (`frame_slot_measure`, already in tools/measures.txt) gains cases `shift_down`, `shift_up`,
`shift_w5`, `shift_w50` and `shift_w500` on the 1M-row list. Keys:
- `placed` (EXACT already; D263's ceiling of 17 tightens to the new value);
- `offset_writes`;
- `access_sent`;
- `rebases`;
- plus the existing `hit_visits`, `walk_visits`, `alloc` and `frame_alloc`.

Proposed for `FRAME_EXACT`: `offset_writes`, `access_sent` and `rebases`. The performance-dx-lead decides the
budget and key promotion (D260 owner). They are consulted at handoff, because this is a hot path. The harness
itself asserts that `placed` is equal across w5, w50 and w500, and that the scroll-through `rebases` bound holds.

## 8. Revisit when

- Windows above about 1 000 rows (tiny rows, 8K screens) make the column's O(window) arithmetic visible in
  bench. Then the column skips clean rows between dirty ones.
- Verdict shows a seam from the 1/128 px quantization gap. Then switch `units()` to a ceiling, giving overlap
  instead of a gap, in both the extent tree and the column.
- Field data shows blank lead space during a fling. Then bound the lead space, or widen reach.
- P12 brings f64 coordinates. Then fold the pivot into the deep-coordinate origin, and retire §5.4.
- Horizontal or grid virtualization lands. Then extend list space to the x axis.
- The RELEASE measure for (a) or (b) fails.
