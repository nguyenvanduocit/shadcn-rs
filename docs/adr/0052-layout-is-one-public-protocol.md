# 0052. Layout is one public protocol, and gui's containers are written in it

Status: **proposed** 2026-12-12 (architect, issue 1041, LAYOUT-PROPOSE). Revised in EXTEND-ADR r2 after review r1
(issues 1044–1048, 1055, 1056, 1059–1061, 1064, 1065, 1070–1074; "r1 → r2" at the end) and in r3 after review r2
(1044, 1071; "r2 → r3" at the end). Not accepted, not built.

**Consults before acceptance.**
- **performance-dx-lead** owns three budgets: the release question counter and the run-time cap (§3), the size of
  `Answer` and of a cache entry (§1, §17), and the overrun budget (§10).
- **product-manager** owns the scope and order of P0–P7, and chatcn (paused; D401 approves only its item-field
  migration).

**Relations to other ADRs, if accepted.**
- **ADR-0027.** Supersedes its sealed `Kind`/`LineKind` and its "the protocol is private" stance. Its slot rules, fill
  arithmetic, bound and bridge counts stand, as the specification of the `Row`, `Column`, `Stack` and CSS layouts
  below. It amends ADR-0027's bound from a debug finding to a run-time cap (§3).
- **ADR-0014.** Amends it: one node kind, whose algorithm is a trait object.
- **ADR-0039.** Amends it: batching becomes public API.
- **ADR-0036.** Amends it: a new `Site::Layout`, and an in-layout flag on the gate.
- **ADR-0053.** Shares one transform composition rule with it (§8).

Research: [research-2026-12-12-layout-protocol.md](../research-2026-12-12-layout-protocol.md).

## Context

**The user (2026-12-12).**
- "We still lay out the CSS way. Is there another way, like Flutter?"
- "Whatever we do, it must be powerful and atomic enough that other people can render things we don't support out of
  the box, things that are fancy or crazy."
- "Research deeply, do it long-term, make it 100x better."

**What gui has.** ADR-0027 built the protocol that Flutter, Compose and SwiftUI share:
- limits go down and sizes come up;
- a kept *measure* places nothing, and a *layout* places;
- a per-node bound;
- a cache keyed by what was read, boundaries set by what the parent read, and parallel batches (ADR-0014, ADR-0039).

**But nobody outside gui can use it.**
- The algorithms are a closed enum (`typed::Kind`, `engine/typed.rs:58-66`; `LineKind` is sealed at `:301`).
- Leaves are a closed enum (`layout/leaf.rs:19-49`).
- Apps get only `on_measured` (`element.rs:2781`).

**Most code still says CSS** (research note §5, counted as candidates, not verified ports):
- shadcn has 179 flex and grid containers against 57 typed; chatcn has 3 314 against 6.
- About 90 % of those chains in both crates are plain rows and columns.

