# Research: why the scroll range keeps breaking, and the root-cause design (SCROLL-OVERFLOW-RANGE, issue 148)

**Decisions:**
- D405: in-flow bounds are emitted at placement.
- D406: the algorithm emits the scroll origin.
- D407: extent and permission are separate.
- D408: the referee is judged against Chrome goldens first.
- D409: the scope call for round 2.

The orchestrator accepted the design on 2026-12-12. Follow-ups:
- issue 1091, owner performance-dx-lead: §5.A, a hidden/hidden box scrolled from code;
- issue 1092, owner architect: §5.B, failure-class numbering;
- issue 1093, owner architect: §5.C, ADR-0052 `place` in-flow bounds, override and origin;
- issue 1094, owner performance-dx-lead: D407's per-wheel permission check and its budget.

Architect note, 2026-12-12. This note covers research and design only. No source was edited and no tests were run.
Every claim about our code comes from reading it at the round-2 working tree. A claim marked **(read, not run)** has
a code path and no repro yet.

Governing decisions: ADR-0042 (overflow is not a layout answer, with amendments D127 and D129), ADR-0032 (scroll
order) and ADR-0052 (proposed: layout is one public protocol). This note builds on the first research note,
`docs/research-2026-12-12-scroll-overflow-range.md`, and the two round-1 reviews
(`docs/m10/review-scroll-overflow-range-r1-{claude,codex}.md`).

## 0. Goal, invariant, owner, workload

- **User-visible goal.** A scroll container scrolls exactly as far as Chrome scrolls it, in every direction and
  writing direction. User input moves only the axes that Chrome lets the user move. A program can move any axis of
  a scroll container, as `scrollTo` can in Chrome.
- **Invariants and owners.**
  - **I-extent.** Owner: the layout engine (`crates/gui/src/layout/engine`). A node's `scrollable_overflow_rect` is
    CSS Overflow 3 §2.2's scrollable overflow as Blink computes it. It equals a cold layout's after every edit
    (ADR-0042).
  - **I-origin.** Owner: the placing algorithm. On each axis, the side the scroll origin sits on is decided once,
    by the algorithm that placed the children. Every consumer reads that decision.
  - **I-permission.** Owner: style, published by placement and enforced by input routing (compositor and UI
    fallback). Whether user input may move an axis depends only on that axis's computed `overflow`. It never
    depends on the size of the range.
- **Target workload.** ScrollArea, message scrollers, chat logs (reversed columns), data tables (grid) and
  10,000-row lists. A range update reads one retained rect, O(1) for each scroller (ADR-0042 bound). A wheel event
  checks permission in O(1).

## 1. System model

Each fact that the range depends on is created at one place in the pipeline. The bugs sit wherever a later stage
works the fact out again from what reaches it.

| Fact | Where it is created (who knows it) | Where it is consumed | Who derived it in round 1 |
|---|---|---|---|
| A child's in-flow offset, before the relative inset | Inside each algorithm, before it adds `relative_inset` (flex `position`, block `inflow_position`) | The in-flow bounds | The final `c.location`, after the inset (flex.rs:2311, row.rs:1532, block.rs:1046 at r1) |
| The block-end margin (the margin strut, including margins that collapse through from grandchildren) | Block's margin-collapsing state (`commit_strut`) | The in-flow bounds | The child's own `margin.bottom` (block.rs:1019 at r1) |
| The grid area (track span, empty tracks included) | Grid's track sizing and alignment | The in-flow bounds | Union of the items' margin boxes (grid.rs:1573, :1810 at r1) |
| The scroll origin per axis (reverse, wrap-reverse, typed `reverse`, RTL) | The algorithm that chose the main/cross start | `ScrollClip`, the in-flow margin clamp, the range's signed ends | Three places: `ScrollClip::flex` (overflow.rs:85) with wrap-reverse, `place.rs:768-775` without wrap-reverse, and typed's `f.scroll.into()` (typed.rs:2075) with no reverse at all |
| End padding | The container's style | The in-flow bounds only | The whole union, in the old `finish` (ADR-0042 rule 4, from old Taffy) |
| User permission per axis | The computed `overflow-x/-y` | Wheel latch and move, fling, selection autoscroll | The range's magnitude (`wheel_takes`, compositor/scroll.rs:1658-1660; `held` :785-788; UI route interact.rs:3066-3073; autoscroll interact.rs:3934-3975) |

Data flow: algorithm places a child → `record_overflow` (contribution) plus `record_inflow` (in-flow bounds) →
`Union` → node `scrollable_overflow_rect` → `place.rs` range and signed ends → `frame::Scroll` → compose →
`ScrollNode` → `wheel_takes`/`held`/`scroll_node` and the UI fallback.

