# Research 2026-12-12: why the bridge-region counts loop, and a protocol that bounds them by construction

**Recorded 2026-12-12 (architect):**
- Decisions D416–D421.
- ADR [0055](adr/0055-a-node-answers-three-questions-each-bounded-by-construction.md), proposed.
- Issue #1097: perf-DX hot-path budget.
- Issue #1098: the ADR-0052 §3 cap.
- Issue #1085 re-homed to IMA-KEYS (D419 supersedes L2F-RATIO-DEPTH).
- Task order: L2F-FIX → IMA-TRACE → L2F-BASELINE → IMA-INTRINSIC → IMA-KEYS → IMA-GATES.

Author: architect. Status: research and a proposed design (no source changed). Inputs:
decisions D084–D099, D372, D387, D395–D403; ADR-0014, ADR-0027 (Counts), ADR-0039, ADR-0042, ADR-0052 (proposed);
handoffs `docs/m10/l2f-gates-handoff.md`, `l2-counts-c-handoff.md`, `baseline-stale-handoff.md`; logs
`l2f-gates-r1-generator.log`, `l2-counts-c-seedscan.txt`; reviews `review-l2f-gates-r1-{claude,codex}.md`.

## 0. Summary

**Structural cause.** We bound an emergent quantity with predicted constants. The quantity is the number of
distinct questions a node receives in one pass. Its size is set by the protocol we inherited from Taffy, not by an
algorithm we own. That protocol has three multipliers, and every count finding since D084 is one of them showing
up at a new depth or in a new shape:

- **M1. Intrinsic size is computed by running layout.** A CSS container finds its min-content or max-content width
  by running its whole algorithm under a keyword available width. That run asks its children for heights at
  intrinsic widths, and stretch carries those widths down to every level below.
- **M2. Some information exists only in a final layout.** A baseline is never part of a measure answer, so it costs
  a layout. A ratio's content height cost a second run. Each node has one layout slot, so a second layout input
  lays out the whole subtree again.
- **M3. Keys hold inputs the answer does not read.** Every CSS container keys on the available height, keyword
  kinds become keys, and the measure slots evict entries within a pass. Two equal questions get two keys, and the
  split compounds from level to level.

The gates count the product of these multipliers. Their constants were calibrated on observed maxima. Their
counters live inside the engine's cache and use its keys, so a referee can confirm or extend an observation. It
cannot show that a question was unnecessary.

**Proposed design ("IMA": Intrinsic, Measure, Arrange).** Each node answers three kinds of question, and each kind
is bounded by construction:
1. an intrinsic pair `(min, max)` computed without asking any child for a size or a layout;
2. a measure whose answer carries the size, the margins and both baselines;
3. one layout per child per parent run.

Keys are the projection of a question onto what the node reads, and no answer is evicted within a pass. With that:
- "laid out twice" cannot happen;
- "question repeated" cannot happen;
- "heights asked to compute a width" cannot happen;
- the remaining measures per node are judged by an independent structural model.

This is Blink's protocol (separate `ComputeMinMaxSizes`, fragments that carry baselines), Compose's rule (measure
once, alignment lines in the result), and Flutter's caching, fitted onto our cache.

## 1. Five whys and the system model

**Why 1: why does each task in this area find new count faults?** Each generator extension reaches a CSS shape
whose nodes get questions that no rule named:

| Task | Change and what it found |
| --- | --- |
| L2 r3 | 1,500 seeds; D085 adds the min-width re-ask and the pair at each width |
| L2 r4 | ratio and wrap kinds; 48 of 300 seeds fail, which D094 rules on |
| — | 8 seeds; D095 |
| L2-COUNTS-C | a cold scan of 24,000 seeds; issue 1027 (`l2-counts-c-seedscan.txt:47-49`) |
| L2F-GATES | `baseline_rows`; issue 1084 (`l2f-gates-r1-generator.log`, 31 seeds) |
| L2F-GATES | chain shapes; issue 1085 |

