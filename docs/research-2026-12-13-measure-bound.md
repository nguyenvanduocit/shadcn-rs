# Research 2026-12-13: the measure bound is a law of edges, not a count per node

Loop-breaking research under D422 ([process](process-loop-breaking.md)). Architect, fresh context. Docs only.
It covers ADR-0055 §5–6 (the per-node model `M(v) ≤ 2 + 2·e(v)`, D417, and the cap D421/D439), together with
#1085, #1110, #1127 and #1133.

## 0. Verdict

- **§5's model is the wrong invariant.** It predicts an emergent quantity, the number of distinct questions one
  node receives in a pass, from a list of "proposal-introducing" ancestor kinds. That is the error D417 diagnosed
  in D084–D397, moved from constants into a list. ADR-0055 named its own refutation: revisit condition 3
  ([ADR-0055:273](adr/0055-a-node-answers-three-questions-each-bounded-by-construction.md)) and
  [research-2026-12-12-layout-bridge-root.md §4.9 item 3](research-2026-12-12-layout-bridge-root.md). It fired.
  IMA-KEYS r1 found 9,132 over-bound occurrences, with 0 repeats, 0 unequal merges and 0 second layouts
  ([ima-keys-handoff.md, "Gate results"](m10/ima-keys-handoff.md)).
- **The guarantee is a property of how the count changes from parent to child.** We need bounded work, nothing
  exponential in depth, and constant marginal work per level. A node's questions are the image of its parent's
  questions under the parent's algorithm. So the invariant that delivers the guarantee bounds that image. We call
  it the **edge law**:
  - (E1) `W(c) ≤ W(P) + k_w(P)`
  - (E2) `Q(c) ≤ Q(P) + k_q(P)·W(P) + 1`

  Both are counted over distinct projected questions in one pass (§4). The constants come from a closed table
  with one entry per algorithm, each derived from that algorithm's schedule. Growth from one level to the next is
  additive, so work is polynomial at any depth, and exponential growth cannot be expressed.
- **#1127 and #1133** are the parent's legitimate multiplicity passing through. They are not missing sources.
  They close under the edge law, and IMA-EDGE's K0 run is the falsification test.
- **IMA-KEYS r1** is kept whole: the projection, the declared reads, no eviction within a pass, and K4. It may
  merge after its reviews, without D439's "0 over-bound nodes" clause.

## 1. Five whys and the system model

1. **Why do sweeps keep finding nodes over the bound?** Each wider sweep reaches shapes where a node gets a third
   distinct proposal that §5 does not name. Here are the cases:
   - seed 45: open, 98, 70 at inline 10;
   - seed 250: open, 50, 0.0002;
   - seed 25: 203, 100, 155;
   - tree 2000001: V(60), B(40,40), V(158).
2. **Why does the list not name them?** These proposals come from algorithms that are not on the list
   ([ima.rs:16-19](../crates/gui/tests/typed_layout/ima.rs); engine copy
   [reads.rs:197-216](../crates/gui/src/layout/engine/reads.rs)):
   - a typed stack forwards its parent's measure width and layout width;
   - a typed column shares out an `AtMost` height;
   - the measure question itself is definite;
   - a column-wrap traversal.

   Almost every container creates a block size somewhere:
   - typed fill and shrink ([typed.rs:1481-1511](../crates/gui/src/layout/engine/typed.rs));
   - a typed row passes its cross limit to a probe ([typed.rs:1259-1270](../crates/gui/src/layout/engine/typed.rs));
   - flex flexing and stretch ([flex.rs:1809-1875](../crates/gui/src/layout/engine/flex.rs));
   - grid rows, ratio transfer, percentage resolution and wrap lines.

   A list of "sources" can never be complete. It grows by one entry each time a sweep widens: the loop.
3. **Why is "2" not enough even when no source is involved?** The model's base assumes that a node's parent has
   one family of measures, which merges into one question, plus one layout. But a parent that is itself asked
   three times passes three proposals down. Seed 250's three typed columns, each forwarding its height, are this
   case. The count a node can receive depends on its parent's count. It is not a property of the node.