### Five whys: why does the overflow rect come out wrong in so many shapes?

1. **Why are six shapes wrong?** The in-flow bounds were computed from each child's final box: its location after
   the relative inset, its own margin, and the item box.
2. **Why from the final box?** Overflow was computed where the Taffy-inherited code computes it. That is
   `overflow.union(contribution(location, …))`, called after the child has been placed. The in-flow term was added
   there as extra arithmetic on the same inputs.
3. **Why does that site lack the right inputs?** Blink's terms are state that lives inside each algorithm:
   - the offset before the inset;
   - the end margin strut;
   - the track span;
   - the scroll origin.
   Once the final box exists, that state is gone. Peers that compute after the fact lose it in the same way:
   - Servo's TODO "This should consider the box in pre-relative-adjusted position state"
     (`references/servo/components/layout/fragment_tree/fragment.rs:283`);
   - Taffy adds `main_relative_inset` into `location` before it pads (`references/taffy/src/compute/flexbox.rs:2653-2660`,
     contribution at `:2719-2731`);
   - Taffy's grid pads the union of the items, not the tracks (`references/taffy/src/compute/grid/mod.rs:954-970`).
4. **Why did no test catch it?** Two reasons:
   - The referee (`tests/common/scrollable_overflow.rs` at r1) was built from the same final boxes (`c.location`,
     `c.margin`), so it agreed with the bug (classes 11 and 35).
   - The Taffy fixtures compare us with a Taffy that has the same three gaps.
5. **Why does each review find a new shape?** "In-flow bounds" and "scroll origin" have no owner and no contract:
   - No type says that an algorithm which places children must emit its in-flow bounds from its own geometry.
   - No type says that the origin is an output of the algorithm.
   So each site, and `place.rs`, works out its own piece, and every new shape tests one of those copies.

**Structural cause: yes.** The rect was computed after the fact from final boxes, while Blink emits the in-flow
bounds from each algorithm's own geometry at the moment of placement
(`references/chromium/third_party/blink/renderer/core/layout/box_fragment_builder.cc:285-370`). Round 2 has already
moved most sites to that model (`inflow_position`, `inflow_end_margin`, grid tracks at grid.rs:1663-1672). What is
still missing is the *contract* (one function, one owner, a check). The origin also still has three sources.

### Five whys: why did a vertical ScrollArea take a sideways wheel?

1. Why did the wheel move x? `wheel_takes` returned true, because `range.end.0 > range.start.0`.
2. Why was the range nonzero on a hidden axis? Issue 148 correctly made the range include descendant overflow. A
   hidden axis has a range in Chrome too: `scrollTo(500, 0)` reached (300, 0).
3. Why did a nonzero range mean "takes input"? Before issue 148, a hidden axis almost always had a range of 0. The
   magnitude was standing in for the permission. The two values agreed by accident.
4. Why had nobody separated them? The frame `Scroll` and `ScrollNode` carried only the range. The permission had
   nowhere to live, so every consumer used the one value that was there.

**Yes, permission and extent were one conflated concept.** Chrome keeps them as two fields. The extent comes from
layout. The permission is `user_scrollable_horizontal`/`_vertical` on the cc scroll node, derived from style
(`references/chromium/cc/trees/scroll_node.h:58-59`,
`references/chromium/third_party/blink/renderer/core/paint/paint_property_tree_builder.cc:3780-3783`). The
engineer's class 49, "Permission read from a magnitude", names this correctly.

## 2. Peer evidence

### Blink: extent

- **Rule.** Scrollable overflow is the union of four terms:
  - the padding rect;
  - each child's contribution (its border box, united with its own scrollable overflow unless it clips);
  - the in-flow bounds, padded on every side (scroll containers only);
  - all of it cut at the scroll origin.

  `ScrollableOverflowCalculator::Result` is at
  `references/chromium/third_party/blink/renderer/core/layout/scrollable_overflow_calculator.cc:117-131`.
  `AdjustOverflowForScrollOrigin` is at `:235-258`. `ScrollableOverflowForPropagation` is at `:261-320`.