**Why 2: why are the questions unnamed?** Our protocol does not define the set of questions a node gets. That set
is the emergent union of everything the CSS algorithms above it ask (Taffy's flex and grid, ported), passed through
stretch and through the cache key. D397's own reasoning says so: the number "is set by the CSS algorithms … and
grows with the CSS chain above the root".

**Why 3: why does that set grow with the chain?** Because of the three multipliers.

*M1. Intrinsic sizing by layout.*
- D084 measured it: "when the CSS parent is itself being sized intrinsically, it asks the child's height at the
  child's min-content width and at its max-content width. A stretch turns each of those two into one `Exact`
  question at every level below."
- Taffy's grid asks at "a min-content estimate, at the max-content width and at the final width" (issue 1027).
- The typed min-content path computes a width and then goes on to a height at it (`main = Limit::Exact(sum)`,
  `crates/gui/src/layout/engine/typed.rs:1371-1399`).
- A flex column asked for its width alone runs through flexing, then asks a width at each flexed height (D094, the
  hypothetical-main-size source).

*M2. Information only a layout gives.*
- `SizeAnswer` holds no baselines, on the premise that "no parent reads them from a size question"
  (`cache.rs:268-271`). The CSS baseline pass contradicts that premise: it runs `RunMode::PerformLayout` to read a
  baseline (`flex.rs:1816-1819`).
- There is one layout slot (`cache.rs:436`), and `store` overwrites it (`cache.rs:1338-1353`). A second input
  therefore lays out the whole subtree again. That is how 1031 becomes 1084, and nested baseline rows become 2^k.
- The same pattern drove issue 98: `with_ratio` ran a whole layout to learn the content height
  (`sizing.rs:299-359`). It was patched by stopping early (`Report::Until`, `flex.rs:355-376`, `:487-509`), not by
  asking a measure.
- Issue 1033 (a stale baseline at a boundary) is M2 too: the parent read a field that the answer it kept did not
  contain.

*M3. Keys hold inputs the answer does not read.*
- A CSS container is assumed to read the available height ("Anything else reads it", `engine/mod.rs:1381`).
- Only typed nodes are projected onto their reads (`Node::asked_typed`, `engine/mod.rs:1289-1323`).
- Min-content and max-content kinds are separate key kinds (`cache.rs:33-50`).
- Sixteen measure slots with second-chance eviction mark `lost` within a pass (`cache.rs:1379-1400`). A question
  evicted within the pass and asked again runs twice.
- 1084(c) is a direct case: one question under two keys (`W(U x =15)` twice, seed 2000009).

**Why 4: why were the multipliers counted instead of removed?** ADR-0027 took ownership of the algorithms
(option 3) but kept Taffy's vocabulary and protocol: `LayoutInput`, and `RunMode::ComputeSize` serving as both the
intrinsic probe and the measure (ADR-0027 Context, "gives the vocabulary"). It then stated the bound as a gate over
counts it observed. Each finding asked for "the new number", not "which multiplier".

The per-node gate itself was the right fence. ADR-0027 says "a total cannot show it: one node asked five times
hides behind four asked once". Only the thing being counted was wrong.

**Why 5: why did that survive seven amendments?** The referees share the engine's rule (section 5). Two examples:
- the counters live in `NodeCache` and use its keys;
- `Below(R)` is derived from the root's own observed counts.

So review could confirm or extend a count, but it never asked "why is this question asked at all". The work moved
from task to task (L2-COUNTS-A/B/C, BASELINE-STALE, L2F-GATES) without reaching the cause.

**System model.** Let `P(v)` be the set of distinct proposals node `v` receives in a pass, after the cache key
projects them. The child's set is roughly

    P(child) = { f_alg(p) : p ∈ P(parent) } ∪ own(child)

- `f_alg` is what the parent's algorithm asks the child for each of the parent's own runs.
- `own` is what the child adds on its own, such as a keyword width resolved to its own intrinsic.

Under Taffy's protocol, three things push `P` up level by level:
- `f_alg` is multi-valued: a measure run asks for heights at intrinsic widths (M1);
- a baseline adds a layout (M2);
- projection is incomplete, so images that should merge stay apart (M3).

So `|P|` grows by a constant per CSS level (1027, 1085) or doubles per level (1084).

Under IMA three things change:
- intrinsic queries leave `P` altogether, because they ask nothing of children;
- baselines come with measures;
- projection merges the provisional images.

What remains is `|P(v)| ≤ c₀ + c₁·e(v)`, where `e(v)` counts the ancestors on the path whose algorithm, by the
spec, introduces a new proposal (section 4.6). This bound can be computed from the tree.

## 2. Peer evidence

### Blink LayoutNG (the closest peer: it owns the same CSS semantics)

**Rule.**
- **Intrinsic inline sizes form a separate, width-only, bottom-up query that is cached on the box.**
  - `BlockNode::ComputeMinMaxSizes` returns min and max together, with one flag, `depends_on_block_constraints`
    (`references/chromium/third_party/blink/renderer/core/layout/block_node.cc:968-1145`).
  - The cache is used directly unless some descendant depends on block constraints. Only then is it keyed by the
    box's initial block size (`block_node.cc:1098-1121`; stored at `:1136`).
  - That second cache keeps up to 8 entries
    (`references/chromium/third_party/blink/renderer/core/layout/min_max_sizes_cache.h:17-33`, `:44-62`).
  - A box with an aspect ratio and a definite block size answers from the ratio without descending
    (`block_node.cc:1058-1069`).
- **A column flexbox's intrinsic width is the largest of its items' contributions. No height is asked.**
  - `references/chromium/third_party/blink/renderer/core/layout/flex/flex_layout_algorithm.cc:3056-3104`.
  - Only a multi-line column lays items out for this (`:2899`, `kColumnWrapIntrinsicSize`).
- **Layout results have two slots, measure and layout.**
  - The slots are declared at `references/chromium/third_party/blink/renderer/core/layout/constraint_space.h:89`.
  - A layout request with an empty layout slot is answered from the measure cache
    (`references/chromium/third_party/blink/renderer/core/layout/layout_box_hot.cc:98-105`).
  - Before the line cross size is known, everything flex asks is a measure (`flex_layout_algorithm.cc:735-737`).
  - The available block size of a measure is set to indefinite because "it makes the measure cache more efficient"
    (`:799-810`). This is M3, handled.
- **Baselines come out of the fragment.**
  - The line-sizing layout of a baseline item gives its baseline. In other cases the baseline is synthesized and no
    layout runs (`flex_layout_algorithm.cc:1553-1609`).
  - The final layout reuses or replaces that result (`:1912-1917`), and the baseline is read from the final
    fragment (`:2026-2030`).
- **A kept result answers a new constraint space when it gives the same size and no descendant reads a percentage
  of the block size.**
  - `references/chromium/third_party/blink/renderer/core/layout/layout_utils.cc:176-184`, `:310-342`.
  - The keying rests on what the answer depends on, and that is propagated up from descendants.

**Where it still costs extra.**
- Grid's multi-pass algorithm adds up to 6 measure entries and 10 min/max entries per pass (`measure_cache.h:21-33`;
  `min_max_sizes_cache.h:27-32`). Both cite `perf_tests/layout/grid-with-block-constraints-dependence.html`.
- Measure passes freeze scrollbars "to avoid quadratic time complexity for deeply nested flexboxes"
  (`block_node.cc:597-601`). Depth blowups are patched case by case.
- A descendant that reads a percentage of the block size forces a measure and then a layout. Blink accepts two
  layouts there; it never accepts 2^k.
- Outside a layout pass, the intrinsic size of a grid, a column flexbox or an orthogonal box is just its border
  and padding (`block_node.cc:995-1009`). That is a correctness shortcut.

### Flutter

**Rule.**
- One layout per child per parent layout, keyed by constraints.
- Intrinsic dimensions are a separate query, cached by `(dimension, argument)`
  (`references/flutter/packages/flutter/lib/src/rendering/box.dart:1113-1124`; the storage is at `:1139-1160`).
- Dry layout is cached by constraints (`box.dart:1050-1061`).
- The baseline cache is keyed by constraints and shared by the dry baseline and the actual one, so one entry serves
  both (`box.dart:1077-1097`, `:2514-2525`).
- `RenderFlex` lays each child out once and reads its baseline afterwards
  (`references/flutter/packages/flutter/lib/src/rendering/flex.dart:1342-1358`). Its dry path asks
  `getDryBaseline` (`flex.dart:928-990`).

**Where it costs extra, by its own documentation.**
- Intrinsics and dry layout "can result in O(N^2) behavior" (`box.dart:1647`, `:1788`, `:1865`, `:1941`, `:2021`).
- So can a dry baseline asked inside `performLayout` (`box.dart:2116-2121`).
- Flutter does not cap this. It documents it.

**Known bug class.** The dry answer and the wet answer can drift apart. A debug assert checks the dry baseline
against a recomputation (`box.dart:2127-2133`).

### Taffy (our ancestor)

**Rule.**
- The cache holds one final layout and 9 measure entries (`references/taffy/src/tree/cache.rs:10`, `:208-210`).
- An intrinsic size is the algorithm run under `MinContent` or `MaxContent` available space.
- A baseline needs `PerformLayout`:
  - flexbox at `references/taffy/src/compute/flexbox.rs:2104-2140` (the call is at `:2132-2135`);
  - grid at `references/taffy/src/compute/grid/track_sizing.rs:453-503`.

**Known issues.**
- "Upping the number of cache slots from 2 to 4 … fixing the exponential blowup … on deep hierarchies"
  (`references/taffy/CHANGELOG.md:1206`). The bound comes from slot capacity tuned to how the algorithm is used.
  That is the same calibrate-and-count pattern as ours.