4. **Why did we write a per-node closed form?** For two good reasons:
   - ADR-0052 §3 needs a cap that bounds depth. Its review case, `2w` and `2w+1` at each of three levels, shows
     that a purely local "two per child" budget cannot do this
     ([0052:234-236](adr/0052-layout-is-one-public-protocol.md)).
   - ADR-0027's fence: a total hides one node asked many times.

   Both fences hold. The mistake is the jump from "the bound must not be local per run" to "the bound must be an
   absolute number per node". A bound relative to the parent's actual count is neither: it is not local per run,
   and it is not absolute.
5. **Why did review not catch it?** The model and the engine's `measure_bounds` were written to agree with each
   other. `generated_proposal_sources` asserts model == engine ([keys.rs:132-134](../crates/gui/tests/typed_layout/keys.rs)),
   and the model's `reads_block` follows the typed engine's own slot rules ([ima.rs:35-76](../crates/gui/tests/typed_layout/ima.rs)).
   That is class 11 again: a referee shaped like the engine. It also checks a prediction instead of the guarantee.

**System model.** Write `Q(v)` for the distinct projected questions node `v` runs in a pass, and `W(v)` for their
distinct inline proposals. Every question to `c` comes from one run of its parent `P`. So `Q(c) = ⋃_{r ∈ runs(P)} F_P(r, c)`,
where `F_P(r, c)` is what run `r` of the parent's algorithm asks `c`. There are three regimes:

| Regime | What each run of `P` asks `c` | Result |
| --- | --- | --- |
| Pass-through | one question that depends on `r`'s proposal, plus probes that do not | `Q(c) ≈ Q(P) + const`. Flat when projection collapses, as in typed chains (2 per node). |
| Creation | a definite size computed from content (stretch line, flexed main, ratio, share of `AtMost`) | adds a constant per edge. These are §5's "sources", and every algorithm has some. |
| Multiplication | two or more questions that each depend on `r`'s proposal (`2w`, `2w+1`) | `Q(c) = 2·Q(P)`: exponential in depth |

Only multiplication breaks the guarantee. Pass-through and creation are legitimate CSS. Chrome pays for them as
well (§2). A per-node count cannot separate the three regimes, because a node deep in a pass-through chain under
an ancestor asked three times looks the same as a multiplied node. An edge comparison separates them directly.

## 2. Peers: what each bounds, and where it breaks

| Peer | What it bounds | Scope | Where it breaks |
| --- | --- | --- | --- |
| **Blink LayoutNG** | Memory: an 8-way LRU of measure results and 8 min/max entries per box. Work is unbounded. | per box, across passes | Grid adds up to 6 measure entries in one pass. Nested flexboxes were quadratic and were patched case by case. |
| **Taffy** | Memory: 9 measure slots and 1 layout slot per node, round-robin. | per node, no notion of a pass | Exponential blowups were fixed by tuning slot counts three times |
| **Yoga** | Memory: 8 cached measurements, a ring buffer, plus 1 layout. | per node, per generation | A calibrated constant ("98% need fewer than 8") |
| **Flutter** | Layouts: 1 per node per frame by protocol (an equal-constraints early return). Intrinsics, dry layout and baselines: unbounded maps keyed by argument. | layout per frame; intrinsics per question kind | Documented O(N²); no cap |
| **Compose** | Measures: 1 per node per pass, by induction (the parent measures once, then measures each child once). Intrinsics are not cached. | per node per pass, for measure only | Nested intrinsics recompute; `canMultiMeasure` is an escape hatch |
| **Servo** | Memory: one cached layout per box, reusable at any block size when the result does not depend on block constraints, plus a remembered content block size at the default constraint. | per box | One entry, so a second input recomputes |