**What the built-in algorithms read, beyond two limits** (review r1, Codex #1 and Claude I1). This is the surface a
public protocol must carry, or P0 cannot keep boxes identical:

| Input | Where it is read |
| --- | --- |
| The question kind: width alone, both sizes, or layout, with early returns for width alone | `typed.rs:1118-1122`, `:1355-1366` |
| The percentage basis, passed apart from the available space | `typed.rs:1071-1099`; `grid.rs:1439-1440` gives a 200 px block with 40 px of margins and a 160 px block the same 160 px of space but different bases |
| Each child's box model: hidden, margins, padding and border, overflow, contain, scrollbar width, own min and max after `box_sizing`, own cross size (decides `stretch`) | `typed.rs:1204-1264` |
| Each child's structure: `free_cross` (no children, no ratio, a leaf that reads no height), `width_reads_height` | `typed.rs:1233-1242` |
| A stretched `free_cross` child resized in place, after its one layout, without a second | `typed.rs:1608`, `:1621-1622` |
| A list's pivot | `list_origin`, `typed.rs:1131-1150` |
| CSS's sizing mode (`ContentSize` against `InherentSize`), which the cache keys | `cache.rs:142-146`, `:233-245` |

**The invariant and its owner.** The layout engine (`crates/gui/src/layout/engine/`) owns these four:
1. A read invalidates one phase of one node.
2. Every step equals a cold rebuild.
3. Work per pass is bounded per node, so it is constant in depth.
4. Wrong app code leaves the engine correct.

The task is to keep all four for code gui does not own.

**Workload.** shadcn and chatcn; ADR-0014's 60k-node table (cold 11.8 ms on the pool); lists of 10⁷ rows; layout
animation at 120 Hz.

**What would change the decision.**
- A hot-path cost of the trait object above the margin performance-dx-lead sets.
- A common user layout that needs more than the per-node cap.
- A family whose verdict needs CSS semantics at many ported sites.

## Options

1. **Finish ADR-0027 and keep the protocol private.**
   - Cheapest.
   - Every new layout is still a gui change, and CSS stays a second engine beside a bridge.
2. **One public protocol (`trait Layout`).**
   - gui's `row`, `column`, `stack`, `grid` and `wrap`, and CSS `flex`, `grid` and `block`, implement the same trait
     users implement.
   - The engine owns the cache, boundaries, batching, the cap, the cold check and the fault gate for every
     implementation.
3. **Status quo.**
4. **A public trait for user layouts beside a private path for gui's own** (rejected below). Not to be confused with
   §5's sealed extension: that adds inputs on the one path, under the same cache, cap and gate.

## Decision

Option 2.

### 1. The protocol: a question, a proposal and a basis

```rust
// gui::layout (public)

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Limit {
    Exact(f32),
    AtMost(f32),
    Unbounded,
    /// Min-content. Sent only by gui's `intrinsic(Min)` wrapper and the CSS layouts (§5).
    MinContent,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Proposal { pub width: Limit, pub height: Limit }

/// What is asked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ask {
    /// Its width alone; the engine ignores the height of the answer.
    Width,
    /// Both sizes; places nothing.
    Size,
    /// The final layout.
    Layout,
}

/// The whole question: what is asked, under which limits, and against what a percentage resolves (the
/// containing block's content box, per axis, when it is known). Keyed whole by the cache, as `LayoutInput` is
/// today (`typed.rs:1071-1099`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Question { pub ask: Ask, pub proposal: Proposal, pub basis: Size<Option<f32>> }

pub trait Layout: Send + Sync + PartialEq + std::fmt::Debug + 'static {
    /// Kept beside each child by the container: `Row`'s fixed, hug, fit or fill; a grid cell; `()`.
    type Slot: Clone + PartialEq + std::fmt::Debug + Send + Sync + 'static;
    /// Kept between runs for reuse only: never an input (§11).
    type Scratch: Default + Send + 'static;
    /// Named guides this layout answers (besides the baselines), interned once.
    const GUIDES: &'static [Guide] = &[];

    /// Answer `q`. One function for all three asks, so they cannot drift apart. For one proposal, `Size` and
    /// `Layout` must give one size, and `Width` that size's width (class 49). Under `Ask::Width` a layout may
    /// return early, as `line()` does.
    fn layout(&self, cx: &mut Cx<'_, Self>, q: Question) -> Size;

    /// Its guides, from the placements its run recorded (in a `Size` run too, so baselines are in measures:
    /// issue 1031). Default: the first child's first baseline and the last child's last baseline.
    fn guides(&self, placed: &Placed<'_, Self>, size: Size) -> Guides { placed.inherit() }
}
```

**`Cx`: everything a layout may read or do.**

```rust
impl<L: Layout + ?Sized> Cx<'_, L> {
    // Its own box, resolved by the engine (ADR-0027's `frame()`): insets, own size, min and max, direction, and
    // whether it scrolls.
    pub fn own(&self) -> OwnBox;
    pub fn len(&self) -> usize;
    pub fn slot(&self, i: usize) -> &L::Slot;     // a plain index into the erased layout's Vec<L::Slot> (§17)
    pub fn scratch(&mut self) -> &mut L::Scratch;

    /// A child's box model, resolved against this run's basis: hidden; margin; insets; own size, min and max
    /// after box-sizing; ratio set or not; overflow clips per axis; scrollbar; contain; and its structure
    /// (`free: Axes<bool>`, the axes its layout does not read; `width_reads_height`). These are what `gather`
    /// reads today (the table in §6). A change to them dirties this container, as a child's style change does now.
    pub fn child(&self, i: usize) -> ChildBox;

    /// Set the box size of a child already laid out in this run, on an axis its layout does not read, without
    /// laying it out again: a stretched leaf across a line whose size became known after it was laid out
    /// (`typed.rs:1621-1622`). Preconditions, checked: the child was laid out in this run; `child(i).free`
    /// holds on `axis`; the size is within the child's own min, max and inset floor (the engine clamps as
    /// `Member::clamp_cross` does). It is not a question: it runs nothing and is not counted in `Passes` or
    /// the cap, exactly as today. A call that breaks a precondition is refused, the child keeps its laid size,
    /// and the run is faulted (class 51, placement debt). The cold rebuild makes the same call from the same
    /// inputs, so the box it publishes is compared like any other.
    pub fn set_free_size(&mut self, i: usize, axis: Axis, px: f32);

    /// Questions to a child. The basis defaults to this node's content box, as a CSS containing block's.
    pub fn ask(&mut self, i: usize, q: Question) -> Size;                 // records a size read (§2)
    pub fn measure(&mut self, i: usize, p: Proposal) -> Size { /* Ask::Size, default basis */ }
    pub fn measure_width(&mut self, i: usize, p: Proposal) -> f32 { /* Ask::Width */ }
    pub fn layout(&mut self, i: usize, p: Proposal) -> Size { /* Ask::Layout; in a Size run, a kept Size */ }

    /// The same questions for many children: ADR-0039's batch, from 128 nodes up. Identical work on every
    /// schedule. The engine calls `plan` once per child (one dyn call per child callback).
    pub fn ask_all(&mut self, plan: &(dyn Fn(usize, &L::Slot, &ChildBox) -> Option<Question> + Sync));

    /// Reads of an answer, each recorded (§2).
    pub fn size(&mut self, i: usize) -> Option<Size>;
    pub fn baseline(&mut self, i: usize, which: Baseline) -> Option<f32>;   // First or Last
    pub fn guide(&mut self, i: usize, g: Guide) -> Option<f32>;

    /// Placement, staged until the run returns (§10). Logical by default, mirrored once by the engine under
    /// right-to-left.
    pub fn place(&mut self, i: usize, at: Logical);
    pub fn place_physical(&mut self, i: usize, at: Point);
    pub fn place_with(&mut self, i: usize, at: Point, how: Placement);    // §8
    pub fn skip(&mut self, i: usize);
    pub fn overlay(&mut self, i: usize, anchor: Anchor);                   // §11's logical edges
}
```

**No other input.**
- No `Style`: the CSS vocabulary is not visible to a layout.
- No engine handle.
- No signal: a layout runs on any thread, so it is `Send + Sync`, and reactive handles are `!Send`.
- What a layout may read beyond its value and slots is `OwnBox` and `ChildBox`. Both are typed, closed views the
  engine computes and keys.

**The sealed extension** (§5) adds CSS-only inputs, on the same path.

### 2. Invalidation: one phase of one node, read by field

| Input | How a change is seen | What it dirties |
| --- | --- | --- |
| The layout's value | It is `impl IntoValue<L>`, so it can be a binding, compared by `PartialEq` through the gate | This node's layout phase. The parent reruns only if this node's answer moved in a field the parent read (below) |
| A slot | It is `impl IntoValue<L::Slot>`, compared the same way | The owning container's layout phase |
| A child's box model | Its style edit, as today (`patch.rs`) | The container's layout phase |
| A child's answer | Graded field by field | The container, only if the changed fields meet its read mask |
| Scratch | Not an input | Nothing. Checked by the cold rebuild (§11) |

**Reads are tracked per field** (issue 1046):
- A parent reads a child's answer only through `size`, `baseline` and `guide` (and `ask` returns the size, recording a
  size read).
- Each read ORs one bit into the child's `parent_reads: u8`: size (which includes margins and out-of-flow boxes),
  first baseline, last baseline, and four named-guide bits.
- `cache::moved` (`cache.rs:316-337`) grades a change today as `Nothing`, `Last`, `First` or `Answer`. It is
  generalised to the same bit set: which fields differ.
- A parent reruns if and only if `moved & parent_reads != 0`.
- The mask is the union over the parent's runs this pass. It is conservative: it may rerun extra, and is never stale.
- It replaces `BaselineRead` (`engine/mod.rs:700-725`) and the assumption that no container reads a last baseline
  (`cache.rs:319-322`).
- In issue 1046's scenario, the parent that read only the width does not rerun, and the one that placed on the last
  baseline does.

### 3. The cap: the bound is enforced before the work

The bound becomes a run-time cap (issue 1045). Review r1's case is three nested layouts, each measuring its child at
`2w` and `2w + 1`. That gives the leaf 8 widths, even though each layout obeys a local "two per child" budget. A local
budget cannot bound depth, so the bound is per node:

- **A per-node cap of distinct questions per pass.**
  - **Strict node (no CSS above):** ADR-0027's D095 maxima. At most 6 measures, 1 layout, 0 probes.
  - **Bridge region root:** at most 10 measures, 4 probes, 1 layout.
  - **Below the root:** at most 19 measures, 4 probes, 1 layout.
  - **Repeats are free.** A question already answered this pass is a cache hit and does not count.