- **Where the in-flow bounds come from.** `BoxFragmentBuilder::AddChild` (`box_fragment_builder.cc:285-370`). It is
  the one choke point every algorithm places children through, and only a scroll container records them (`:295`).
  It records:
  - **The offset before the relative inset**: "Use the original offset (*without* relative-positioning applied)",
    `:319-321`.
  - **The end margin strut in block flow**: `end_margin_strut.Append(margins.block_end)`, `:305-316`. A
    self-collapsing block uses only the difference.
  - **Margins clamped by origin**: the margin on the side the container scrolls toward may be negative, down to
    minus the fragment size; the far margin is clamped to 0 or more (`:323-358`, using `HasTopOverflow`/`HasLeftOverflow`).
  - **Empty fragments too**: "Even an empty (0x0) fragment contributes" (`:365-369`).
  - **Not out-of-flow boxes**: they contribute through `AddChild` on the calculator, not through the in-flow bounds.
- **Override for grid.** Grid calls `SetInflowBounds` with the full track span:
  `references/chromium/third_party/blink/renderer/core/layout/grid/grid_layout_algorithm.cc:169-180`. The comment
  there reads: "grid is unique in that the inflow-bounds are the size of the grid, and *not* where the inflow grid
  items are placed". Grid-lanes does the same (`grid_lanes/grid_lanes_layout_algorithm.cc:730`).
- **The contract is enforced.** An `AddChild` with `relative_insets` sets `needs_inflow_bounds_explicitly_set_`
  (`box_fragment_builder.cc:252`). When a scroll container's fragment is built, Blink DCHECKs that the algorithm then
  called `SetInflowBounds` (`physical_box_fragment.cc:205-207`; setter at `box_fragment_builder.h:584-591`). So
  Blink turns "in-flow bounds taken from inset positions" into a debug fault instead of leaving it as a silent wrong
  range.
- **Scroll origin.** One virtual function per box, read by everyone: the calculator (`scrollable_overflow_calculator.cc:86-87`),
  the builder's margin clamp (`box_fragment_builder.cc:330-331`), and out-of-flow placement (`out_of_flow_layout_part.cc:556-557`):
  - **Base rule**: `LayoutBox::HasTopOverflow` and `HasLeftOverflow` follow writing mode and direction
    (`layout_box.cc:3138-3165`).
  - **Flex override**: it also considers flex-direction reverse and wrap-reverse
    (`flex/layout_flexible_box.cc:20-45`, `:76-82`). Column-reverse swaps block start and end; wrap-reverse in a
    column swaps inline start and end.
- **Edge cases and known gaps.**
  - Blink's own TODO "Handle fill-reverse for inflow bounds" (`box_fragment_builder.cc:449`).
  - A fieldset legend taller than the border is not handled (`scrollable_overflow_calculator.cc`, the padding-rect TODO).
  - Fragmentation is excluded (`!IsFragmentainerBoxType()`).

### Blink and cc: permission

- **Where permission comes from.** `PaintLayerScrollableArea::UserInputScrollable` reads only the axis's overflow
  style: `scroll` or `auto` allows user input; `hidden` does not (`paint_layer_scrollable_area.cc:854-880`). It is
  copied into the scroll paint node (`paint_property_tree_builder.cc:3780-3783`) and then into
  `cc::ScrollNode::user_scrollable_horizontal`/`_vertical`.
- **How input uses it.**
  - Latching skips a node that is user-scrollable on neither axis (`references/chromium/cc/input/input_handler.cc:2381-2385`).
  - `CanConsumeDelta` runs the delta through `ComputeScrollDelta` (`:2462-2492`).
  - `UserScrollableDelta` zeroes a denied axis (`:2704-2713`).
  - `ScrollTree::ScrollBy` zeroes it again before clamping (`references/chromium/cc/trees/property_tree.cc:2455-2466`).
  - Overscroll elasticity also checks it (`cc/input/scroll_elasticity_helper.cc:130`).
- **User scrolls versus programmatic scrolls.** A scroll-into-view of type `kUser` keeps the old offset on a denied
  axis (`paint_layer_scrollable_area.cc:2566-2571`). Selection autoscroll is `kUser`
  (`layout/layout_box.cc:1550-1565`). Programmatic scrolls (`scrollTo`, focus reveal) are not masked, which is the
  Chrome 145 `scrollTo(500, 0)` → (300, 0) measurement in the handoff.

### Taffy (current)

- **Rule.** `compute_scrollable_overflow_contribution`
  (`references/taffy/src/compute/common/scrollable_overflow.rs:41-104`):
  - the end padding extends only the in-flow child's margin edge (`:89-101`);
  - a box that is a scroll container in one axis clips both (`:61-64`);
  - wholly unreachable boxes are dropped (`:80-87`).