- Adding axis, parent and available space to the key cost "~60% in pathological" cases (`CHANGELOG.md:310`).
- Measurements were reused for the wrong axis (`:220`, #1010).
- The sizing mode was left out of the key (`:132`, #1214).
- Grid now takes its baseline from the final layout (`:55`, #1322).

### Compose, and Yoga briefly

- **Compose.**
  - Measuring a child twice is an error: "measure() may not be called multiple times … use methods like
    minIntrinsicWidth()"
    (`references/androidx/compose/ui/ui/src/commonMain/kotlin/androidx/compose/ui/node/LayoutNodeLayoutDelegate.kt:403-407`).
  - Alignment lines, including `FirstBaseline`, are part of every measurement
    (`references/androidx/compose/ui/ui/src/commonMain/kotlin/androidx/compose/ui/layout/Measured.kt:32-35`).
  - So a baseline never costs a layout, and a second layout cannot be expressed.
- **Yoga.**
  - It caches 8 measurements (`references/yoga/yoga/node/LayoutResults.h:26`).
  - A baseline is read from whatever positions the last pass left (`references/yoga/yoga/algorithm/Baseline.cpp:17-59`).
    This is correct only because every pass lays out in full. It is the stale-baseline class we fixed in 1033.

**What the peers agree on.**
1. Intrinsic widths form a separate query that asks for no heights (Blink, Flutter, Compose).
2. A baseline is part of the answer (Blink fragments, Compose alignment lines, Flutter's shared baseline cache).
3. One placement per child per pass (Compose enforces it; Flutter by protocol; Blink by having two slots).
4. A key holds what the answer depends on (Blink's propagated percentage and block-constraint flags; Blink sets the
   available block size of a measure to indefinite).

No peer bounds per-node work by construction where intrinsic arguments vary. Flutter documents O(N²). Blink caps
its caches at 8 and patches the quadratic cases. That is the gap this design names. It bounds the multipliers by
construction and judges what remains against a model that can be computed from the tree.

## 3. Mental models

- **First principles: what must a parent know about a child?**
  - Its min-content and max-content widths, to share space.
  - Its size, margins and baselines under a proposal, to build lines.
  - Its placement, once.
  - *Change:* three questions; baselines go in every answer; a width-alone question becomes a read of the pair
    (fit-content = `min(max, max(min, available))`, CSS Sizing 3), not a run.
- **Inversion: what makes "laid out twice" and "question repeated" impossible to write?**
  - Nothing needs a layout for information: baselines and ratio content come from measures.
  - The only API that places is called at most once per child per parent run.
  - An intrinsic computation has a context type with no measure method.
  - Keys are projections onto declared reads, and a pass's answers are never evicted.
  - *Change:* `check_passes`' layout and repeat rules become engine debug asserts and compile-fail tests. They stop
    being gates, and stop needing waivers.
- **Chesterton's fence: why are the current rules there?**

  | Rule | Its purpose | Outcome |
  | --- | --- | --- |
  | Per-node gate (ADR-0027) | Totals hide one node asked many times | Kept, against a model |
  | `Below(R)` anchored to the root (D085) | Keep work constant in depth | Kept as the model's purpose |
  | D372 known-height rule | The 5,000-row hot path | Kept: it is a projection rule |
  | `width_reads_height` (D094) | A ratio turns a height into a width | Kept, as Blink's `depends_on_block_constraints` |
  | Region constants, cells, tripwire, `ROOT_WIDTHS`, `KEPT` | Each was a prediction | Retired |

  Taffy's intrinsic-by-layout also had a reason: it is general for ratio items inside columns. *Change:* only the
  spec cases that need it keep it, as declared exceptions (column-wrap; a box that depends on its block size).
- **Second-order effects.**
  - Boxes move where Taffy differs from Chrome:
    - a column's intrinsic width with ratio items;
    - text laid out under a keyword width rather than at the width it resolves to.
    - The move is toward Chrome. `taffy_fixtures` is generated in Chrome, and Chrome goldens and verdict judge it.
  - ADR-0052 §3's cap becomes safe for CSS. Today it would refuse legal questions in deep chains (section 6).
  - The intrinsic pair is a new cached answer, so it can go stale (class 9). It must drop with the same layout
    marks as the other entries.
  - `cache::moved` and read masks must cover measure answers, now that they carry baselines.
  - Intrinsic queries are independent per child, so ADR-0039 batching and four-schedule invariance still hold.
  - Engineers stop amending constants. That is the throughput gain.
- **Theory of constraints: where is the real bottleneck?**
  - Not CPU: `layout_bench` takes 11 ms at 5,000 rows, with 170,007 misses, and shipped components use baseline
    alignment 0 times.
  - It is the verification loop: five tasks spent proving predictions.
  - Inside the engine, the constraint on depth is one channel: proposals that multiply (M1–M3).
  - *Change:* remove that channel. Subordinate the gates to properties that follow from the construction. Keep only
    the referees that measure the guarantee itself: complexity, the cold rebuild, schedule invariance, and the G1(a)
    ratchet.
- **Goodhart's law.** Once counts were the target, they were met by waivers: `ISSUE_1084_SEEDS`, `Waive1084`,
  `in_a_baseline_item`, `relaid_by_baseline`. *Change:* no waiver by seed or by subtree. A known red is a named,
  ignored test that runs the whole set.

## 4. The design: IMA (Intrinsic, Measure, Arrange)

### 4.1 The three questions

| Ask | Answer | May ask children | Key | Runs per node per pass |
| --- | --- | --- | --- | --- |
| `Intrinsic` | `(min, max)` inline widths, as a contribution, with `depends_on_block` | `Intrinsic` only (by type: `IntrinsicCx` has no `measure` or `layout`). Declared exceptions: column-wrap; a box that depends on its block size, asked at its own definite block size | none; or its own definite block size where `depends_on_block` | 1, plus at most one per distinct own definite block size |
| `Measure(proposal)` | size, margins, collapse-through, first and last baselines | `Intrinsic`, `Measure` | the projection (4.3) | by the model (4.6) |
| `Layout(proposal)` | the same answer, plus placements | all three; `Layout` once per child per run | the projection | 1 |

- **Width-alone questions become reads of the pair.**
  - This covers Taffy's `ComputeSize` + `Horizontal` + `MinContent`/`MaxContent`/`Definite` probes, ADR-0027's
    `Q::Width`, and the `M(min x h)` probes.
  - `W(U)` reads `max`; `M(min)` reads `min`.
  - `W(<=w)` reads `clamp(min, w, max)`, for a box whose width does not depend on its block size.
  - A box that does depend on it reads the pair keyed at its definite block size, and runs nothing when that size
    is indefinite.
  - This removes D086/D087's width groups and D091's probes per height outright.
- **A keyword width inside a `Measure` or `Layout`** (for example, both sizes under a `MinContent` available width)
  is resolved to `Exact(min)` or `Exact(max)` before keying.
  - Chrome lays a box out at the width the keyword resolves to. Taffy runs it under the keyword.
  - This is the one place boxes move. It is judged by Chrome goldens.
- **A layout at proposal `p` answers a later measure at `p`, and its answer is that measure's.** This is
  ADR-0052's rule that one proposal gives one size (its class "One layout, two answers"), kept as a single entry.
  - It is the cache side of Blink's fallback from the layout slot to the measure cache (`layout_box_hot.cc:98-105`).
  - Today `get` answers a final layout only from the layout slot and a probe only from `sizes`
    (ADR-0027 Counts, `cache.rs:1291-1316`).

### 4.2 Baselines are in every answer (D402, unchanged; ADR-0052 P1)

- `SizeAnswer` gains `first_baseline` and `last_baseline`. They are compared by `verify`, the cold check and
  `cache::moved`.
- The flex baseline pass (`flex.rs:1791-1850`) and grid baseline alignment ask a `Measure` at the item's
  provisional proposal and read the baseline from its answer.
- `with_ratio`'s first run becomes a `Measure` of itself at the ratio's height. Its content is read from that
  answer, and the node then has one `Layout` at the settled height. This deletes `Report::Until`, `Laid`,
  `runs_may_stop`, `baselines_move_lines` and the stop logic of `row_content`
  (`flex.rs:355-376`, `:487-509`, `:1776-1788`; `sizing.rs:238-282`).
- **Result.** One layout per node per pass follows by induction. The root is laid out once; a layout lays out each
  child once; nothing else lays out. 1031, 1084 and 1088 close, and the 2^k growth cannot be expressed.

### 4.3 The key is the projection onto declared reads; a pass evicts nothing

- **Projection.** `Node::asked` today projects typed nodes only. It becomes the one projection for every node,
  driven by flags each layout declares. Blink propagates the same flags up from descendants.
  - `depends_on_block`: the inline answer reads the block size (a ratio, column-wrap, orthogonal flow). It replaces
    the heuristic `width_reads_height` and `content_width_reads_height` with a propagated, declared flag.
  - `reads_percent_block` and `reads_percent_inline`: some node in the subtree resolves a percentage against this
    node's basis. The basis is keyed only on such an axis (Blink's `HasDescendantThatDependsOnPercentageBlockSize`,
    `layout_utils.cc:310-342`).
  - **The available block size is not an input to a `Measure`.** It is keyed as indefinite unless the layout
    declares that it reads it. The only CSS reader is column-wrap line breaking. This is
    `flex_layout_algorithm.cc:799-810`, and it deletes `Reads::available_height`.
  - D372 stays as a projection rule: an answer at a known height is that height.
- **No eviction within a pass.** The answers of the current pass are kept whole. A per-node `Vec` holds only the
  entries beyond the 16 slots, and the trimming to 16 by second chance moves to the next invalidation. A question
  repeated within a pass is a hit by construction. 1084(c) "one question under two keys" becomes a projection
  finding, decided by the answer-equality referee in section 5.

### 4.4 How CSS (the Taffy fork) and typed containers answer

- **Typed** (`typed.rs`). The `Q::Width` paths already ask only for widths (`typed.rs:1318-1393`). They become one
  `Intrinsic` run:
  - a row's minimum is Σ of fixed sizes, the hug contents and the fit and fill floors;
  - a row's maximum is Σ of the contents;
  - a column takes the largest of each.
  - `Measure` and `Layout` are unchanged: ADR-0027's one pass, with its "two" now being one measure plus one layout.
- **Leaf and text.** The intrinsic pair comes from the shaped text's min-content and max-content widths, which are
  measured today as two widths in `NodeCache::measures`.
- **Block** (`block.rs`). The pair is the largest child contribution plus insets.
- **Flex** (`flex.rs`). Blink's `ComputeMinMaxSizes` semantics:
  - a row sums its items' contributions (flex base size, the automatic minimum from `Intrinsic`, min and max);
  - a single-line column takes the largest contribution (`flex_layout_algorithm.cc:3056-3104`);
  - column-wrap is the declared exception (`:2899`).
  - A width-alone question to a flex container never runs `preliminary`.
- **Grid** (Taffy 0.15.1 track sizing, pinned).
  - Column sizing already asks items for width-alone contributions. The adapter in `View::child_layout`
    (`engine/mod.rs:2736-2830`) answers those from the pair, so no rewrite is needed.
  - Rows ask a `Measure` at the column widths that were resolved.
  - The spec's re-resolution step (CSS Grid §12.1) runs only for `depends_on_block` items, through `Intrinsic` at
    the row size.
  - Taffy's "min-content estimate" height questions (issue 1027) are asked only where the spec's estimate step
    applies, which is items that depend on their block size.

### 4.5 Issue 1085 (the CSS ratio chain)

**What is measured.** Misses per node grow with depth:

| | Depth 12 | Depth 24 | Depth 48 |
| --- | --- | --- | --- |
| Average | 6.26 | 7.30 | 9.11 |
| Marginal, per added level | — | 8.4 | 10.4, then 11.5 |

(Claude L2F-GATES r1, P1.) The cause has not been diagnosed (D403).

**IMA's prediction.** The question that is new at each level is one of two kinds:
- (a) a width at a height (`W(U x =h)`), asked by a flex column with each item's flexed or ratio height, which is M1;
- (b) the same measure split by the available-height key or by the keyword kind, which is M3.

Under 4.1 and 4.3, (a) becomes a read of the pair (the ratio column's pair keyed at its own definite height, at
most one per pass), and (b) merges.

**What refutes it.** The per-level diagnosis of IMA-TRACE (section 7) finds that the new question is a `Measure` or
`Layout` at an *actual* width that IMA keeps, meaning a final width, or the flexed size of a real layout. Then
IMA does not cover 1085, and it returns to the architect with the spec citation and Chrome's count. That is D403's
exit, kept.

### 4.6 What becomes an invariant by construction, and what remains a referee

| Property | Today | Under IMA |
| --- | --- | --- |
| One layout per node per pass | `check_passes` gate, D398 exemption, 1084 waivers | By construction (4.2). Debug assert in the engine; a second `Layout` to one child in one run is refused and faulted (Compose's rule, ADR-0052's "A question past the cap" class) |
| No question repeated in a pass | D397(a), `counted()` merges | By construction (4.3). Engine debug assert on the pass store; the answer-equality referee judges the projection |
| No height asked in order to answer a width | not stated | By construction: `IntrinsicCx` has no measure method (a compile-fail doctest) |
| Intrinsic runs per node | min-content probes per height, `PROBES` | At most 1, plus one per distinct own definite block size for `depends_on_block`: an engine debug assert |
| Distinct measures per node | D084–D095 cells and groups, the D397 tripwire, `KEPT` | **Referee.** The structural model `M(v) ≤ 2 + 2·e(v)` (below), computed outside the engine |
| Work constant in n and depth | Two-point averages (D403), x1.5 | **Referee.** The complexity referee (section 5, R5) |
| Same work on every schedule | G4 | Unchanged (ADR-0039) |
| `layout_bench` misses | G1(a) ratchet at 170,007 | Unchanged; expected to fall |
| Boxes | the cold rebuild, `taffy_fixtures`, `chrome_layout` | Unchanged, plus a Chrome golden for each shape where a box moves |

**The structural model.**
- `e(v)` is the number of ancestors of `v`, up to the nearest ancestor whose proposals all project to one (a fixed
  size on both axes, or the root), that introduce a proposal under the spec. These are:
  - a grid with an intrinsic track and a `depends_on_block` item;
  - a column-wrap;
  - a ratio box with a content minimum;
  - a user layout that declares more than one measure per child (ADR-0052's `Solver`).
- The 2 is one measure from the parent's family of measure runs, whose images merge under projection, plus one
  from its layout run (a flex item's hypothetical size against its final size; typed's measure against its
  layout).
- The 2 per ancestor is the provisional and final pair that each such ancestor adds.
- These constants are derived, not calibrated. A node above `2 + 2·e(v)` with no repeat is a design finding with its
  named source. The constant is not raised.

**The cap of ADR-0052 §3** takes the same `2 + 2·e(v)`, computed by the engine at settle. The referee computes it
apart from the tree. It must not take D095's maxima (6/10/19), which D397 withdrew. The 1085 chain's marginal cost
is already above 10 misses per node at depth 36. That figure is an average, so some nodes of the chain are already
above it. The CSS-first chain is red today, as filed. Unless its growth stops, some
node will pass 19 at some depth, and there the cap would refuse legal CSS questions and give wrong boxes.

### 4.7 What it removes

**Rules.**
- D084, D085's constants, D086, D087;
- D091 rules 3 and 4;
- D093, D094, D095;
- D397 (b) and (c), plus (a) as a gate;
- D398 (already superseded);
- D403's tail rule (and #1086 with it).

**Code** (all of it test or debug only unless marked).
- The `Bound` enum (`Strict`, `RegionRoot`, `Below`).
- The constants `ROOT_WIDTHS`, `ROOT_FINITE_CEILING`, `CEILING`, and `KEPT`/`PROBES` as limits.
- The `Passes` functions `cells`, `crowded`, `finite_widths`, `finite_heights`, `bridge_fault` and `probed_twice`.
- `counted()`, `height_of`.
- The baseline waivers and exemptions: `relaid_by_baseline`, `in_a_baseline_item`, `ISSUE_1084_SEEDS`,
  `Judge::Waive1084`, `check_passes_waiving`, `Passes::fault_relaid`.
- The diagnostics `check_passes_split` and `stats.bridged`.
- In release code: `Reads::available_height`, `Report::Until`, `Laid`, `runs_may_stop`, `set_whole_ratio_runs`
  (as a stop switch), `baselines_move_lines` and the stop paths of `row_content`.

**Text.** About 250 lines of ADR-0027 "Counts" amendments become one section.

### 4.8 What it costs

- **Engine work.** Four engine-lane tasks (section 7), about two to three M-sized tasks' worth in all.
  - `flex.rs` gets a new intrinsic path for columns and wraps (Blink semantics).
  - The grid keeps Taffy's track sizing and changes only behind the adapter.
- **Hot path.** These need a budget from performance-dx-lead before they are built:
  - one classification branch per child question in `child_layout`;
  - 2 × f32 plus flags per node for the pair;
  - the pass store growing beyond 16 entries only on nodes past 16 distinct questions.

  The expected direction is fewer misses, because width-alone runs become reads. Gate it as D372 did:
  instructions at most x1.01, and misses at or below the before value.
- **Boxes.** They move where Taffy differs from Chrome: column intrinsics with ratio items, and keyword-width
  layouts. Each moved shape gets a Chrome golden. A deliberate move goes in `better.tsv`.
- **Transition risk.** D397, D402 and D403 stay as the gates until IMA-GATES. Each IMA task removes a rule only in
  the same task that lands the property replacing it. No window is left in which neither holds.

### 4.9 Evidence that would show the design is wrong

1. IMA-TRACE's per-level diagnosis of 1085 finds that the new question is at an actual width (4.5).
2. A Chrome golden shows a case where Chrome's box needs a height at an intrinsic width outside the declared
   exceptions. Then `Intrinsic` cannot be height-free there, and the exception list grows by a spec citation, not
   by a constant.
3. After IMA-KEYS, a generated tree puts a node above `2 + 2·e(v)` with no repeat. The model then misses a source.
4. `layout_bench` instructions rise past performance-dx-lead's margin, or misses rise.
5. The pass store grows past 64 entries on a node in any shipped demo or in the generator.

## 5. The referee mistakes behind the loop

**The class** is 11 (a referee that shares the path) together with 28 (a ratchet looser than the step it locks)
and 45 (counters over different scopes). These are the instances:

| Mistake | Where | Effect |
| --- | --- | --- |
| The counter lives inside the engine's cache and is cleared by it | `Passes` in `NodeCache` (`cache.rs:461-463`), reset by `clear` (`cache.rs:1114-1115`) | #1087: an absolute child's counters run on while its siblings' reset, so a two-pass tree reads as laid out twice |
| The counter uses the engine's own key | `record` uses `Key::of` on the input after `Node::asked` (`engine/mod.rs:2383`, `:2492`); `counted()` merges heights by issue 96's rule (`cache.rs:599-604`) | A merge the engine got wrong is invisible. 1084(c), one question under two keys, showed only because `Passes`' key happened to differ from the cache's |
| The bound comes from the engine's own output | `Below(R)` with `R` = the root's observed measures, probes and layouts (D085, D086) | Circular: the more the root over-asks, the more its descendants may ask |
| Constants calibrated on observed maxima | D087 ("observed max is 4, so the cap is set there"), D397 (tripwire 8 > observed 5), D094's `F ≤ 1` (a false premise) | Each predicts nothing, and the next seed falsifies it |
| Gates proven only with hand-fed counters | L2F-GATES table rows (b) and (c); Claude r1 NIT 2 | Never shown red on an engine variant |
| An exemption written with the engine's own predicate | `relaid_by_baseline` uses flex's `participates_in_baseline_alignment` | Handoff note B: the broken variant lost its catch |
| Waivers by seed list or by subtree | `ISSUE_1084_SEEDS`, `in_a_baseline_item` | The generator excludes exactly the region where the bug lives |
| Statistically weak scaling | two points, averages (#1086); `label(depth)` repeats every 7, so text work varies with depth (Codex r1); the fixed top cost dilutes the result (#97) | Slow growth passes (`100 + log₂ d` gives x1.010) |

**Rules for the next generator and referees (IMA-TRACE builds them first).**

- **R1. Observe outside the engine.**
  - A test-only `Trace` records every question as the parent sent it. Each record holds a pass id, the node id,
    the raw `LayoutInput` before projection, the projected key, and whether it ran or hit.
  - It is reset by pass id only. It is not stored in `NodeCache`, and it is not keyed by `Key::of`.
  - This fixes #1087.
- **R2. Judge against an independent model.**
  - `e(v)` and the per-node bounds are computed in the test crate from the element tree's styles alone.
  - A module-level lint keeps the referee from importing `gui::layout::engine::cache` or `typed`.
  - The engine's settle-time `e(v)`, used by the cap, is compared with the referee's on every generated tree. A
    broken engine `e(v)` (off by one on a grid ancestor) must be caught.
- **R3. Judge merges by their answers, not their keys.**
  - For every pair of raw questions the engine projected to one key, the referee runs both cold (a fresh engine,
    no cache) and asserts bit-equal answers. An unsound merge fails this.
  - For pairs kept apart whose cold answers are equal, it reports an over-split as an efficiency finding, not a
    failure.
- **R4. Every gate goes red on an engine variant, never only on a hand-fed counter.** The required variants:
  1. a baseline pass that lays out (the old `flex.rs:1819`);
  2. a store that evicts within a pass;
  3. a projection that drops a read input;
  4. a key that reintroduces `available_height`;
  5. an `Intrinsic` that asks a `Measure` (the old Taffy path);
  6. `with_ratio` with two layouts;
  7. a cap that uses D095's 19.
- **R5. A complexity referee replaces D403.**
  - Depths 8, 16, 32 and 64, and widths 10, 100 and 1,000.
  - The workload per level is identical: the same labels at every level.
  - It is judged by the marginal cost per added level: the least-squares slope of total work against nodes, with
    the slope of per-node work against depth required to be within noise of 0.
  - A broken variant adds the smallest growth the gate claims to exclude (one extra question per node per 16
    levels), and must be caught.
  - This settles #1086.
- **R6. No waivers.** The main generator never skips a seed or a subtree. A known red is a named, ignored test
  that runs its whole set.
- **R7. Constants are derived.** Every numeric bound in a gate cites the protocol rule that produces it (4.6).
  "Set above the observed maximum" is not a reason.

## 6. Relation to ADR-0052 (proposed)

- IMA is the core of the protocol that ADR-0052 makes public:
  - its `Ask::Width` becomes `Ask::Intrinsic`, a pair, with width-alone limits read from it;
  - its P1 ("guides in every answer, measures included", closing 1031) is section 4.2 here;
  - its `guides()` already runs in `Size` runs.
- **Finding for EXTEND-ADR.** ADR-0052 §3 sets the run-time cap from D095's maxima (strict 6, root 10, below 19).
  D397 withdrew those counts because CSS asks more than they allow, and the 1085 chain shows per-node cost still
  rising with depth. As written, the cap would refuse legal CSS questions in deep chains and publish fault answers,
  which are wrong boxes. The cap must be the derived `2 + 2·e(v)`, and it can be set only after IMA-KEYS. I
  recommend that the orchestrator file this against the EXTEND-ADR card. This note does not file it.
- ADR-0052 §2's read masks generalise `BaselineRead`. Under 4.2 they apply to measure answers too.

## 7. Migration and task split (one engineer at a time, D340)

| # | Task | Lane, cap, engineer | What | Closes | Gate |
| --- | --- | --- | --- | --- | --- |
| 1 | **IMA-TRACE** | engine, cap 3; ordinary engineer (Codex 6.2 high) | The `Trace` observer (R1), the independent model scaffold (R2), the answer-equality referee (R3), the complexity referee (R5), engine variants 1–4 (R4). The 1085 per-level diagnosis: for depths 8 to 24, each new question at depth k, by origin (M1, M2, M3, or actual) | #1086, #1087, the diagnosis half of #1085 | The generator is unchanged in outcome. The model runs as a **report** on today's engine, and its faults are classified by multiplier |
| 2 | **L2F-BASELINE** (D402, already planned) | engine, cap 3; gpt-6.3-astra xhigh | 4.2: baselines in `SizeAnswer`; the baseline pass measures; a layout at `p` answers a measure at `p`; `with_ratio` as a self-measure | #1084, #1088 | One layout per node per pass on every seed, from the external trace. `ISSUE_1084_SEEDS` and the exemption are deleted. Chrome nested-baseline golden |
| 3 | **IMA-INTRINSIC** | engine, cap 3; gpt-6.3-astra xhigh. May split: 3a adapter, typed, leaf, block; 3b flex row, column, wraps, and the grid adapter | 4.1, 4.4: the pair, `IntrinsicCx`, width-alone questions as reads, keyword resolution, `depends_on_block` | #1027's class | `taffy_fixtures` (1,689), `chrome_layout`, `chrome_one_pass`, verdict on the affected demos; a Chrome golden for each moved shape; `layout_bench` misses ≤ before; instructions within performance-dx-lead's margin |
| 4 | **IMA-KEYS** | engine, cap 3; gpt-6.3-astra xhigh | 4.3: projection for every node, the available block size dropped from measures, percentage flags, the pass store without eviction | #1085, if section 4.5's prediction holds | R3 on the generator; `issue_1085_…` and the scaling referee green; G4; G1(a) |
| 5 | **IMA-GATES** | engine, cap 2; ordinary engineer | Delete what 4.7 lists. The structural model becomes a gate. ADR-0027 Counts is rewritten. ADR-0052 §3's cap is set from the model | D397/D403 retired | Every R4 variant red; generator plain and cold, four schedules |

- Order: 1 → 2 → 3 → 4 → 5.
- Task 1 comes first because every later task needs a referee that does not share the engine's rule. Its diagnosis
  checks the decision-critical assumption (4.5) before tasks 3 and 4 are built.
- If 1085's diagnosis refutes M1/M3 as its cause, tasks 3 and 4 still stand for 1027 and the M1/M3 multipliers, and
  1085 goes to the architect under D403's exit.
- Consults before tasks 3 and 4: performance-dx-lead (hot-path budget, 4.8); product-manager (priority against the
  release; this is engine work, and no shipped component is slow today).

## 8. Decision rows (recorded as D416–D421; row 7 filed as issue #1097)

1. **architect, architecture.** Adopt IMA as ADR-0055 (proposed):
   - three questions: an intrinsic pair that asks no child for a size, a measure with baselines, and a layout once
     per child per run;
   - keys are the projection onto declared reads;
   - no eviction within a pass.
   *Why:* sections 1 and 2.
2. **architect, architecture.** On IMA-GATES, supersede the count rules D084–D087, D091(3, 4), D093–D095 and
   D397(b, c), and D403's tail rule. Replace them with the by-construction asserts, the structural model
   `2 + 2·e(v)` and the complexity referee. Constants are derived, never calibrated (R7). D397, D402 and D403 stand
   until then.
3. **architect, architecture.** L2F-BASELINE keeps D402's contract and adds two things: a layout at `p` answers a
   measure at `p`, and `with_ratio`'s first run becomes a self-measure (deleting `Report::Until`).
4. **architect, architecture.** L2F-RATIO-DEPTH folds into IMA-TRACE's diagnosis, with an origin classification per
   new question. A question at an actual width refutes IMA for 1085 and returns it to the architect (D403's exit).
5. **architect, architecture.** For #1086: D403's two-point tail rule is replaced by R5's marginal-slope referee.
   For #1087: counters move to a pass-scoped trace outside `NodeCache`.
6. **architect, api-dx, jointly with performance-dx-lead.** ADR-0052 §3's cap is `2 + 2·e(v)`, not D095's maxima.
   It is amended before P2 (PROTO-FAULT).
7. **performance-dx-lead, budget.** The IMA hot-path margin (theirs to set): instructions at most x1.01 and misses
   at or below the before value on `layout_bench` 5000 cold, as D372 did.

## 9. Aspect ratio has one owner (added 2026-12-12, the L2F-FIX loop check, D422; decided D426; issues 1102–1104 and 1108 owned by RATIO)

**The loop.** L2F-FIX r1 fixed #1034. Its review then found five more ratio defects, one per formatting
context:
- **F1:** `min-height: 0` still took the content minimum.
- **Codex:** the final percentage basis in a definite-height row was wrong.
- **#1102:** a grid item took no content minimum.
- **#1103:** a root's max-height was carried into its width.
- **#1104:** a flex container shrank its percentage children.

**The cause is structural, not five bugs.** The ratio's rules are computed at 46 sites across `mod.rs` (7),
`block.rs` (12), `flex.rs` (10), `grid.rs` (12) and `leaf.rs` (5). That is `ratio_of`, `Ratio::find`, `transfer`,
`percent_height` and Taffy's `maybe_apply_aspect_ratio`. Each context applies a subset of four rules, and each with
a subset of their preconditions. A fix in one context therefore exposes the gap in the next.

**How Blink does it.** Blink computes these four rules in one file, `length_utils.cc`, and every algorithm reads
them through the box's initial geometry:
- `InlineSizeFromAspectRatio` and `BlockSizeFromAspectRatio`: lines 283–310.
- `ComputeTransferredMinMax{Inline,Block}Sizes`: lines 700–740.
- The automatic minimum and its preconditions: lines 850–871 and 687–689.
- `ComputeInitialBlockSizeForFragment`: lines 934–944.
- `CalculateInitialFragmentGeometry`: line 1748.
- `CalculateChildPercentageSize`: line 1819.

**The owner.** A module, `layout/engine/ratio.rs`, absorbs `sizing.rs`'s `Ratio`, `transfer` and
`width_without_content`, and `block.rs`'s `percent_height`. It is the only code that reads `aspect_ratio()`.

**Its four functions.** Each states the full precondition list of the rule it computes.

1. **`transfer(size, ratio, box_sizing)`.** It converts one axis to the other through the box that `box-sizing`
   names (Blink 283–310). It is the only arithmetic on a ratio.
2. **`transferred_min_max(axis, other_axis_min_max)`.** This is Blink 700–740: a positive min and a finite max of
   the other axis move across; the min wins over the max.
   - It applies only when the axis's own size is `auto` and the other axis is definite.
   - The result clamps the ratio-derived size of that axis. It never becomes the other axis's preferred size
     (#1103: `max-height: 20` limits the height and leaves the width at 60).
3. **`automatic_minimum(style, axis) -> Option<Floor>`.** This is Blink 850–871 and 687, as CSS Sizing 4
   §5.1 (`aspect-ratio-minimum`). It returns `Some` only when all of these hold:
   - the ratio applies, meaning the other axis is definite;
   - the axis's size is `auto`, or is a content or intrinsic keyword;
   - the axis's min is `auto` (F1);
   - the box is not a scroll container on that axis.
   The floor is the min-content size, then clamped by the max.
   Every context calls it: block, the root adapter, the flex item's own sizing, the grid item (#1102), and a flex or
   grid container with a ratio.
4. **`initial_block_size(input) -> Option<f32>`.** This is Blink 934–944 and 1748. It returns the box's block size
   before content: the ratio's size (after `transferred_min_max`, before the automatic minimum).
   - It is `None` when the parent marks the initial block size indefinite. That is the column flex item measure of
     D425.
   - The parent's fixed block size wins only when the parent imposes one: a stretched line cross size, or a column
     item's flexed main size (Blink `flex_layout_algorithm.cc:760-790`).
   - It is the percentage basis for the box's children, in every context (Blink 1819). The Codex finding:
     flex-start items, a wrap line and a max equal to the natural height impose nothing, so the basis stays 30 and
     the child is 15. #1104: a flex container with a ratio resolves its children's percentages against 30, not 75.

**Invariant and owner.**
- The ratio arithmetic and each rule's preconditions exist once, in `ratio.rs`. The layout engine owns it.
- Contexts pass inputs and read answers; they never compute a ratio.
- Check: a scan in `tools/check.sh` fails on `aspect_ratio()`, `maybe_apply_aspect_ratio` or `/ ratio`-style
  arithmetic in `layout/engine/` outside `ratio.rs`, with the Taffy fork's own call sites routed through it.

**The referee.** A Chrome golden matrix, measured once with `layout.mjs`, independent of the engine:
- Contexts: the root, a block, a flex row (stretch, flex-start, wrap, definite height), a flex column (auto,
  definite), and a grid item.
- The box as a leaf container and as a flex container.
- `min` on the ratio axis: `auto` or `0`. `max`: none, below or equal to the natural size.
- A percentage child, and no percentage child.

The matrix grows only from the CSS Sizing 4 §5 condition list, never from findings. A broken variant
(`automatic_minimum` without its min-auto precondition) must turn the matrix red.

**What it removes.**
- The per-context ratio code.
- `percent_height`.
- `indefinite_block_probe`'s special case, which becomes `initial_block_size`'s `None`.

**Cost.** One call per box with a ratio, and nothing for boxes without one. No hot-path change: the ratio branch is
already taken today.

**Relation to IMA.**
- `initial_block_size` is the input that IMA-KEYS projects as `reads_percent_block`.
- `automatic_minimum` is a measure-side rule, not part of the intrinsic pair. RATIO lands before IMA-INTRINSIC and
  needs no IMA change.

**Failure class.** Add class 58, "one spec rule computed per context, each with a subset of its preconditions".
- **The question:** for every rule that CSS states once and several algorithms apply, is it computed in one place,
  and does a golden matrix over the rule's conditions × the contexts that apply it pass?
- **The instances:** F1, the Codex finding, and 1102–1104.
- **When:** RATIO adds the class with its matrix. `docs/failure-classes.md` is claimed by SCROLL-OVERFLOW-RANGE
  today.

**Revisit when** a Chrome golden needs a context to treat a ratio in a way the four functions cannot express. Then
the module grows by a spec citation; the context gets no local rule.

### 9.1 The ratio contract, refined after RATIO r1 (2026-12-13; D433 the rules, D434 enforcement and Taffy paths; issue 1121 GRID-RATIO; supersedes §9's function sketch where they differ)

RATIO r1 failed both reviews:
- `docs/m10/review-ratio-r1-codex.md`: 5 IMPORTANT;
- `docs/m10/review-ratio-r1-claude.md`: 2 IMPORTANT.

Every mismatch with Chrome traces to a rule §9 left open. The rules below are Blink's, read from source, and they
are canonical for r2. Line numbers are in `third_party/blink/renderer/core/layout/`.

**L1. Limits transfer in one direction only.**
- A block-axis min or max may become an inline-axis limit
  (`length_utils.cc:700-720`, `ComputeTransferredMinMaxInlineSizes`; applied at `:788-797`).
- An inline limit never becomes a block-axis limit. The block axis is clamped only by its own min and max
  (`ComputeMinMaxBlockSizes`, `:671-698`).
- One tentative exception: a column flex item's content-based flex basis is clamped by the inline-to-block
  transferred limits (`flex/flex_layout_algorithm.cc:955-967`). That clamp never touches a final size.
- Fixes: Codex `absolute`, `inner_row` and `line`, and `wrap` (#1108 reopened through a source-axis max).

**L2. Transferred inline limits clamp only an automatic inline size that is not an explicit stretch.**
- They apply only when `width` is `auto` and the inline auto behaviour is not explicit stretch (`:788-790`). That
  covers:
  - fit-content and shrink-to-fit sizes;
  - an implicit stretch (block flow, a grid item under `normal`, an absolute box with both insets).
- They do not apply to:
  - a flex item's main-axis size, where Blink passes `TransferredSizesMode::kIgnore` (`flex_layout_algorithm.cc:1174-1181`);
  - a size the parent imposes by explicit stretch (`:790-796`). In flex, a stretch alignment over a definite cross
    size is explicit, and `normal` counts as stretch here (`flex_layout_algorithm.cc:788-796`). Fixes: Codex
    `column`, which becomes 400 × 20. A grid item under `normal` and an absolute box with both insets are implicit;
    Claude's grid and absolute rows, 40 × 20, show the clamp;
  - a styled width.
- **Item 7 is ruled: match Chrome, 100 × 20; no `better.tsv` row.** css-flexbox §4.5's clamp of the content size
  suggestion is not what any shipping engine we compare against does. Matching Chrome also keeps one rule instead
  of a flex special case.

**L3. A minimum wins over a transferred maximum.**
- The automatic minimum is capped only by the box's own max in that axis (`:687-689` block, `:782-784` inline).
- The own min, the automatic minimum, and a transferred min clamped by the own max all beat a transferred max
  (`:794-797`, then `max = max(max, min)` at `:804`).
- Fixes: Codex `reverse`. With width `auto`, height and max-height 30, and content 120 wide, the box is 120 × 30.

**L4. The block size is ratio-dependent by default.**
- Once the inline size is resolved, the auto block size is the ratio of that inline size (`BlockSizeFunc`,
  `:873-880`).
- It is then clamped by the box's own block min and max, with the automatic minimum (content, capped by the own
  max) when `automatic_minimum`'s preconditions hold.

**L5. The ratio applies as soon as the inline size is known, whatever set it.**
- Blink's test is `may_apply_aspect_ratio = inline_size != kIndefiniteSize` (`:829`). The inline size may be
  styled, imposed, stretched, or the fit-content of the box's intrinsic contributions. Fixes: Claude 1.
- The transfer runs the other way, inline from block, only when the block size is definite and the width is
  `auto`. The box's intrinsic inline contributions are then the transferred size, clamped by L1's limits
  (`block_node.cc:1145-1160`).
- `Ratio::find` no longer needs an axis known before content. `leaf.rs:250-261` becomes a call to the same rule,
  and is no longer a separate copy.

**L6. Limits are resolved against the containing block before any transfer.**
- Transfer happens in `ratio.rs`, at the box's own sizing, with the containing block from
  `LayoutInput::parent_size`.
- A style adapter never transfers or resolves a limit by itself.
- Fixes: Codex 2, Claude 2.

**L7. The initial block size (the children's percentage basis) is L4's value before content.**
- It is computed from the style, the resolved inline size and the containing block. A percentage height that does
  not resolve is treated as `auto`.
- No measured or final size replaces it. Only an imposed fixed block size replaces it: a column item's flexed main
  size, or a definite stretched cross size (`flex_layout_algorithm.cc:772-796`). It is indefinite in a column
  measure (D425).
- Fixes: Codex 3 `pct` (basis 30, child 15) and `fit` (inline 0, basis 0, child 0).

#### The paths Taffy runs

**The root.** The root adapter applies to every display, not only `Display::Block`.
- A root of any display has the viewport's inline size as an implicit stretch, clamped by L2.
- It then goes through L4 to L7. Fixes: Codex 4 (`root_flex` 60 × 75, `root_grid` 60 × 60).
- Taffy's `compute_root_layout` stretches only `is_block()` roots (`taffy/src/compute/mod.rs:214,246-255`). The
  adapter decides the root's size before Taffy runs.

**Absolute boxes.** Taffy's out-of-flow code sizes the box and stores its own clamp (`oof.rs:694-708,746-748`).
- The adapter is built with the containing block the caller hands Taffy: the `area` at `mod.rs:2198`, and the
  padding box at `:2830`.
- It hands Taffy only the L1 limits (block to inline), resolved under L6. It hands Taffy no ratio and no limit
  going inline to block.
- Taffy then sizes the inline axis, and the box's own sizing (`ratio.rs`) sizes the block axis.

**The general (Taffy) grid.**
- Taffy fixes the item's size before the item answers (`taffy-0.15.1/src/compute/grid/alignment.rs:345-375`).
- It resolves a percentage limit against the grid area, which only its track sizing knows (`grid_item.rs:335-363`).
- No adapter can reproduce that. So for general-grid items only, the adapter shows Taffy the ratio, exactly as
  before RATIO. This is the one exception to the single owner, and it keeps r1's `grid_pct` regression from
  landing.
- The rows Taffy's two-way transfer gets wrong are pre-existing. They go to issue GRID-RATIO: port the general
  grid's item sizing and alignment into `engine/grid.rs`, calling `ratio.rs`. They are kept as one ignored test
  named after that issue; they are not a waiver inside the matrix.

#### Enforcement by type

A regex scan cannot follow method references, aliases or renamed scalars (Codex 5, Claude's issue). The ratio is
therefore made unreachable instead.
- **Engine algorithms see no ratio.** They read styles through a view whose `CoreStyle::aspect_ratio` returns
  `None`. These are block, flex, grid, leaf and the root, absolute and grid adapters.
- **Only `ratio.rs` reaches the real ratio.** `ratio::of(node)` returns an opaque `Ratio`. Its scalar is a private
  field, and there is no getter, `Deref` or `Into<f32>`. Every conversion is a `ratio.rs` function.
- **Natural ratios too.** An image's natural ratio is built with `Ratio::natural(w, h)` and transferred by the same
  functions. That covers `layout/leaf.rs`, outside `engine/`.
- **Checks:**
  - a `compile_fail` doctest proves the scalar cannot be read;
  - the `check.sh` scan shrinks to one token rule: `aspect_ratio` anywhere under `crates/gui/src/layout/` outside
    `ratio.rs` and the general-grid adapter fails. A token catches method references and aliases.

#### The matrix (Chrome 145 goldens, generated from these factors)

The goldens are a covering array: every pair of factor values, and every triple of the first four factors. Codex's
1,104 rendered combinations are its seed.

1. **Context.**
   - Root: block, flex and grid displays.
   - A block child.
   - A flex row item: stretch, flex-start, wrap, definite height, auto height.
   - A flex column item: auto, definite, flex-start.
   - A grid item: the engine's path and the Taffy path, under `normal` and `start`.
   - An absolute box: both insets, one inset, auto width.
2. **Where the inline size comes from.**
   - A styled px or a styled percentage.
   - An implicit stretch, or an explicit stretch.
   - Content (shrink-to-fit or fit-content), or a keyword.
   - A definite block size, so the transfer runs inline from block.
3. **The box's own limits on each axis.**
   - None.
   - px below, equal to or above the transferred value.
   - A percentage, resolvable or not.
   - min `auto` or `0`.
4. **The content.**
   - Smaller than the transfer, or larger, in either axis.
   - A percentage child, or none.
5. **The box itself.**
   - A block container, a flex row container, a flex column container, a grid container.
   - A text leaf, an image leaf.
6. **`box-sizing`.** Content-box or border-box, with padding and border.
7. **Scrolling.** A scroll container or not.

The broken variants each matrix must catch:
- an inline-to-block transfer;
- a transferred max applied over the automatic minimum;
- a measured height used as the percentage basis;
- a transfer gated on an axis known before content.

The layout generator gains ratio edits: toggling the ratio, limits in px and in percentages, `min-height: 0`, and
the parent's context.
