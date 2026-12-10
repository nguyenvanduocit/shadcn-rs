# GPUI's BoundsTree, and what our hit testing and paint order take from it

Date 2026-12-10. Research only (no code changed). Line numbers in `crates/gui/src/{interact.rs,layout/*}` are as of
the working tree on this date, while POINTER-SCOPE edits them.

User-visible goal: a pointer move, a hover and a frame stay at display rate with lists of millions of rows,
charts of millions of points and a zoomable canvas, and the target hit is the shape the screen painted, under
scale, flip and rotation (issues 816, 906; `docs/research-2026-12-09-scale-hit.md`).

## (a) What GPUI does

**It is not a hit-test index.** `BoundsTree` assigns draw orders to primitives so the renderer can batch by
kind. GPUI's hit test is a reverse linear scan of the frame's hitboxes, axis-aligned, clipped by the content mask:
`references/gpui/crates/gpui/src/window.rs:1185-1207` (`hit_test`), boxes pushed in prepaint at
`window.rs:6284-6299` (`insert_hitbox`). No transform is undone and no spatial index is used for the pointer.

The draw-order contract (`references/gpui/crates/gpui/src/scene.rs:155-249`, `bounds_tree.rs:749-800`):
each primitive (or a closed layer, as the union of its primitives' clipped bounds) gets
`ordering = 1 + max ordering of everything already inserted that intersects it`, or the same ordering when every
intersecting entry at that maximum has a kind at most `max_shared_kind` (`scene.rs:466-484`: sprites can share
only with lower kinds, since sprites are re-sorted by atlas texture inside an ordering). `Scene::finish` then sorts
each kind's vector by `(order, texture)` (`scene.rs:296-330`) and the renderer draws batches by order then kind.
So the query asked per primitive is **"max key among stored rects intersecting R"**, then an insert. The tree is
cleared every frame (`scene.rs:72-86`); cached views replay their paint operations into it (`scene.rs:277-294`).

The new tree, `references/gpui/crates/gpui/src/bounds_tree.rs` (commit 4ad1a22, 1,577 lines with tests):

| Mechanism | Lines | What it buys |
|---|---|---|
| Pages of 8 entries in structure-of-arrays lanes, `repr(C, align(16))` | 4-6, 236-310 | the branch-free 8-lane `intersection_mask` auto-vectorises (`281-293`) |
| f32 to i32 total-order key mapping, its own inverse | 18-40, 177-234 | integer compares match `ScaledPixels: Ord = f32::total_cmp` (`geometry.rs:3218-3223`) for NaN, -0, negative sizes; vectorisable |
| `Key(u64)` = ordering << 8 \| kind | 104-124 | one integer compare for the lexicographic key |
| Keys sorted ascending inside a page; internal slot key == child max key | 320-333, 389-414, 75-77 | scan from the top, `highest_slot(mask)` (`533-537`) gives the leaf winner in O(1); prune any page whose max key <= best |
| Global `max_leaf` fast path | 84-86, 832-836 | a query that meets the topmost stored rect is answered without a search |
| Early exit when best == global max key | 621-623, 851-853 | |
| Insert: least enlargement (half-perimeter), tie by smaller; split 9 entries along the longer axis of their union by centre, 4 left / 5 right | 416-465, 500-531 | balanced: all leaves at one depth (asserted, `1080-1086`) |
| Three size tiers by half-perimeter relative to the union of everything inserted so far (>= 0.25, >= 0.0625, rest) | 12-16, 802-812 | big backgrounds do not inflate the pages of small glyphs |
| Subsumption: a new rect contained in the winner with a key >= its own is not stored; a stored rect contained in a new one with key <= is overwritten (same leaf page only, best effort) | 70-73, 467-475, 773-782 | nested and overlapping UI (panel > row > glyph) stores few entries |
| "Tiers, split axes and subtree choice only affect speed, never orderings" | 75-77 | the result is defined by the brute-force rule; the tree is only an accelerator |

Tests (`bounds_tree.rs:859-1577`): a brute-force `Vec` oracle checked on every insert over seeded scenarios
(overlap, nested shrinking/growing, clusters, grid, stripes, overlay, random; four kind modes), a structural
invariant check every 97 inserts (leaf depth equal, keys sorted, internal key == child max, scene bounds cover),
plus touching edges, zero and negative sizes, negative coordinates, `f32` edge values (NaN, infinities, -0),
reuse after `clear`. 2,500 items per scenario.

The older tree (`references/zed/crates/gpui/src/bounds_tree.rs`, 500 lines, 2026-11-20): one `Vec<Node>` of
generic `Bounds<U>`, `MAX_CHILDREN = 12`, max-key child kept last, `NonNull` pointers in the search stack
(`unsafe`), insertion by **union** half-perimeter rather than enlargement, and **no split**: a full node whose best
child is a leaf replaces that one leaf with a 2-child internal node (`zed/.../bounds_tree.rs:224-330`), so nested
or overlapping inserts grow a chain: O(N) per insert, O(N^2) per frame.

## (b) Why: the PRs

- zed-industries/zed#67443 (merged 2026-11-25), "Add BoundsTree test suite": the brute-force oracle first, plus two
  rare bugs: f32 imprecision past 24 bits (overlaps of ~0.00003 px) and NaN comparisons. Motivation stated as
  "a clean test suite to test out the performance optimizations in a follow-up PR".
- zed-industries/zed#67446 (merged 2026-12-01, +979 -612), "Make BoundsTree self-balancing and take advantage of
  SIMD". Bugs: enlargement vs union cost; full internal nodes never split, "insertions to take O(N) and a full frame
  O(N^2)", "mainly showed up in benchmarks rather than typical Zed frames". Microbenchmarks (Apple Silicon):
  overlap-4096 25.66 ms -> 92.7 us, nested-4096 24.43 ms -> 93.2 us, random-4096 5.90 ms -> 4.12 ms; Metal paint
  nested-4096 24.87 ms -> 1.25 ms. Real Zed sessions: -1.8% to -6.6% foreground instructions.
  Review (anantdgoel) ran an ablation: on the synthetic patterns subsumption is "pretty much the whole win" (4.2x),
  balanced splitting alone fixes the O(N^2) chain (overlap-4096 20 ms -> 211 us), tiers and SoA ~1%; **on captured
  realistic frames (2.5-3.5k primitives) it flips**: no tiers 1.19x slower, no SoA 1.20x, no subsumption 1.09x.
  Author: "the primitive benchmark suite shows significant gains while zed/delta don't actually improve that much".
- zed-industries/zed#66810 (merged 2026-11-12), "Improve primitive batching": the shared-ordering rule
  (`max_shared_kind`) and layers inserted at close as the union of what they painted. Zed: batches per frame 20 -> 4
  at startup, 22 -> 6 with a selection; GPU time -2.5..4.5% on an Intel HD 4600.
- zed-industries/zed#31025 (2025-05), an earlier ordering-update optimisation; zed#3739 (2023) "Assign draw order
  to surfaces using plane splitter", a missed primitive kind made screenshare frames invisible: a wrong order is a
  visible bug, not only a slow frame.
- Related: GPUI draws opaque quads front to back with a depth buffer before the ordered pass
  (`scene.rs:436-446` `quad_depth`; `references/gpui/crates/gpui_platform_apple/src/metal_renderer.rs:733-760`),
  the outcome of zed#8043 "GPUI overdraws too much" (closed) and the abandoned zed#44771.

## (d) Our current state

### Hit testing

One rule, `clip::hit_in` (`crates/gui/src/clip.rs:236-254`), over the hit table of the frame **presented**
(`compositor::Hit`, `crates/gui/src/compositor/mod.rs:180-218`: rect in its paint space, shape, slop, transform id,
clip id, effect id). Every dispatch path goes through it (`interact.rs:1577-1598`, `interact/shown.rs:356-381`).

Index (`clip.rs:546-690`, `HitIndex`), two levels:
1. Per transform space, a static R-tree packed by Sort-Tile-Recursive, `FANOUT = 16`, over boxes in their own
   space (`clip.rs:976-1196`); each node keeps `top`, its greatest entry (paint index), and the query passes over
   nodes at or below the best found (`clip.rs:1073-1140`). This is the same max-key pruning as GPUI's internal slot
   key, applied to the hit question.
2. Over spaces, an STR tree of each space's bounds on the canvas, **refit** each frame (O(S)) and repacked when its
   expected cost over the window passes twice the packed cost (`clip.rs:779-975`, `expected_cost` SAH at
   `clip.rs:916-962`).
3. Narrow phase `takes` (`clip.rs:450-479`): the point inverse-mapped through the composed transform chain, the
   real shape (`shape::takes_pointer`, rounded/superellipse, slop), text fragments, then the clip chain's coverage
   of the device pixel as the screen showed it (`keeps`, >= 0.5, through resampling layers).

Cost per pointer move: O(log S + k_s) spaces, then per space O(log N + k) candidates, sorted descending and
narrow-tested topmost first, stopping at the first that takes (`clip.rs:386-434`); spaces are visited topmost
first and skipped whole below the best (`clip.rs:402-409`). Counters `CANDIDATES`, `COMPOSED`, `PLACED` exist for
cost tests (`clip.rs:276-330`).

Cost per frame: the index is keyed by the hit table's `Arc` and built lazily at the first hit
(`clip.rs:704-741`), O(N log N). The table is kept as the same `Arc` while equal (`paint.rs:2541-2565`,
`keep_compositing`), and rebuilt by a whole-frame walk only when a visited node's hit box, cursor, modal region or
text changes (`paint.rs:2056-2101`, `hit_changed`; `paint.rs:1853-1854`; `tables` at `paint.rs:2152-2160`). Scroll
and motion change only property trees, so the per-space trees survive and only the space tree is refit. A scroll
that brings new rows in (structure change) rebuilds the table, O(N) walk plus O(N log N) index on first hit; N is
the published nodes (a windowed list publishes only its window).

Gaps seen:
- One changed hit box rebuilds the whole table and index (no incremental update).
- With no frame presented (devtools, before first present) every hit repaints the whole frame
  (`interact/shown.rs:342-354` `painted`, called per hit at `shown.rs:502-507`): O(N) per hit, devtools only.
- Primitives' own containment checks (`Placed::window_to_local`, `crates/gui/src/layout/frame.rs:73-110`, commit
  6005a9d0) map through the frame laid out (`interact::laid_local_point`), a second mapping path beside `Shown`.
  It is exact under transforms, and it answers "is the point in my rect", not "what is on top": occlusion is not its
  question, so it is not a class-26 duplicate of the hit, but its transforms are the laid frame's, not the shown
  frame's (one-frame skew during a compositor-driven animation).