Citations:
- **Blink.**
  - The measure cache keeps 8 results: `references/chromium/third_party/blink/renderer/core/layout/measure_cache.h:21-33`.
    Its comment cites grid's 6 entries per pass, from `perf_tests/layout/grid-with-block-constraints-dependence.html`.
  - The min/max cache keeps 8 entries: `min_max_sizes_cache.h:26-33`, eviction at `:76`.
  - Measure passes freeze scrollbars "to avoid quadratic time complexity for deeply nested flexboxes":
    `block_node.cc:597-601`.
  - The important rule, at `flex/flex_layout_algorithm.cc`:
    - "Until we have a line cross-size, everything is a measure pass" (`:735-737`).
    - A column measure has an indefinite available block size and an indefinite percentage block size (`:797-810`).
    - A definite block size is set only from `main_axis_final_size` or `line_cross_size` (`:763-784`).
    - Line sizing lays the item out once at its flexed size, and that one result gives both the cross size and the
      baseline (`:1553-1609`, the baseline at `:1599-1609`).

    So each flex run asks each item one measure at an indefinite block size and one final layout.
  - A cached result is reused when its block size cannot change (`layout_utils.cc:79-111`). A cached layout
    request falls back to the measure slot (`layout_box_hot.cc:96-105`).
- **Taffy.**
  - `references/taffy/src/tree/cache.rs:10` (`CACHE_SIZE = 9`).
  - Lookup is a full key compare (`:271-298`). Store evicts round-robin with no pass boundary (`:301-352`), so
    a pass can evict its own answers.
  - `CHANGELOG.md:1206`: "upping the number of cache slots from 2 to 4 … fixing the exponential blowup".
    `:852`: exponential blowup with min and max sizes. `:1344`: exponential blowup with deep nesting.
