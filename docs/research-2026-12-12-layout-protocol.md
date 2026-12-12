# Layout as one public protocol (LAYOUT-PROPOSE, issue 1041)

Research note for [ADR-0052](adr/0052-layout-is-one-public-protocol.md). Architect, 2026-12-12.

**The user's goal** (2026-12-12): lay out the way Flutter, Compose and SwiftUI do, not the CSS way. The protocol must
be "powerful and atomic enough" that people outside gui can write layouts we do not ship, including fancy ones
(radial menus, masonry, graph layouts, layouts along a curve). Aim long-term, and "100x better".

**The contract under study.** The parent proposes a size, the child picks its size, and the parent places the
child. Intrinsic sizes are asked only when a container asks for them explicitly. The protocol is a public trait,
and gui's own `row`, `column`, `stack`, `grid` and `wrap` are written in it. **Owner:** the layout engine
(`crates/gui/src/layout/engine/`).

**Target workload.** Today: shadcn's components and chatcn's 847 elements. Also lists and tables of millions of
rows, a 60k-node table (ADR-0014's `layout_bench`), and layout animation at display rate.

Peers were read in `references/`, with refx (`target/refx/release/refx peers … -a layout`) and grep. SwiftUI is
closed source. Its `Layout` protocol is described from Apple's public documentation and WWDC22 session 10056
("Compose custom layouts with SwiftUI"), from memory, and is marked **[doc]** where it is used. No SwiftUI claim
below rests on source.

## 1. What we have (verified 2026-12-12)

- **Typed containers.** `row`, `column` and `stack` take slots `fixed`, `hug`, `fit`, `fill`, `spacer` and `overlay`
  (`crates/gui/src/layout/lay.rs:48-70`, `crates/gui/src/layout/engine/typed.rs:405-461`), and are laid out by
  `typed::compute` (`typed.rs:1011`). The kinds are a closed enum, `typed::Kind` (`typed.rs:58-66`), and
  `LineKind` is sealed (`typed.rs:301`). ADR-0027's `grid([Track; N])` and `wrap()` are not built.
- **Leaves are closed too.** `gui::layout::Leaf` is an enum of `Text`, `Image` and `Input`
  (`crates/gui/src/layout/leaf.rs:19-49`). `Measure` is a trait, but only over that enum. App code sees layout
  only through `on_measured` (`crates/gui/src/element.rs:2781`), which reports and decides nothing.
- **The protocol exists, privately.** ADR-0027 has two questions:
  - a *measure* places nothing and is kept per limit;
  - a *layout* places the children.

  Each axis has a limit: `Exact`, `AtMost` (widths only) or `Unbounded`. The bound is at most two kept measures at
  distinct limits and one layout per node (ADR-0027 "What is promised"), checked per node by `Passes` and
  `check_passes` (`typed.rs:532-560`).
- **Most of the bound's complexity sits at the CSS bridge.** ADR-0027 was amended six times (D084, D086, D087, D091,
  D094/D095, D372, plus L2-COUNTS-C), each time because CSS put a question to a typed child that the bound had not
  named. The amendments live in `0027-…md:333-510`. A strict typed node is at most 6 measures and 1 layout. A bridge
  root is at most 10 measures, 4 probes and 1 layout. A node below the root is at most 19.
- **Cache, boundaries and parallelism already belong to us** (ADR-0014, ADR-0039):
  - the cache is keyed by what a node read (`engine/cache.rs:1-17`, `Reads` `cache.rs:55-77`);
  - a relayout boundary is found from what the parent read, first baseline included since 7c36def9
    (`engine/mod.rs:15-22`);
  - a parent batches exactly the questions it is about to ask (`View::batch`; ADR-0039 decision 1);
  - the work is bit-identical on four schedules (ADR-0039 decision 3).

  A layout job is `Send` and reads no signal, because reactive handles are `!Send` (ADR-0014 "Parallel waves").
- **Lists.** Rows are island roots, not children. Heights live in an `ExtentTree`: a B+ tree in 1/64 px with `u64`
  sums, where seeks and splices are O(log n) (`crates/gui/src/list/extent_tree.rs:1-11`). The scroll position is an
  anchor `(row, key, offset)` (`list/virtual_list.rs:95-101`). The typed engine already has one list-shaped path,
  `list_column` (`typed.rs:1157-1181`).