### Paint order and batching

Paint order is submission order of retained chunks (ADR-0016). The GPU pass merges only **adjacent** draws of the
same pipeline and bind group (`crates/gui/src/gpu/mod.rs:2522-2534` `push_op`; draw loop
`gpu/frame.rs:3630-3690`). Most items are one uber "quad" pipeline with a record kind
(`gpu/record.rs:1-35`: solid, shadow, gradient, mono and colour glyph, image, mask, layer, LCD, read), so kind
changes do not break batches; what breaks them is a pipeline change (quads / path / slug glyph-from-curves / fill)
or an `Extra` bind group change (image, layer texture, mask, read-back) (`gpu/frame.rs:3631-3655`). There is no
overlap analysis that reorders non-overlapping draws to merge batches, and no draw-call counter in stats.
Overlap analysis exists in two places: opacity groups (a sweep over primitive rects, ADR-0016 l.215-219,
`gpu/frame.rs:1644-1720`) and the canvas box runs (64 x 64 occupancy grid, ADR-0017 l.274-277).

### Charts (1M points)

Hover is the plot's own CPU query over the series snapshot (`crates/gui/src/chunk/plot.rs:881-960`): x is
monotonic, so binary search on x plus a FANOUT min/max tree over y prunes (`chunk/series.rs:568-640`,
`nearest`, `nearest_within`); O(log n + k). The plot's node is found first by the one hit rule, then the pointer is
mapped by `Shown::local` (`interact.rs:2125-2165`), so scale and rotation are honoured; repeated hovers at the same
point are memoised (`interact.rs:2136-2145`). ADR-0018 l.81-82 says "a uniform spatial grid for scatter"; the code
uses the x-sorted series tree instead (doc drift, minor). Per frame: no per-point CPU work; scatter is culled on the
GPU (ADR-0018 l.76-77).