- **A question past the cap is not run.**
  - The child answers it with the fault answer (§10).
  - The asking layout is faulted (class 50) with its type, call site and question list.
  - The work per pass is therefore at most 20 runs a node: O(N) at any depth.
- **A second `Ask::Layout` to one child in one parent run is not run either.** It gets the first layout's size, and
  the parent is faulted (class 50; Compose's rule, `LayoutNodeLayoutDelegate.kt:403-407`, reported instead of thrown).
- **The cap is deterministic.** A node's questions all come from its one parent's runs, which are sequential code. A
  batch asks each child its one question (ADR-0039). The order in which questions reach a node is therefore the same
  on every schedule, and so is which question is refused.
- **ADR-0027's relative bounds stay as debug findings.** These are D086's `max(2, R + 1)` and D095's per-height cells:
  tighter than the cap, and they report without refusing.
- **The cost is a release counter:** one byte and a pass id per node. performance-dx-lead sets the budget.
- **The generator gets the review's case** (`2w`, `2w+1` at depths 1–5). The fault must fire at depth 3. The frame
  must equal a cold rebuild, and work must be ≤ 20 runs a node.

### 4. Intrinsics

- **`intrinsic(child, axis, Content::Max)`** asks the child `Unbounded` on that axis, which is a strict measure, then
  lays it out `Exact` there.
- **`Content::Min`** sends `MinContent`: a probe. Its subtree is a probe region under D095's root rules.
- **A leaf runs at most twice: one probe and one layout** (issue 1073).
  - The wrapper's `Size` run asks the child `Exact(h)` at the width it probed.
  - That is answered from the probe's entry by D372's known-height rule (`cache.rs`, 005869f7) where the child's
    width reads no height. A leaf's layout then reuses its measure (ADR-0027).
  - Where the width does read the height, the bound is three runs. Measured by `INTRINSIC-MEASURE`.
- **No multiplier over Flutter is claimed.**
  - Flutter caches intrinsics per node by dimension and argument (`box.dart:1113-1124`).
  - A nested `IntrinsicHeight` under a tight height asks nothing (`proxy_box.dart:829-833`).
  - On the nested-wrapper fixture, Flutter likely does one intrinsic and one layout per leaf, as we do.
  - The research note §4 gives the measurement plan for the shapes where the two might differ.

### 5. CSS: layouts like any other, with a sealed extension on the same path

- **`css::Flex`, `css::Grid` and `css::Block` implement `Layout`.**
  - They are today's `flex.rs` (with `row.rs` and `stack.rs` as its fast paths), `grid.rs` (Taffy 0.15.1 pinned for
    track sizing) and `block.rs`.
  - They also implement the sealed `CssLayout`, which gives them `CssCx`: the sizing mode (`ContentSize`/
    `InherentSize`), margin struts and collapse-through, the float exclusion space, and the region caps of §3.
  - `CssCx` can be named only inside gui (the sealed-token pattern, issue 100).
- **Why this is not option 4.** The node, cache, key, cap, gate and cold check are the same. `CssCx` adds inputs that
  only CSS semantics have, and each one is already a field of the cache key (`cache.rs:142-146`, `:233-245`).
- **The test that the public `Cx` is atomic enough:** `Row`, `Column`, `Stack`, `Grid`, `Wrap`, `intrinsic` and every
  lazy layout use only the public `Cx`. No built-in outside `css::*` touches `CssCx`.
- **Out-of-flow boxes are the engine's, around every layout.** That covers hoisting a CSS `absolute` descendant to its
  containing block (`Member.oof` today). A user layout neither sees nor forwards them.
- **Inline stays a leaf with atomic inlines** (`Measure::measure_inline`). Any layout can be an atomic inline: its
  size and first baseline.
- **CSS remains for** growers that need the automatic minimum, grids with row spans or auto placement, wraps that
  grow from a basis, ratios outside ADR-0027's rule, and percentages of indefinite sizes. Baseline rows move to `Row`
  after P1.
- **`Display` stays only as the name of a CSS layout.** No algorithm is chosen at run time. Whether CSS ever goes is
  decided by field data.

### 6. gui's layouts in the protocol

- `typed::Kind`, `Node::typed` and the `row → stack → flex` chain go.
- A node holds `Option<Box<dyn DynLayout>>`, the erased `Erased<L> { value: L, slots: Vec<L::Slot>, scratch:
  L::Scratch }`. Slots are typed inside, so there is no downcast and no `unsafe` (§17).

| Layout | Slot | Algorithm | Questions per child |
| --- | --- | --- | --- |
| `Row`, `Column` | `Item` (ADR-0027 slots with `min`, `max`, `align`) | `typed.rs` `line()` as it is, through `Cx` | ADR-0027's table |
| `Stack` | `Child(Place)`, `Matching`, `Overlay` | `typed.rs` `stack()` | ≤ 1 measure, 1 layout |
| `Grid<N>` (new) | `Cell { col, span, align }` | Px, fr and hug columns; each cell measured at `(Exact(col), Unbounded)`, then laid out once. Column spans only: row spans stay `css::Grid` | ≤ 2 measures, 1 layout |
| `Wrap` (new) | `Hug`, `Rest { min }` | Width-alone measures, line breaking, one layout each | ≤ 2 measures, 1 layout |
| `intrinsic` (new) | `()` | §4 | 1 probe, 1 layout |
| `List` (built in until P5) | `()` | `typed.rs` `list_column` and `list_offsets` (`:1157-1202`) as they are | 1 layout, rows batched |

**A list's pivot is part of `List`'s value.** `List { gap, origin: Option<ListOrigin { pivot: usize, at: i64 }> }`.
The list window writes `origin` through the value path where it writes `Node::list_origin` today; `PartialEq` on the
value dirties `List`'s layout phase, which is the dirtying the field gets now. It is not on `OwnBox`, because no other
layout reads it. At P5 `LazyLayout` replaces `List`, and the pivot becomes the engine's anchor (§7).

**Container parameters live in the value.** Gap, justify, cross alignment and reverse are fields of `Row`, set
through the builder (`row(|r| { r.gap(8.0); … })`), not through `Style`. P0 updates the 63 typed call sites with this
change. A bound parameter is a binding written through a fn-item setter (D264).

**P0's gate: identical boxes, `Passes`, `Stats` and measure counts.** It holds by construction if every read of
today's typed path has one home in `Cx`. This is the list, checked against `run`, `resolve`, `frame`, `gather`,
`Member::keep`, the stretch pass and `finish` in `typed.rs`:

| Read today | Where | Home in the protocol |
| --- | --- | --- |
| Run mode and axis, as `Q` | `run` `:1114-1130`, `question` `:1071-1099` | `Question.ask` |
| Known sizes, definite flags, available space | `resolve` `:911-960`, `limits` `:888-909` | `Question.proposal` |
| `parent_size` (percentage basis) | `resolve`, `question` | `Question.basis` |
| Own padding, border, box-sizing; own size, min, max when the mode is `InherentSize` | `resolve` | `OwnBox`, resolved by the engine under the incoming sizing mode |
| Gap, justify, align-items, reverse, `typed.kind` | `frame` `:963-1000`, `run` | The `Row`/`Column`/`Stack` value (§6) |
| Direction (`rtl`), scroll overflow | `frame` `:995` | `OwnBox` |
| Child padding, border, box-sizing, size (which decides stretch), min, max, ratio, margin, hidden, overflow, contain, scrollbar | `gather` `:1204-1264` | `cx.child(i)` (`ChildBox`) |
| Child structure (`free_cross`, `width_reads_height`) | `gather` `:1233-1242` | `ChildBox.free`, `ChildBox.width_reads_height` |
| The child's slot and its `align` | `gather` | `cx.slot(i)` |
| A child's answer: size, first and last baselines | `Member::keep` `:844-849` | `cx.size(i)`, `cx.baseline(i, …)` |
| A child's scrollable overflow rect and out-of-flow candidates | `Member::keep` | Engine: unioned in `finish` from the placements (§8, ADR-0042) |
| A stretched leaf resized after its one layout | `:1608`, `:1621-1622` | `cx.set_free_size` (§1) |
| `list_origin` | `run` `:1131`, `:1149` | `List`'s value (above) |
| `view.parallel()` | `:1058` | Engine: `cx.ask_all` chooses |
| Child boxes, scrollbar gutters, hidden children | `finish` `:2003-2101`, `write_child_box` `:1989-1997` | Engine: written from the staged placements and sizes at commit |

A read missing from this table is a P0 bug: the move adds it to `Cx` or the gate fails. A box that moves is a bug in
the move.

### 7. Text, leaves and lazy layouts

- **Text stays an engine leaf** (ADR-0019). It answers every limit, and its baselines are guides in measures too
  (issue 1031).
- **A user leaf** is a layout with no children.
- **Lists keep ADR-0014's island model.** P5 opens it to users as `LazyLayout`, redesigned for issue 1048: lanes are
  first-class.

```rust
pub trait LazyLayout: Send + Sync + PartialEq + std::fmt::Debug + 'static {
    /// How many lanes, each a run of items in index order whose offsets grow with the index.
    fn lanes(&self) -> u16;
    /// Where item `i` goes: its lane, and its group in that lane (items of one group share an extent:
    /// a grid row). A pure function of the index and the value, so each lane is a monoid in index order.
    fn track(&self, i: u64) -> Track;            // Track { lane: u16, group: u64 }
    /// The inverse: the first item of `group` in `lane`, and how many items it holds.
    fn items(&self, lane: u16, group: u64) -> (u64, u32);
    /// The proposal item `i` is laid out at, its extent along the scroll axis from its answer, and the
    /// estimate for an unmeasured one.
    fn proposal(&self, viewport: Size, i: u64) -> Proposal;
    fn extent(&self, i: u64, size: Size) -> f32;
    fn estimate(&self, lane: u16, measured_sum: f64, measured: u64) -> f32;
    /// Cross-axis placement of an item from its lane (the scroll-axis offset is the engine's).
    fn cross(&self, viewport: Size, track: Track) -> (f32, f32);   // (offset, size)
}
```

- **The engine keeps one `ExtentTree` per lane, over groups** (fanout 16–32, `sum_tree.rs:40-42`).
- **The visible set is the union of one O(log n) seek per lane.** Each seek is `row_at` as today
  (`extent_tree.rs:239-260`), and each lane gives a disjoint range of groups.
- **Mounted items = Σ over lanes of the visible items + prefetch.**
- **Issue 1048's board:** even lane of 1 000 px items, odd lane of 1 px items. At y = 1 000 it mounts even item 2 and
  the odd items near 2 001, and nothing between. A `LAZY-MEASURE` count gates the mounted count.
- **Covered:** a list (1 lane, group = i), a uniform grid (1 lane, group = i / C), index-mod masonry (K lanes),
  horizontal lists, sectioned lists.
- **Not covered: greedy masonry.** The lane of a greedy masonry item depends on every earlier height, so it is not a
  function of the index. See "Open".
- **The engine owns** the window, pooling, prefetch, the anchor, estimate refinement and the cold check. The user owns
  arithmetic.

### 8. Placement transforms, and one composition rule shared with ADR-0053

- **What a placement may carry** (`cx.place_with(i, at, Placement { turn, scale })`):
  - a translation, always;
  - a rotation by any angle;
  - a **uniform, positive** scale.

  Both apply about the child's border-box centre: `P = T(at) · T(c) · R(turn) · S(scale) · T(−c)`.
- **What a placement may not carry:** a non-uniform scale or a skew. Those belong to a node's own style transform,
  which ADR-0053 maps as any affine.
