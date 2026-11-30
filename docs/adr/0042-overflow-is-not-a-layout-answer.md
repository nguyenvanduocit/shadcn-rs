# 0042. Overflow is not a layout answer

Status: accepted 2026-11-30 (architect, GATE no-go on Lay, issue 145; D122 task LAY-OVERFLOW). Amended by D127 (scope of "sibling-independent", per-axis clip rule) and D129 (an out-of-flow box's overflow belongs to its containing block). Not yet built.
Supersedes the ADR-0014 "As built" clause that a boundary whose scrollable overflow changed passes the change up
(`0014-...md:209-210`, built as `relayout()`'s `outer = true`, `crates/gui/src/layout/engine/mod.rs:1259-1261`).
It also amends ADR-0014's and ADR-0027's verify rule: a node whose content changed is checked against its old
answers on what its parent's algorithm reads, and its scrollable overflow is not part of that check.

## Context

GATE measured a fixed 300 px typed column with 1,000 keyed `fixed(20)` rows. Renaming one row so that its label
gets wider while staying inside the row costs 1,005 layout calls (3 misses). A rename that keeps the width costs 2.
The row is a relayout boundary, so its size cannot change. Its own scrollable-overflow rect does change, because its
label's box moved inside it. `relayout()` treats that as a change its parent must see, so the parent's algorithm runs
again and asks all 1,000 children, mostly as cache hits. This breaks the principle "no per-row work in a long list".
Every eager keyed family (tables, menus, form lists) would hit it on each keystroke in a row.

The verify path has the same fault. `verify()` (`mod.rs:1283`) compares a final-layout answer as a whole
`LayoutOutput`, which includes `scrollable_overflow_rect`. So a non-boundary child whose size holds and whose overflow
moves also sends its parent's algorithm over every sibling.

Facts that shape the rule (read from the code at `17012c30`):

1. **No algorithm reads a child's overflow to size or place anything.** Every use of a child's
   `scrollable_overflow_rect` is a union into the parent's own overflow: typed `finish` (`typed.rs:1857`), stack
   (`stack.rs:1108-1125`), flex (`flex.rs:2122`), grid (`grid.rs:1571`), block (`block.rs:690-697`) and inline
   (`inline.rs:141-148`). Overflow is a pure bottom-up output of layout. It is not an input to layout.
2. **A child's contribution, not its rect, is what the parent unions.** `overflow_contribution` (`stack.rs:265-310`,
   Taffy's `compute_scrollable_overflow_contribution`, `references/taffy/src/compute/common/scrollable_overflow.rs:43`)
   gives the child's border box extended by its overflow only where the overflow leaves the box. It also gives just the
   box when the child clips or contains. In the GATE case the rect moved and the contribution did not.
3. **Nothing in the product reads the engine's overflow yet.** The scroll range in `place.rs:318-345` comes from the
   children's margin boxes. Overflow is read only by the Taffy fixtures and the differential tests
   (`tests/taffy_fixtures.rs:582`, `flex_columns.rs:327` and others). That gap is filed separately. The long-term
   design still needs overflow, because Chrome scrolls to content that overflows a fixed descendant.
4. **Our boundaries can overflow.** Flutter's rule (`is_boundary`) makes any child whose size its parent fixed a
   boundary, whether it clips or not. Blink avoids this whole class by making a box a relayout root only if it clips
   both axes or has layout and size containment
   (`references/chromium/third_party/blink/renderer/core/layout/layout_object.cc:1539-1561`). So for Blink, overflow
   cannot leave a relayout root. Ours can.

## Peers (research note for LAY-OVERFLOW)

- **Blink keeps overflow recalculation separate from layout.** A box has two bits,
  `SelfNeedsScrollableOverflowRecalc` and `ChildNeedsScrollableOverflowRecalc` (`layout_object.h:1541-1568`), set up
  the container chain by `SetNeedsOverflowRecalc` (`layout_object_hot.cc:54-75`). `LayoutBox::RecalcScrollableOverflow`
  (`layout_box.cc:3269-3341`) walks only the marked chain:
  - It recomputes a box's overflow without running its layout algorithm.
  - It replaces the cached layout result in place (`CloneWithPostLayoutFragments`, `layout_box.cc:3320-3324`).
  - It tells the parent "changed" only if the overflow changed and the box neither clips both axes nor has layout
    containment (`layout_box.cc:3330-3338`, `RecalcScrollableOverflowResult`, `layout_object.h:177-196`).

  A cache hit with the bit set runs the recalculation instead of layout (`layout_box_hot.cc:470-490`). A subtree
  layout root marks its container for layout only when its baselines moved or it propagated objects
  (`layout_box.cc:976-994`). An overflow change is never a reason to mark it.
  **Where Blink falls short:** `RecalculateScrollableOverflowForFragment`
  (`scrollable_overflow_calculator.cc:28-80`) loops over every child of each marked box. That is O(children) for each
  ancestor on the chain, so per-row work is still done, only cheaper.
- **Servo** computes scrollable overflow in a separate pass over the fragment tree
  (`references/servo/components/layout/fragment_tree/fragment_tree.rs:90-126`, `box_fragment.rs:592`). The pass covers
  the whole tree and is not incremental.
- **Taffy** computes overflow inside each algorithm (`references/taffy/src/tree/layout.rs:25-81`,
  `compute/common/scrollable_overflow.rs:8-112`). It has no incremental path. This is what we inherited.
- **Flutter** has no propagated scrollable overflow. A relayout boundary's `markNeedsLayout` never reaches its parent
  (`references/flutter/packages/flutter/lib/src/rendering/object.dart:2683-2702`). `paintBounds` and `semanticBounds`
  (`object.dart:3609`, `:3880`) are not layout. A scrollable's extent is its child's size. This proves the boundary
  rule, but the semantics are not Chrome's.

**The gap.** Blink has the right split: overflow is recalculated outside layout, a dirty chain is walked, propagation
stops at boxes that clip, and the cache is patched in place. Its per-ancestor rescan is O(children), and our
boundaries can overflow while Blink's cannot. No peer keeps the union in O(changed children), including the case
where the child that held an extremum shrinks. That part is ours.

## Options

1. **Overflow-only bit with a per-container incremental union (chosen).** This is Blink's split, with the rescan
   replaced by an index of the children whose overflow leaves their box.
2. **Blink exactly: bits plus a rescan of all children of each marked ancestor.** This is simpler, and it removes the
   algorithm run and the cache hits. It still loops over every row for every rename, so the principle's measure
   ("per-row work") still fails. It is rejected for long lists.
3. **Blink's boundary restriction: only a box that clips both axes is a boundary.** This makes overflow escape
   impossible, but most `fixed` rows do not clip. They would lose boundary status and go through verify, so a
   height-preserving edit would scan siblings. It is rejected because it gives up the boundary that ADR-0014 and
   ADR-0027 rely on.
4. **Compare contributions only, with no bookkeeping.** This fixes the GATE case, but a contribution that changes
   (overflow that leaves the box) still reruns the parent. That keeps per-row work on a real case: a cell's text
   overflowing a fixed cell in a non-clipping table. It is kept as the first test in option 1, not as the whole
   rule.
5. **Overflow as a frame phase of its own, invalidated by reads (the paint, composite pattern).** No signal reads or
   writes overflow. It is derived from layout output only, so a separate phase would have no invalidation source of
   its own. It is rejected for now (see "Revisit when").
6. **Drop propagated overflow, as Flutter does.** This contradicts the Chrome reference for scroll ranges. It is
   rejected.

## Decision

**Invariant (owner: the layout engine, `crates/gui/src/layout/engine`).** After every layout pass:
- Every node's `layout.scrollable_overflow_rect` and its cached final answer's overflow equal what a cold layout of
  the same tree gives.
- Overflow never causes a parent's layout algorithm to run.

The cost of an edit that does not change any size is bounded by the changed nodes and their ancestor chain up to the
first box whose contribution did not change or that clips or contains. Its calls into nodes never depend on the number of siblings; the flag scans that find dirty children are parked to LAY-DIRTY (amendment D127).

### Rules

1. **Overflow is not an answer.** A changed child is compared with its old answers on everything except
   `scrollable_overflow_rect`. This covers both `relayout()`'s boundary path and `verify()`. If those parts agree, the
   parent's algorithm does not run. `relayout()` loses its `outer = true` on an overflow change.
2. **The parent sees a contribution.** When a node's final layout is computed, it records two things: its
   contribution in its parent's frame, and that frame's origin. The parent's algorithm writes both through one shared
   accumulator, replacing the ad-hoc `overflow.union(overflow_contribution(..))` at each of the algorithm sites listed
   in Context. After a boundary relayout or a verify that agreed, the node recomputes its contribution from its new
   rect with the stored origin and its own style. If the contribution is unchanged (the GATE case), the work stops.
   That is O(1).
3. **A changed contribution marks the overflow chain.** The node sets its parent's `overflow_self` bit, and
   `overflow_child` bits are set up to the root, using Blink's two bits. A pass ends with a walk of only the marked
   chain, bottom-up. For each marked node it:
   - updates the node's union (rule 4);
   - writes the new rect into `layout.scrollable_overflow_rect`;
   - writes the same rect into the overflow of its cached final answer (`NodeCache.layout`), so that a later hit
     answers the current rect, as Blink's `CloneWithPostLayoutFragments` does;
   - recomputes the node's own contribution, and continues to the parent only if that contribution changed.

   Propagation therefore stops by itself at a box that clips or contains, because its contribution is its box. Any
   copy of a child's overflow that a parent memoized outside the child's cache must be removed or read through.
   The case known today is `stack.rs`'s `Final.overflow`. The rule is that only the child's cache and its
   `layout` hold its overflow.
4. **The union is indexed by escaping children.** A container keeps two things:
   - `base`: the union of its own terms and every child's border-box contribution, computed when its algorithm runs.
     It cannot change until the algorithm runs again, because the children's sizes and positions are the
     algorithm's.
   - `escapes`: one ordered multiset per edge (min left, min top, max right, max bottom). It holds only the children
     whose full contribution goes beyond their box contribution, keyed by edge value with child index as the
     tiebreak.

   The container's overflow is `finish(base ∪ extremes(escapes))`. Here `finish` is the step the algorithm applies
   after the union, recorded when the algorithm runs: the end padding that grid and block add (`grid.rs:1773-1774`,
   `block.rs:800`), and the clip a scroll container makes (Taffy's `finalize_scrollable_overflow`,
   `scrollable_overflow.rs:112`). Because `finish` is applied to the same pre-finish union as in a cold run, the
   result is bit-identical. A child's contribution change removes its old keys and
   inserts its new ones. That costs O(log e), where e is the number of escaping children, and it is exact when the
   child holding an extremum shrinks: the next key becomes the edge, with no rescan. The algorithm rebuilds `base` and
   `escapes` when it runs, because it visits every child at that point anyway. Union is min and max, so the
   incremental rect is bit-identical to the cold one whatever the order. A container with no escaping children
   allocates nothing.
5. **One phase, one owner.** Overflow recalculation is a sub-step of the layout phase. It runs after the pass's
   boundary jobs and before placement, on the thread that owns the subtree, so ADR-0039's determinism holds unchanged.
   No signal reads overflow, so no read can invalidate it. Its only source is a layout result. "A read invalidates one
   phase of one node" holds: a layout read dirties layout, and layout's output dirties overflow on the chain.
6. **Faults.** If the walk finds a marked node whose parent's cache is gone or whose input is unset, the parent had
   to lay out anyway. The bit is dropped, because the algorithm run rebuilds everything. A recursion that would
   revisit a node in the same walk is a debug assertion, never a loop.

### What the referee checks

- The typed generator's cold referee (`tests/typed_layout.rs:2765-2830`) compares each node's
  `scrollable_overflow_rect` along with its box. Today it compares boxes only (`engine_boxes`, `:2490`). The cold
  tree never runs rule 3, because a fresh tree has no marks, so its overflow comes only from the algorithm runs.
- The cold path itself is judged by a test-side overflow model. This is a recursive function over the cold tree's
  boxes and the description's clip styles that applies CSS Overflow 3's scrollable-overflow rule without calling any
  engine function. So the referee and the live path share neither the recalculation nor `overflow_contribution`
  (failure class 11).
- A test-only fault in the engine keeps a removed extremum. It shows that the generator catches a stale union.

### Bound and measure

- An in-box rename costs the same number of layout calls at 100, 1,000 and 10,000 rows, and no more than the
  equal-width rename plus the label's own measure.
- A rename that changes a contribution costs the same calls plus O(depth × log e) overflow updates, independent of
  the row count.
- Both are ratcheted by a `LAYOUT-MEASURE` harness in `tools/measures.txt` whose layout-call counts are exact (any
  rise is a REGRESS).

## Amendment D127 (2026-11-30): what "sibling-independent" covers, and the per-axis clip rule

The engineer's red tests confirmed 105, 1,005 and 10,005 calls for the in-box rename, with cold geometry equal. They
also showed that taking overflow out of layout answers does not make the *whole* edit independent of N. Three loops
still look at every sibling, read from the code at `2fe98dac`:
- `Node::settle` folds over all children for `count`, `floats` and `oof` (`mod.rs:977`, `:986`, `:990`);
- `relayout()` filters all children to find jobs, then sweeps all of them for `failed` (`mod.rs:1215-1230`);
- above the engine, `patch_children` loops over every kid of the patched parent, and then `sum_below` runs
  (`crates/gui/src/layout/patch.rs:660-680`).

The Decision section's sentence "never depends on the number of siblings" was too strong for this task. It is
narrowed here.

### 1. Per-row work is a call into a row; a scan is a touch, and it is parked

- **Per-row work**, which "no per-row work in a long list" forbids, is any call that does work *for* a row. That
  includes a layout algorithm run, a measure, a cache lookup (hit or miss), an overflow-walk visit, an
  escape-index update, a setup and a binding. LAY-OVERFLOW makes all of these O(1) in N. The counts that judge it
  are `layout_calls`, `layout_misses` and `overflow_walk`, and they must be equal at 100, 1,000 and 10,000 rows.
  This is also how GATE-LAY reads its revisit condition, "the same in-box rename stays bounded as row count grows".
- **A touch** is a read of a flag in a parent's contiguous `children` vector, made to *find* the changed
  rows. LAY-OVERFLOW leaves these scans O(N). They are measured, not hidden: a new `Stats.scanned` counter counts
  the children that `relayout()` examines while discovering jobs, and the harness prints it as `layout_scan`. It is
  recorded and is expected to grow with N. It is **parked**, not accepted. Follow-up task **LAY-DIRTY** (engine
  lane, below) must make it O(changed) before RELEASE. The ambition targets millions of items, and a scan per
  keystroke over a 10,000-row eager table is a real cost even when each step is cheap.
- **The overflow walk itself must not scan.** A walk that found marked children by a fresh pass over `children`
  would just be option 2 again. So the walk rides `relayout()`'s recursion. Each job returns its contribution
  delta (child index, old contribution, new contribution) the way it returns `failed` today. The parent applies
  the delta to its escape index once its jobs are done, and returns its own delta up. There is no second
  descent from the root, and no visit to an unmarked sibling. The `overflow_self` and `overflow_child` bits of rule
  3 become this returned delta. A parent with no job whose delta is non-empty does no overflow work.
- **The contribution's frame.** Rule 2's stored "origin" is the whole parent-frame input of the shared
  contribution function: location, `parent_is_scroll_container`, and the parent's padding and `reversed`, as in
  Taffy's `ScrollableOverflowContainer` (`references/taffy/src/compute/common/scrollable_overflow.rs:8-12`).
  The box-only contribution and the full contribution both come from that one function (`stack.rs:266`), called
  once with propagation on and once with it off. So the zero-size cutoff and the unreachable-in-a-scroller cutoff
  (`stack.rs:292-308`) are never re-derived by the index.

**Why not build the indexed dirty set in this task.** It changes `settle`'s contract: it must take the changed child
indices, not only a `Change`. That contract is shared with the structure layer (`patch.rs:307-309`, `:681`). The
set also brings failure classes of its own: an index made stale by a reorder, an entry for a removed child, a
duplicate entry, and a set left half-drained by a panic mid-pass. Building it and the escape index in one cap-3
round puts two engine contracts under one review. Parking it costs one O(N) flag scan per pass. It adds no
calls into rows and no wrong shape that the follow-up has to undo. The returned-delta walk is exactly what
LAY-DIRTY's list will drive.

### LAY-DIRTY (follow-up, engine lane, filed)

- **Shape.** Each parent keeps a list of the child indices that reported a change this pass, and `settle` gains the
  indices it was given. The patch walk already knows the index (`ci` in `patch.rs:663-669`).
  - `relayout()` iterates the list instead of filtering `children`. The `failed` sweep and the overflow deltas
    use the same list.
  - The `settle` summaries are kept by delta: `count` adds new minus old for each changed child, and `floats`
    and `oof` become counts of children that carry the trait.
  - A structural change (`content`) clears the list, because the parent's algorithm runs over every child then
    anyway. Indices are only valid between structural changes.
  - `unwind` clears every list.
- **Why a list per parent and not a global set.** Flutter keeps one list per owner and sorts it by depth on every
  flush (`references/flutter/packages/flutter/lib/src/rendering/object.dart:1105`, `:1161-1176`). Compose keeps a
  `DepthSortedSet` tree ordered by depth
  (`references/androidx/compose/ui/ui/src/commonMain/kotlin/androidx/compose/ui/node/MeasureAndLayoutDelegate.kt:48`,
  `:402-430`; `DepthSortedSet.kt:118`). Blink keeps a list of layout roots (`layout_subtree_root_list_`,
  `references/chromium/third_party/blink/renderer/core/frame/local_frame_view.cc:843-850`). For a box that is not a
  root, Blink marks the container chain (`layout_object.cc:1660`) and the container's algorithm walks every child
  again as cache hits. That is our O(N) today.
  - A global depth-ordered set does not fit ADR-0014's parallel islands, because each island owns its subtree and
    no shared set should cross threads.
  - It also costs O(d log d) per flush for an order that our recursion already gives, deepest first.
  - A list per parent is O(changed), it is local to the thread that owns the subtree, and it needs no sort.
- **Scope of the measure.** LAY-DIRTY first counts touches end to end for the GATE repro: patch walk, `settle`
  and `relayout`. Its acceptance is `layout_scan` equal across n. If the structure layer's `patch_children` loop
  still touches every kid, that part is filed to the structure-and-identity owner, with the count attached.
- **Failure classes:** 1 (a panic mid-pass leaves a list half-drained), 13 (per-row work), and 18 (a stale index read
  again), plus a generator step that reorders children and edits one row in the same pass.

### 2. The per-axis clip rule (CSS Overflow 3)

CSS Overflow Module Level 3, section 3.1, gives the computed value of `overflow-x` and `overflow-y` as follows: "as
specified, except with `visible`/`clip` computing to `auto`/`hidden` (respectively) if one of `overflow-x` or
`overflow-y` is neither `visible` nor `clip`" (<https://www.w3.org/TR/css-overflow-3/#overflow-properties>). The
`clip` value "forbids all scrolling" and does not make the box a scroll container. Section 2.2 says a box's
scrollable overflow includes its descendants' scrollable overflow except where the box clips it.

The rule the escape index and the walk use:
- **A box that is a scroll container stops both axes.** That is a box with `Hidden` or `Scroll` (or `Auto`) on
  *either* axis. After the computed-value fixup, the other axis is never `visible`. So `Hidden`/`Visible` clips
  both axes, and its contribution is its border box on all four edges.
- **Otherwise, the rule applies per axis.** A `Clip` axis contributes the border box on that axis's two edges. A
  `Visible` axis lets the overflow escape on its two edges. So `Clip`/`Visible` stops x and lets y through.
- **Containment** (`contain: layout` or `paint`) stops both axes.

This is what `overflow_contribution` already computes (`stack.rs:274-279`), and Taffy does the same
(`scrollable_overflow.rs:60-64`). The engineer's cold repro confirms it: bottom 20 for `Hidden`/`Visible`, bottom 90
for `Clip`/`Visible`.

The escape index holds a child on an edge only where that edge escapes. The walk continues to the parent while
*any* edge of the node's contribution changed. A y-only change under `Clip`/`Visible` therefore goes up on top and
bottom and leaves left and right untouched. No other per-axis logic is needed.

The test-side `model_overflow` must apply the computed-value fixup itself, from the description's two specified
values. It must not read the engine's `is_scroll_container`, because it is a referee (failure class 11).

## Amendment D129 (2026-11-30): an out-of-flow box's overflow belongs to its containing block

**Evidence.** The engineer's repro `an_escaping_label_in_a_hoisted_box_updates_its_containing_block` builds
Relative root > Static wrapper > Absolute 100px column. Shrinking a label inside the column moves the root's right
edge from 252 to 182, which matches a cold layout. But it costs 20 calls, 9 misses and four placements, where only the
row needs one placement.

Two things in the code cause this:
- The column's delta is addressed to its structural parent, the wrapper. The wrapper never unions it, so the
  frame check fails and the node goes `stale` (`mod.rs:1265-1269`).
- Two checks escalate any node that has an out-of-flow box anywhere inside it: `outer = ... || node.oof`
  (`mod.rs:1293`) and `!oof` on the boundary path in `settle` (`mod.rs:1030`). The `oof` flag is transitive
  (`mod.rs:1005`), so every ancestor up to the root goes `Outer`.

**Option (b), keeping that escalation, is not constant in N.** Each `Outer` step runs the parent's algorithm, and the
algorithm calls into every child of that parent, as cache hits at best. These are calls into rows, which amendment
D127 §1 defines as per-row work. So the cost is the sum of the child counts along the chain up to the root:
O(N) at the containing block and at every box between it and the edit.

This is not a corner case. A row that holds an absolute descendant marks the row `oof`, so any edit inside that row
runs its list's algorithm over every row. Examples of such descendants:
- `VisuallyHidden` (`crates/primitives/src/visually_hidden.rs:30`);
- the field and native-select decorations (`crates/shadcn/src/field.rs:448`, `native_select.rs:249`);
- the tabs indicator (`crates/primitives/src/tabs.rs:374`).

Popovers and tooltips are layers, so they do not count. But these in-row cases are ordinary shadcn rows. The bound
that (a) buys is the guarantee AGENTS.md already names: "no per-row work in a long list". That bound is what justifies
the added mechanism.

**Prior art.**
- **Taffy.** A containing block claims its out-of-flow candidates and lists them in `hoisted`. It unions their
  overflow into its own output only after its in-flow result has been finalized, end padding included
  (`references/taffy/src/compute/oof.rs:350-391`, the union at `:383-389`). The structural parent's in-flow union
  never includes them.
- **Blink.** When an out-of-flow box is dirtied, the walk jumps to `ContainingBox()` and marks it for simplified
  layout, not full layout (`references/chromium/third_party/blink/renderer/core/layout/layout_object.cc:1704-1708`).
  Simplified layout re-places only the out-of-flow children and copies the in-flow result
  (`simplified_layout_algorithm.h:20-36`). Its gap is that it still iterates every child to copy it. Our returned
  delta does not.

### Rules

1. **The containing block owns the contribution.** A claimed out-of-flow box has two things that belong to the
   containing block that claimed it, not to its structural parent:
   - **Frame.** Its contribution frame is that containing block's positioning area, the same frame Taffy unions
     at `oof.rs:383-389`. The frame is computed by the same shared contribution function as an in-flow contribution
     (D127 §1).
   - **Slot.** Its slot is its index in that containing block's `hoisted` list. The index carries the containing
     block's `run` epoch, as `overflow_frame` already does (`mod.rs:668`). The `hoisted` list is rebuilt every time
     the containing block's algorithm runs, so an index with an old epoch is stale. A stale index falls back to the
     current conservative path. It is never applied (failure class 18).
2. **The delta rides the return path to its owner.** A delta from an out-of-flow box names the containing block it
   belongs to.
   - Each ancestor between the box and its containing block passes the delta up unchanged and does no union work.
     The cost is O(depth), with no calls into siblings.
   - The containing block applies the delta to its out-of-flow escape entries after its in-flow union. It then
     returns its own delta as usual.
   - An in-flow delta keeps the structural parent rule unchanged.
3. **An out-of-flow descendant escalates only when it must be placed again.** Rule 3 replaces the blanket
   `|| node.oof` and `!oof`. A node whose own answers agree goes `Outer` because of an out-of-flow descendant only
   in two cases:
   - that box's own answers changed, so its size changed;
   - the node's algorithm ran and gave a still-unclaimed candidate a different static position from the one its
     containing block recorded when it placed the box.

   Neither case covers an overflow-only change. Neither covers an in-row edit that leaves the box's size and static
   position as they were. A box's placement depends only on four inputs: the containing block's area, the box's
   static position, its own size and its own style. When all four are equal, its placement is equal.
4. **Placing the box again stays conservative in this task.** When rule 3 escalates, the containing block's
   algorithm runs, as it does today. That cost is O(N), and it is recorded, not gated. Placing only that box, from
   its stored static position, is Blink's simplified layout without the copy over every child. It is filed to
   LAY-DIRTY. Building it here would put a second engine contract into the same review.

**Failure classes.** The red tests must cover:
- 13 (per-row work), with the repro at n = 100, 1,000 and 10,000;
- 18 (a stale `hoisted` index after the containing block runs again or reorders);
- 11 (a referee independent of the live path): the overflow referee unions out-of-flow boxes at the containing
  block from the description, not from the engine's `hoisted` list.

**Generator edit.** The typed generator gains these steps:
- toggle a box between Static and Relative, which moves the containing block;
- toggle a box between in-flow and Absolute;
- edit a node inside an absolute box that sits under a Static wrapper.

**Revisit when** a family's measure shows that re-placing an out-of-flow box (rule 4) happens per keystroke in a long
list. Single-box re-placement then moves out of LAY-DIRTY into its own task.

## Consequences

- The GATE repro drops from 1,005 calls to the equal-width count. Eager keyed families can rename rows without
  scanning siblings.
- Every algorithm's overflow sites move to one accumulator. These are the six algorithm files listed in Context,
  plus the leaf. Taffy fixtures that compare overflow then check the accumulator against Taffy's numbers.
- Each node gains a contribution rect and origin (24 bytes). A container with escaping children gains four small
  ordered multisets.
- The verify path stops reporting false "changed" for overflow-only differences. That removes a second source of
  sibling scans in CSS containers (flex columns of styled rows).

## Alternatives rejected

These are options 2 to 6 above, for the reasons given there.

## Revisit when

- **Placement reads descendant overflow for scroll ranges** (the filed `place.rs` gap). Overflow then has a product
  consumer, and the marked chain must reach the scroll container. It already does. Re-measure the scroll-range path.
- **A transform, sticky offset or any non-layout source can change overflow**, as Blink's `transform_changed` calls
  `SetNeedsOverflowRecalc` (`layout_object.cc:3474-3479`). Overflow then has an invalidation source outside layout
  and becomes its own frame phase (option 5).
- **Ink or visual overflow is used for paint culling.** It follows the same chain, as a second rect with the same
  bookkeeping.
- **A measured workload keeps e (escaping children per container) large**, more than 1,000, and the multiset's
  allocation shows in `alloc` per interaction. Consider a flat tournament tree over escapes then.
- **A family's measure shows overflow updates growing with rows.** Then the bound above is wrong, and this ADR goes
  back to the architect.
