# ADR-0048: Boxes under a scroller stay in its content space

Status: accepted 2026-12-09, built by SCROLL-SPACE. The performance-dx-lead approved it with the exact gates in
D271 and D273. The public `on_measured` contract is D275: it reports layout-space `Placed` and maps with
`Placed::to_window()`. Was proposed 2026-12-09 (architect, from D270(a); engine-lane task SCROLL-SPACE, issue 730;
RELEASE blocker carrying D267(c)). Amends ADR-0016 "As built" (a transform entry no longer has scroll offsets folded in), ADR-0021 (a scroll
sends the container alone; this makes it true for every scroller), ADR-0045 §3 and §5 (see §11), and D266's
list-space note (see §12). This is the scroll-node half of P12 (D002). P12 keeps deep coordinates and
parent-relative transforms in general.

## Context

When a scroll container's offset changes, every box below it moves in the frame today:

- `place.rs:775-778` computes the scroller's device-snapped `applied` offset. `place.rs:926-930` adds it into
  the children's `Placed.offset`, so every descendant's `bounds`, `content_box`, `space`, `offset` and `clip`
  is in window space with that offset included.
- `paint.rs:2436-2446` writes the scroller's content transform at `node.offset + applied`. Every transform
  entry below it is also an absolute window offset (`scene.rs:441-448`: "the whole of it from the space to
  the window, not from the parent").
- The compositor scrolls between commits by moving the content transform by `drawn applied − committed
  applied` (`compose.rs:228-240`) and composing the displacement down the tree (`compose.rs:294`, `totals`).
  In other words, the render thread already treats scroll as a displacement on one entry. Only the UI folds
  it into every box.
- `access.rs:1083-1101` derives children's spaces from the scroller's offset in two different ways: a
  special case for `Windowed` lists, and `bounds − offset` for everything else.

Result: a visible 4 px wheel places 53 nodes in the FRAME-MEASURE fixture (`frame_slot.rs:384`,
`wheel_in_window_visible`). It also re-sends their AccessKit bounds and rewrites their property entries. The
cost is the same for every plain scroller, nested or not, and it scales with the subtree. That breaks "no
per-row work in a long list, no redraw in a steady frame" for scrolling, which is the most common interaction
there is.

User-visible goal: a scroll costs the same whatever the scroller holds. Its hit testing, accessibility,
anchored layers, caret and sticky boxes stay exactly where the pixels are.

Target workload: the 1M-row FRAME-MEASURE list, a plain scroller of 50 to 10^4 children, and three nested
scrollers. All scroll at display rate, by wheel, by trackpad fling (compositor-driven, ADR-0015/0032) and
by program jumps.

## Decision

**Invariant (owner: `layout/place.rs`; checked by the scroll-invariance referee).** No frame field of a node
below a scroll container is a function of any scroller's offset. The offset lives in exactly two places: the
scroller's own `Scroll` entry, and the `scroll` field of its content transform entry. Everything that needs
window coordinates composes through that entry.

1. **Layout space.** Frame geometry (`bounds`, `content_box`, `space`, `space_content`, `offset`, `clip`) is
   in *layout space*: window coordinates with every scroll offset at zero. Below a scroller, layout space is
   its content space shifted by a constant: the scroller's own layout position, which does not change on
   scroll. `place.rs` stops adding `applied` into `Placed.offset`. `Scroll.applied` stays on the scroller's
   own frame node. A wheel therefore changes one frame entry: the scroller's.
   *Note.* An ancestor *moving* by layout still re-places the subtree, as today. Making boxes
   parent-relative is P12's job, not this ADR's.

2. **The transform entry carries the scroll.** `TransformNode` gains `scroll: (f32, f32)`, which is zero
   except on a content transform: a scroll container's, or a text field's own (`paint.rs:953-959`). There it
   equals `ScrollNode.applied` (device-snapped, signed as paint applies it, ADR-0020). `offset` becomes the
   layout-space offset. The **presented offset** of entry `t` is
   `offset(t) + Σ scroll(c)`, summed over `t` and its transform ancestors.
   The sum adds the scrolls first, then adds `offset` once. Each scroll is a whole number of device pixels,
   so the sum is exact below 2^22 device px. The presented fractional part therefore equals the layout
   fractional part at every scroll position, and glyph subpixel bins and raster paths cannot flip with
   scroll (failure class 31). `ScrollNode.applied` keeps its meaning: the committed value of that `scroll`.

3. **Resolve at the GPU boundary, on the render thread.** When the compositor applies a commit, it resolves
   presented offsets into the scene's properties for:
   - every entry whose own fields changed;
   - the transform subtree of every entry whose `scroll` changed.

   Clip rectangles and effect window regions are in layout space. They are displaced by their transform's
   resolved scroll sum, the same rule `Properties::clip` already applies to a moved transform. The resolve
   keeps a children index per transform, patched on apply.

   Everything downstream reads the resolved properties unchanged:
   - the GPU property table (`gpu/words.rs`);
   - `Presented.properties`, `HitView` (`clip.rs:404-410`, `:447`) and damage;
   - `ShownText::scrolled` (`compositor/mod.rs:467-484`, which takes a difference of presented offsets);
   - the compositor's live delta (`compose.rs:234`), whose baseline is the committed `scroll`.

   Cost per scroll commit is O(property entries under the scroller), never O(frame nodes). Most nodes have
   no entry of their own: they paint under `up.content` (`paint.rs:2352-2365`). This is the walk that
   `totals` already does on every live compositor frame. It is counted as `resolve_visits`.

4. **Cull by an interest rect, not by the scrollport.** Paint records a chunk within 4000 px of its clip
   (`paint.rs:103`, Chromium's `kPixelDistanceToRecord`). If descendants kept the scroller's scrollport in
   their `clip`, every scroll would re-place them. So:
   - `Scroll` gains `interest: Bounds` in content space. It is the scrollport, intersected with the
     ancestors' interest mapped into this content space, expanded by 4000 px.
   - It moves (re-centred) only when the visible scrollport leaves it, or when the ancestor interest it was
     derived from moves.
   - Descendants' `FrameNode.clip` holds only clips between them and their nearest scroller, in content
     space. Paint intersects that with the nearest scroller's `interest` when it records.
   - An interest move re-culls that scroller's subtree in paint. It is counted as `interest_moves`, at most
     `ceil(travel / 4000 px) + 1` per scroll-through, and 0 for any wheel inside the band.

5. **One map from layout to window on the UI side.** `FrameNode` gains `scroller: Option<Slot>`: its nearest
   scroll ancestor, generation-checked (ADR-0046), set at placement and stable across scroll.
   `Frame::to_window(slot, rect)` adds the laid `applied` of each scroller up that chain, plus the sticky
   offset of each sticky ancestor (§11). Its cost is O(scroller depth). It is the only UI-side layout-to-window
   map. Its readers are:
   - layer anchoring (`layers.rs` anchor box, `bounds_by_ref`, `Positioning::Over`/`Anchored`);
   - the input-method caret rectangle;
   - devtools, `inspect` and the debug overlay (`overlay.rs`, `devtools.rs`, `inspect.rs`);
   - the testing geometry helpers (`testing.rs`).

   Mapping a pointer to a node keeps its single path, the presented `HitView` (`clip.rs:378`), which already
   maps through transforms. No reader may re-derive window coordinates by hand (failure class 26).

6. **Hit tables do not change on scroll.** `Hit.rect` is already local to its transform (`clip.rs:404-410`),
   and no `Hit` field holds an offset. The slot log's `Changed` entry for a scroller whose only change is
   `Scroll` (offset, applied, interest) is marked as not touching hit fields. Publication then keeps the
   previous `Arc<[Hit]>`, so D268's table walk is 0 on such a commit (`table_walks`). The `ScrollNode` table
   changes in one entry, and `compose.rs`'s same-index path (`:183-200`) diffs only that entry.

7. **AccessKit: children are scroller-relative, and the scroller's transform carries the offset.**
   - Children's bounds are in the scroller's local content space, which does not change on scroll.
   - The scroller node gets `transform = translate(layout origin within its parent's space + applied)` and
     `bounds = (−applied, size)`, so its own rectangle lands where it shows (AccessKit applies a node's
     transform to its own bounds too, `accesskit-0.25.2/src/lib.rs:2513-2536`).
   - It also gets `scroll_x`/`scroll_y`.

   A wheel sends exactly one node update. The `Windowed` special case at `access.rs:1088-1095` is deleted:
   lists and plain scrollers follow one rule.

8. **Anchored layers.** At layout, a layer anchored to a node below a scroller reads the anchor through
   `to_window` with the laid offsets. On a commit where its anchor's scroller chain moved, the layer's root
   and subtree are re-placed. That is legitimate work: the layer is in window space. Between commits it
   follows the compositor one commit late, as it does today. Recorded as `anchored_placed`, ungated. A
   compositor-side anchor translation (Chromium's) is a revisit condition, not part of this task.

9. **Caret reveal and `scroll_into_view` work in content space.** The target's box minus the scroller's
   content origin is already its content position, so nothing subtracts an offset any more.
   - `interact/shown.rs:56-60` (`laid_bounds`) documents the space.
   - `caret_reveal` (`place.rs`) reads a field's content box, which has no ancestor scroll in it.
   - Nested reveal walks the `scroller` chain and needs no window coordinates.

10. **Nested scrollers.** The inner scroller's box transform has the outer content transform as its parent,
    and the resolve (§3) composes the two. Latching, chaining and hand-off (`compositor/scroll.rs`,
    ADR-0032) do not change. When a node starts or stops being a scroll container (its overflow appears or
    goes), its children's space changes, so its subtree is re-placed once (failure class 9).

11. **Sticky (ADR-0045, GUI-STICKY not built).** Sticky constraints now read content-space boxes directly,
    and those are stable across scroll, so GUI-STICKY needs no re-layout on scroll. The sticky offset is a
    render-thread displacement on the sticky node's transform. It is applied in the same resolve, after the
    ancestor scroll sum (Chromium's order: scroll, then sticky, then anchor, `property_tree.cc:858-866`).
    ADR-0045 §3 changes as follows:
    - the UI's hit test is the presented `HitView`, which carries the sticky offset already;
    - `to_window` adds the laid sticky offset for anchors;
    - AccessKit gives a sticky node a transform with its offset.

    ADR-0045 §5's per-sticky-node re-send stands, and is the only exception to §7.

12. **LIST-COORDS (D266, D270).** List space is the content space of the list's scroll node. Rows sit at
    `y(i)` in integer list units, converted to f32 once. `V = y(anchor) + anchor.offset` and the built-bounds
    clamp (D270(c)) act only on the `ScrollNode`'s shown offset, which becomes the content transform's
    `scroll`. An in-window wheel therefore places only the scroll node. A one-row shift stays at
    `entering + 2` (D270(b)). A rebase is a layout change and keeps its own counter. LIST-COORDS lands first.
    SCROLL-SPACE then deletes the device-snapped-origin assumption it leaves in `windowed.rs` and in
    `access.rs`.

13. **FRAME-SLOT (ADR-0046, built).** A wheel logs one `Changed(scroller slot)`. Paint, tables, access and
    refs each patch one entry. Paint writes one transform entry, plus the thumb's when it shows.

14. **Compositor-driven scroll (ADR-0015, ADR-0032).** The protocol does not change:
    - the compositor shows `clamp(target, built bounds)` (D270(c));
    - the UI plans from the target;
    - the seen offset reaches the owner;
    - no delta is lost.

    The only difference is that the committed baseline lives in one transform's `scroll` instead of in
    every descendant's offset.

## Peers

- **Chromium (Blink and cc).** This is the model we adopt.
  - The scroll translation node is `translate(−scroll position)`
    (`references/chromium/third_party/blink/renderer/core/paint/paint_property_tree_builder.cc:3945-3953`).
  - A scroll updates that one node directly on the compositor (`DirectlyUpdateScrollOffsetTransform`,
    `:3977-3995`). Content keeps its paint offsets.
  - cc applies scroll, then sticky, then the anchor-position adjustment in one local transform
    (`cc/trees/property_tree.cc:810-866`) and composes to screen per node (`:272-290`). The anchor adjustment
    sums the containers' scroll offsets (`:668-700`).

  Failure reports:
  - The anchor adjustment depends on later nodes, so `stale_forward_dependencies` must re-run them
    (`:695-700`). Our §8 avoids this by placing anchors at layout from laid offsets.
  - Compositor scroll hit tests that disagree with the hit layer's scroll chain fall back to the main thread
    (`cc/trees/layer_tree_host_impl_unittest.cc:9567` `ScrollHitTestIsNotReliable`, `:9598`
    `ScrollHitTestAncestorMismatch`). This is a second path to one judgement, and our §5 keeps one.
  - Sticky must use the offset the transform tree shows (`property_tree.cc:513-519`). The tests for nested
    and clipped sticky are `StickyConstraintChain`, `StickyUnderOverflowHidden` and
    `StickyUnderScrollerWithoutOverflow` (`paint_property_tree_builder_test.cc:6369`, `:6461`, `:6572`);
    nested scrollers are tested by `NestedScrollProperties` (`:4193`).
  - Accessibility keeps bounds container-relative and subtracts the container's `scroll_x`/`scroll_y` when
    composing (`ui/accessibility/ax_tree.cc:1045-1051`). That is our §7, expressed through AccessKit's
    transform.
- **Flutter.**
  - `RenderSingleChildViewport` does what we adopt. A scroll only marks paint and semantics
    (`references/flutter/packages/flutter/lib/src/widgets/single_child_scroll_view.dart:400-403`). Paint
    and hit testing apply the paint offset as a transform (`applyPaintTransform` `:576-579`,
    `hitTestChildren` with `addWithPaintOffset` `:590-601`).
  - `RenderViewport` instead lays out again on every offset change (`rendering/viewport.dart:536`, `:685`,
    `addListener(markNeedsLayout)`). It computes paint offsets at paint (`paintOffsetOf` `:1873`) and hit
    positions at hit time (`:1024-1041`). This is the per-scroll layout cost we reject.
  - Even the single-child path re-marks semantics for the whole subtree on every scroll. §7 sends one node
    instead.
- **GPUI (Zed).** GPUI is immediate mode. Every frame lays out and prepaints under
  `with_element_offset(scroll_offset)` (`references/zed/crates/gpui/src/elements/div.rs:2135`,
  `window.rs:4566`) and inserts hitboxes in window space again (`window.rs:5745`). It is correct after a
  scroll because it rebuilds everything, so a retained engine has nothing to borrow from it.
- **Floem failure test.** `test_clip_aware_hit_testing_after_scroll_clipped`
  (`references/floem/test/tests/scroll_behavior.rs:968-1019`) reproduces a hit test that ignored the clip
  after a scroll. It is the model for our class-26 test.

Gap the peers leave: Chromium's split is per paint layer and keeps main-thread layout in absolute
coordinates. Flutter's sliver viewport lays out on scroll. Nobody keeps a frame whose entries are
bitwise-invariant under scroll and checks it against a cold rebuild. That check is our scroll-invariance
referee.

## Alternatives

- **A. Fold at paint on the UI thread.** Paint would add the scroll sum into each descendant transform and
  clip entry. Rejected because the commit then carries k entries per scroll, paint walks the subtree's
  entries, and the offset lives in more than one entry, against the D270 contract.
- **B. Fully parent-relative boxes and transforms now (P12).** Rejected for this task. It changes every
  reader and the semantics of ancestor moves, and deep coordinates are P12's. §2's `scroll` field becomes
  the local translation once P12 lands, so this ADR is forward-compatible with it.
- **C. Keep folding the offset and make bulk re-placement cheaper.** Still O(descendants) per scroll and
  still re-sends AccessKit bounds. Fails D267(c).
- **D. Lay out on scroll (Flutter `RenderViewport`).** Rejected, as above.
- **E. Rebuild per frame (GPUI).** Rejected for a retained engine.

## Verification

Engine lane: research note, red failure-class tests, a generator edit, then Codex and Claude review. Cap 3.

**Referees (independent of the live path; each shown to catch a deliberately broken variant).**
1. *Scroll-invariance referee.* Fork the frame, set every scroller's offset to a different seeded value cold,
   and rebuild. Every frame entry except the scrollers' `Scroll` must be bitwise equal.
   Broken variant: re-add `applied` into `Placed.offset`.
2. *Window referee.* A test-side brute force walks the cold frame's parent chain and adds each scroller's
   applied and each sticky offset. It is compared with:
   - presented geometry, via `HitView::local` at sampled points and the topmost hit found by a brute-force
     O(N) scan;
   - AccessKit rectangles, composed by `accesskit_consumer`'s own transform math;
   - `to_window` for anchors.

   Broken variants:
   - the resolve drops `scroll`;
   - only the nearest scroller is summed;
   - access forgets the scroller's transform;
   - `to_window` skips a sticky ancestor.
3. `GUI_COLD_CHECK=1` on every scenario and generated step.

**Failure-class tests (red before code).**
- 28: `wheel_in_window_visible` asserts `placed == 1`. It is red today at 53.
- 26: in three nested scrollers, after a wheel and with an overlay and an ancestor clip, the node hit at a
  fixed window point, the hover target, an anchored popover's position and the AccessKit rectangle all match
  the window referee. Modelled on Floem's test.
- 9: a node becomes a scroller later (its content grows) and stops being one. Its subtree is re-placed once,
  and its geometry is correct at both edges.
- 7: a scroller as a component root, a scroller inside a list row, a list inside a scroller, three levels of
  nesting, and a right-to-left scroller.
- 8: a scroller remounted by a key change gets a new instance and content transform. No stale `scroll`
  reaches a reused slot (generation check).
- 3 and 19: a scroller disposed mid-fling. The resolve drops its subtree, and a late seen-offset answer is
  dropped by its owner.
- 13: 10^4 wheels. The resolve tables and children index do not grow, and `interest_moves` stays within its
  bound.
- 31: at rest, the glyph raster path and clipped edges are identical across seeded scroll positions.
- 11: both referees, with their broken variants.

**Generator.** The layout-area seeded generator (`crates/gui/src/layout/referee/frame_slot.rs` and its
`tests.rs`) and `crates/gui-pbt/tests/virtual_list.rs` gain these operations:
- insert or remove a scroller;
- nest a scroller;
- wheel (scroller, delta);
- one fling step;
- a program jump;
- grow or shrink overflow;
- toggle right-to-left;
- open an anchored layer;
- add a sticky node once GUI-STICKY lands.

Every step runs both referees.

**Measure keys** (FRAME-MEASURE, `tools/measures.txt` line for `frame_slot_measure`; EM to grant the claim):

| Case | placed | offset_writes | access_sent | rebases | prop_writes | chunks_recorded | table_walks | interest_moves | resolve_visits |
|---|---|---|---|---|---|---|---|---|---|
| `wheel_in_window_visible` (list, 4 px) | 1 | 1 | 1 (≤ 1 pending perf-DX) | 0 | 1 | 0 | 0 | 0 | recorded |
| `wheel_plain` (50 children) | 1 | 1 | 1 | 0 | 1 | 0 | 0 | 0 | recorded |
| `wheel_nested_outer` (3 deep) | 1 | 1 | 1 | 0 | 1 | 0 | 0 | 0 | recorded |
| `scroll_through_plain` | 1 per step | – | – | 0 | – | – | – | ≤ ceil(travel/4000 px)+1 | recorded |

- `placed`, `prop_writes`, `chunks_recorded`, `table_walks` and `interest_moves` join FRAME_EXACT, where any
  rise is a REGRESS.
- `resolve_visits` and `anchored_placed` are recorded, ungated until RELEASE (D114).
- The harness runs with accessibility on (D267(b)).
- Each gate is shown red with §1 reverted (class 28).

**Landing order** (each step leaves the tree compiling):
1. Red tests, referees and generator operations.
2. `TransformNode.scroll` and the render-thread resolve, while the UI still folds the offset. The resolve
   with `scroll = 0` must equal today's output.
3. Flip `place.rs` §1 and the paint content transform.
4. `FrameNode.scroller` and `to_window`, then move every reader in §5 to it.
5. AccessKit §7, deleting the `Windowed` case.
6. Interest culling §4.
7. Hit-table reuse §6, then the measures.

## Revisit when

- `resolve_visits` per scroll commit exceeds the render thread's frame budget, for example in a scroller
  holding more than about 10^4 transform entries (charts, canvases). Then resolve in the shader from parent
  indices, or give each scroller its own transform table.
- Field data shows anchored layers lagging or costly to re-place under scroll. Then add a compositor-side
  anchor translation (Chromium's anchor-position scroll translation, `property_tree.cc:668-700`).
- P12 lands. `scroll` then becomes a parent-relative translation, and `to_window` folds into the general
  map.
- `interest_moves` dominates scroll-through on large plain scrollers. Then use tiled interest.
- An AccessKit platform adapter mishandles a transform on a scroll container. Then fall back to re-sending
  only the visible children's bounds.
- SCROLL-SPACE finds the hit or access composition cost exceeds the `hit_visits` budgets (D270's revisit).

## Files

Blast radius: every scroll container, and every reader of frame geometry below one.
- `crates/gui/src/layout/place.rs`: `Placed.offset`, `Scroll.interest`, the descendants' `clip`,
  `FrameNode.scroller`, `caret_reveal`.
- `crates/gui/src/layout/frame.rs`: `to_window` and the `scroller` link.
- `crates/gui/src/layout/layers.rs`: the anchor box.
- `crates/gui/src/scene.rs`: `TransformNode.scroll` and the resolved properties.
- `crates/gui/src/paint.rs`: the content transform, interest culling, hit-table reuse.
- `crates/gui/src/compositor/mod.rs` and `compose.rs`: resolve on apply, the children index, the live-delta
  baseline.
- `crates/gui/src/gpu/words.rs`: reads the resolved offsets.
- `crates/gui/src/access.rs`: the scroller transform, and deleting the `Windowed` case.
- `crates/gui/src/interact/shown.rs` and `crates/gui/src/scroll.rs`: `scroll_into_view`.
- `crates/gui/src/effects.rs`: regions in layout space.
- `crates/gui/src/overlay.rs`, `devtools.rs`, `inspect.rs` and `testing.rs`: move to `to_window`.
- `crates/gui/src/list/virtual_list/windowed.rs`.
- Tests that read `FrameNode` bounds below a scroller directly move to the `testing.rs` helpers.