- **Yoga.**
  - `references/yoga/yoga/node/LayoutResults.h:23-26` ("chosen based on empirical data: 98% of analyzed
    layouts require less than 8 entries").
  - The ring overwrite is at `yoga/algorithm/CalculateLayout.cpp:2988-3005`. The cache is reset per generation
    at `:2854-2865`.
  - Size-based reuse is at `yoga/algorithm/Cache.cpp:45-101`: an exact size that matches the old measured size,
    or a max-content answer that still fits.
- **Flutter.**
  - `references/flutter/packages/flutter/lib/src/rendering/box.dart:1120-1124` (memoize by
    `(dimension, argument)`) and `:1139-1160` (unbounded maps, cleared on relayout).
  - `:1647` ("can result in O(N^2) behavior").
  - `object.dart:2871`: the layout early return only on equal constraints, so a second set of constraints
    relays out.
  - `debug.dart:117` and `box.dart:2657`: `debugCheckIntrinsicSizes` re-checks intrinsics against a
    recomputation in tests.
- **Compose.** All under `references/androidx/compose/ui/ui/src/commonMain/kotlin/androidx/compose/ui/`:
  - `node/LayoutNodeLayoutDelegate.kt:403-407`: measuring a child twice is an error.
  - `node/MeasurePassDelegate.kt:493-512`: one `measurementConstraints` slot, and a remeasure is skipped when
    the constraints are equal.
  - `node/IntrinsicsPolicy.kt:29-53`: intrinsics call the policy on every query, with no cache.
  - `node/LayoutNode.kt:881-882`: `canMultiMeasure`.
- **Servo.** Under `references/servo/components/layout/`:
  - `layout_box_base.rs:44-67`: one `cached_layout_result`.
  - `layout_box_base.rs:453-470`: `applicable_for_block_size` passes when `!depends_on_block_constraints`.
  - `layout_box_base.rs:209-228` and `formatting_contexts.rs:529-570`: the remembered content block size under
    the default constraint.

**What the peers agree on, and the gap.**
- Every peer that owns CSS bounds memory per node, not work per pass. Each one patched its exponential and
  quadratic cases one at a time: Taffy three times, Blink's scrollbar freeze, Yoga's calibrated 8. Every bound
  that exists is a constant calibrated against observed use. That is the pattern this project already left
  behind (D417 R7).
- The only work bound by construction is Compose's 1 measure per node per pass. It holds because its protocol has
  no provisional measures: intrinsics are a separate, uncached channel. CSS needs provisional sizes, so that rule
  cannot carry over directly.
- Blink's flex comes closest to a structural rule. Each run asks a child one indefinite-block measure plus one
  final, definite question. It holds by algorithm design, not as a checked invariant, and grid breaks it (6 per
  pass).
- **The gap.** No peer states or checks an invariant that makes exponential growth impossible while admitting
  every legal CSS question. The edge law is that invariant. It formalises Blink's flex rule ("one
  proposal-dependent question per run") and Compose's induction ("a child's count follows from its parent's"),
  and adds a check at the moment a question is asked.

## 3. Mental models

- **First principles.** Work per pass is the sum over nodes of distinct runs. K3 makes repeats free, so only
  distinct questions cost. "Nothing exponential, constant marginal work per level" means the ratio `Q(c)/Q(P)`
  tends to 1, so per-level growth is additive. That is a statement about an edge. *Change:* bound the edge, not
  the node.
- **Inversion.** What makes an exponential chain impossible to express? A question that would make a child's
  count exceed its parent's by more than the parent algorithm's constants is refused at the moment it is asked.
  Doubling can then never get past depth 3. *Change:* the check runs at question time (debug assert, and ADR-0052's
  run-time cap), not as a sweep afterwards.
- **Chesterton's fence.** Three fences, and how the new rule keeps each:
  - ADR-0052 §3, "a local budget cannot bound depth" (the `2w`, `2w+1` case). Kept: the law is relative to the
    parent's actual count, and E1 catches that case at depth 3 (§4.3).
  - ADR-0027, "a total hides one node asked five times". Kept: the law is per node.
  - D417 R7, "derived constants". Kept: the constants are per algorithm, from its schedule.

  Totals and per-run budgets are rejected for these reasons. The named-source list is the one thing removed.
- **Theory of constraints.** The bottleneck is again the verification loop, not CPU:
  - `layout_bench` is 145,005 misses with instructions down 0.6% in r1;
  - each sweep turns up legal cases as findings.

  Under the edge law, inherited multiplicity cannot trip the gate, and a real violation is reported at one edge,
  in one run, with the algorithm and the call site.
- **Single source of truth.** The constants live in one table keyed by algorithm. The engine's copy and the
  referee's copy are written independently, and the generator compares them. A user layout (ADR-0052 `Solver`)
  declares its own constants, which replaces the "user layout that declares more than one measure" source.
- **Separation of concerns.** §5 folded two questions into one number:
  - "is growth multiplicative?", a correctness property that holds by construction;
  - "is marginal work constant on this chain?", a workload property judged by R5.

  *Change:* E1 and E2 answer the first, R5 answers the second, and neither stands in for the other.
- **Second-order effects.**
  - Boxes: no change. The law refuses nothing that built-in algorithms ask once the table is right.
  - Hot path: a pass id and two `u16` counters per node, and one compare per question (performance-dx-lead,
    D092 family).
  - DX: a user layout states its schedule as two small numbers.
  - The `2 + 2·e(v)` code (`ima::bounds`, `reads.rs` `measure_bounds`, `proposals`) and D439's per-axis clause
    are deleted.
- **Independent oracle.** The referee counts from the pass-scoped `Trace` (R1) and reads constants from a table
  keyed by the generator's own `Desc` kinds (R2). It never imports engine modules. Counting projected keys trusts
  the projection in one direction only:
  - a wrong merge is caught by R3, which compares fresh subtree answers;
  - a needless split only raises counts, which is the safe direction.

## 4. The design

### 4.1 Counts

For each pass, node `v`:
- `Q(v)` is the number of distinct runs of `v` that can ask a child a `Measure` or a `Layout`. That covers its
  `Measure` and `Layout` runs, and its declared-exception `Intrinsic` runs: the column-wrap traversal, and a box
  asked at its own definite block size, which only matters if it lays out. They are counted in the pass store, so
  a hit is not a run.
- `W(v)` is the number of distinct projected inline components among those questions.
- `Intrinsic` runs keep ADR-0055 §1's own bound: 1, plus 1 per distinct own definite block size. Their bound is
  checked as it is now.

### 4.2 The law (replaces §5's structural model and §6's cap)

For every pass, parent `P` and child `c` (in flow, out of flow or overlay):

- **E1.** `W(c) ≤ W(P) + k_w(alg P)`
- **E2.** `Q(c) ≤ Q(P) + k_q(alg P) · W(P) + 1`

**`k_w`** is the number of inline values the algorithm can ask a child that do not vary with its own inline
proposal:
- the child's `Exact(min)` and `Exact(max)` keyword resolutions;
- a clamp of the child's own basis;
- a fixed slot.

**`k_q`** is the number of questions per own inline size that do not vary with its own block proposal: the probes
at an indefinite block size, such as typed `first` at `Unbounded` ([typed.rs:1408-1424](../crates/gui/src/layout/engine/typed.rs))
and the flex basis probe.

**The `+1`** is the `Layout` run's extra dependent question (the one `Layout`, next to a baseline or ratio
measure in the same run).