- **The composition rule, in the same words as ADR-0053.** A node's world transform is `world = parent · placement ·
  style`. Its style transform (ADR-0016's style motion included) maps its own box first. Then the placement its
  parent's layout gave it applies, then its parent's world transform. Placement and style are two separate nodes of
  the transform tree, so motion curves on the style node never overwrite a placement (issue 1070).
- **What is unturned:** the child's layout box, and its own layout, which never sees the placement. Hit testing, clip,
  shadow, focus ring and accessibility bounds map the child's shape through the presented chain (ADR-0053; AccessKit
  already takes bounds plus an `Affine`, `access.rs:1749-1751`).
- **Scrollable overflow** (ADR-0042) takes each placed child's transformed bounding rectangle.
- **Hit spaces** (issue 1071). ADR-0053 §8 owns the rule; this ADR adopts it word for word.
  - A pure-translation placement folds into the offset and makes no hit space.
  - A turned or scaled one is a hit space. Today the space tree is refit once a frame over all of them
    (`clip.rs:622-648`); that is what changes.
  - A space under a scroller is stored in that scroller's content frame (ADR-0048). The canvas-level space tree holds
    one entry per scroll group, not per row.
  - A scroll frame refits only the groups: per-frame work is O(groups + spaces whose own transform changed).
  - Under a lazy layout only visible items plus overscan are mounted, so a group holds O(visible) spaces.
  - `HIT-SPACE-MEASURE` counts refits per scroll frame. Gate: with 10⁵ rows, each turned 2° by a user layout, a
    steady scroll refits 1 group and 0 rows per frame.

### 9. Animation: placement tracks (FLIP)

Nothing interpolates between two layouts today: `Moving` holds only style curves (`frame.rs:646-654`, built at
`place.rs:1048-1053`). P6 adds **placement tracks** (issue 1065):

- **Opt-in.** A layout value or a slot can carry `transition: Some(Curve)`.
- **The track.** When a final run moves a child that has one, the child's layout box goes to its new place at once.
  The engine writes a track on the child's *placement* node: a translation from `old − new` to zero over the curve,
  starting at the turn's logged time (ADR-0050).
- **Who samples it.** The compositor samples the track on the render thread, as style motion is sampled. That is
  **0 layout runs per animated frame.**
- **Hit testing** reads the presented transform chain (`style.rs:1904-1907`; `clip.rs:625-648`), so a pointer
  mid-flight hits the child where it is drawn.
- **What the cold check compares mid-flight.** It compares layout geometry, which is the end state. A track is adopted
  state (ADR-0041), as a scroll offset is. The check asserts that each live track ends at the cold box of its child
  and starts from a logged time. It does not compare sampled positions.
- **A size change** snaps. A child whose size must animate is relaid each frame, and only its subtree runs.
- **A value animated by a binding** (a radial radius) runs that node once a frame. Its children, laid out
  `Unbounded`, are cache hits.

### 10. Faults: deterministic answers, all-or-nothing commits

**The gate.** Every call into user layout code goes through ADR-0036's gate as `Site::Layout` (`engine/turn.rs:631`),
inline and on workers alike: `layout`, `guides`, `PartialEq` on values and slots, and `Drop`. The gate sets an
in-layout flag for the call.

**Commit is all-or-nothing per node run** (issue 1047).
- Placements, skips and the node's answer are staged in the run, and published only when `layout` returns normally
  and the run's checks pass.
- Children's own answers in their caches are pure functions of their subtree and question, so they stand whatever the
  parent does. A cold run reaches them identically.

**The fault answer is a function of the question alone,** never of history:
- `Exact(v)` gives `v` on that axis;
- any other limit gives the node's floor: its insets, or its own min if larger;
- no guides.

A faulted run publishes none of its child placements, and its children are not shown this frame (not painted, not
hit, hidden from accessibility). A cold rebuild runs the same deterministic code to the same fault and gets the same
answer. A fault that does not repeat cold is class 52, and the cold check reports it.

| Fault | Effect |
| --- | --- |
| A panic | The fault answer. Scratch is reset to `Default` |
| A NaN, infinite or negative size | Coerced (NaN and negative to 0; infinite to the proposal's finite bound or the floor) and reported |
| `Exact` answered with another size | Coerced to the proposal and reported |
| A second layout of a child, or a question past the cap | §3; class 50 |
| A child neither placed nor skipped at the end of a run | The run is faulted (class 51) |
| Measure and layout disagreeing for one proposal | Reported (class 49). The layout answer wins for the frame, and the measure entry is dropped |
| A clock or random read in a user call | `gui::clock` and `gui::random` see the gate's in-layout flag on any thread, inline (`typed.rs:1058`, not parallel) or on a worker. They report a named fault and return the turn's logged values |
| **Overrun** (issue 1072) | The gate times each user call on the monotonic clock (engine code). See below |

**How an overrun works.**
- A call past `B` (performance-dx-lead sets it; 4 ms proposed) still returns its own result for this pass: safe Rust
  cannot stop it.
- The gate appends `layout-overrun <site> <node> <pass>` to the turn log (ADR-0050, ADR-0040).
- From the next pass the node is **quarantined**: it answers the fault answer, without a call, until its value, slots
  or children change.
- Replay does not time the call. It reads the log line and quarantines at the same pass.
- The cold check takes the quarantine set as a frame input, so live equals cold.
- A call that never returns cannot be recovered in safe Rust. ADR-0051's hang detector reports it with the
  `Site::Layout` frame the gate entered.

**Structure cannot change during a call.** The tree is changed in the sequential step before the layout waves
(ADR-0014), and a pass holds the tree, so no node is disposed while its layout runs. A layout returns synchronously,
so there are no late answers. A value's `Drop` runs in the sequential step, through the gate.

No layout cycle exists: nothing reachable from `Cx` dirties anything. Compare XAML's 250-iteration limit
(`Layout-overview.md:360-365`).

### 11. Purity: what is enforced and what is an obligation (issue 1056)

| What | How |
| --- | --- |
| No signal reads | **Compiler:** `Send + Sync` and `!Send` handles. A `compile_fail` doc-test |
| No engine access | **Compiler:** `Cx` holds no engine handle |
| No clock or random | **Run time, every build:** the gate's in-layout flag (§10) |
| Every input is a compared value, a slot, `OwnBox`, `ChildBox`, a question or a recorded read | **Construction** |
| No reads of process-wide state (a static, an env var, a thread-local, a file, an `Arc<Mutex<_>>`) and no output that depends on scratch history | **The author's obligation. Not enforced, and undetectable in release.** Detected in debug and under `GUI_COLD_CHECK=1` only when that state changes between the live run and the cold run (diagnostic below) |

**The diagnostic.** The cold rebuild runs every layout fresh. When a node's cold answer differs while its value,
slots, `OwnBox`, `ChildBox` and child answers are equal to the live run's, the check reports `hidden input in
<layout type> at <call site>` (class 52), naming the first such node.

**The generator's broken variant** reads a `static AtomicU32` that the test changes between two frames with no edit.
The diagnostic must name it. A run-twice check within one frame catches nondeterminism with no intervening change.

### 12. CSS words, mapped (issue 1061)

| CSS | Home in the protocol | Example |
| --- | --- | --- |
| `padding`, `border` | The node's own box, applied by the engine, read as `cx.own().insets` | `row(…).padding(8.0)` |
| `margin` | The child's box, `cx.child(i).margin`. Built-ins honour it | `.margin(4.0)` |
| `margin: auto` | `spacer()` in a line; centring is the slot's `align` | `r.spacer(); r.hug(x)` |
| `gap` | A container parameter, in the value | `r.gap(8.0)` |
| `width`, `height`, `min-*`, `max-*` | The node's own, applied by the engine around every layout (ADR-0027's `frame()`); a child's are in `ChildBox` | `.width(120.0)` |
| `flex: none` / `flex: 1` / `flex: 0 1 auto` | `hug` / `fill(1.0)` / `fit(1.0)` | `r.fill(1.0, body)` |
| `position: absolute; inset-*` | `overlay(Anchor)`. **Edges are logical** (below) | `r.overlay(Anchor::top_end(4.0), badge)` |
| `position: relative; left/top` | The node's style transform (`translate`), which does not move siblings | `.translate(2.0, 0.0)` |
| `position: fixed`, popovers | The layer stack (ADR-0024) and its placement (popper), not a layout | `popover(…)` |
| `position: sticky` | A scroll constraint the compositor applies (ADR-0045) | `.sticky(Edge::Top)` |
| Free `x`, `y` | `cx.place_physical` in a user layout, or a canvas world for data coordinates (ADR-0018) | the radial example |
| `z-index`, order | Paint order is child order, and layers are above (ADR-0024). There is no `order` (ADR-0027) | — |

**Overlay edges** (issue 1060). Today `Edge::Start` is physical, the left or top (`typed.rs:159-186`, "Edges are physical" at `:175`). The public
`Anchor` gets:
- `x: InlineStart | InlineEnd | Left | Right | Center | Span`, where the inline edges follow direction as Chrome's
  `inset-inline-*` does;
- `y: Top | Bottom | Center | Span`.

P0 maps today's sites `Start → Left` and `End → Right`, so no box moves. Ports switch to inline edges per family,
under verdict on the RTL demos.

### 13. Examples outside gui

A radial menu with items turned to face outward. A dial has no direction, so it places physically:

```rust
use gui::layout::{Cx, Layout, Placement, Point, Proposal, Question, Size, Turn};