- **What the built-ins read beyond two limits** (added in r2 after review r1, Codex #1 and Claude I1). This is the
  real input set a public protocol must carry:
  - the question kind, with early returns on width alone (`typed.rs:1118-1122`, `:1355-1366`);
  - a percentage basis apart from the available space (`typed.rs:1071-1099`; `grid.rs:1439-1440`);
  - each child's box model and structure (`gather`, `typed.rs:1204-1264`, `free_cross` at `:1233`);
  - a stretched `free_cross` child resized after its one layout, with no second run (`typed.rs:1621-1622`);
  - a list's pivot (`typed.rs:1131`, `:1149`);
  - CSS's sizing mode, which the cache keys (`cache.rs:142-146`, `:233-245`).

  ADR-0052 §1 carries these as `Question`, `ChildBox`, `OwnBox` and `Cx::set_free_size`, the pivot as `List`'s
  value, and the CSS-only inputs behind a sealed extension on the same path (§5 there). ADR-0052 §6 has the full
  read-by-read table (added in r3 after review r2).
- **Placement transforms.** `style::Transform` holds translate, scale and rotate. "Hit testing uses the transform
  of the presented frame" (`crates/gui/src/style.rs:1904-1928`).

## 2. Peers: the rule each one adopts, and where it breaks

### Flutter (`references/flutter/packages/flutter/lib/src/rendering/`)

**Rule.**
- Constraints go down, sizes go up, and the parent sets the offset.
- A node is a relayout boundary when `!parentUsesSize || sizedByParent || constraints.isTight || parent == null`
  (`object.dart:2870`).
- A child laid out again with equal constraints and nothing dirty returns at once (`object.dart:2871-2890`).

**Where it breaks.**

1. **Intrinsics can be quadratic in the worst case, and are cached.** (Corrected in r2: r1 overstated this; issue
   1055.)
   - Every intrinsic getter warns "Calling this function is expensive as it can result in O(N^2) behavior"
     (`box.dart:1647`, `1788`, `1865`, `1941`). `RenderIntrinsicWidth` "in the worst case … O(N²) in the depth of the
     tree" (`proxy_box.dart:623-626`, `782-786`).
   - Intrinsics are cached per node by dimension and argument (`putIfAbsent((this, input), …)`,
     `box.dart:1113-1124`).
   - A nested `RenderIntrinsicHeight` asks nothing once its height is tight (`constraints.hasTightHeight`,
     `proxy_box.dart:829-833`).
   - So on nested equal-width `IntrinsicHeight` wrappers, Flutter likely does one intrinsic and one layout per leaf,
     which is what we target. The worst case needs a different intrinsic argument per level: for example an
     `IntrinsicWidth` around a `Row` whose children are `IntrinsicHeight`s at widths that differ per level. That has
     not been measured here (§4, measurement plan).
2. **Three implementations of one layout.** A `RenderBox` writes `performLayout`, four `computeMin/MaxIntrinsic*`, a
   `computeDryLayout` and a `computeDryBaseline` (`box.dart:2025-2090`). They can disagree. Flutter's answer is a
   debug flag that tests must remember to set (`debugCheckIntrinsicSizes`, `box.dart:1567`, `1694`, `1840`), plus a
   thrown error when dry layout is missing (`box.dart:2076-2090`).
3. **A boundary is crossed by intrinsics and baselines.** `markNeedsLayout` must escalate to the parent whenever
   intrinsic or baseline storage is non-empty, "regardless of relayout boundaries" (`box.dart:2845-2866`). This is
   the hole our issue 1033 closed (`docs/research-2026-12-12-baseline-cache.md`).
4. **The custom-layout delegate needs manual invalidation and cannot hug.** `MultiChildLayoutDelegate`:
   - `shouldRelayout` must be written by hand (`custom_layout.dart:291-297`). A wrong `false` leaves a stale
     layout; a wrong `true` relays out every rebuild;
   - `getSize` "cannot reflect the sizes of the children" (`custom_layout.dart:276-282`);
   - its intrinsics are derived "dubiously" from `getSize` (TODO at `custom_layout.dart:364-367`).

   The good part is that every child must be laid out exactly once, and a second layout or a forgotten child
   throws (`custom_layout.dart:143-180`, `244-262`). Those checks exist in debug only.
5. **`Flow`** places children with a `Matrix4` at paint time (`flow.dart:41-49`, `104-113`). That is the
   transform-in-placement idea we want for radial layouts, but split from layout.
6. **Slivers (huge lists).**
   - A list that does not know item extents estimates, and corrects with `scrollOffsetCorrection`. That re-runs the
     sliver in the same frame (`sliver.dart:815-830`; `sliver_list.dart:130-191`).
   - The child manager estimates the total extent (`sliver_multi_box_adaptor.dart:25-69`).
   - Jumping far without `itemExtent` lays out from a known child forward.
7. **Flex errors and overflow.**
   - A non-zero flex under unbounded constraints is an error at run time
     (`flex.dart:1115`: "RenderFlex children have non-zero flex but incoming … constraints are unbounded").
   - Overflow is painted as stripes. ADR-0027 rejected that rule ("Alternatives rejected").

### Jetpack Compose (`references/androidx/compose/`)

**Rule.**
- `MeasurePolicy.measure(measurables, constraints)` measures each child once and returns a `MeasureResult` whose
  placement block runs later (`ui/ui/src/commonMain/kotlin/androidx/compose/ui/layout/MeasurePolicy.kt:58-92`).
- "There is no measurement negotiation between the parent and children." A child may violate its constraints and is
  then coerced and centred (same, `:60-85`).

**Where it breaks.**

1. **Measuring twice throws, and a real layout needed an exception.** `MeasuredTwiceErrorMessage`
   (`ui/node/LayoutNodeLayoutDelegate.kt:403-407`) is enforced by `trackMeasurementByParent`
   (`ui/node/MeasurePassDelegate.kt:536-559`) with `checkPrecondition`, in release too: it is a crash. ConstraintLayout
   needed an escape, `canMultiMeasure`, which is deprecated as "Temporary API to support ConstraintLayout
   prototyping" (`ui/node/LayoutNode.kt:881-882`). So "once" is too strict for a constraint solver. ADR-0027's
   hugging column of stretched rows needs a width measure and then a layout for the same reason.
2. **Intrinsics are not cached.** `IntrinsicsPolicy` calls the policy on every query (`ui/node/IntrinsicsPolicy.kt:29-54`).
   The default intrinsic runs `measure` with stand-in children (`MeasurePolicy.kt:99-110` and the three that follow),
   so a nested `IntrinsicSize` walks its subtree once per ancestor that asks.
3. **Lookahead adds a second layout phase.**
   - `LookaheadScope` describes a lookahead pass followed by an approach pass (`ui/layout/LookaheadScope.kt:35-46`).
   - The source does not say how often both run per animated frame (corrected in r2: r1 said "every frame").
   - While `isMeasurementApproachInProgress` or `isPlacementApproachInProgress` is true, the approach measure runs.
   - The approach must converge exactly to the lookahead, or "there may be visual discontinuity when we snap"
     (`ui/layout/ApproachLayoutModifierNode.kt:50-66`).
4. **Lazy layouts compose during measure, and staggered grids jump.**
   - `LazyLayoutMeasureScope.compose(index)` and `measure(index, constraints)` are the public lazy API
     (`foundation/…/lazy/layout/LazyLayoutMeasureScope.kt:41-67`). There is no extent index: scrolling is by item
     index plus offset, with no exact pixel position for far items.
   - The staggered grid keeps a lane per item (`staggeredgrid/LazyStaggeredGridLaneInfo.kt:27-38`). On a scroll up it
     detects "misaligned" lanes and moves them (`staggeredgrid/LazyStaggeredGridMeasure.kt:384-460`, "incorrect
     measurement (e.g. item was deleted or it changed size) … correct this by offsetting affected lane"). Items jump.
5. **Alignment lines are the best design here.** They are typed keys with a merge rule: `FirstBaseline` takes min and
   `LastBaseline` takes max (`ui/layout/AlignmentLine.kt:53-103`). We adopt them, as "guides".

### Chromium LayoutNG (`references/chromium/third_party/blink/renderer/core/layout/`)

**Rule.**
- A layout reads only its node, its style, its children and its `ConstraintSpace`. "Accessing additional
  information outside this set will break caching" (`layout_ng.md:20-38`).
- Results are immutable fragments with physical coordinates (`layout_ng.md:52-56`).
- The cache has two slots per box, measure and layout (`LayoutResultCacheSlot`, `constraint_space.h:83-89`), and
  four outcomes: hit, simplified layout, reuse lines, full layout (`layout_utils.h:25-30`).

**Where it breaks.**
- **Multi-pass algorithms flood the intrinsic cache.** `MinMaxSizesCache` keeps 8 entries because "a single layout
  pass … can add up to 10 entries into this cache due to grid's multi-pass algorithm" (`min_max_sizes_cache.h:19-32`).
- **The cache tests read as a bug catalogue.** `layout_result_caching_test.cc` has a test per input the key missed:
  - floats and BFC offsets (`:51-560`);
  - flex measure against layout (`HitColumnFlexBoxMeasureAndLayout`, `HitRowFlexBoxMeasureAndLayout`, `:1380-1487`);
  - table baselines (`:1638-1686`);
  - `MissGridIncorrectIntrinsicSize` (`:2092`).

  Each one is the class "a referee or cache that does not key what was read" (our classes 11 and 26).

### SwiftUI `Layout` [doc]

**Rule.**
- `sizeThatFits(proposal: ProposedViewSize, subviews:, cache: inout Cache) -> CGSize` and
  `placeSubviews(in:proposal:subviews:cache:)`.
- `ProposedViewSize` uses `.zero` for the minimum, `.infinity` for the maximum and `nil` for the ideal, so an
  intrinsic is just a proposal.
- Per-child values come through `LayoutValueKey`. `explicitAlignment(of:)` gives alignment guides.
- `Layout` is `Animatable`, and `AnyLayout` switches layouts while keeping identity.

**Where it breaks** (documented behaviour, not verified against source):
- `sizeThatFits` may be called any number of times with any proposal, and stacks probe each child at `.zero`,
  `.infinity` and the offer to rank flexibility, so nested stacks multiply the probes;
- the cache can be discarded at any time;
- there is no custom lazy layout;
- placement and sizing are two functions, which the author keeps consistent.

### Contrast peers (skimmed)

- **Masonry** (xilem, `references/xilem/masonry_core/src/core/widget.rs:255-362`; `layout/len_req.rs:10-17`). It
  measures per axis (`MinContent`, `MaxContent`, `FitContent`) with an optional cross length, then calls
  `layout(size)`. "There might be any number of `measure` calls per layout pass" (`:291-294`). Its cache key is
  `(axis, len_req, cross_length)`. Any other input is the widget's job: "call `request_layout` … if you can't detect
  changes … disable the cache" (`:296-302`). The bound and the invalidation are both left to the user.
- **XAML / WinUI** (`references/microsoft-ui-xaml/docs/design-notes/`).
  - Measure/Arrange loops up to `MaxLayoutIterations = 250` and then throws `AG_E_LAYOUT_CYCLE`. Cycles come from
    "app code dirtying some element during the layout passes, float rounding" (`Layout-overview.md:360-365`). The
    best practice is to avoid changing layout inside a pass (`:36-38`).
  - The public custom `VirtualizingLayout` (ItemsRepeater) is that repo's largest crash list:
    - "custom VirtualizingLayout inside ScrollViewer crashes in MeasureOverride on scrolling from bottom to top";
    - "ItemsRepeater and ScrollView jumping back and forth";
    - "breaks when scrolling through variable height items";
    - over 20 Watson failures in `MeasureOverride` and `ArrangeOverride`;
    - "FlowLayout (buggy)".

    These are at `ItemsRepeater-overview.md:18`, `32-70`.
- **Yoga** carries its old bugs as switchable errata (`references/yoga/yoga/enums/Errata.h:18-27`) and caches 8
  measurements a node (`yoga/node/LayoutResults.h:26`). **Taffy** caches 9 (`references/taffy/src/tree/cache.rs:10`).
  CSS engines bound their probes by cache size, not by a rule.

## 3. Gaps: what every peer misses that our goals need

| # | Gap | Who misses it |
| --- | --- | --- |
| G1 | **A custom layout is invalidated without hand-written code and is proven equal to a cold rebuild** | Flutter (`shouldRelayout`), Masonry (`request_layout`) and SwiftUI (cache discarded) all trust the author. None checks a custom layout against a cold rebuild |
| G2 | **Work per pass is bounded per node at any depth, before the work is done** (a cap, not a cache size) | Flutter's worst case is O(N²) in depth (its cache removes it for repeated arguments, not for distinct ones); Compose's intrinsics are uncached; Chromium's grid overflows its 8 entries; CSS engines bound their probes by cache size |
| G3 | **One function serves both sizing and placement**, so the two cannot disagree | Flutter (three paths), SwiftUI (two), Compose (intrinsics separate from measure) |
| G4 | **A per-node bound on questions that holds for user layouts, and fails as a named fault instead of a crash** | Compose crashes even in release; SwiftUI and Masonry have no bound; Flutter has debug-only throws |
| G5 | **Custom layouts run in parallel, with schedule-independent work** | Every peer above lays out on one thread (Servo and Ladybird are parallel but have no custom-layout API) |
| G6 | **A user lazy layout seeks to any offset in O(log n) and never moves the anchored item when estimates refine** | Flutter corrects in-frame; Compose has no extent index and its staggered grid realigns lanes; WinUI's public virtualizing layout is a crash list |
| G7 | **Animating positions between two layouts costs no layout run per frame, and hit testing follows the drawn position** | Compose runs an approach measure while an approach is in progress (`ApproachLayoutModifierNode.kt:50-66`); we have no position motion today (`frame.rs:646-654`) |
| G8 | **Misbehaving user layout code (panic, NaN, a skipped child, a second layout) leaves the frame correct** | Flutter throws in debug only, Compose crashes, XAML throws a layout cycle |

## 4. "100x": the target per axis

Each row says where the best peer stops, our target, and how we measure it. Where the gain is not a ratio, the row
says what changes instead. **Cut:** energy, because it follows from row 7 and from AGENTS' "no redraw in a steady
frame". **Kept out:** text shaping, which is ADR-0019's.

| Axis | Best peer today (evidence) | Our target | Measured by |
| --- | --- | --- | --- |
| 1. Work per pass at depth, intrinsics included | Flutter caches intrinsics per argument (`box.dart:1113-1124`) and forwards a tight height (`proxy_box.dart:829-833`); its worst case with distinct arguments is O(N²) in depth (`proxy_box.dart:623-626`). Compose recomputes intrinsics on every query (`IntrinsicsPolicy.kt:36-54`). No peer caps distinct questions | **Absolute targets, no multiplier claimed.** ≤ 20 runs a node per pass whatever the depth, refused before the work (ADR-0052 §3). ≤ 2 runs per leaf under any nesting of `intrinsic()` where the leaf's width reads no height | `INTRINSIC-MEASURE` (d = 1…64 wrappers over 1 000 leaves); the generator's `2w`/`2w+1` chain to depth 5. Plan for a multiplier: below |
| 2. Invalidation correctness of user layouts | Manual code in every peer (G1); a mistake is a stale layout that nobody detects | **Zero lines of invalidation code.** Parameters and slots are compared by `PartialEq`, child reads are recorded by `Cx`, and every step equals a cold rebuild | Layout generator with user kinds: 5 broken variants (hidden input, a third measure, a mode mismatch, a skipped child, a panic), each caught |
| 3. Questions per node, for any mix of built-in and user layouts | Compose measures once but leaves intrinsics unbounded; SwiftUI and Masonry are unbounded | **A per-node cap, enforced before the work** (r2; a local per-child budget compounds with depth, issue 1045). D095's maxima are 6 measures and 1 layout on a strict node, and 10 + 4 + 1 / 19 + 4 + 1 in a CSS bridge region. A refused question gets the fault answer, and the asking layout is named | The cap in release; `check_passes` relative findings in debug; 4 schedules; `LAYOUT-MEASURE` unchanged |
| 4. Faults from user layout code | Compose crashes in release (`MeasurePassDelegate.kt:540-545`); Flutter has debug-only throws; XAML gives up after 250 iterations (`Layout-overview.md:360-365`) | The frame **is still laid out, cold-equal for every node**. A faulted run publishes nothing (all-or-nothing). The node answers a fault answer that is a function of the question alone (r2: not the last good answer, which cold cannot reproduce; issue 1047). An overrun is quarantined through a logged input, so replay is deterministic. A fault names the layout type, its call site and the rule broken. No layout cycles exist by construction | Failure-class tests 1, 2, 3, 5, plus new classes 49–52 |
| 5. Lazy custom layouts over 10⁷ items | Flutter corrects offsets (`sliver_list.dart:148-191`); Compose has no extent index and lanes jump (`LazyStaggeredGridMeasure.kt:435-460`); WinUI crashes | **Seek to any pixel or index in O(lanes · log n)**, with one tree per lane and disjoint per-lane windows (r2, issue 1048); frame work O(window + changes · log n) with **0 per-item work**; the anchored item moves **0 px** when estimates refine. On 10⁷ items a seek is 5–6 levels of our B+ `SumTree` (fanout 16–32, `sum_tree.rs:40-42`) | `LAZY-MEASURE` mounted counts (uneven lanes: 1 000 px against 1 px); a new lazy generator (n ≤ 2 000, against a full layout of all items as the model) |
| 6. Parallel custom layouts | Single-threaded in Flutter, Compose, SwiftUI and LayoutNG | A user layout batches exactly like a built-in (`cx.ask_all`: one pool submission, one dyn call per child callback). A cold 60k-node table whose rows are a **user** layout gets the same speed-up as built-in rows (ADR-0039: 28.9 → 11.8 ms, 2.4x), with work identical on the 4 schedules | `layout_bench` with a user-layout row variant; `Passes` identical across schedules |
| 7. Layout animation | Compose runs its approach measure while an approach is in progress (`ApproachLayoutModifierNode.kt:50-66`); the per-frame frequency is not stated in `LookaheadScope.kt:35-46`. We have no position motion today (`frame.rs:646-654`) | Animating only positions (placement tracks, ADR-0052 §9, new work): **0 layout runs per frame**, and hit tests follow the drawn position. Animating a layout's parameters (a radial menu's radius): **1 run of that node, 0 child runs** per frame | `MOTION-MEASURE` `layouts_per_frame`; a mid-flight hit test |
| 8. Baselines and alignment guides | Compose computes lines lazily; Flutter's dry baseline is opt-in with a throw (`box.dart:2097-2110`); ours today: only a final layout answers a baseline (issue 1031) | **Guides are part of every answer, measures included.** A guide change moves only the parents that read it: today's (3, 2) for a middle row of 1 000 (7c36def9), for any layout | The baseline generator of 7c36def9, run over user layouts |
| 9. RTL | Flutter: every layout handles `textDirection` itself; Compose and SwiftUI mirror `placeRelative` | **Mirrored once by the engine**, with logical placement as the default. A user layout is RTL-correct without code | Generator step "flip direction": boxes are the mirror image |
| 10. Edit cost under a user layout of n children | At parity: Flutter and Compose skip children with equal constraints (`object.dart:2871`) | 1 child run + 1 parent run + (n−1) cache hits, **0 allocations**; above the parent, only what it read changed (`cache::moved`) | `layout_bench` counts with a user layout |
| 11. DX: lines for a radial layout | Flutter about 35 with `shouldRelayout`; SwiftUI about 25 [doc]; Compose about 20 | **≤ 20 lines, with no invalidation, intrinsic, RTL or dry-layout code** (ADR-0052 example) | API snapshot plus a doc-test compiling the example |

**Top five** (they carry the guarantees no peer has): 1, 2, 4, 5 and 6.

Where these targets come from:

- **No row claims a multiplier over a peer** (r2, issue 1055 and the brief's decision 6). Each states an absolute
  target and what the peer does as read from its source. A multiplier may be claimed only after the identical
  fixture has been measured on both sides.
- **The plan for row 1.** The same tree is built in Flutter (a widget test under
  `references/flutter/packages/flutter/test/rendering/`, counting `computeMaxIntrinsicHeight`,
  `computeMinIntrinsicWidth` and `performLayout` calls per leaf with a counting `RenderBox` leaf) and in gui
  (`INTRINSIC-MEASURE`), in two shapes:
  1. nested equal-width `IntrinsicHeight`, where Flutter is expected to do 1 intrinsic + 1 layout per leaf;
  2. `IntrinsicWidth` > `Row` > d levels of `IntrinsicHeight` with per-level padding, so every level asks a distinct
     argument.

  The note is updated with both counts before any ratio is written.
- **Row 5's depth.** It is our `SumTree`'s fanout (16–32), not log₂ n, which r1 wrote.
- **The other rows** are stated as properties (0 runs, 0 px, 0 lines), not as measured speed-ups.

## 5. Site counts

**Method.**
- Files: `crates/{shadcn,chatcn}/src`, cut at the first `#[cfg(test)]` at column 0.
- A *container site* is the rustfmt builder chain (the contiguous lines starting with `.`) around each
  `Display::Flex` or `Display::Grid`.
- Item features are counted per line, or per chain for growers.
- The script ran inline with `python3 -` (not kept). Raw `grep -o` counts are given too, because they include tests.
  On 2026-12-12 they were `Display::Flex` 185 (shadcn) and 3 254 (chatcn), against the issue's 177 / 3 200.

**Containers.**

| Containers | shadcn | chatcn |
| --- | --- | --- |
| All flex and grid chains | 179 | 3 314 |
| Plain row or column: no wrap, ratio, baseline, non-100 % pct or grid | 149 | 2 940 |
| Plain, and itself `absolute` (becomes an `overlay` slot of its parent) | 12 | 82 |
| `flex_wrap` | 5 | 173 (+9 with baseline, +1 with pct) |
| Grid | 12 | 60 |
| Aligns on baselines | 0 | 36 (+9 with wrap) |
| Has a ratio | 1 | 0 |
| Non-100 % percentages | 0 | 9 (+4 absolute) |
| **Candidates to move straight to `row`/`column`** (plain plus absolute; a chain classification, confirmed per site at port) | **161 (90 %)** | **3 022 (91 %)** |
| Move to `wrap()` once it is built (hugging items) | 5 | about 173 |
| Move to `grid([Track; N])` only if it gains spans; else stay `css::Grid` | 12 (all of them use placement: alert, card, native_select, questionnaire, sonner, table) | 60 |

**Items: what relies on CSS.**

| Items: what relies on CSS | shadcn | chatcn |
| --- | --- | --- |
| Growers (`flex_grow`, `Flex::grow`) | 21 | 977 |
| … of which no `min_width(0)`/`min_height(0)`/overflow in the chain: **relies on the automatic minimum** (pixels move only when the content is wider than its share) | 12 | 559 |
| `pct(100…)`, which becomes `Stretch`/`fill` | 82 | 644 |
| Other `pct(…)`: needs a typed fraction (an overlay `Offset::fraction`) or stays CSS | 10 | 299 |
| `aspect_ratio(` calls | 12 | 77 |
| Grid placement or span lines | 21 | 80 |
| `Align::Baseline` | 0 | 63 |
| `Position::Absolute`, which becomes `overlay` | 35 | 728 |
| `auto` margins, which become `spacer` | 27 | 42 |
| `flex_shrink(0.0)`, which becomes `hug` | (45 any) | 554 |
| `.min_width(` (mostly the zero that `fill` makes unnecessary) | 51 (zero) | 780 |

**The 12 shadcn growers that rely on the automatic minimum:**
- `accordion.rs:141`
- `chart.rs:992`
- `combobox.rs:188`
- `field.rs:269`
- `input_group.rs:183`
- `item.rs:248`
- `navigation_menu.rs:91`, `130`
- `scroll_area.rs:116`
- `tabs.rs:233`, `381`
- `tags_input.rs:347`

These are sites to test under constrained width when their families port. ADR-0027 found that verdict demos have
room, so no box is expected to move there. All counts in this section are candidate populations from source chains,
not verified ports.

**Reading.** About 90 % of container sites in both crates are plain rows and columns. The CSS semantics that matter
are concentrated in four things:
- growers without a zero minimum: 12 / 559;
- grids with placement: all of shadcn's 12;
- wraps that grow from a basis: few;
- baselines: chatcn's 63.

The protocol below keeps CSS for those as ordinary layouts, so no site is forced to move pixels to adopt it.

## 6. Prior art adopted, and what is new

**Adopted as proven:**
- constraints down, sizes up, the parent places (all peers);
- Flutter's boundary rule, already ours;
- Compose's "a child is laid out once a pass", as a fault and not a crash;
- Flutter's "every child laid out or explicitly skipped" (`custom_layout.dart:244-262`);
- SwiftUI's intrinsic-as-proposal (`MinContent` and `Unbounded` are proposals, cached like any measure);
- Compose's alignment lines with merge rules, as guides;
- LayoutNG's "a layout reads only its inputs" (`layout_ng.md:34-38`) and its two cache slots;
- SwiftUI's per-child values (`LayoutValueKey`), as typed slots;
- Zed's and our `SumTree`/`ExtentTree` for lazy layouts.

**New, each for a named gap:**
- one function for all three asks (width, size, layout), for G3;
- a per-node question cap enforced before the work, for G2 and G4;
- parameters compared by value, plus answers read by field through per-child read masks, with the cold check as
  referee, for G1;
- batching in the public API, for G5;
- a lazy layout written as lanes of monoids over engine-owned trees, with disjoint per-lane windows, for G6;
- placement tracks sampled by the compositor on a placement transform node separate from the style node, for G7;
- the user-code gate around every layout call, with all-or-nothing commit, a fault answer from the question alone,
  and overrun as a logged input, for G8.

## 7. Failure reports that shape the tests

| Peer failure | Our test |
| --- | --- |
| Flutter `shouldRelayout` returns false while a field changed | Generator broken variant: parameters with a field `PartialEq` ignores. The cold check must catch it, which is how the referee is shown to work |
| Flutter dry layout ≠ `performLayout` | Mode-equality check: the `Width`, `Size` and `Layout` answers agree for one proposal (new class 49) |
| Compose `MeasuredTwice`; ConstraintLayout's `canMultiMeasure` | A second layout of a child, or a question past the node's cap, is refused before it runs and faulted. Review r1's `2w`/`2w+1` chain to depth 5 is the generator case. A layout that measures at two distinct proposals and then lays out passes (class 50) |
| Flutter "forgot to lay out the following children" | Placement debt: a child neither placed nor skipped faults the run, which publishes nothing (class 51) |
| Masonry "if you can't detect changes … disable the cache" | A layout reading a `static AtomicU32` that the test changes between two frames with no edit gets the named `hidden input` diagnostic (class 52) |
| Review r1 (Codex #4, Claude I2): fault by the last good answer | A panic after placing child A, before B: live and cold give the same fault answer, and no child of the run is shown |
| Compose staggered lane realignment; WinUI "jumping back and forth" | Lazy generator: refine estimates above the anchor; the anchored item's screen y is unchanged (class 53) |
| XAML layout cycle | No API lets layout dirty anything: `Cx` has no engine handle, and reactive handles are `!Send` |
| LayoutNG cache tests named after missed keys | Every new answer field (guides, transforms) is one judgement in `cache::moved`, never a second path (class 26). Per-field read masks are checked by a referee that changes one field and counts which parents rerun |

**Numbering.** Class 48 is taken in the register (`docs/failure-classes.md:292`, TELEMETRY-DATA-LOSS). ADR-0052
proposes 49–53 and ADR-0053 proposes 54–56. Any further class from either is numbered after 56. These numbers are
provisional: they are assigned in `docs/failure-classes.md` when the ADRs are accepted, and shift if the register
has moved by then.