**Every other question in a run must be the run's single proposal-dependent question.**

**The table** has one row per algorithm: typed row, column and stack; block; inline; flex row, column and wrap;
grid; leaf; user layout (declared). Each value cites the code path and the spec step that produce it. A value is
never set from an observed maximum (R7).

### 4.3 What it guarantees, and what it does not

- **Nothing exponential, by construction.** E1 makes `W` grow by at most `k_w` per level, and E2 makes `Q` grow
  by at most `k_q·W + 1`. So `Q` at depth `d` is `O(d²)` in the worst case the law admits, and constant where
  projection collapses a chain. That covers typed chains, and #1085 and #1110 after K1 and K2.
- **The two doubling cases fault at depth 3:**
  - ADR-0052's review case, `2w` and `2w+1` per run, fails E1: `W` goes 1, 2, 4, and with `k_w ≤ 1`,
    `4 > 2 + 1`.
  - Its block-axis twin, `h` and `h+1` per run at one width, fails E2: `Q` goes 1, 2, 4, 8, and with `k_q ≤ 1`,
    `8 > 4 + 1 + 1`.
- **Constant marginal work per level is judged by R5,** on chain shapes, as D420 says. The law admits additive
  growth on purpose: creation by legal CSS is additive, and Chrome pays for it too. R5 is extended to every pair
  of container kinds the generator makes (§5). A chain with a positive slope is an architect finding, with the
  edge where it grows.
- **The law does not judge whether a distinct question was necessary.** Projection and R3 judge that (K1, K2,
  class 62).

### 4.4 Where it runs

1. **Engine, at question time** (test feature and debug builds). `View::child_layout` keeps `Q`, `W` and a pass
   id per node.
   - The check is valid online. Each of `c`'s questions comes from a run of `P` that has already started, so
     both inequalities hold at every moment of a pass that obeys the law.
   - A violation faults with the parent's algorithm, the call site, and both nodes' question lists.
2. **ADR-0052 §3's run-time cap** is the same check in release. A question past it is refused with the fault
   answer (class 50), as ADR-0052 already specifies.
   - It replaces D421's `2 + 2·e(v)` and D095's maxima, and it needs no `e(v)` computed at settle.
   - Cost: a pass id and two `u16` counters per node, and one compare per question, within performance-dx-lead's
     budget. Built-in algorithms never reach it, because §4.2's table is correct by derivation.
3. **The referee** (tests) recomputes `Q` and `W` from the `Trace` and checks E1 and E2 on every generated tree,
   edit and schedule, plain and cold, with its own table.

### 4.5 Expected engine changes (predictions, verified in IMA-EDGE K0)

- **The flex row's baseline question.** It asks a second definite-block question at the item's hypothetical
  height ([flex.rs:1942-1995](../crates/gui/src/layout/engine/flex.rs)), after the hypothetical-cross probe
  ([flex.rs:1809-1875](../crates/gui/src/layout/engine/flex.rs)).
  - Since D402 every answer carries baselines, so Blink's rule applies: the line-sizing answer gives the baseline
    (`flex_layout_algorithm.cc:1599-1609`).
  - The probe becomes a `Both` question at an indefinite block size, and the separate baseline question goes.
  - If K0 shows it as an E2 violation, this is the fix.