#[derive(Clone, Debug, PartialEq)]
pub struct Radial { pub radius: f32, pub start: f32, pub sweep: f32 }

impl Layout for Radial {
    type Slot = ();
    type Scratch = ();
    fn layout(&self, cx: &mut Cx<'_, Self>, q: Question) -> Size {
        let size = q.proposal.resolve(Size::square(2.0 * self.radius)); // Exact wins
        cx.ask_all(&|_, _, _| Some(Question::layout(Proposal::UNBOUNDED)));
        let n = cx.len().max(1) as f32;
        for i in 0..cx.len() {
            let s = cx.size(i).unwrap_or(Size::ZERO);
            let deg = self.start + self.sweep * i as f32 / n;
            let (sin, cos) = deg.to_radians().sin_cos();
            let at = Point::new(size.width / 2.0 + self.radius * cos - s.width / 2.0,
                                size.height / 2.0 + self.radius * sin - s.height / 2.0);
            cx.place_with(i, at, Placement::turned(Turn::degrees(deg + 90.0)));
        }
        size
    }
}
```

A masonry board. Its lanes mirror under right-to-left without code, because it places logically:

```rust
use gui::layout::{Cx, Layout, Limit, Logical, Proposal, Question, Size};

#[derive(Clone, Debug, PartialEq)]
pub struct Masonry { pub lanes: u16, pub gap: f32 }