### Zoomable canvas

`canvas::World` (`crates/gui/src/canvas/mod.rs:1-30`): Box2D-style dynamic AABB tree in f64
(`canvas/aabb.rs`), fractional z keys (`canvas/zkey.rs`), LOD box/drop, tiles past 4,096 visible objects. Hit:
`hit_where` (`canvas/mod.rs:1233-1243`) collects **every** object whose box meets the slop square
(`drawn`, `canvas/mod.rs:1158-1178`, via `visible` `1143-1153`), sorts them by rank, then scans from the top. Cost
O(log n + k log k), where k is every object under the point, not only the top one; a zoomed-out view over a dense
region makes k large (the whole stack under one pixel). The AABB tree carries no max rank, so it cannot stop at the
topmost. The canvas hit tests boxes only, "a path's own shape is not tested" (`canvas/mod.rs:1569-1570`).

## (c) Peers

**Draw order (the BoundsTree question).**
- **Skia Graphite `BoundsManager`**, the closest analogue (`references/skia/src/gpu/graphite/geom/BoundsManager.h`):
  the same two calls, `getMostRecentDraw(bounds)` and `recordDraw(bounds, order)` (`:38-45`). It has three
  implementations, kept virtual on purpose "for correctness testing by comparing against trivial implementations
  and for identifying how much 'smarts' are actually worthwhile" (`:49-51`). Naive (`:53-75`) assumes every draw
  overlaps. Brute force (`:77-123`) scans parallel arrays. Grid (`:125-243`) keeps the max order per cell.
  Hybrid (`:245-330`) uses brute force for the first 64 draws, then a grid of 16 px cells capped at 32 x 32
  (`references/skia/src/gpu/graphite/Device.cpp:517-536`, tuned with `BoundsManagerBench`). The grid is
  conservative: a coarse cell can only raise an order, never lower it, so it costs batching and never
  correctness. Only draws that read the destination ask it (`Device.cpp:1984-1989`). Opaque draws are ordered by
  the depth buffer instead. Disjoint stencil draws inside one order are grouped by `IntersectionTree`
  (`geom/IntersectionTree.h`; `Device.cpp:372-418`), a k-d tree of non-overlapping rects.