- **Typed.** `across`, `last` and the baseline re-ask ([typed.rs:1526-1541, 1589-1628](../crates/gui/src/layout/engine/typed.rs))
  look like one dependent question per run each. K0 confirms.
- **Grid.** CSS Grid §12.1's re-resolution goes through `Intrinsic` at the row size (ADR-0055 §4). So a grid
  run asks a `Measure` at the resolved column width, which is a probe per inline size, plus one final question.

## 5. Referee, gate and broken variants

- **The edge referee** checks E1 and E2 on 674 seeds × 24 edits × 4 schedules, plain and with `GUI_COLD_CHECK=1`.
  - It reports the parent's algorithm, both question lists, and the inequality that failed.
  - It runs first as a report (K0). It becomes a gate only after K0 shows 0 violations, or after every violation
    is fixed in the algorithm.
- **Broken variants.** Each must go red (R4):
  1. A test layout that measures each child at `2w` and `2w+1` (ADR-0052's generator case, depths 1–5). E1
     faults at depth 3, both in the engine and in the referee.
  2. A test layout that asks `h` and `h+1` at one width. E2 faults at depth 3.
  3. A table perturbation: `k_q(typed column) = 0`. Generated trees must fail. This shows the law is tight
     enough to bite on real trees, not vacuous.
  4. R5's existing variant, one extra question per node per 16 levels, must still be caught by R5.
- **R5, extended.** `generated_chains` ([keys.rs:219-265](../crates/gui/tests/typed_layout/keys.rs)) gains every
  ordered pair of container kinds the generator makes:
  - typed row, column and stack;
  - flex row and column;
  - row-wrap and column-wrap;
  - grid and fr-grid;
  - a ratio box;
  - a baseline row;
  - a percentage-height child.

  Each runs at depths 8, 16, 32 and 64 on four schedules, judged by marginal slope.
- **Kept unchanged:**
  - R3: fresh-subtree answers, 0 unequal merges;
  - one layout per node per pass;
  - no repeat, with a debug fault on a duplicate projected insert;
  - the cold rebuild and G4;
  - the `layout_bench` misses ratchet;
  - the Chrome goldens.
- **Referee lesson.**
  - The model's `reads_block` and source list mirrored the typed engine's slot rules, and the test asserted
    model == engine. A referee may compare a *derived bound* with the engine only when it checks the guarantee
    itself. Here that is "the child's growth is additive", read from raw trace counts.
  - The table is a referee input, so it is pinned by golden trees: a three-level chain per algorithm with
    hand-computed `Q` and `W`.

## 6. Per issue

| Issue | Ruling |
| --- | --- |
| #1085 | Fixed (K1, K2), settled. Under this design it belongs to R5, which judges marginal growth on chains. The edge law is not meant to catch additive growth. |
| #1110 | Fixed (K1, K2), settled. Same as #1085. |
| #1127 | Re-homed to IMA-EDGE. Prediction: seed 2000001's V(60), B(40,40), V(158) and seed 3000000's three heights are the parent's runs passing through. E1 and E2 hold. Closed when K0 shows them within the law with R3 exact. |
| #1133 | Re-homed to IMA-EDGE. Same prediction for seeds 45, 250 and 25 and the 87 initial-schedule nodes. A violation found is a multiplication at one named edge, fixed in that algorithm (§4.5), never by adding a source. |
| #1098 | ADR-0052 §3's cap text becomes E1 and E2 (§4.4 item 2). |

## 7. IMA-KEYS r1's work

| Part | Ruling | Why |
| --- | --- | --- |
| K1: `Key::project`, compared by `==` | Keep | Projection is how chains collapse. With it, "distinct" means distinct work, and the law's counts are exact. |
| K2: declared reads, with the debug fault on an undeclared read | Keep | Soundness of the merge, judged by R3. Reads decide where a chain resets. |
| K3: no eviction within a pass, with a trim at invalidation | Keep | This is candidate 3's premise: repeats cost nothing, so only distinct questions count. |
| K4: `flex_item::content_main_size` | Keep | Independent of the bound. |
| `reads.rs` `measure_bounds` and `proposals`, `ima::bounds`, `generated_proposal_sources`' model == engine assertion, D439's `e(v)`-per-read-axis clause | Drop, in IMA-EDGE | Replaced by the edge law. They are test and debug only, and can be left in place for the merge. |
| D439 acceptance "0 over-bound nodes" | Withdrawn | It judged against the wrong invariant. The other acceptance items stand: 0 repeats, 0 unequal merges, R5 slopes, the bench, class 62 red first. |

**Merge.** IMA-KEYS r1 may merge as is, once its Codex and Claude reviews pass against D439 without the
withdrawn clause. #1127 and #1133 are re-homed to IMA-EDGE with this note as the checkable reason. IMA-EDGE
starts after the merge (one writer, D340).

## 8. Alternatives considered

1. **Extend the source list** (keep 2 + 2·e). Rejected: this is the loop. The list grows with every sweep, and
   "2" is wrong whenever the parent has three runs.
2. **A total-work bound per tree.** Rejected: it fails ADR-0027's fence (a total hides one node asked many
   times), and its constant would be calibrated.
