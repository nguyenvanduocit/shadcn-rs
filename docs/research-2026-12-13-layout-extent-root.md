# Layout lengths stay finite and inside ±E: why producer guards never close, and the membrane that does

Loop-breaking research under `docs/process-loop-breaking.md` (D422) by a fresh architect, 2026-12-13. Research and
design only: no source edit, no decision row, no test run. Contract: ADR-0055 §7 (D447 contract), failure class 63.
Inputs read: `docs/m10/ima-extent-handoff.md`, `docs/research-2026-12-13-ima-extent.md`, both r1 reviews
(`docs/m10/review-ima-extent-r1-claude.md`, `docs/m10/review-ima-extent-r1-codex-sub.md`), ADR-0055 §7, class 63,
D446–D449, D454, D460, D461, research-2026-12-13-measure-bound §15–§16, and the uncommitted guard code in
`crates/gui/src/layout/engine/`.

## 0. Verdict

The guarantee sits at the wrong layer. Every value that moves from one node to another goes through one of three
protocol channels: the question going down, the answer coming up, and the placement that gets published. All three are
plain `f32` structs (`taffy::LayoutInput`, `LayoutOutput`, `Layout`), so a channel cannot tell a bounded value from an
unbounded one. D449/D460 therefore placed the bound on *producers*. A producer is any arithmetic expression whose result
ends up in a channel, and that set is open: it is every expression in roughly fifteen thousand lines of ported layout
code, and it grows with every edit. Every round enumerates more of it (25 chains, then 4 producer kinds, then the typed
inputs), and the generator never draws the inputs that reach the rest.

Close the class at the channels instead (design D, §6). One saturating function admits a value where it becomes node
state:
- a question, where it becomes a run's input or a cache key;
- an answer, where a run returns it;
- a placement, where it is published.

Three newtypes with private constructors make every channel go through that function. The compiler then lists the
sites, so no human has to enumerate producers. One extra rule keeps Chesterton's fence from seed 261: a container lays
its children out in the size it will answer (the fixed-point rule). Inputs that do not come from layout get entry
clamps: style lengths and scalars, `Lay` values, leaf measures. Release and debug behave the same, and the debug
crossing assertions go away. The referee proves the membrane is *sufficient* (a build with only the membrane passes a
hostile-magnitude generator), not only that each guard is *needed*.

## 1. The loop, as evidence