- **GPUI**, section (a). It uses the exact max (an R-tree), the shared-ordering rule by kind, and an opaque quad
  depth prepass.

**Hit testing.** None of the peers indexes the hit set spatially:
- WebRender: a reverse linear scan of every hit item, with the inverse transform cached per run of one spatial
  node and the clip chain walked per candidate
  (`references/webrender/gfx/wr/webrender/src/hit_test.rs:350-420`). This is our narrow phase without our index.
- Chromium cc: a front-to-back loop over every layer (`references/chromium/cc/trees/layer_tree_impl.cc:2763-2803`,
  `FindClosestMatchingLayer`), with `PointHitsLayer` inverting the screen-space transform (already cited in
  `docs/research-2026-12-09-scale-hit.md`). Layers number in the tens to hundreds, so linear is enough.
  `crbug.com/445727120` (TODO at `:2772-2775`) notes that a touch rect hitting a region but missing the centre is
  not handled. Blink walks paint layers front to back with overflow-rect rejection, and memoises the last 2 hits
  (`third_party/blink/renderer/core/layout/hit_test_cache.h:17-35`, cleared on DOM, scroll or style change).
- Fuchsia Flatland: a reverse linear scan of the flattened topology inside the view's subtree
  (`references/fuchsia/src/ui/scenic/lib/flatland/global_topology_data.cc:169-247`).