impl Layout for Masonry {
    type Slot = ();
    type Scratch = Vec<f32>; // lane tops, kept for capacity only
    fn layout(&self, cx: &mut Cx<'_, Self>, q: Question) -> Size {
        let lanes = usize::from(self.lanes.max(1));
        let width = q.proposal.width.finite().unwrap_or(240.0 * lanes as f32);
        let lane_w = ((width - self.gap * (lanes - 1) as f32) / lanes as f32).max(0.0);
        let p = Proposal::new(Limit::Exact(lane_w), Limit::Unbounded);
        cx.ask_all(&|_, _, _| Some(Question::layout(p)));
        let mut tops = std::mem::take(cx.scratch());
        tops.clear();
        tops.resize(lanes, 0.0);
        for i in 0..cx.len() {
            let lane = (0..lanes).min_by(|&a, &b| tops[a].total_cmp(&tops[b])).unwrap_or(0);
            cx.place(i, Logical::new(lane as f32 * (lane_w + self.gap), tops[lane]));
            tops[lane] += cx.size(i).map_or(0.0, |s| s.height) + self.gap;
        }
        let height = tops.iter().fold(0.0f32, |m, &t| m.max(t - self.gap)).max(0.0);
        *cx.scratch() = tops;
        q.proposal.resolve(Size::new(width, height))
    }
}
```

Neither example handles invalidation, intrinsics, dry layout, threads, hit testing or (for masonry) direction. Both
get:
- a cold check;
- the per-node cap: one layout per child, no measures;
- parallel child layout from 128 nodes;
- named faults;
- for the radial menu, a turned hit region and focus ring through ADR-0053.

### 14. Failure classes

**Numbering.** Class 48 is taken in the register (`docs/failure-classes.md:292`, TELEMETRY-DATA-LOSS). This ADR
uses **49–53**. ADR-0053 uses **54–56**, and any further class of either ADR is numbered after 56. These numbers are
provisional: they are assigned in `docs/failure-classes.md` when the ADR is accepted, and shift if the register has
moved by then.

**Existing classes touched:**

| Class | Test |
| --- | --- |
| 1 (panic part-way) | Panic after placing some children; panicking `PartialEq` and `Drop` |
| 2 (re-entry) | `compile_fail`: a `Signal` read in `layout` |
| 3 (disposal mid-flight) | Shown structurally impossible (§10); a test disposes the owner between passes while a quarantine is active |
| 4 (unordered iteration) | A layout over a `HashMap`, caught by run-twice and the four schedules |
| 5 (laws the bound does not promise) | A NaN value; a slot unequal to itself |
| 11 (referee sharing the path) | Fresh `Cx`, default scratch, independent models |
| 13 (quadratic) | Distinct proposals at depth (§3) |
| 26 (second path to one judgement) | Read masks through `cache::moved` only; hits through the presented chain only |
| 28 (ratchet looser than the step) | Each new ceiling is shown red with its change reverted |
| 35 (constraint construction against reference) | Models derive questions from inputs |

**New classes:**
- **49. One layout, two answers.** Its `Width`, `Size` and `Layout` answers at one proposal disagree, or differ from
  run to run. *Flutter: dry layout against `performLayout`.*
- **50. A question past the cap.** A second layout of a child in one run, or a distinct question past a node's
  per-pass cap. *Compose `MeasuredTwiceErrorMessage`; `canMultiMeasure`; review r1's 2w/2w+1 chain.*
- **51. Placement debt.** A child neither placed nor skipped, placed twice, placed without a layout, or resized by
  `set_free_size` without a layout or on an axis its layout read. *Flutter: "forgot to lay out the following
  children".*
- **52. A hidden input.** A layout reads state outside its compared inputs, or its scratch history. *Flutter
  `shouldRelayout`; Masonry's "if you can't detect changes, disable the cache".*
- **53. The anchor drifts on refinement.** A lazy layout moves the anchored item when estimates above it are measured.
  *Compose's staggered realignment; WinUI's "jumping back and forth".*

### 15. Generators and referees

`crates/gui/tests/typed_layout.rs` (renamed `layout_protocol.rs` at P0) gains user kinds written against the public
trait only:
- `Radial`, `Masonry`, `Probe` (asks a seeded question list), and two must-fault variants.
  `Solver` asks two distinct proposals before placement. `Doubler` asks
  `2w` then lays out at `2w+1`. Both must fault at depth one, including
  with warm answers and the analogous height pair (D443).
- edits to values, slots, children and direction;
- four schedules, plain and `GUI_COLD_CHECK=1`.

**Referees:**
1. a cold rebuild;
2. an independent arithmetic model per user kind, computed from the cold leaves;
3. mode and run-twice equality;
4. the per-node cap and the ADR-0027 relative findings;
5. read-mask minimality: after a change to one field, exactly the parents whose mask holds it rerun;
6. mirror equality.

**Broken variants that must be caught:**
- a value field that `PartialEq` ignores;
- a `static AtomicU32` changed between frames;
- a third distinct question;
- a skipped `place`;
- a `Size` run that returns the proposal;
- physical placement where the model mirrors;
- a mask that drops the last-baseline bit;
- a fault answer taken from the last good answer.

**The lazy generator (P5):** n ≤ 2 000 against a full model, uneven lanes, estimate refinement above the anchor
(class 53), and the mounted count.

### 16. Migration and cost

| Step | Lane | What | Gate |
| --- | --- | --- | --- |
| P0 PROTO-CORE | engine, cap 3 | The trait, `Cx`, `ChildBox`, `OwnBox`, `Erased<L>`, `Site::Layout`; `Row`, `Column`, `Stack` and `List` moved; container parameters out of `Style`; 63 typed call sites updated; physical anchor edges kept | Identical boxes, `Passes`, `Stats` and measure counts; instructions within the performance-dx-lead margin |
| P1 PROTO-READS | engine | Per-field read masks, guides in every answer, measures included (1031); `Row` baselines | The 7c36def9 baseline generator; a middle row of 1 000 still (3, 2); referee 5 |
| P2 PROTO-FAULT | engine | Run-time cap, all-or-nothing commit, fault answer, overrun and quarantine (logged), clock flag, `intrinsic()`, classes 49–52 | Failure-class tests red then green; `INTRINSIC-MEASURE` ≤ 2 runs per leaf where the width reads no height |
| P3 PROTO-GRID-WRAP | engine | `Grid<N>`, `Wrap`, logical overlay edges | ADR-0027's gate; new Chrome fixtures |
| P4 PROTO-CSS | engine | CSS layouts behind the trait with `CssCx` | `taffy_fixtures` (1 689), `chrome_layout`, `chrome_one_pass` unchanged |
| P5 PROTO-LAZY | engine | `LazyLayout` with lanes; `virtual_each` its first implementation | List generator unchanged; lazy generator; `LAZY-MEASURE`; `list_heap` not worse |
| P6 PROTO-MOTION | engine | Placement tracks; hit spaces per scroll group (with ADR-0053) | `MOTION-MEASURE` `layouts_per_frame = 0`; a mid-flight hit test; `HIT-SPACE-MEASURE` 1 group and 0 rows per steady scroll frame |
| P7 PORT-* | port, cap 2 | shadcn by family; chatcn when resumed | Verdict, `score.py` |

**Port candidates** (research note §5; chain classification, to be confirmed per site):
- **shadcn:** 161 rows or columns, 5 wraps; 12 grids stay `css::Grid` unless their placement is only columns; 35
  overlays, 27 spacers; 51 `min_width(0)` calls deleted.
- **chatcn:** 3 022 rows or columns by a codemod that writes `fit(1.0)` for row items with no flex class; 63
  baseline rows after P1; 77 ratios and 80 placement lines stay CSS.

### 17. Pixels expected to move

- **P0–P6: none.** Identical boxes are each step's gate, with one exception: logical anchor edges move RTL overlays
  toward Chrome, recorded per site in `better.tsv` when a family ports.
- **Ports:** only where ADR-0027's "Differences from Chrome" apply, chiefly a grower with no zero minimum whose content
  outgrows its share.
  - In shadcn that is 12 sites, to test under constrained width: `accordion.rs:141`, `chart.rs:992`,
    `combobox.rs:188`, `field.rs:269`, `input_group.rs:183`, `item.rs:248`, `navigation_menu.rs:91`, `130`,
    `scroll_area.rs:116`, `tabs.rs:233`, `381`, `tags_input.rs:347`.
  - Verdict demos have room, so no demo is expected below its floor in any of the 8 styles.
  - chatcn's candidates are its 559 such growers.

### 18. Performance

- **Dispatch.**
  - **One dyn call per node run** (`DynLayout::run`), replacing a `match` on `Kind`.
  - **Slots are a plain index** into `Vec<L::Slot>` inside `Erased<L>`: no downcast, no per-read dyn, no `unsafe`
    (issue 1064).
  - **The element path downcasts once per child per patch.** A child's slot arrives on its element as `Box<dyn Any>`,
    is downcast once when the patch splices it into the parent's `Vec`, and reaches `Erased<L>` through one dyn
    `splice_slots` call per structural edit.
  - **Batches.** `ask_all` makes one pool submission and calls `plan` once per child: one dyn call per child
    callback, which is AGENTS' "dyn at most once per user-code call".
- **Answer and cache size** (issue 1073).
  - Baselines stay as today, in `LayoutOutput`.
  - Named guides live only on nodes whose layout declares `GUIDES`, in a side array per kept entry: 4 bytes a guide.
  - `Guide` is an interned `u16`, not a string. A cache entry of a node with no named guide does not grow.
  - The read mask is one byte on the child. The cap is one byte and a pass id per node.
  - performance-dx-lead budgets these against `layout_bench`.
- **Acceptance.**
  - `layout_bench` cold at 5 000 rows keeps its misses, and its instructions stay within the margin.
  - A steady frame runs 0 layouts.
  - `LAYOUT-MEASURE` is unchanged.
  - `list_column` and the stack memo stay what `List` and `Stack` do.

## Consequences

- **Layouts outside gui have gui's guarantees.** Anyone can write one and get invalidation, the cold check, a cap that
  bounds work at any depth, parallelism, right-to-left, deterministic faults and placement animation.
- **One engine path.** CSS layouts are peers under the same cap, and their extra inputs are sealed fields of the same
  key.
- **`Style` loses** `display`, `flex_direction`, `gap`, `justify` and `align` for protocol containers. Ports move them
  into builders.
- **Issues closed:** 1031 is closed by P1. Issue 1027 is judged by the cap and the relative findings.
- **New engine work:** P0–P6. The public trait may change, since AGENTS rules out backward compatibility, and every
  gui implementation changes with it.

## Alternatives rejected

- **Options 1 and 3.** They fail the user's requirements.
- **Option 4.** A second path to one judgement (class 26). `CssCx` is not option 4, because it shares the path (§5).
- **A local per-child budget as the bound.** It compounds with depth (issue 1045). The per-node cap does not.
- **Faulting by the last good answer.** It depends on history, and cold cannot reproduce it (issue 1047).
- **Whole-answer reads.** A parent's reads cannot be told apart (issue 1046). Reads are by field.
- **Allowing constraint solvers to remeasure.** Rejected by D443. Adopt Compose's
  measure-once rule for user layouts. Width, size and layout may share one projected
  proposal. Read the cached intrinsic pair first when choosing it. Refuse a second
  proposal before work as specified in ADR-0055 §6.
- **Flutter's separate intrinsic, dry and baseline methods.** They can disagree. One function cannot drift.
- **SwiftUI's unbounded proposals; Masonry's user-driven invalidation.** No bound; gap G1 left to the user.
- **A public lazy API in which the user creates and recycles children** (WinUI). Its own bug list is the evidence.
- **A placement with any affine.** A non-uniform placement would make the focus ring and slop anisotropic for every
  child of a layout. Style transforms carry it where a node wants it.
- **Measuring wall time during replay.** Overrun is a logged input (§10).
- **Deleting CSS now.** About 9 % of sites need it, and it costs nothing where it is unused.

## Open

- **Greedy masonry over 10⁶ items.** Its lane is a fold over every earlier height, so it is outside `LazyLayout`. The
  candidate is checkpoints every K items, with refinement held by the anchor (class 53). Decide at P5 against a
  measured board.
- **Row spans in `Grid<N>`**, for card's header: keep `css::Grid`, or allow one extra measure. Decide at P3.
- **`AtMost` heights** in built-ins. Allowed by the protocol; sent by none.
- **Slot storage for 10⁵ non-lazy children** (one `Vec<L::Slot>`): measure first.
- **Whether the cap's fault answer should also hide the asking layout's subtree,** rather than only the refused
  child. Decide at P2 against the generator.

## Revisit when

- The trait object, the read masks or the cap exceed performance-dx-lead's margin. Then give built-ins a monomorphic
  entry behind the same trait.
- Real user layouts hit the per-node cap. Then widen it by a declared count, still capped before the work.
- A CSS question the region caps do not name appears (D095's clause).
- A family's verdict needs the automatic minimum at many ported sites. Then consider a content floor slot.
- The lazy generator cannot hold the anchor for a lane layout. Then revise `LazyLayout` before opening it.

## r1 → r2 (EXTEND-ADR, 2026-12-12)

| Issue | What changed and why |
| --- | --- |
| 1044 | Redesigned. `layout` takes a `Question` (ask, proposal, basis) that maps one to one onto `LayoutInput`. `ChildBox` and `OwnBox` carry exactly `gather`'s and `frame()`'s reads (§1, §6). CSS-only inputs go through the sealed `CssCx` on the same path, which is why this is not option 4 (§5). P0's identity gate now holds by construction |
| 1045 | Redesigned. The bound is a per-node run-time cap enforced **before** the work, with a deterministic refusal and a named fault: O(N) per pass at any depth (§3). The generator gets the `2w`/`2w+1` chain |
| 1046 | Redesigned. Answers are read by field through `Cx`. A per-child read mask meets `cache::moved`'s per-field grading, generalising `BaselineRead` (§2) |
| 1047 | Redesigned. All-or-nothing commit per node run, a fault answer from the question alone, and children not shown. Disposal and late answers shown impossible by structure (§10) |
| 1048 | Redesigned. `LazyLayout` has lanes and groups, one tree per lane, disjoint per-lane windows, and a mounted-count gate (§7) |
| 1055 | Multiplier withdrawn. Flutter caches intrinsics (`box.dart:1113-1124`) and forwards tight heights (`proxy_box.dart:829-833`). Absolute target, plus a measurement plan in the research note |
| 1056 | §11 separates what the compiler, the run time and construction enforce from what is the author's obligation, and gives the hidden-input diagnostic and the broken variant with an intervening change |
| 1059 (0052 part) | Compose lookahead frequency corrected in the note. Port counts labelled as candidates. Classes 49–53 here, 54–56 in ADR-0053 (provisional; 48 is taken). Batch accounting is one dyn call per child callback (§18) |
| 1060 | Logical overlay edges (§12) |
| 1061 | The CSS word map (§12) |
| 1064 | `Vec<L::Slot>` inside `Erased<L>`: no downcast on read, no `unsafe` (§6, §18) |
| 1065 | Placement tracks designed: what samples them, what hit testing reads, and what the cold check compares (§9) |
| 1070 (0052 part) | Placement carries translation, any rotation and a uniform positive scale. `world = parent · placement · style`, as two transform nodes (§8) |
| 1071 (0052 part) | Translation-only placements make no hit space. Spaces are bounded by the mounted window under lazy layouts. `HIT-SPACE-MEASURE` (§8) |
| 1072 (0052 part) | Overrun fault, quarantine as a logged input, and the clock flag through the gate on inline and worker runs (§10) |
| 1073 | Named guides in a side array only for declaring nodes, and `Guide` as a `u16`. `intrinsic()` serves its `Exact` measure from the probe via D372: ≤ 2 runs per leaf (§4, §18) |
| 1074 (0052 part) | "About 23 levels" corrected to 5–6 levels (fanout 16–32, `sum_tree.rs:40-42`). AccessKit's `Affine` cited (`access.rs:1749-1751`). Stale `typed.rs` line numbers refreshed |

## r2 → r3 (EXTEND-ADR, 2026-12-12; review r2 in `docs/m10/review-adr-0052-0053-r2.md`)

| Issue | What changed and why |
| --- | --- |
| 1044 (a) | `Row` does need the in-place stretch (`typed.rs:1621-1622`), so `Cx::set_free_size(i, axis, px)` is added: only for a child laid out in this run, only on an axis `ChildBox.free` marks unread, clamped by the engine, counted as no question (0 runs, `Passes` unchanged, as today), staged with the placements, compared by the cold rebuild; a misuse is refused and faults the run (class 51). `ChildBox.cross_free` becomes per-axis `free` (§1) |
| 1044 (b) | `list_origin` is routed as `List`'s value (`ListOrigin { pivot, at }`), written by the list window, dirtied by `PartialEq`; `LazyLayout` replaces it at P5 (§6) |
| 1044 (identity) | "Holds by construction" is now a table: every read of `run`, `resolve`, `frame`, `gather`, `Member::keep`, the stretch pass and `finish`, with its home in `Cx` or the engine (§6) |
| 1071 (0052 part) | ADR-0053 §8's rule adopted: spaces stored per scroll group, a scroll frame refits groups only, `HIT-SPACE-MEASURE` gate 1 group and 0 rows per steady scroll frame (§8, P6). "Once a frame at O(S)" and "≤ the mounted turned rows" removed |