| Step | Rule | What broke it |
|---|---|---|
| D447 | Clamp every crossing field to ±E | The clamp minted E/3^k values, which broke R5, and cost ×1.030 (#1148) |
| D449 | Same contract, held "at the producer" | 25 R5 chains were missing guards (container sums) |
| D460 | "By construction": entries, own sums, multiplies; copies only debug-asserted | r1 review: `inner − margins`, auto margins, `line_cross + margins`, `Edge::Span` and `Lay` inputs all leave E in release |

These are the signs from the procedure §1: a rule rewritten three times in a day, the same class in two review rounds,
new findings every time the area is fixed, and a generator that agreed with the bug. Its typed margins are drawn only
from {0, 2, 5} (`typed_layout.rs:2690`), and it has no auto, negative or percentage margins, no overlay spans and no
`Lay` magnitudes.

## 2. Five whys and the system model

1. **Why did r1 fail again?** Questions and placement margins computed from in-domain operands left E. Examples:
   `stretch_width = (inner − margin_sum).max(0)` (`block.rs:1217`); `available_space: size_sub(container_size,
   margin.sum_axes())` (`flex.rs:2608`); `free_space / auto_margins` (`row.rs:1196`); `len − a.of(len) − b.of(len) −
   m` (`typed.rs:2007`); `Slot::Fixed(px)` passed through unchecked (`typed.rs:1352`).
2. **Why were they unguarded?** D460 classified them as copies of bounded values. In fact each one is derived by
   arithmetic.
3. **Why does safety depend on that classification?** The guard sits at the producer. Any expression whose result
   reaches a channel is a producer, so completeness means proving every expression bounded, by hand, in code ported
   from Taffy.
4. **Why can't the channel protect itself?** It carries plain `f32`, which looks the same bounded or not. The only
   check at a crossing is a debug assertion (`domain.rs:265`, `:411`, `:438`, called from `reads.rs:429-431`). Debug fires and
   release publishes (1.8e38, ∞, NaN), so the two builds diverge.
5. **Why plain `f32` with no enforcement?** §7 took Blink's *location* rule ("bound at the operation") without Blink's
   *enforcement*. Blink gets completeness over producers from its type: every `LayoutUnit` operation saturates. We keep
   `f32` inside runs on purpose, for bit identity with the Taffy oracle (`taffy_fixtures.rs:600-625`), so we have the
   rule without its mechanism.

**Structural cause.** The guarantee is attached to an open set (producers) instead of a closed set (channels), and the
closed set carries a type that cannot hold a guarantee. The reviews' findings are not separate bugs. Each one is the
next element of an open set that has not been enumerated yet.

**System model.**
- **Nodes and channels.** Treat the tree as runs (nodes) joined by three channels: Q (question, parent to child), A
  (answer, child to parent) and P (placement, parent to the published frame).
- **Compounding.** Growth that multiplies with depth (×3 per level in #1147) must cross a channel at every level:
  upward through A (the max-content sums) and downward through Q (`inner − margins` → known width → the next level's
  `inner`). P feeds no layout decision. Its only internal reader, the overflow union, leaves through A again.
- **Headroom inside one run.** A run combines a bounded number of values: channel values ≤ E = 2^25, style values,
  and scalars (percent, ratio, flex factors, fr). With scalars clamped at entry, the largest value one run can make is
  about n·S^k·E for n children and k multiplies. That is near 2^32·2^50·2^25 = 2^107, far below `f32::MAX` ≈ 2^128.
  So a run cannot reach ∞ or NaN from admitted operands, and it does not need per-expression guards.
- **What follows.** Bound the channels and clamp the scalars at entry, and every length is finite everywhere and inside
  ±E at every crossing, whatever the code between the crossings computes. Servo's `Au` uses the same idea (§4): values
  ≤ 2^30 in an `i32`, so one operation cannot overflow the representation, and a clamp restores the bound.
- **What else matters.** Two things are outside the domain contract.
  - **Fixed point (R3).** A container that lays its children out in a size larger than the one it answers publishes
    geometry that a re-layout at that answer does not reproduce. That is seed 261: live E, cold E−6.
  - **Value sentinels.** `f32::INFINITY` is a legitimate value inside runs: a css-grid growth limit (`grid.rs:721`,
    `:746`, `:796`, `:894`), a flex line break (`flex.rs:1469`), a float contribution of `-inf` (`block.rs:63`,
    `:1343`). Any design has to leave values inside runs alone.

## 3. Mental models

- **First principles.** A consumer needs two things. A cache key must be finite and must collapse beyond E, which is
  #1147's NaN miss storm. Paint and hit testing need finite, bounded coordinates. Nobody consumes an intermediate
  value inside a run. So bound what crosses, and leave alone what is computed in between.
- **Inversion.** The bug is an out-of-domain value that crosses. Make crossing impossible without admission: the node
  entry, the run exit and the published layout each accept only a type whose one constructor saturates. A forgotten
  site then fails to compile instead of failing review.
- **Chesterton's fence.**
  - D447's boundary clamp was withdrawn for two reasons: E/3^k ladders and ×1.030.
    - **The ladders no longer count against it.** D449 already scopes R5 by domain and pins out-of-domain chains,
      and the producer design shows the same ladder (#1149: "E/3^k widths flow down through the fr levels").
    - **The cost does count.** It was measured with a min and a max per field on every field of every crossing. The
      membrane must be cheaper: it admits on the miss path, uses one integer reduction per struct, and keeps no debug
      re-checks (§5).
  - Seed 261's fence stays: a container's own size must be bounded *before* its children run. That is not a domain
    guard. It is the fixed point, and it keeps a re-layout reproducing the same subtree.
  - The Taffy fence stays: arithmetic inside a run is `f32` in Taffy's order.
- **Second-order effects.**
  - **Developer experience.** Ordinary CSS no longer panics a debug build (Codex F1). App authors see the same
    numbers in debug and release.
  - **New algorithms and user layouts.** Each new algorithm, user layout (ADR-0052, #1138) and `Lay` field is covered
    without an audit.
  - **Performance.** The cost is per crossing event, not per expression (§5).
  - **Oracle.** The membrane is the identity in the domain, and the largest fixture is 2e7 < E, so all 6,688 Taffy
    fixtures stay bit-identical. Chrome goldens and R5 are unchanged.
- **Theory of constraints.** Cycles are not the bottleneck. Review completeness is, since every round is spent
  enumerating producers. The design moves that cost from people to the compiler. The remaining hot-path constraint is
  the placement publisher (22 fields × about 1M placements per bench process).
- **Single source of truth.** One function decides what a length beyond the domain becomes: `admit`, with Blink's
  `saturated_cast` semantics (±∞ and |x| > E go to ±E, NaN goes to 0, each counted). Today there are two
  (`domain.rs:129` `bound` keeps NaN, `:136` `enter` zeroes it). `bound`'s premise, "an own operation cannot make NaN
  from operands in the domain", is false once style scalars or `Lay` fractions are unbounded.
- **Separation of concerns.** Two concepts were folded into "producer guards": the domain (a crossing value is in
  ±E) and the fixed point (a container lays out in its answered size). They have different owners and referees. The
  membrane owns the first. A closed, spec-derived list of own-size producers owns the second (§6.3).
- **Make invalid states unrepresentable.** Use `Asked`, `Sealed` and `Published` for the channels, and bounded `Px`
  and `Fraction` for the public `Lay` inputs, which are constructed by app code.
- **Independent oracle.** The referee walks every observed length against its own literal E. It is already
  independent (both reviews say so). What it lacks is coverage of the input space, and proof that the membrane is
  enough (§7).

## 4. Peers: how each bounds a length, and where it still breaks

| Peer | Mechanism | Where it still breaks | What we take |
|---|---|---|---|
| WebKit `LayoutUnit` | 26.6 fixed point. Constructors clamp (`references/webkit/Source/WebCore/platform/LayoutUnit.h:64-66`, `:77-85`); add and subtract saturate (`:442`, `:477`); multiply saturates in 64-bit (`:278-284`) | Mixing with floats escapes the type: `LayoutUnit * float` returns `float` (`:294-302`), and `LayoutUnit + float` too (`:450-470`). The bound returns only when the value converts back through a constructor, and that conversion is the real membrane | The bound holds at the conversion back into the type, which is a boundary, not the operation |
| Blink | The same type, plus per-site handling where saturation would change meaning: a saturated grid area becomes 0 (`references/chromium/third_party/blink/renderer/core/layout/grid/grid_item.cc:495-497`); a saturated fr expansion is declined (`grid/grid_track_sizing_algorithm.cc:1303`); a saturated gap ends the row walk (`grid/grid_layout_algorithm.cc:2172-2173`) | A saturating type still needs sites enumerated, but for *meaning*, not for range. Blink's two-path consistency check is skipped when values may be saturated (`inline/inline_node.cc:2301-2306`), as D449 exempts out-of-domain chains from R5. Its sentinel collides with saturation: indefinite maps to `LayoutUnit::Max()` (`length_utils.h:140`), and `Max()` also means "empty" (`min_max_sizes.h:23`) | Saturation that changes meaning (#1163) is a Chrome-control issue. It is separate from the domain |
| Ladybird `CSSPixels` | 26.6 fixed point. Add and subtract saturate (`references/ladybird/Libraries/LibWebCommon/PixelUnits.h:187-192`), multiply clamps (`:195-200`), a float entry maps NaN to 0 (`:274-277`) | Floats escape it as in WebKit (`:317-323`). A separate, smaller entry bound (`max_dimension_value` 17,895,700 from Firefox, `:78`) is applied by hand at a parser entry (`references/ladybird/Libraries/LibWeb/HTML/Parser/HTMLParser.cpp:2347`) | NaN goes to 0 at entry, and entry bounds are separate from the range of the type |
| Servo `Au` | i32 at 1/60 px with `MAX_AU` = 2^30−1. The headroom means one operation cannot overflow `i32`, and the clamp restores the bound (`references/servo/components/layout/geom.rs:836-840` relies on it at the translate) | `f32` crosses into `Au` at boundaries by hand (`display_list/hit_test.rs:106`, `replaced.rs:103`, `query.rs:689`). `MAX_AU` is reused as the open stretch size (`sizing.rs:584`): a sentinel again | The **headroom argument**: we have 2^103 of it inside a run, so only the crossings need the clamp |
| Taffy | `f32`, no bound. Margins are subtracted without one (`references/taffy/src/compute/block.rs:1333`, `:1482`) | It reaches ∞ and NaN (#1147). Its epsilon comparison (`style/available_space.rs:126-130`) is meaningless above 2 px. `f32::INFINITY` is a sentinel (`compute/flexbox.rs:1430`, `compute/float.rs:668`, `:694`) | Arithmetic inside a run keeps its sentinels, so a newtype over every operation is ruled out |
| Yoga | `float`, with NaN as "undefined" (`references/yoga/yoga/YGValue.h:20-23`, `numeric/FloatOptional.h:15-17`) | An overflow to NaN *silently becomes* auto. `inexactEquals` treats NaN as equal to NaN (`numeric/Comparison.h:54-60`), so the cache never misses on NaN, and the value is wrong anyway | Never give a non-finite value a meaning. NaN goes to 0, and the counter reports it |
| Flutter | `double`. The boundary is the single `RenderObject.layout` entry, which asserts the constraints are valid (`references/flutter/packages/flutter/lib/src/rendering/object.dart:2817-2830`; NaN checked at `box.dart:565-570`; `isNormalized` at `:543-545`), and the size is asserted finite at exit (`box.dart:2593`) | Debug only: release propagates NaN and ∞. That is r1's release/debug split. Infinity is a legal "unbounded" constraint, a keyword folded into the value | Flutter shows the **membrane location** works (one entry and one exit per child). We change the mode: saturate in release, identically in debug |
| Slint | Saturating add only for the `i32` coordinate; `f32` uses plain `+` (`references/slint/internal/core/layout.rs:120-135`) | `f32` builds rely on IEEE ∞ | — |
| Morphorm, Clay | ±`f32::MAX` as min/max sentinels (`references/morphorm/src/layout.rs:7-8`, `references/clay/clay.h:1063`, `:1937`). Morphorm rejects a non-finite ratio at entry (`morphorm/src/layout.rs:111`) | No domain | A scalar entry check (ratio) is cheap and standard |

**The gap no peer closes.** The integer peers bound by type, which is complete over the type's own operations. It
leaks at every float mix and needs per-site sentinel care. The float peers do not bound, or bound only in debug
(Flutter). No peer keeps unbounded `f32` arithmetic inside a unit of work (for oracle identity), *and* guarantees a
bounded, finite domain in release at every boundary between units, *and* proves it by construction. The membrane plus
headroom design does that. It is ours, informed by Flutter's location and Servo's headroom.

## 5. Designs weighed

Event counts per `layout_bench 5000` process (7 cold layouts):
- about 2.1M questions (≈300k `calls` per layout);
- about 1M runs (misses);
- about 1M placements;
- about 0.42M leaf measures.

Costs per field are r1's measured rates (handoff "Where the cost is"): about 2.1 instructions per plain `f32` in a
reduction, and about 4–5 for an `Option<f32>` or an `AvailableSpace`. D461 allows ×1.006, which is 44M. The D460
guard set measured ×0.9975, so the per-site ablation rates overstate the real totals (codegen dominated). Treat the
numbers below as upper bounds.

### (A) Per-producer guards (today)

- **Removes:** nothing.
- **Cost:** measured inside noise.
- **Why it fails:** completeness is a manual enumeration over an open set. Every new algorithm, `Lay` field or user
  layout is a new audit, and debug and release diverge at every missed site. The generator can show that each guard is
  needed, but never that the list is complete (class 28).
- **Proved wrong already** by r1.

### (B) Pure membrane: question at node entry, answer at run exit, placement at commit, plus entry clamps

- **Complete for the domain.** By §2, no value moves between nodes except through Q, A and P.
- **Fails R3.** Seed 261's container lays its children out in E+6 and answers E, and the membrane does not stop that.
  B alone is falsified by evidence we already have.
- **Cost (questions admitted on every entry):** Q 2.1M × ~25 ≈ 52M, A 1M × ~28 ≈ 28M, P 1M × ~46 ≈ 47M. That is
  ≈ ×1.017 upper bound. Too much.

### (C) A saturating length newtype everywhere (WebKit)

- **Removes:** the producer audit, for range.
- **Cost:** every float operation becomes add + abs + compare + select. Tens of millions of layout operations make
  that ×1.05 or more. It breaks the `INFINITY` sentinels in grid, flex and block (§2), so every algorithm would have to
  be redesigned around an explicit "infinite" variant.
- **What it does not remove:** peers show it still leaks at float mixing and still needs meaning sites
  (`MightBeSaturated`).
- **Taffy fixtures:** identical in the domain only if every sentinel is preserved.
- **Rejected:** most cost and most migration, and it still does not remove the enumeration of meaning sites.

### (D) Hybrid: a typed membrane at the state boundary, plus the fixed-point rule, plus entry clamps

D is B with three changes:
1. **Questions are admitted where they become state** (a run's input, a cache key), not on every lookup. A cache hit
   creates no state: it returns a sealed answer, and a raw field it matched without reading cannot affect the answer.
   So admission costs about 1M events, not 2.1M.
2. **The fixed-point rule** (§6.3) keeps seed 261 correct.
3. **Debug assertions at crossings are deleted.** The membrane *is* the behaviour, in both builds.

| Item | Events | Fields | Upper cost | Already paid in the D460 set |
|---|---:|---:|---:|---|
| M1 question admitted on the miss path | ~1M | 6 | ~25M | foreign questions only |
| M2 answer sealed at run exit (size, lines, overflow, margin sets, out-of-flow area) | ~1M | ~14 | ~30M | lines, overflow, some sizes (~16–21M) |
| M3 placement published (all lengths) | ~1M | 22 | ~47M (≈20–26M fused into the writer's existing `!=` compare) | location (2), foreign (22) |
| Fixed point (own size before children) | per container | 1–2 | existing | yes |
| Entries (style, `Lay`, leaf) | off path / 0.42M | — | existing | yes |
| Removed: `Ratio` is kept as a fixed-point site; ForeignQuestion, GridAnswer, ForeignPlacement, the `sized` flag and the debug re-checks go | — | — | −5 to −10M | — |

- **Net over the guards-off tree:** about +40M (with the fused publisher) to +75M (unfused), so ×1.0055–×1.010, and
  probably lower given how the D460 measurement compared with its ablation.
- **Removes:**
  - every own-producer domain guard (`Site::Placement`, `Size`, `ForeignQuestion`, `ForeignPlacement`,
    `GridAnswer`);
  - R4's `sized` flag (`mod.rs:2637`);
  - the three debug crossing assertions (`domain.rs:265`, `:411`, `:438`);
  - the `bound`/`enter` split;
  - the per-site broken variants that cannot be observed (the `Ratio` NIT);
  - every future producer audit.
- **Migration:** three newtypes in `domain.rs`. The compiler lists every site that must change (§6.4).
- **What would prove it wrong:**
  - the hostile generator finds an out-of-domain crossing value in a build that keeps only the membrane: a fourth
    channel exists;
  - it finds a fixed-point divergence the closed list does not cover;
  - a NaN or ∞ appears inside a run under entry-bounded scalars, which breaks the headroom argument (for example a
    0/0 division);
  - the bench exceeds the budget performance-dx-lead sets for this contract.

## 6. Recommendation: design D

### 6.1 One function

`domain::admit(x)` keeps x when |x| ≤ E. Otherwise ±∞ and |x| > E go to ±E, and NaN goes to 0. Each saturation is
counted on the cold path (`Stats::saturated`, unchanged), with the same semantics in every build. A struct is judged by
one integer-max reduction over the sign-cleared bits (`domain.rs:165`, kept), and is repaired field by field on a
`#[cold]` path. User layouts (#1138, #1165) go through M2 like any run. The ADR-0052 §6 fault names a NaN answer, and
the value is still the defined 0.

### 6.2 The three channels (release, same in debug)

**M1 `Asked`: the question, where it becomes state.**
- **The type.** `Asked` wraps `LayoutInput`, has a private field and one constructor, `Asked::admit`. It holds all six
  lengths: known sizes, parent sizes and definite available sizes. Keywords pass through.
- **Who takes it.**
  - `In::new` (`reads.rs:51`): the only way a run reads its question, so `run_own` (`mod.rs:2601`) and `leaf_width`'s
    run both read admitted values;
  - `NodeCache::store_for` (`cache.rs:1420`): the only way a key is stored.
- **When it is admitted.** After projection: `intrinsic::resolve` (`intrinsic.rs:407`) and `Node::asked`
  (`mod.rs:1307`) put the node's style-derived own size into the question, so admitting there also bounds that size.
- **A lookup that misses.** `Node::cached` (`mod.rs:1348`) re-probes with the admitted question only when the raw one
  is outside the domain. That re-probe is the cold path, and it is what stops #1147's NaN miss storm and the
  6.03e25/6.0303e25 split.
- **The miss paths become one sequence.** `compute_against` (`mod.rs:2405`) uses `taffy::compute_cached_layout` at
  about `:2490`. Replace that with the lookup → admit → re-probe → run → store sequence that `compute_missed`
  (`mod.rs:2514`) already has, so there is one miss path. The floats path (about `:2478`) and `leaf_width`'s closure
  (`intrinsic.rs` ~330-395) use the same sequence.
- **The intrinsic pair.** It admits inside `BoxWidths::resolve` (`intrinsic.rs:467`), which every pair query and pair
  key reads (`:564`, `:552`).
- **What it subsumes:**
  - Taffy's questions (`compute_child_layout`, `mod.rs:3282`, `intrinsic.rs:874-876`);
  - batch jobs (`mod.rs:3173`);
  - the root;
  - every own algorithm's `child_layout` (`reads.rs:420`);
  - the I-1 and F1 question findings and F2's `Slot::Fixed` question;
  - the block known-width branch (`block.rs:500`), whose `known_dimensions.width` is now admitted.

**M2 `Sealed`: the answer, where a run returns it.**
- **Fields.** One seal at the end of `run_own`, replacing `domain::sized` (`mod.rs:2742`) and `overflowed` (`:2792`).
  It covers size, baselines, the overflow rect, the top and bottom margin sets and the out-of-flow positioning area,
  for every arm. The `sized` flag goes.
- **Other exits.**
  - `leaf_width`'s store (`intrinsic.rs` ~395);
  - the intrinsic pair's outer sum (`intrinsic.rs:546`, kept as the pair's exit).
- **The type.** `NodeCache::store_for` takes `Sealed`.
- **What it subsumes:** Taffy's grid answer (`grid.rs:1822`), `grid_widths` (`intrinsic.rs:822`) and the overflow
  union.

**M3 `Published`: the placement, where it is written.**
- **The type.** `Node.layout` (`mod.rs:893`) becomes `Published`: a private field, with `set(Layout) -> bool`
  (moved) and `set_overflow(Rect)` as its only writers. `set` admits every length of a changed placement.
- **The writers it replaces:**
  - `write_layout` (`mod.rs:2834`), which covers `place_own` and Taffy's `set_unrounded_layout`;
  - `grid.rs:1607`, `inline.rs:200`, `row.rs:1348`, `row.rs:1441`, `stack.rs:962`, `typed.rs:2047`;
  - the overflow-only writes at `mod.rs:1407` and `:2194`.
- **Cost.** Every writer already compares the 22 fields to set `moved`. Fusing the reduction into that comparison is
  the main cost lever, and it stays inside one function.
- **What it subsumes:** auto margins (`row.rs:1196`, `flex.rs:2169`, `block.rs:1386`), `Edge::Span` positions,
  Taffy's 2E grid item sizes, and every inset resolved against a basis wider than E. One example is a grid item's
  percentage padding against an area spanning several E-wide tracks: a "copy" argument would have missed it.

**Not a channel.**
- `BlockContext` (`block.rs:72-99`) accumulates offsets within one formatting context. They grow linearly with depth,
  stay finite by headroom, and leave only through M1 and M3.
- Frame absolute coordinates are paint's concern (see §9).

### 6.3 The fixed-point rule (Chesterton's fence; owner: each algorithm; a closed list)

A container lays its children out in its own size as it will answer it. By CSS Sizing 3, a box's own size has exactly
five sources:
- **(a) a definite size from the parent.** It comes in through the question and is admitted by M1, with no site.
- **(b) the specified style size.** Its lengths are clamped at entry, and a percentage over 1 resolves as a calc that
  saturates (`calc.rs:68`, `Site::Percent` kept as a fixed-point site).
- **(c) a ratio transfer.** `ratio.rs:111` is kept, renamed as a fixed-point site, and that resolves the `Ratio`
  broken-variant NIT: it was redundant with M2 for the domain, not for the fixed point.
- **(d) the content.** The `Sum` sites are kept: `block.rs:506`, `:580`; `flex.rs:374`, `:622`, `:661`, `:2329`;
  `typed.rs:927`, `:936`, `:1420`. Check that row, stack, own grid and inline resolve their content sizes through one
  as well. Today they rely on the run-exit check, which bounds the answer but not the size their children were laid
  out in.
- **(e) min and max.** These are bounded by (b).

This is a list of spec sources, closed by the spec, not a list of arithmetic sites. Its referee is R-d (§7). If R-d
finds an escape, the escalation is one structural site rather than another list: at the end of a `PerformLayout` run
whose seal changed its size, lay the node out again once at the sealed size. That second layout happens only out of
the domain, and it needs a D449 (c) amendment.

### 6.4 Entries (inputs that do not come from layout)

- **Style.** `BoxStyle::settled` (D460 (1)) clamps lengths and adds the missing ones:
  - grid `Track::Px` in `grid_template_*` and `grid_auto_rows` (I-2);
  - scalars: percent |p| ≤ 2^25 (a percentage over 1 still becomes a saturating calc, per (b)), aspect ratio into
    [2^-25, 2^25], flex grow and shrink, and fr into [0, 2^25].

  Scalars matter only for the headroom argument. N-3's writes after `settled()` (`patch.rs:1247-1252`,
  `layers.rs:328-330`) go through the same function. An app's own `NodeStyle` and raw `taffy::Style` fixtures stay
  outside the entry guarantee (N-4). They are still bounded at M1, M2 and M3, which is the point of the membrane.
- **`Lay`.**
  - `Slot::Fixed`, `Item::min`, `Item::max` and `Offset::px` take a bounded `Px`;
  - `Offset::fraction` takes a bounded `Fraction` (`typed.rs:~140-156`), clamped when constructed.

  Their public constructors are the entry, at no layout cost. The membrane would bound their *crossings* anyway; the
  newtypes keep run arithmetic inside the headroom (F2).
- **Leaf measures.** `domain::measured` (`mod.rs:2724`, `intrinsic.rs:372`, `:679`, `:786`, `inline.rs:77`) is kept.

### 6.5 What is deleted

- `Site::{Placement, Size, ForeignQuestion, ForeignPlacement, GridAnswer}` and `domain::{placed, entered_placement,
  sized, overflowed, enter_question, enter_output, check_question, check_output, check_placement, skip_any}`, all
  folded into the three newtypes.
- R4's per-arm logic.
- The debug-only crossing assertions. A class 63 panic in a debug build becomes impossible by construction, so ordinary
  CSS no longer panics debug.

### 6.6 The ADR and decisions to record (proposed; recorded by their owners)

- **A new ADR (proposed), "a length crosses a node boundary only admitted".** It supersedes ADR-0055 §7's
  implementation (the D449 producer rule and D460's coverage) and keeps D447's contract and D449's R5-by-domain.
- **Architect:** a `Dnnn` superseding D460.
- **performance-dx-lead (consulted, hot path):** a ruling that supersedes D461 R1, R2 and R4 for this mechanism.
  - The budget should be measured on design D against the same tree with the membrane as the identity.
  - If it lands between ×1.006 and ×1.010, the named payoff for the higher figure is that class 63 is closed by
    construction: release equals debug, and no producer is ever audited again.
  - The programme ceiling of ×1.011 against pre-IMA-KEYS interacts with the ×1.0043 creep D461 already flagged.
- **engineering-manager:**
  - park IMA-EXTENT r2;
  - open IMA-MEMBRANE (engine lane, cap 3, strongest model);
  - re-home I-1, I-2, F1 and F2 to it, with the checkable reason "closed by M1/M3/entry types; R-a reproduces each
    before the fix".

## 7. Referee and generator: prove sufficiency, not only necessity

**The class 28 lesson.** R6 (`each_extent_guard_is_needed`) skips one guard and expects red, which proves that guard
is *needed*. Nothing proved the list was *enough*, because the generator never reached the inputs that would show an
unguarded producer. The referee was independent (its own literal E). Its *input space* agreed with the bug.

- **R-a: a hostile-magnitude generator.**
  - **Values.** Every numeric input field is drawn from H = {0, −0, 1e-45, 1, E−1, E, E+1, 2E, 3E, 1e30, `f32::MAX`,
    +∞, −∞, NaN}, with both signs.
  - **Margins.** Margins are also drawn negative, auto and as percentages (−100%, 300%).
  - **Placement in trees.** The values are spliced at depth 1–4 under every container kind and into the
    `typed_layout/depth.rs` chains.
  - **Which fields.** The field list is the input types themselves: `BoxStyle`, grid templates, `Slot`, `Item`,
    `Offset`, `Edge`, `Measured`, and the user-layout answer.
  - **Assertions:**
    - every observed question, answer and published placement field is finite and within ±E (the referee's own
      literal E);
    - debug output equals release output bitwise (no debug-only behaviour exists);
    - cold equals live;
    - schedules are invariant;
    - one layout per node.
- **R-b: sufficiency and necessity.**
  - **Sufficiency.** A test-feature build in which everything but M1, M2, M3, the fixed-point sites and the entries is
    the identity must pass R-a.
  - **Necessity.** Making any one of M1, M2, M3, one fixed-point source or one entry the identity must turn R-a or
    R-d red.

  This replaces `set_unguarded_site`'s ten producer variants with about eight membrane variants plus the sufficiency
  run.
- **R-c: a meta-test for field coverage.** The generator destructures each input type exhaustively, with no `..`. A new
  style, `Lay` or answer field fails to compile until the generator draws it. That pins every model term, as the
  procedure's step 7 asks.
- **R-d: the fixed-point referee.** For every node in R-a's trees, a cold layout of its subtree at known = its
  published size reproduces its children's placements bitwise. It compares two runs and uses no engine rule. Its
  broken variants:
  - skip a `Sum` site;
  - skip the ratio site;
  - keep a percentage over 1 as plain.
- **Kept:**
  - the Chrome controls, for the operations whose meaning saturation changes (#1163, #1164);
  - the four R5 growth mutations, and the D449 pinned out-of-domain list. It may change only with evidence, now
    reported against design D.

**For the next referee in any area.** Derive the input space from the types, never from a hand list. Prove sufficiency
with a build that keeps only the mechanism under test. A referee that shows each guard is needed has said nothing about
whether the guards are enough.

## 8. Class 63 text (proposed replacement for its "Guard each length once…" sentences)

"Admit every length where it becomes node state: a question where it becomes a run's input or a cache key (`Asked`),
an answer where a run returns it (`Sealed`), a placement where it is published (`Published`). Saturate to ±E, and map
NaN to 0, in every build. Clamp the inputs that do not come from layout when they are built: style lengths and scalars,
`Lay` values, leaf measures. A container lays out its children in the size it will answer: own-size sources (a)–(e).
Test with a hostile-magnitude generator over every input field, enumerated from the types, in debug and release, with
a sufficiency build that keeps only the membrane. *IMA-EXTENT r1 review: `inner − margins`, auto margins,
`Edge::Span` and `Slot::Fixed` left E in release while debug panicked. Producer guards cannot be listed completely.*"

## 9. Revisit when

- **R-b's sufficiency run finds an out-of-domain crossing.** A fourth channel exists: give it a newtype, never a
  producer guard.
- **R-d finds a fixed-point escape.** Move to the single re-layout-at-sealed-size site (§6.3).
- **A NaN or ∞ appears inside a run under entry-bounded scalars.** Find the 0/0 or x/0 division, and decide whether it
  is a spec case (Blink-style declined operation) or an entry bound that is missing.
- **The measured cost exceeds performance-dx-lead's ruling.** The levers, in order:
  - fuse M3 into the publisher's comparison;
  - vectorise the reductions;
  - only then the per-field-kind exemption, and only with R-a covering it.
- **Paint consumes absolute coordinates beyond E.** Frame offsets are sums of placements over depth. That is a paint
  contract, outside §7.