- **Scroll origin travels with the rect.** `ScrollableOverflow::new(rect, reversed)` encodes the per-axis reversed
  flags in the output (`references/taffy/src/tree/layout.rs:23-35`). `Layout::scroll_width`/`scroll_height` read
  the flags (`:799-820`). The algorithm that knows the origin is the one that writes it (`finalize_scrollable_overflow`,
  `scrollable_overflow.rs:107-131`, called from flexbox `:581`, `:637`, grid `:966`). No consumer re-derives it.
  Its tests name the shapes:
  - `wrap_reverse_lines_overflow_above_the_scrollport` (`tests/hand_written/scrollable_overflow.rs:387`);
  - `flex_reversed_origins_include_negative_overflow` (`:356`);
  - `reversed_flex_scroll_ranges_include_padding_and_exclude_borders` (`:525`).
- **Where it differs from Chrome** (each one is a round-1 finding):
  - **Relative inset**: the inset is included in `location` (`flexbox.rs:2653-2660`).
  - **Grid**: it pads the item union, not the tracks (`grid/mod.rs:954-970`).
  - **Block-end margin**: excluded on purpose (`block_end_margins_do_not_extend_scrollable_overflow`, `:15-50`),
    while Chrome includes the end strut (golden 70×30).
  - **Negative end margin**: Taffy pads by `max(0, padding + margin)` (`:91-100`), not Blink's per-margin clamp.
    The −30 px golden agrees only because the child's border box also bounds the edge.
- **Lesson.** Taffy is a peer, not a referee, for these terms.

### Servo

- **Rule.** A post-pass over the finished fragment tree:
  - `calculate_scrollable_overflow` is at `references/servo/components/layout/fragment_tree/box_fragment.rs:655-753`.
  - Children contribute through `scrollable_overflow_for_parent` (`:592-636`).
  - The padding contribution is each child's `margin_rect()`, grown by padding (`:723-750`;
    `fragment.rs:279-305`).
- **Known bugs, all from computing after the fact.**
  - **Relative inset**: the pre-relative position is a TODO (`fragment.rs:283`). This is our F2(a).
  - **Margins**: it uses the child's own margin, not the strut, and has no grid track span.
  - **Scroll origin**: it comes from the writing mode only (`style_ext.rs:1135-1142`), so a flex reverse direction
    gets no reversed origin. This is Codex #1.
  - **Spec gap**: its comment quotes the spec's "additional padding … for place-content: start and end"
    (`box_fragment.rs:682-684`, `:712-724`), which no engine implements as worded.

### Ladybird (second permission peer)

`wheel_scrollable_axes` (`references/ladybird/Libraries/LibWeb/Rust/src/painting/chrome_geometry.rs:196-215`)
computes, per axis:

    style ∈ {auto, scroll}  AND  overflow extent > scrollport

It keeps permission and extent as two terms joined by AND, so a range is never read as permission. The same axes
decide whether a scrollbar is drawn (`:319`, `:341`).

## 3. Mental models, each applied

- **Single source of truth.**
  - **In-flow bounds**: the placing algorithm owns them, and it records them at placement through one
    origin-aware function. This changes:
    - `inflow_bounds` and `flex_bounds` (overflow.rs:214, :223) merge into one function that takes the origin;
    - no site passes a final `c.location`.
  - **Scroll origin**: the algorithm owns it. This changes two places:
    - `place.rs:768-775` stops deriving `reverse_x`/`reverse_y` from `flex_direction`;
    - typed's `ScrollClip` (typed.rs:2075) stops ignoring `reverse`.
    Today the origin has three sources and they disagree:
    - **wrap-reverse**: `ScrollClip::flex` cuts the bottom while `place.rs` measures the range from the bottom
      **(read, not run)**;
    - **typed `column().reverse()`**: it places from the bottom (typed.rs:1633-1663) under a `Forward` clip, so a
      reversed chat column that overflows loses its overflow **(read, not run)**.
- **Separation of concerns: extent versus permission.**
  - The extent is a layout output (I-extent).
  - The permission is a style output (I-permission).
  - They meet only in input routing, as `user_range()`.

  **This changes:** `wheel_takes`, `held`, `scroll_node`, the fling and selection autoscroll stop reading `range()`.