3. **A per-run local budget only.** Rejected by ADR-0052's own case: `2w` and `2w+1` obey "two per child" at
   every level and reach 8 at the leaf.
4. **Blink's protocol rule only** (provisional questions at an indefinite block size, one final per run, by API).
   This is the right shape for built-in algorithms, and §4.5 applies it where K0 finds a violation. On its own it
   is unchecked, does not cover user layouts or inline-axis doubling, and grid needs more. The edge law is the
   checked form of it.
5. **The edge law** (candidate 3 in the brief: every distinct question cached for the pass, with the distinct
   questions bounded by the parent algorithm's question set, made relative and checkable). Chosen.

## 9. Evidence that would prove this wrong

1. K0 finds an E1 or E2 violation whose questions Chrome also asks, as distinct layouts at that edge, for a legal
   CSS step that needs two proposal-dependent questions per run. Then that algorithm's row gains a spec-cited
   term. If that term multiplies, the step must move to `Intrinsic` or to an indefinite-block probe, which is
   what ADR-0055 §1 did for grid §12.1.
2. R5 shows a positive marginal slope on a generated chain where every extra question has a distinct cold answer.
   Then CSS asks for growing work there. Report it with the edge list and a Chrome comparison, before any constant
   is considered.
3. performance-dx-lead finds the per-question counter over its release budget.

## 10. ADR amendment proposal (ADR-0055 §5 and §6, and ADR-0052 §3)

To apply once the decision row is recorded:

- **§5, "The structural model".** Replace the whole bullet with "The edge law". Text:
  - "For every pass, parent `P` and child `c`: `W(c) ≤ W(P) + k_w(P)` and `Q(c) ≤ Q(P) + k_q(P)·W(P) + 1`.
  - `Q` counts distinct runs that may ask a child a `Measure` or a `Layout`; `W` counts their distinct inline
    proposals.
  - `k_w` and `k_q` come from one table per algorithm, each value cited to its schedule and spec step.
  - A violation is an architect finding at that edge.
  - Constant marginal work is judged by the complexity referee."
- **§6.** Replace "`2 + 2·e(v)` measures" with "the edge law, checked when a question is asked". Delete "computed
  at settle" and "compares it with the referee's `e(v)`".
- **Revisit 3.** Replace with: "A generated edge violates the law with Chrome asking the same distinct questions
  (research-2026-12-13-measure-bound §9)."
- **ADR-0052 §3.** Replace the D095 maxima bullet and D421's text with the edge law and its release counter.
  Keep "repeats are free", the refused question's fault answer and class 50.