- Flutter: a recursive walk of children in reverse paint order, `addWithPaintOffset` or `addWithPaintTransform`
  per child (`references/flutter/packages/flutter/lib/src/rendering/box.dart:3364-3383`). A parent rejects points
  outside its own size, which makes overhanging children unreachable (#75747, #78120, cited in the 12-09 note).
- Servo layout: a walk of stacking contexts and fragments (`references/servo/components/layout/display_list/hit_test.rs:184-350`).

So our two-level index with max-key pruning (`clip.rs:546-1196`) is already ahead of every peer read here, on
the point query a pointer asks. The peers stay linear because their hit set is small (layers) or their tree
prunes by subtree bounds. GPUI's tree answers a different query, rectangle against max-key, run once per
primitive (thousands per frame). That is a workload our hit path does not have.

## (e) Gap table

| Idea (source) | Guarantee or budget it buys | Cost | Us |
|---|---|---|---|
| Max-key pruning, where an internal node's key is its subtree's max (`bounds_tree.rs:75-77, 592-624`) | topmost-first query that stops early | one u32 per node | **have** in the UI hit index (`clip.rs:990-1008` `RNode::top`, `1073-1140`); **missing** in the canvas AABB tree (`canvas/aabb.rs`), whose hit is O(k log k) in everything under the point (`canvas/mod.rs:1158-1178, 1233-1243`) |
| Brute-force oracle plus structural invariants on seeded scenarios, including f32 edge values (`bounds_tree.rs:1006-1577`) | the index changes speed only, never answers | test time | **partial**: `the_index_finds_what_a_walk_of_the_table_finds` (`clip.rs:2750-2843`) compares against a table walk with the same `takes` on one fixed scene plus 4,000 seeded points. Missing: random raw tables (NaN, inf, -0, negative size, huge coordinates, scale 0, flips, deep clip chains) and tree invariants (`top` == subtree max, bounds cover). The canvas has `snapshots_find_what_a_scan_finds_through_edits` (`canvas/tests.rs:1057`) |
| Balanced dynamic insert with split (`bounds_tree.rs:416-465, 628-734`) | O(log N) incremental insert | about 600 lines | not needed for hits. Our trees are static STR packs, rebuilt when the table changes (`clip.rs:711-770`), and the canvas has an AVL dynamic tree (`canvas/aabb.rs`) |
| Incremental hit-table maintenance | a frame that changes one hit box costs O(changed), not O(N) walk plus O(N log N) index | medium | **missing**: one changed box rebuilds the whole table (`paint.rs:2056-2060, 2152-2160`) and every space's tree at the next hit |
| SoA 8-lane pages, i32 total-order keys (`bounds_tree.rs:4-6, 18-40, 236-310`) | about 1.2x on a query-heavy insert loop (#67446 ablation) | layout complexity | **reject** for hits. There is about one query per event, and the narrow phase (compose, coverage) dominates |
| Size tiers (`bounds_tree.rs:12-16, 802-812`) | large boxes do not inflate small pages (1.19x in the ablation) | three trees | **reject** for now. STR plus `top` pruning, and spaces split by transform, already separate the window-sized blockers |
| Subsumption, which drops a rect contained in a higher-key rect (`bounds_tree.rs:467-475, 773-782`) | fewer stored entries in nested UI | small | **reject** for hits. It is unsound under our rule (see inversion) |
| Max-intersecting draw-order assignment plus kind sharing (#66810; Skia `BoundsManager`) | fewer GPU batches when pipelines and bind groups interleave | O(P log P) per changed frame, and the order depends on every earlier primitive | **missing**. Adjacent merge only (`gpu/mod.rs:2522-2534`). No draw or batch counter exists, so the need is unmeasured |
| Opaque depth prepass (GPUI `quad_depth`, Skia depth for opaque draws) | less overdraw, less GPU energy | a depth attachment and pipeline variants | **missing**. Damage-scoped redraw covers steady frames (ADR-0016) |
| Shape narrow phase on canvas objects | a canvas object is hit where its path is painted, not by its box | an f64 distance or winding test on the candidates | **missing** (`canvas/mod.rs:1569-1570`, "a path's own shape is not tested") |

## (f) Mental models

**First principles: what query do we ask, how often, and at what size?**
- Pointer move: "the topmost box whose painted shape and clip keep the pixel under p". That is one point query
  per event, a handful per frame. N is the published nodes. A windowed list publishes only its window, so N is in
  the thousands even for a million rows. k, the boxes stacked under p, is about the tree depth. The current index
  gives O(log S + log N + k). The cost that remains is the narrow phase and the table rebuild, not the search.
- Chart hover: "the nearest point within r of p". The plot node is found first by the shared hit rule. The plot
  then queries an x-sorted series with a min/max tree, O(log n + k) (`chunk/series.rs:568-640`). That is better
  than any general R-tree, because x is already sorted. A spatial index of a million points would be pure cost.
- Canvas hit: "the topmost object (that `pick` takes) under p". There are up to millions of objects and k can be
  the whole stack under a pixel when zoomed out. This is the one place where k is unbounded and max-key pruning
  pays.
- Paint order: "can draw j move next to draw i without changing a pixel?" This is a rectangle query per
  primitive per changed frame. It is GPUI's question, and we do not ask it.

**Inversion: what would make a hit wrong?**
1. Subsumption in the hit index. Box A (rounded corners, slop, or under a clip) lies inside box B with a greater
   paint index. A point in B's rounded-off corner, or one that B's clip keeps under half of, or B refused by
   `accept` (the modal floor, `past_modal`, `shown.rs:371-380`), must fall through to A. If A was dropped, the
   hit goes to whatever lies below A. Subsumption is sound for GPUI only because its predicate is pure AABB
   intersection with no filter. **Reject.**
2. An index whose comparison disagrees with the narrow phase. GPUI ties its i32 keys to `ScaledPixels: Ord`
   (`geometry.rs:3218-3223`). Our index is conservative by construction: inclusive `within` plus `SLACK` and
   `MARGIN` (`clip.rs:664-676`), and non-finite rects go to `loose`, which every point visits
   (`clip.rs:1160-1180`). Keep that property and test it with edge values (proposed task T1).
3. Index and frame from different frames. This is handled already: keyed by the table `Arc` plus `FrameKey`
   (`clip.rs:616-652`). Keep it.
4. Canvas hit by bounding box: a diagonal stroke's box covers empty space, so a click in empty space selects
   it. Under our class-26 goal ("hit the painted shape") this is a wrong hit, not a slow one.

**Second-order: what would adopting GPUI's draw ordering cost us?**
- GPUI clears and refills the tree every frame (`scene.rs:72-86`). Our chunks are retained and an unchanged frame
  submits nothing (ADR-0016). A max-intersecting order depends on every earlier primitive, so a change low in
  the stack can renumber everything above it. Either we recompute over the whole frame on each changed frame
  (O(P log P), against "an incremental frame equals a cold rebuild cheaply"), or we keep it incrementally with
  a cascade bound. Correctness against cold is easy, because the order is a pure function of the sequence.
  Cost is the risk.
- Determinism: the order is a function of the inserted sequence and f32 bounds, so replay stays deterministic
  provided bounds are bit-identical. Ours are, because chunks carry their recorded bounds.
- The payoff is smaller than in GPUI. We have one uber-quad pipeline across 11 record kinds
  (`gpu/record.rs:23-33`), so kind changes do not split batches. Only path, slug and fill pipeline switches and
  `Extra` bind groups (each image, layer or mask texture) do. Reordering cannot merge two images with different
  bind groups anyway. Whatever remains is unmeasured.

**Challenge (bottlenecks).** If the bottleneck under a resting pointer during a layout animation is the hit-table
rebuild (O(N) walk each frame, O(N log N) index at each move), then neither SIMD nor reordering matters, and the
work belongs in incremental tables (T3). If GPU batch count is the bottleneck on a real demo, T4 becomes the
priority. Both need a deterministic counter before any mechanism. The recommendation survives with that
ordering.

## (g) Recommendations

| Idea | Verdict | Reason | Evidence that would change it |
|---|---|---|---|
| Max-key pruning | **adopt** in `canvas::aabb` (augment nodes with the subtree's max rank, best-first descent, stop at the first object `pick` takes). Already have it in `clip.rs` | turns canvas hit from O(k log k) into about O(log n) in a dense zoomed-out stack. It is the same mechanism our UI index and GPUI both proved | k stays small in every real canvas (measure candidates per hit at the zoomed-out tile threshold of 4,096 visible) |
| Oracle plus invariant generator | **adopt** for `HitIndex` (raw random tables) and for the canvas tree's max rank | GPUI's #67443 found two real float bugs this way before the optimisation. It closes class-26-style drift between index and rule | none. It is test-only |
| Subsumption | **reject** | unsound under shape, clip coverage and `accept` filters (inversion 1) | the hit rule loses its filters (it will not) |
| SoA pages, i32 keys, SIMD | **reject** | one query per event. The narrow phase dominates. The ablation shows about 1.2x on an insert-heavy loop we do not run | a profile where `Rtree::visit` is over 20% of hit time with N above 10k |
| Size tiers | **reject** | spaces split by transform plus `top` pruning already. Unmeasured | an `expected_cost` blow-up traced to window-sized boxes in one space |
| Balanced dynamic insert | **reject** for UI hits (static STR per table is simpler and better packed). **Keep** AVL in the canvas | rebuilding is cheap at N in the thousands | T3's measure shows the rebuild dominating, and per-space incremental rebuild is not enough |
| Incremental hit table, rebuilding only changed spaces | **adapt** (after T2 measures) | a layout animation under a resting pointer pays O(N log N) per move. "No per-row work" for long windows | T2 shows table walks and index builds per frame are already 0 in those scenarios |
| Max-intersecting draw order plus kind sharing | **reject now, revisit** | small payoff with the uber pipeline. Second-order cost against retained chunks | T4's counter shows over 2x draw calls vs adjacency-optimal on a judged demo (an icon-heavy list, a chart with path overlays) |
| Opaque depth prepass | **reject now** | out of scope here. Damage-scoped redraw covers steady frames | a GPU-time or energy budget miss on a full-redraw animation |
| Canvas shape narrow phase | **adopt** | class 26 asks that we hit the painted shape. A bbox hit selects empty space | none. Design-tool peers (tldraw, Figma) hit geometry |
| Plot hover radius under scale | **check** (PLAUSIBLE, no repro run): `plot.hit(.., radius)` gets the radius in local units after `Shown::local` (`interact.rs:2138-2152`), so under `scale(0.5)` the on-screen radius halves | NIT unless the reach drops below a pointer's | a repro at scale 0.5 |
| ADR-0018 l.81-82 "uniform spatial grid for scatter" | **fix the doc** | code uses the x-sorted series tree | n/a |

## (h) Proposed tasks (not filed; the engineering-manager decides)

- **T1 HIT-INDEX-GEN** (engine lane, S). A seeded generator of raw hit tables: random rects with negative, zero,
  NaN, infinite, -0 and 1e7-scale coordinates; transforms with scale 0, flips, rotations and nested chains;
  clips; slop; shapes. Referee: the table walk with `takes` (`clip.rs:2826-2832` pattern), independent of the
  tree. Add invariants on `RNode::top` == subtree max and node bounds covering their children. Broken variant:
  `top` set to the first entry instead of the max, which the referee must catch. Acceptance: 1,000 seeds x 500
  points, red on the broken variant. Also run with `GUI_COLD_CHECK=1`.
- **T2 HIT-TABLE-MEASURE** (engine lane, S, measure only). Add a `HIT-MEASURE` harness to `tools/measures.txt`.
  It counts `table_walks`, index builds and `CANDIDATES` per frame and per move in three scenarios: a resting
  pointer over a layout animation, a windowed 1M-row list scrolled by the compositor and by the UI, and a scaled
  zoom preview. Acceptance: counts recorded. Compositor scroll and transform-only frames show 0 table walks and
  0 index builds (they should already).
- **T3 HIT-TABLE-INCREMENTAL** (engine lane, M, only if T2 shows walks or builds per frame). Rebuild only the
  spaces whose boxes changed (`HitSpace` held per space, kept by content), and patch the table instead of a
  whole-frame walk. Acceptance: T2's counts are O(changed). T1's generator is extended with edit sequences, and
  its referee is a fresh `HitIndex::build` plus walk.
- **T4 DRAW-BATCH-COUNT** (engine lane, S). Count GPU draw calls and pipeline/bind-group switches in `Drawn`, plus
  an "adjacency-optimal" lower bound computed by a brute-force max-intersecting order (Skia's brute-force
  manager as the referee). Report it on the verdict demos the change touches. Acceptance: a MEASURE line. The
  decision on reordering rests on its ratio.
- **T5 CANVAS-TOPMOST** (engine lane, M). Add a max rank to `canvas::aabb` nodes, kept on insert, move, raise and
  rerank. `hit_where` descends best-first, highest max rank first, and stops at the first object `pick` takes.
  Add a narrow phase on the object's f64 path (fill winding or stroke distance within slop), the painted shape.
  Seeded generator: extend `snapshots_find_what_a_scan_finds_through_edits` with hit queries. Referee: a scan of
  all objects by rank with the same shape test. Broken variant: a stale max rank after a raise. Acceptance: the
  referee agrees on every step, and candidates per hit stay O(log n) for a 1M-object stacked world (counter).