- **Inversion: how a wrong range could be made unrepresentable.**
  - **Extent.** The default in-flow bounds come from the placement call itself, using the offset the algorithm
    passed before any inset (as Blink's `AddChild` does). Only an explicit override (grid) can replace them. A debug
    check, Blink's DCHECK, faults a scroll container whose algorithm placed in-flow children with an inset but set
    no in-flow bounds.
  - **ADR-0052.** Its `place(i, at)` (`docs/adr/0052-layout-is-one-public-protocol.md:191`) already maps
    `position: relative` to a style transform applied after placement (`:512`). Under that protocol, "the in-flow
    bounds are what `place` was told" follows from the API shape: a user layout cannot get it wrong.
  - **Permission.** User-input code never sees the raw range. `ScrollNode::user_range()` collapses a denied axis to
    `[pos, pos]`, and the raw range is renamed `program_range()`, so every caller has to choose one. Then a wheel on
    a hidden axis cannot move it: the clamp keeps it where it is, and `wheel_takes` returns false. These are cc's
    `UserScrollableDelta` and `ScrollBy` semantics.
- **Chesterton's fence.** Each fence here, and whether it stays:

  | Fence | Why it exists | Decision |
  |---|---|---|
  | Permission packed into `ScrollInput` with the list band (frame.rs:622-655) | Keeps `FrameNode` at 1,768 bytes, a per-node memory budget for millions of nodes | Keep it. Read it through a named accessor. |
  | `wheel_takes` takes a wheel held against an edge | The overlay scrollbar still shows, as in Chrome (compositor/scroll.rs:1652-1657) | Keep it. Only feed it `user_range`. |
  | The direct-child walk in `place.rs` (:727-760) | Serves tracked handles and the first row of a list, not the range | Keep it. |
  | The old `finish`, which padded the whole union | Old Taffy's rule | Remove it. Taffy itself changed (#1114-1117, CHANGELOG), and Blink pads in-flow only (`scrollable_overflow_calculator.cc:117-131`). |
  | Taffy's deliberate block-end exclusion | Taffy's own spec reading | Do not follow it. Chrome is our reference (D185), and golden 70×30 pins it. |
  | Blink's asymmetric negative-margin clamp | It keeps the bounds' size non-negative (`box_fragment_builder.cc:359-362`) | Keep it, exactly. |
  | The primitives ScrollArea checks `bars` before a key scroll (scroll_area.rs:1088-1102) | `bars` is the same value that sets the overflow style (:791-795), so it is the same source, not a derivation from magnitude | Keep it. A key scroll is a user scroll (Chrome's keyboard scroll is `kUser`). |
- **An independent oracle.** The ground truth is Chrome 145's goldens. The spec model is a second referee and must
  first match every golden. Independence rules:
  - The model reads only the inputs (the description's styles and sizes) and an independent box producer:
    Taffy 0.15.1 for CSS, or the typed generator's model. It never reads the engine's in-flow geometry: not
    `c.location` from our engine, not `inflow_position`, not `inflow_end_margin`, not the engine's tracks, not
    `ScrollClip`.
  - It may read engine boxes only where the same step judges those boxes against an independent box referee.
  - **Every term of the model must be load-bearing.** A meta-test deletes each term in turn (pre-inset offset,
    strut, tracks, origin per cause, padding only on in-flow, negative-margin clamp, nested-scroller cut, per-axis
    clip, containing-block ownership). Each deletion must make at least one golden fail. A term no golden can kill
    is an interpretation nobody has measured (class 35). It needs a golden before it can judge the engine.
- **Two more models.**
  - **"Make it work, then make it right" stops here.** Each review so far patched one shape. The class closes only
    when the contract exists.
  - **Pre-mortem.** If round 3 fails, the likeliest reason is an origin cause nobody pinned (wrap-reverse, typed
    reverse, RTL plus wrap-reverse). That is why the list in §4.4 enumerates the causes.

## 4. Root-cause design

### 4.1 In-flow bounds are emitted at placement (I-extent)

- **One function.**
  `overflow::inflow_bounds(at_pre_inset, size, margins: Rect, end_strut: Option<f32>, padding: Rect, origin: Point<bool>) -> Rect`.
  It is Blink's `AddChild` block (`box_fragment_builder.cc:296-370`) in our inline-start frame:
  - when `end_strut` is set, it replaces the block-end margin;
  - the margin on the origin side may be negative, down to `-size`; the other margin is clamped to 0 or more;
  - the padding is added on the far side of the origin on each axis, and on the near side for a reversed axis
    (Blink pads all four sides, then cuts at the origin).

  It replaces `inflow_bounds` and `flex_bounds`. Every algorithm calls it. None does its own margin arithmetic.
- **Each algorithm passes its own geometry, never the final child box:**

  | Algorithm | Offset before the inset | End margin | Override |
  |---|---|---|---|
  | block | `inflow_position` (block.rs:1197) | `inflow_end_margin`, the strut (block.rs:1198, :1435) | none |
  | flex, row | `position(0, 0)` / `position(Size::ZERO)` (flex.rs:2307, row.rs:1543) | own margin | none |
  | stack, typed | the slot position before any style translate | own margin | none |
  | grid (both paths) | — | — | the track span, empty tracks included (grid.rs:1663-1672, :1800-1821), as Blink's `SetInflowBounds` |
  | inline | the line box | — | none |
  | out-of-flow | never in-flow; contributes to its containing block (D129) | — | — |

- **The contract check (debug and test builds).** Blink's
  `needs_inflow_bounds_explicitly_set_` (`box_fragment_builder.cc:252`, `physical_box_fragment.cc:205-207`): if a
  scroll container's algorithm placed an in-flow child and recorded no in-flow bounds, `Union::finish` reports a
  fault that names the algorithm. It is cheap (one counter) and catches the next algorithm that forgets, including
  a user layout under ADR-0052.
- **What does not change.** ADR-0042's escape index, the bound "O(1) per scroller per range read", and the measures.
  In-flow bounds go into `base`, because they change only when the algorithm runs (as the child box does).

### 4.2 The scroll origin is an output of the algorithm (I-origin)

- The algorithm that builds `ScrollClip` records the per-axis `reversed: (bool, bool)` on the node's layout, two
  bits beside `scrollable_overflow_rect`, in the same step. It covers three causes:
  - flex `*-reverse` and `wrap-reverse`, from `reverse_axes` (overflow.rs:196);
  - typed `reverse`, on the main axis;
  - nothing else in horizontal writing modes.
- RTL is not a "reversed" flag. Our rect is in the inline-start frame (round 1), so RTL is handled by the frame, and
  RTL plus `row-reverse` is reversed in that frame. Blink's `HasLeftOverflow` (`layout_box.cc:3156-3165`) and the
  flex converter (`layout_flexible_box.cc:20-45`) give the same result once the frame mirrors.
- `place.rs` reads `l.scroll_reversed` (name to be decided). The derivation at `:768-775` is deleted. The signed ends
  (`start = -max`, `end = 0` on a reversed axis) stay as they are.
- **Why stored, not a function of style (Blink's way).**
  - Under ADR-0052 a user layout has no `Style` ("No `Style`: the CSS vocabulary is not visible to a layout",
    `0052:200`), so only the algorithm can know its origin. Taffy reached the same answer (`layout.rs:23-35`).
  - It costs two bits.
  - It cannot go stale: the origin changes only when the container's own style changes, and that reruns its
    algorithm.
- **Handle coordinates.** Chrome reports `scrollTop = -100` for column-reverse, and `scrollLeft = 100` for RTL
  `row-reverse`. Our handle is in the inline-start frame, so the RTL `row-reverse` x is −100. That is a documented
  mapping (round 2), not a bug. Keep it in the ScrollHandle docs.

### 4.3 Permission lives on the scroll node and only user input reads it (I-permission)

- **Source.** `user_axes(style)` applies CSS Overflow 3 §3.1's computed values: per axis, user input is allowed
  when the computed overflow is `scroll` or `auto`. It is published on `frame::Scroll` (round 2 has done this,
  `ScrollInput`) and copied into `ScrollNode` at compose. It is style-derived, so cold equals live with no extra work.
- **Enforcement by type.**
  - `ScrollNode::user_range(pos)` and `frame::Scroll::user_range()` give `[pos, pos]` on a denied axis.
  - `range()` is renamed `program_range()`.
  - **User consumers** (`user_range`):
    - `held` and `scroll_node`, which also feeds the `asked` mask (compositor/scroll.rs:785-842);
    - fling and resampling (:1233-1311);
    - the UI-thread wheel route `can_scroll` and `takes` (interact.rs:3066-3073);
    - the UI wheel `add` (:1529, :3176);
    - selection autoscroll (:3934-3975), which is `kUser` in Blink (`layout_box.cc:1550-1565`).
  - **Programmatic consumers** (`program_range`): `ScrollHandle` jumps and `reveal`, focus reveal (interact.rs:4360-4392)
    and accessibility scroll actions.
  - A node allowed on neither axis is skipped while latching and chaining, as cc does
    (`input_handler.cc:2381-2385`). This follows directly from `wheel_takes(user_range)`.
- **Why not mask the range in `place.rs`.** Masking there would break `scrollTo` on a hidden axis (Chrome 145:
  (300, 0)), and it would bring back the conflation.
- **ADR-0032.** This is a short amendment: ordering is unchanged. The permission only decides which deltas exist.

### 4.4 Referee design

- **Ground truth.** Chrome 145 goldens (`chrome_layout`, `scroll` lines, ±1 px).
- **Second referee.** The spec model (`tests/common/scrollable_overflow.rs`), judged against every golden first. It
  then checks the retained tree after seeded edits, plain and cold. Round 2 does this in
  `scroll_inflow_model_matches_chrome_and_judges_seeded_edits`.
- **Meta-test.** Each model term deleted in turn kills at least one golden (§3).
- **Typed.** The typed referee keeps computing from the generated inputs. Its boxes are judged by the typed model in
  the same step.
- **Permission.** A property table: `overflow_x, overflow_y ∈ {visible, clip, hidden, scroll}`, with the spec's
  computed-value fixup, written from the spec table and not from `user_axes`. For each row it runs:
  - a wheel on x, on y and diagonally;
  - a fling;
  - a selection autoscroll;
  - a `ScrollHandle` jump.

  The expected values come from CSS Overflow 3 §3 and the Chrome 145 measurement. The broken variant reads
  permission from the range and must fail. That is class 49.

Shapes that must be pinned by a Chrome golden (✓ = already in `scroll_descendant*`, `scroll_inflow` or `overflow`):

| # | Shape | Pins |
|---|---|---|
| 1 ✓ | Wide label in a fixed row (LTR, RTL) | Descendant propagation |
| 2 ✓ | Nested scroller, hidden wrapper | Border box only |
| 3 ✓ | Bordered descendant | Border translation |
| 4 ✓ | Mixed child and parent direction | Reflection |
| 5 ✓ | Relative inset, block and flex | Offset before the inset |
| 6 ✓ | Relative shift with end padding | The shifted border still contributes, padding does not |
| 7 ✓ | −30 px end margin with padding | Negative-margin clamp |
| 8 ✓ | Margin collapsing through from a grandchild | End strut |
| 9 ✓ | Sparse 300×300 grid; empty second row | Track span |
| 10 ✓ | `column-reverse` | Reversed y origin |
| 11 ✓ | RTL `row-reverse` | Reversed x in the mirrored frame |
| 12 ✓ | Hidden x, 500 px descendant: wheel and `scrollTo` | Permission versus extent |
| 13 | `flex-wrap: wrap-reverse` row and column (LTR, RTL) | Origin cause 2 (Taffy `:387`) |
| 14 | Typed `column().reverse()` / `row().reverse()`, through a CSS twin of the fixture | Origin cause 3 |
| 15 | Positive start margin in a reversed axis; negative start margin of more than the size | Origin-side clamp (`box_fragment_builder.cc:337-350`) |
| 16 | Self-collapsing last child (empty block with margins) | The `is_self_collapsing` branch (`:309-316`) |
| 17 | Zero-size in-flow child at the far end | "Even an empty fragment contributes" (`:365`) |
| 18 | Absolute child under a static wrapper inside the scroller | Not in-flow, so no padding (D129) |
| 19 | `overflow: hidden / visible` (computed `hidden / auto`) | Permission fixup on y |
| 20 | Grid with `justify-content: end` in RTL | Aligned track offsets in the mirrored frame |

## 5. The task call

**Round 2 of SCROLL-OVERFLOW-RANGE carries all of it, bounded to this list.** Everything in it is either a round-1
finding or the same class closed at its owner:

1. **In-flow bounds.** One origin-aware `inflow_bounds` (§4.1), every site through it, and the debug check.
2. **Origin.** Recorded by the algorithm, read by `place.rs`, typed `reverse` included (§4.2). Goldens 13 and 14.
3. **Permission.** `user_range`/`program_range` and the consumer table (§4.3). This is a regression this task
   introduced, so the task cannot merge without it, and a merge that masks the range in `place.rs` would be the
   "cheaper wrong shape" AGENTS.md forbids.
4. **Referee.** The meta-test, goldens 13-20, and the permission property table (§4.4).

- **Split rule.** If round 2 cannot land item 3 together with items 1, 2 and 4, item 3 goes to its own engine-lane
  task, SCROLL-USER-AXES (dispatch area, ADR-0032 amendment). SCROLL-OVERFLOW-RANGE then waits for it instead of
  merging with F1 open.
- **Round 3 is verify only.** Each finding of the same class after that comes back to the architect. It does not
  get a round 4.

**Out of scope. These get filed with `guard.py issue`, not built here:**

- **A. A `hidden/hidden` box with no `ScrollHandle` is not a scroll node** (`place.rs:707-710`). Chrome scrolls it
  on focus reveal and `scrollTo`, and `overflow: hidden/visible` (computed `hidden/auto`) makes y user-scrollable.
  Making every clipping box a scroll node changes compositor node counts. It needs a performance-dx-lead budget
  consult (owner: architect plus performance-dx-lead).
- **B. A failure-class number collision.** The engineer's class 49 ("Permission read from a magnitude") is in the
  canonical `docs/failure-classes.md`. ADR-0052 and ADR-0053 use provisional 49-56 (`0052:137`, `:462`, `:668`).
  The canonical file wins. ADR-0052 and ADR-0053 renumber at acceptance (owner: architect, EXTEND-ADR).
- **C. ADR-0052 protocol.** `place` must record in-flow bounds by default, and the protocol needs one override
  (`cx.inflow_bounds(rect)`, Blink's `SetInflowBounds`) and an origin output on the layout's answer. To be written
  into ADR-0052 before P1 (owner: architect).

## 6. Evidence that would show this design is wrong

- **A golden that needs a term known only after placement.** For example, Chrome implementing the spec's
  "additional padding for place-content: end" (Servo `box_fragment.rs:712-724`), or alignment overflow that moves
  after the in-flow bounds are recorded. The in-flow bounds would then need a finish-time term, and the "recorded at
  placement" contract would be incomplete.
- **A Chrome measurement in which user input moves a `hidden` axis.** For example: keyboard scrolling, find-in-page,
  or a `kUser` scroll-into-view that Chrome does not mask. Or one in which a programmatic path is masked. Either
  breaks the user/program split.
- **A rising measure.** Recording the origin and the in-flow bounds at placement raises `layout_calls`,
  `layout_misses`, `overflow_walk` or `layout_scan` at 100/1,000/10,000 rows, or `FrameNode` grows past its
  assertion. The mechanism would then cost a budget it does not buy.
- **Origin data that does not fit two bits.** A user layout under ADR-0052 needs an origin that two bits cannot
  express, such as a centre-anchored canvas (Blink's `scrolls_all_directions_`, `scrollable_overflow_calculator.cc:84`).
  The origin output would then need a third state: both directions reachable.
- **A meta-test term no golden can kill, where Chrome cannot express the shape** (typed-only constructs). The
  oracle would then need a second independent source, a hand-derived spec case reviewed by both families, and the
  "goldens are ground truth" rule would need a documented exception.

## 7. Decision rows (proposed, not recorded)

- **architect / architecture.** "In-flow bounds are an output of the placing algorithm. They are recorded at
  placement from the offset before the relative inset, the block-end margin strut and, for grid, the track span,
  through one origin-aware function with a debug check. Nothing derives them from final child boxes." Why:
  - Blink `box_fragment_builder.cc:285-370`, `grid_layout_algorithm.cc:169-180`, `physical_box_fragment.cc:205-207`;
  - Servo and Taffy show the after-the-fact failure (`fragment.rs:283`, `flexbox.rs:2653-2660`);
  - six Chrome 145 goldens;
  - it amends ADR-0042 rule 4's `finish`.
- **architect / architecture.** "The scroll origin per axis is emitted by the algorithm with the overflow and read
  by placement. No consumer re-derives it from style." Why: there are three disagreeing sources today
  (`place.rs:768-775`, `ScrollClip::flex`, typed `f.scroll.into()`). This follows Taffy `layout.rs:23-35`, and
  ADR-0052 layouts have no `Style`.
- **architect / architecture (api-dx jointly with performance-dx-lead for the per-wheel check).** "Scroll extent
  and user permission are separate. Permission is the computed overflow per axis, carried on `ScrollNode`. Every
  user-input path reads `user_range()`, and programmatic paths read `program_range()`." Why:
  - cc `UserScrollableDelta` and `ScrollBy`, `input_handler.cc:2381-2385`;
  - Blink `UserInputScrollable`;
  - Ladybird `wheel_scrollable_axes`;
  - the Chrome 145 wheel and `scrollTo` measurement;
  - it amends ADR-0032.
- **architect / architecture (verification).** "A scroll-range referee is judged against Chrome goldens first, and
  each of its terms must be killed by at least one golden. It never reads the engine's in-flow geometry or origin."
  Why: class 35 at r1.
- **architect / architecture (scope).** "F1 and F2, the origin unification and the referee meta-test stay in
  SCROLL-OVERFLOW-RANGE round 2. Permission splits to SCROLL-USER-AXES only if it cannot land with them, and the
  range task does not merge without it. Hidden-box scroll nodes (A), class renumbering (B) and the ADR-0052
  protocol hooks (C) are filed." Why: F1 is this task's own regression, and the rest closes the class at its owner.
