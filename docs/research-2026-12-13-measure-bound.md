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

> §10 is superseded by §11 (D442). Do not apply it.

## 11. K0 result: no count law is sound here; the guarantee is checked as growth (D442, supersedes §4–§6 and §10)

### 11.1 What K0 showed

Evidence: `docs/m10/ima-edge-k0.tsv`, with 1,026 distinct violating edges, and the
[Chrome control](../crates/gui/tests/typed_layout/edge_chrome.html). The TSV shows three separate failures of the
law's shape:

1. **Transfer from block size to inline size**
   ([ima-edge-handoff.md "K0 stop"](m10/ima-edge-handoff.md)).
   - A flex row asked at one width asks its column-wrap item for two different widths:
     - 80 from V(160, open);
     - 100 from L(160, 70).
   - The width the item gets is a function of the row's *block* proposal, through Flexbox §9.9.2's new lines for
     the item's max-content cross size.
   - Chrome 145 gives the same four geometries.
   - E1 assumed that a child's widths depend only on its parent's widths. CSS breaks that wherever block size
     transfers to inline size: column-wrap, ratio boxes, and every box that depends on its block size.
   - Counting W per parent run instead of per parent width does not repair this. It turns E1 into
     `W(c) ≤ k·Q(P)`, which is multiplicative and therefore bounds nothing.
2. **Questions with no parent run.** In 739 rows, all of them live, the parent has `(W,Q) = (0,0)` and the child's
   questions are `root→…`. Incremental layout asks a dirty child again from its kept input while its parent stays
   clean. That is the cache's re-check (`NodeCache::take_check`) and the relayout root. So in our engine, "every
   question to `c` comes from a run of `P` in this pass" is false. The count can be re-attributed. That would be a
   third patch, and it would not fix item 3.
3. **Per-edge multiplication is common and harmless.** In the other 287 rows the edge ratio `Q(c)/Q(P)` averages
   2.55 and reaches 6.0. Examples: typed column → column `(1,2)→(2,5)`, row-wrap → row-wrap, grid → column-wrap.
   Yet R3 is exact, and the chain slopes for #1085, #1110 and K0's chain shapes are 0. The extra questions
   collapse one level down, because the grandchild does not read the input they differ in.

### 11.2 Why counting cannot be made sound (the plain answer to "patch or stop")

Whether a multiplying edge is harmful depends on whether the multiplication *compounds*. It compounds only if the
descendants keep reading the inputs that differ. That is an emergent property of the subtree: what it reads,
after projection, all the way down. So any local law, per node (§5) or per edge (D440), forces a choice:

- it is tight enough to reject 2× at one edge, and then it rejects legal, non-compounding CSS (items 1 and 3); or
- it is loose enough to accept that, and then it accepts an exponential chain of the same edges.

No choice of `W`, `k_w` or `k_q` escapes this, because the bit that decides it is not at the edge. This is the
third form of one error: D084–D397 predicted counts, §5 predicted sources, and D440 predicted edges. **Stop
predicting counts.**

The answers to the coordinator's questions:
1. E1 is wrong in shape, not only in what `W` counts.
2. No count revision keeps both acceptance of legal CSS and additive growth.
3. E2 is withdrawn as well. It fails in item 3's rows, and in item 2's rows whenever a root question has no parent
   run.

### 11.3 What gives the guarantee instead

The guarantee is three things: no exponential growth in depth, constant marginal work per level, and bounded total
work. Check the guarantee itself, in three layers.

1. **By construction (unchanged).**
   - One layout per node per pass.
   - No repeated question in a pass, and no eviction within a pass: K1 and K3.
   - `IntrinsicCx` cannot ask `Measure` or `Layout`.
   - The bound on `Intrinsic` runs from ADR-0055 §1.
   - R3 is exact.

   These remove M1–M3, the multipliers that are bugs.
2. **Growth, measured directly: R5 becomes the gate for built-in algorithms.**
   - **Chain pairs.** Keep every ordered pair of container kinds, at depths 8, 16, 32 and 64.
   - **New: seeded deep random chains.** A seeded generator draws a sequence of container kinds and slot or style
     edits of length 64. The referee lays out its prefixes at depths 8, 16, 32 and 64 on four schedules, plain
     and cold, and judges per-node work against depth by least-squares slope. The slope must be ≤ 0 within
     resolution. This covers compounding patterns of any period, which pairs alone miss.
   - **Broken variants:**
     - a built-in algorithm (a `TraceVariant`) that asks `h` and `h+1` per run must be caught by depth 16;
     - so must its `2w`/`2w+1` twin;
     - D420's "+1 per 16 levels" variant must still be caught.
   - **A positive slope is an architect finding.** It comes with K0's per-edge report of where the questions
     multiply, and a Chrome comparison. It is never answered with a constant.
3. **The run-time cap (ADR-0052 §3) applies only to user code, and uses Compose's rule.**
   - A user layout run may ask each child for at most one `Measure` and one `Layout`, plus any number of reads of
     the `Intrinsic` pair, which ask the child nothing more than the pair. The rule comes from
     `LayoutNodeLayoutDelegate.kt:403-407` (Compose).
   - A second `Measure` to one child in one run is refused with the fault answer (class 50).
   - The rule is local, costs a per-run bitset and no pass counters, and ADR-0052's `2w`/`2w+1` case faults at
     depth 1.
   - Through user edges, growth is additive by construction: a child's measures are at most its parent's runs,
     plus one layout.
   - Built-in CSS and typed algorithms are never refused. They are trusted code, verified by layer 2. Refusing
     them would produce wrong boxes, which is the D397/D421 lesson.
   - This replaces D421's cap and #1098's text. It changes ADR-0052's `Solver` API (one measure per child per
     run), so it needs a consult with performance-dx-lead (api-dx is a joint area).

**ADR-0027's fence** ("a total hides one node asked five times") is now held by these: no repeats, the
`layout_bench` misses ratchet, and K0's per-node and per-edge report, which stays as a diagnostic. It is no longer
a gate on a predicted number.

### 11.4 Checked against the K0 table

- **Legal rows accepted.** All 1,026 rows: no layer-1 property fails in them (R3 exact, 0 repeats, 0 second
  layouts per K0), and the rows are not gated on counts. The Chrome control's four geometries are unchanged.
- **Multiplicative variants rejected:**
  - as user layouts, `2w`/`2w+1` and `h`/`h+1` fault at depth 1 (layer 3);
  - as broken built-in algorithms, R5 catches them on deep chains (layer 2). An `h`/`h+1` variant gives 2^d work
    at a node at depth d, which slope fitting separates from flat by depth 8.
- **Not covered: a compounding built-in pattern that the seeded chains never generate.** This is the stated
  residual risk. The chain generator, like every engine-area generator, grows when review finds a hole.

### 11.5 What happens to IMA-KEYS, IMA-EDGE, #1127 and #1133

- **IMA-KEYS r1.** Unchanged ruling: it merges after its reviews.
- **IMA-EDGE is re-scoped:**
  - K0's counters and edge report stay, as a diagnostic.
  - K1 (fixing violations in algorithms) is dropped. The flex-row baseline change becomes a performance-only
    proposal to performance-dx-lead.
  - K2 becomes the seeded deep-chain R5 and its variants, plus the Compose rule for user layouts.
  - K3 still deletes the `e(v)` model code.
- **#1127 and #1133** are resolved as legal CSS:
  - R3 is exact, and the Chrome control agrees;
  - they close once the seeded deep-chain R5 passes over the seeds they name.
- **Revisit when:**
  - a seeded deep chain shows a positive slope that Chrome does not show;
  - a shipped user layout needs two measures of one child in one run;
  - `layout_bench` misses rise.

## 12. K1 result: the R5 slope compared trees in different regimes (D444, amends §11.3 layer 2)

Evidence:
- [ima-edge-handoff.md "r1 after K0"](m10/ima-edge-handoff.md);
- `docs/m10/ima-edge-r5.tsv`, which has every main edge of the 8 trees;
- `crates/gui/tests/typed_layout/depth_chrome.html`;
- issue #1137.

### 12.1 Typed row over column-wrap: an artifact of regime, not compounding

Requests to each main child by level, from the TSV:

| Depth | Per-level child requests |
| --- | --- |
| 8, 16 | 3, 12, then (6, 24) repeated to the bottom |
| 32, 64 | 3, 12, 8, 32, then (9, 36) repeated to the bottom, identical in both trees |

- **Each regime is flat.** Inside a tree the per-level cost is a constant period at every level. Nothing grows
  with the distance from the root, and nothing grows with the depth below.
- **The trees flip regime as a whole.** The 400 px totals are exactly the 1,024 px control at depths 8 and 16
  (202, 434), and exactly the 80 px control at 32 and 64 (1,308, 2,684). Once the root's natural width passes
  400, every level runs the constrained pattern.
- **The marginal cost per interval** is 14.5 (both trees free), then 27.3 (the jump), then 21.5 (both
  constrained). 14.5 and 21.5 are the two controls' marginal costs.
- **Conclusion.** Fitting one line across 8/16/32/64 compared trees that run different algorithms' branches
  (wrap with lines, or without). The positive slope measured the regime switch, not growth. This is not
  compounding, and no algorithm fix applies at this edge.

### 12.2 Seed 0: not a regime artifact, and not decided by this data

- The 1,024 px control rises too, with marginal slope +0.196. So the width limit does not explain it.
- **Shared prefixes are identical at every depth.** Levels 0–31 have the same counts in the 32-deep and the
  64-deep tree. Nothing below a node changes its work.
- **Later levels cost more.** The mean child requests per 16 levels are 8.9, 11.2, 12.2 and 16.4. The mean child
  `Q` is 3.06, 3.31, 3.50 and 4.94. Same-kind levels cost more in the second half: flex column 10 → 17.3, flex row
  11.7 → 25, baseline 11.7 → 26, typed row 4.5 → 11.
- **The samples are too small to decide.** That is 1–3 levels per kind, and a random chain changes its mix of
  kinds with depth. The prefix slope confounds composition (later draws happen to be costlier kinds) with
  accumulation (the same kind costs more because more multiplying ancestors sit above it).
- **What decides it** is the like-with-like rule below, which repeats one block. If seed 0's block fails it, the
  growth is real: an architect finding at the edges where the block's `Q` rises (K0's report), fixed in that
  algorithm.

### 12.3 The R5 rule (replaces §11.3 layer 2's prefix slope)

**Judge one deep tree, block against block, never prefix trees against each other.**

- **Chain shape.** One warm-up block, then R = 4 repetitions of a block of 16 levels, then the bottom word.
  - For an ordered pair, the block is the pair repeated to 16 levels.
  - For a seed, the block is the first 16 levels the generator draws.
  - The repetitions are identical in kinds, slots and styles.
- **Pinned regimes.** Each chain is laid out under two outer width limits, on four schedules, plain and with
  `GUI_COLD_CHECK=1`:
  - available width `MaxContent`, where no level is width-constrained;
  - available width 0, where every level is.

  A middle limit (400 px) can put a regime boundary inside one tree. It is reported, never gated.
- **Measure.** `work(r)` is the number of observer requests, hits included, to the nodes of repetition r.
  The counts are deterministic integers.
- **Gate.** `work(r+1) ≤ work(r)` for every interior r (r = 2 … R−1). This compares the block with itself at a
  greater distance from the root.
  - Repetition 1 is excluded because of the root boundary, and the bottom word because of the leaf boundary.
  - There is no fitted slope and no tolerance.
- **Why it fails real compounding and passes regimes:**
  - Additive accumulation of `b` per level adds `16·16·b` to every next block.
  - Doubling multiplies it.
  - A regime is constant per block under a pinned limit.

  Row → column-wrap passes in both regimes: its blocks are (6, 24)×8 and (9, 36)×8, equal block after block.
- **Broken variants that must fail the gate.** Each must fail in both regimes:
  - D420's "+1 question per node per 16 levels". It adds 16 requests to each next block, so `work(3) > work(2)`.
  - `trace::branch`, the built-in `h`/`h+1` and `2w`/`2w+1` per run.
  - New: **"+1 per ancestor of its kind"**. A built-in variant asks one extra question for each ancestor of the
    same kind. It is the linear accumulation that seed 0 might show, and it is the case a prefix fit could hide
    behind composition.
- **Chrome control.** The pair's 244 boxes stay a golden. For seed 0, issue #1139 decides whether the level-13
  divergence is an engine bug or the translation of typed stacks.

### 12.4 Seed 0's Chrome divergence (§12.2, issue #1139)

- Depths 8 and 16 match box for box. At depths 32 and 64 the first difference is the block at level 13 under an fr
  grid: 152 in gui, 124 in Chrome. Level 13 exists in the 16-deep tree, where it matched. So the subtree added
  below it changes its width, through grid track sizing and the subtree's min-content contribution.
- The translation renders a typed stack's matching children as absolute boxes. Those contribute nothing to a CSS
  intrinsic size, and the grid's tracks read intrinsic sizes. So the control cannot separate an engine bug from
  a translation limit.
- **Ruling.** Not yet a correctness bug, and not dismissed. #1139 cuts the subtree under the level-13 fr grid into
  a fixture with no typed stack, and compares gui with Chrome 145. Any box that still differs is filed as a layout
  correctness bug with its Chrome golden.

### 12.5 Why this is not a fourth count rule

§11 stopped predicting counts. §12 keeps that. It checks growth, the guarantee itself, but holds everything else
equal: the same tree, the same block and the same regime. The two defects were in the comparison, not in what is
measured:
- comparing trees in different regimes;
- comparing levels of different kinds.

**Revisit when:**
- an interior block grows under a pinned limit;
- a compounding pattern turns out to need a period longer than 16;
- #1139 finds an engine bug.

## 13. K1b: an eager baseline creates one height per level (D445)

- **#1140.** The cause is a measure at open height that asks its first or stretched child at the stretched line
  height *only to read a baseline* (`row.rs:1297-1311`; `typed.rs:1609-1628`). No ancestor reads that baseline.
  Each level creates a new definite height, the percentage chain carries it down (20, 10, 5, …), and every node
  reads its block size, so nothing collapses. A node gets about d/2 heights, and the total is quadratic. This is
  M2 (information only a final size gives) in a new form: D402 removed the layout, and this removes the
  unrequested question. **Rule:** a baseline is on demand. A `Measure` question carries a "wants baselines" bit,
  set by a baseline-aligning parent, or along the baseline path of a parent that was itself asked for one. When
  the bit is clear the answer has no baselines and the algorithm asks no baseline-only question. Peers do the
  same: Yoga `Baseline.cpp:61-76`, Flutter `box.dart:1077-1097`, Blink `flex_layout_algorithm.cc:1599-1609`.
- **#1141.** A different cause: the leaf boundary reaches the last repetition. Under `MaxContent` the available
  width is the natural width, which grows with remaining depth. The block next to the word is the only one that
  changes, and it moves in opposite directions in the two regimes. **Rule:** 6 repetitions, with blocks 0–1 as the
  root buffer, 5 as the leaf buffer, and 2–4 gated.
- Details and acceptance: `docs/m10/ima-edge-brief.md` "K1b corrections".

## 14. K1c: forwarding is not reading; the sweep is run to completion (D446)

- **#1142.** Containers recorded `LIMIT` when they read the whole available size up front only to forward it
  (`flex.rs:438`, `:1799-1846`, `row.rs:1095-1110`). Each wrapping row's layout added a new limit (980, 960, …),
  every node keyed it, and all of them answered 660. This is the D441/D445 family: an input no reader consumes.
  **Rule:** a container reads the available height only when its own arithmetic consumes it, or when a child that
  received it recorded the read. Blink, `layout_utils.cc:66-77`.
- **#1143.** Two content heights coincide (158/158) at one remaining depth and differ (112/126) at another. The
  result is one step, then flat. It is a referee artifact of the same kind as #1141. **Rule:** 8 repetitions,
  blocks 2–6 gated, and a failure needs at least 2 rising transitions. A single step is a diagnostic.
- **Standing rule.** The engineer runs both sweeps to completion, clusters the failures by first differing
  request, fixes the clusters that existing rules cover, and escalates contract changes and new referee artifacts
  in one batch. Details: `docs/m10/ima-edge-brief.md` "K1c corrections".

## 15. #1145: a layout length has no domain, so it gets Blink's extent (D447)

Loop-breaking research under D422 by a fresh architect. Docs only, with no source edit and no test run. Evidence:
[handoff "r1 after D446"](m10/ima-edge-handoff.md), `docs/m10/ima-edge-d446.tsv` (rows 2–70 hold every growing step,
and 74–80 the Chrome controls) and issue #1145.

**Verdict in one line.** The engine is wrong, not the gate. A layout length has no numeric domain, so a legal
chain carries f32 numbers that are not geometry: 6e25 px, and at about 156 levels infinity. Bound every length
that crosses a node boundary to Blink's extent, ±2^25 px. R5 stays as D446 left it, so this is not a fourth
rewrite.

### 15.1 Five whys and the system model

1. **Why do seven pinned cases rise twice?** In one or two levels of a gated block, a node is asked at two widths
   that differ by one f32 step, for example 6.030343e25 and 6.0303426e25. Each width starts its own runs below.
2. **Why are there two widths?** Two arithmetic paths compute the same quantity.
   - The column-wrap intrinsic probe asks the child at its own max-content contribution, `widest + inset`
     (`intrinsic.rs:695-703`).
   - The parent grid's layout divides its own width among its fr tracks (`grid.rs:809-841`, `:899-908`).
   - In exact arithmetic the two values are equal. In f32 they agree or differ depending on magnitude.
3. **Why only in these cases?** f32 holds every integer pixel only below 2^24 (16,777,216 px).
   - The 41 growing combinations in the TSV fall into two groups.
   - **Large values.** In the gates, seeds 8 and 1000045 and both pair orders. In the singles, seeds 66, 169, 212,
     252, 266, 276, 298, 1000051, 1000104, 1000121 and 2000049. The largest length in their differing requests is
     between 2.9e7 and 6.7e24, and it is above 2^24 for every one of them. These are splits of this kind.
   - **Small values.** Seeds 41, 68, 166, 263, 1000030, 1000033, 1000098, 4000020, 4000028 and 4000032. Every length
     in their requests is below 1.3e5. Each rises once and stays at the new count: an exact coincidence of the #1143
     kind.
4. **Why does geometry reach 6e25 px?** Repeated 1fr/2fr grids over column-wrap multiply the max-content width by
   about 1.73 per level on average: 9.6e31 px at the root after 128 levels.
   - Nothing bounds a length. Taffy, which our algorithms follow step for step, has no domain either.
   - At about 156 levels, the same chain passes f32's maximum (3.4e38) and becomes infinite. A free space of
     `inf − inf` is then NaN, and so is every box below it.
5. **Why is there no bound?** We inherited Taffy's f32 and never stated what numbers a layout length may hold.
   Every engine that ships CSS at scale states it (§15.3). Chrome's limit is 2^25 px. Beyond it our numbers carry
   no geometry: one f32 step at 1e25 is 1e18 px.

**System model.** R5 assumes that a repeated block runs in a repeated context. Geometry that grows with the
remaining depth breaks that assumption in two ways:
- **Regime.** Some levels are width-constrained and some are not. D444 fixed this by pinning the outer width.
- **Arithmetic.** Whether two paths agree in f32 depends on magnitude, and the engine lets magnitude grow without
  limit, so the gated blocks run at magnitudes up to 3^16 apart.

The structural cause is the missing domain. #1141, #1143 and #1145 are one class: values that differ with
remaining depth. With a bounded domain, the context above the extent is a single value. Each earlier fix was a
real fix, but the loop kept producing findings because nothing bounded magnitude.

### 15.2 Mental models

- **First principles.** R5 protects one thing for the user: a deep tree costs a constant amount per level. Beyond
  2^25 px there is no screen, no scroll range (lists live in their own i64 space, D266; a row is capped at 2^26 px,
  D358) and no Chrome geometry. There the user needs finite numbers, determinism and bounded work. No particular
  number is owed.
- **Inversion.** What makes the split impossible, not merely detected?
  - Values that are the same quantity must be bitwise equal: by one path, or by a domain in which they collapse.
  - A tolerance cannot do it. Any comparison window has boundaries, and two paths can straddle one. Seed
    1000045 also shows that merging one f32 step would merge real geometry: 25942640000 against 25942639000.
  - A saturating domain makes every length beyond the extent one value, so a split there cannot be represented.
- **Same quantity, two paths (D437, D438).** The general fix is one path.
  - Here the two paths are the two branches of css-grid §12.7.1: indefinite space (from contributions) and definite
    space (from the space). D437 already runs them through one track-sizing function.
  - One path at the level of arithmetic would need a rule: "a grid laid out at exactly its own max-content width
    uses its max-content track sizes". That holds in exact arithmetic only when the run read no cyclic percentage.
  - No split has been observed inside the domain, so this rule is recorded as the design to use on revisit
    (§15.6), not built now.
- **Chesterton's fence.**
  - R5 compares blocks in order to hold kinds and regime equal (D444). Keep that.
  - The engine has no clamp because Taffy assumes sane inputs. The fence here is bit identity with the Taffy
    oracle (`taffy_fixtures.rs:600-625` compares f32 exactly, rounding disabled). So arithmetic inside a run stays
    f32, and lengths saturate only at node boundaries.
  - The largest fixture length is 2e7 px (`balance_row_large_sizes.html`, a 20,000,000 px root), below 2^25. Every
    fixture is unchanged.
- **Second-order effects.**
  - App authors get Chrome's extent, with no API change.
  - The hot path gets a min and a max per field at two boundaries per question. performance-dx-lead sets the
    budget (D443 method).
  - Lists are unaffected: rows live in list space (D266), and the row cap of 2^26 px (D358) is above the extent.
  - Paint receives coordinates of at most 2^25 px.
- **Theory of constraints.** The bottleneck is magnitude, not precision. 1,819 of the 1,860 pinned combinations are
  flat, and every multi-step pattern carries lengths above 2^24.
- **Make invalid states unrepresentable.** No infinity and no NaN can cross a node boundary.
- **Independent oracle.** The test checks the extent itself, from the trace's question values and the placed boxes,
  against a constant taken from Blink. It does not use an engine rule.

### 15.3 Peers: what each says a length is

| Peer | Domain | What it tells us |
| --- | --- | --- |
| Blink | `LayoutUnit`: int32 with 6 fraction bits, saturating (`ink_overflow.h:264`, `cc/animation/scroll_timeline.h:68`; `platform/geometry` is not checked out) | Fixed point bounds magnitude but does not make paths agree. Fr expansion still runs in float, adds `kFloatEpsilon` and carries the remainder from track to track (`grid_track_sizing_algorithm.cc:19`, `:548`, `:1286-1310`). A saturated grid area is given zero available size (`grid_item.cc:495-497`). |
| WebKit | int32/64, clamped on construction (`LayoutUnit.h:64-66`, `:77-85`), `mightBeSaturated` (`:184-188`), saturating 64-bit multiply (`:278-284`) | The same extent as Blink. A value beyond it is a defined saturated value, not an error. |
| Ladybird | `CSSPixels`: int32 with 6 fraction bits (`PixelUnits.h:69-75`), saturating add and subtract (`:187-192`), `might_be_saturated` (`:154`) | `CSSPixelFraction` keeps a quotient as a fraction and multiplies before it divides (`:362-367`, `:414-420`). It is the only peer that tries to keep a ratio exact, and it still floors at conversion. |
| Servo | `app_units::Au`, 1/60 px, `MAX_AU` = 2^30−1 Au, about 17.9 M px (the crate is not vendored) | It relies on Au's overflow detection to clamp to [MIN_AU, MAX_AU] (`geom.rs:836-840`), and uses `MAX_AU` as the open stretch size (`sizing.rs:584`, `replaced.rs:649-654`). |
| Taffy | f32, no domain | It answers float trouble with tolerances: `is_roughly_equal` uses an absolute `f32::EPSILON` (`available_space.rs:125-130`), which is meaningless above 2 px; `FIT_TOLERANCE` 0.001 (`float.rs:33-35`); `THRESHOLD` (`track_sizing.rs:1089-1091`). Its cache compares exactly (`tree/cache.rs:279-286`). |
| Yoga | float | Its cache compares with an absolute 0.0001 (`numeric/Comparison.h:54-65`, `algorithm/Cache.cpp:14-42`, `:83`). That merges distinct geometry below 1e-4 px and merges nothing at 1e25. It is the tolerance option, and this is how it fails. |
| Flutter | double, with infinity allowed as a constraint | It puts tolerances in decisions (`foundation/constants.dart:71`, `painting/text_painter.dart:505-510`, `rendering/wrap.dart:186-188`) and asserts that constraints hold no NaN (`rendering/box.dart:565-570`). |
| Blitz | Taffy's | No domain of its own. |

**The gap.** No peer makes its question counts independent of magnitude, because no peer counts questions.
- The integer peers bound magnitude.
- The float peers add tolerances.
- We take the bound and refuse the tolerance.

### 15.4 Decision (D447; amends ADR-0055 with a new §7)

1. **The domain.** `E = 2^25 px = 33,554,432`. That is Blink's `LayoutUnit` maximum as f32, the same extent as
   WebKit and Ladybird, and the size D358 already names. Every length that crosses a node boundary is finite and
   saturated to `[−E, E]`:
   - **Question fields** (known sizes, definite available sizes, parent sizes). They saturate where the question
     enters the node, before `Key::project` and before `In<'_>` hands them to the run, so the key and the run read
     one value.
   - **Answer fields** (size, content size, the intrinsic pair, baselines). They saturate before they are stored
     or returned.
   - **Placement offsets**, when written.

   The `MinContent` and `MaxContent` keywords are unchanged. Arithmetic inside a run stays f32, in Taffy's order.
   One function serves both boundaries.
2. **NaN is outside the domain.** Built-in algorithms cannot produce it from lengths inside the domain; a debug
   assertion at the boundary checks this. A user layout (ADR-0052) that returns NaN gets the class 50 fault
   answer, naming the node. An infinite answer saturates, since that overflow is what the domain exists for.
3. **Saturation is the defined value, and it is reported.** The pass counts saturated fields in the trace and the
   layout stats, and tests read the count. It is not a fault, because legal CSS reaches it.
4. **R5 is unchanged** (D446: 8 repetitions, blocks 2–6, two or more rises fail). Its premise holds once lengths
   are bounded.
5. **Chrome beyond E.** gui saturates at node boundaries. Blink saturates on every operation and zeroes a saturated
   grid area (`grid_item.cc:495-497`). Geometry whose path reaches E is therefore not Chrome-identical.
   - This is recorded, never hidden. The Chrome control attributes each differing box.
   - A box whose ancestors' and probes' values in gui never reached E is a layout correctness bug. It is filed
     with its Chrome golden.
6. **Precision inside the domain stays f32** (alternatives a1 and a2).

### 15.5 Alternatives

| Option | What it buys | Why not now | Revisit when |
| --- | --- | --- | --- |
| a1. Blink's `LayoutUnit` everywhere | Bounded magnitude, Chrome's 1/64 snapping, exact sums | The two paths still disagree: Blink needs an epsilon and a remainder for this itself. Every algorithm would migrate, all 6,688 fixtures would lose bit identity with the Taffy oracle, and D443's ×1.002 budget would be at risk. | Chrome sub-pixel identity becomes a requirement |
| a2. f64 inside, a 1/64 lattice at node boundaries | A quantity whose exact value lies on the lattice agrees on both paths | Values near half-points can still straddle. It doubles key and answer memory and loses the Taffy oracle. | A split appears inside the domain and (b) does not apply |
| a3. A tolerance in keys (Yoga) | Nothing durable | #1145 forbids it. It merges real geometry (seed 1000045), and an absolute epsilon means nothing at large magnitudes. | Never |
| b. One computation for the probe and the fr share ("the max-content fixed point") | Exact agreement for this pair | It is special-cased per algorithm, it needs the cyclic-percentage condition, and there is no split inside the domain to justify it | A split appears inside the domain (§15.6) |
| c. A growth referee on consumed, distinct geometry | — | The distinct values that descendants read are the noise itself: #1142's real bug and #1145's noise are the same observable. Only exact arithmetic separates them. | — |
| d. A fourth gate rewrite (three rises, more repetitions) | — | That is the loop. The 34 single rises show the gate would be filtering noise. | — |
| e. `E = 2^24`, so every integer pixel is exact in f32 | No inexact octave | It breaks `balance_row_large_sizes` (a 2e7 root), and Chrome lays out boxes in [2^24, 2^25). | The octave [2^24, 2^25) produces a gated failure |

### 15.6 Predictions, and the evidence that would prove this wrong

The engineer checks these predictions in the run:
- **Red today.** At 10 repetitions, ColumnWrap/FrGrid under `MaxContent` produces a length that is not finite.
- **After the change:**
  - all 7 gated failures pass the unchanged D446 rule;
  - the single rises with lengths above 2^25 go flat;
  - the small-value single rises stay, as exact coincidences;
  - seed 1000121 (2.9e7, inside the octave [2^24, 2^25)) may stay a single rise;
  - Taffy fixtures and Chrome goldens are unchanged, and misses stay at 140,005.

**Wrong if any of these happens:**
- **A gated case still rises twice, and its first differing request is below E.** That is a split inside the
  domain. It goes to the architect in one batch, naming the two arithmetic paths. The design to use is (b), routed
  through D437's shared track sizing. The answer is never a gate edit.
- **Saturation changes a fixture or a Chrome golden.**
- **The performance budget fails.**

### 15.7 The referee lesson

R5's premise, a repeated numeric context, gets its own assertion in the same driver:
- In all 1,860 pinned combinations, plain and cold, every question value, answer and placed box is finite and at
  most E in magnitude.
- The constant comes from Blink, not from the engine.
- Broken variants: a boundary that skips saturation on answers, and one that skips it on questions. Each must turn
  the extent check red and bring back #1145's rises.

### 15.8 What IMA-EDGE builds (one engineer, in IMA-EDGE)

1. **Red first.** Add `depth::lengths_stay_in_the_layout_extent`: both pair orders over 10 repetitions, plus the
   seed 8 and seed 1000045 chains, at `MaxContent` and 0, on four schedules, plain and cold. It asserts that every
   question field, answer field and placed box is finite with `|v| ≤ 2^25`. Today it fails: 9.6e31 at 8
   repetitions, and a non-finite value at 10. Also add a unit test: two questions at 6.030343e25 and 6.0303426e25
   project to one key and give one answer.
2. **Build.** One saturating function at the node's input (before `Key::project` and `In<'_>`) and at its answer
   exit, plus at placement offsets. Add a saturation counter in the trace and stats, a debug assertion against
   NaN, and the class 50 fault for a user layout that returns NaN.
3. **Broken variants.** `TraceVariant::SkipSaturateAnswer` and `SkipSaturateQuestion` must each turn step 1 red.
4. **Gates.**
   - `depth::ordered_pairs` and `depth::seeded_blocks` pass under the unchanged D446 rule in all 1,860
     combinations, four schedules, plain and cold. The new list of single rises goes in the TSV.
   - The four mutations are still caught. Their chains stay far below E.
   - The generator runs 674 seeds × 25 states with 0 repeats, 0 second layouts and 0 unequal merges.
   - `typed_trees_match_a_cold_rebuild…`, R3, all 6,688 `taffy_fixtures` bit-identical, `chrome_layout`,
     `one_pass_fixtures_match_chrome`, and the flex, grid and block edit oracles all pass.
   - The `depth_chrome.html?case=d446` controls run again. Each differing box is labelled "path reached E" or filed
     as a bug with its golden.
   - Performance: `layout_bench` misses exactly 140,005, instructions within the budget performance-dx-lead sets
     (D443 method against the same tree before), and 0 allocations in USER-LAYOUT-MEASURE.
5. **Failure class 63, "A length outside the layout domain".** Can a legal chain carry a length the domain cannot
   hold (above 2^25 px, infinite or NaN), so that keys split on noise or boxes become NaN? Test: a 1fr/2fr grid
   over column-wrap, 10 repetitions under `MaxContent`; every length is finite and at most 2^25. *#1145: 9.6e31 px
   at the root, splits of one f32 step at 6e25.*

**Revisit when:**
- a split inside the domain fails R5;
- a shipped component or a verdict golden reaches E;
- Chrome sub-pixel identity becomes a requirement;
- the saturation boundary breaks D443's budget.

## 16. D447 falsified: R5 gates in-domain chains, and finiteness is a producer audit (D449, supersedes D447's implementation)

Evidence:
- [handoff "r1 after D447"](m10/ima-edge-handoff.md);
- `docs/m10/ima-edge-d447.tsv`;
- #1148;
- the two-family committee ([brief](m10/committee-r5-loop-brief.md)).

### 16.1 What §15 got wrong

§15.6 predicted that the seven failures would pass under the cap. Instead 15 failed, and every one of them carries
only finite lengths within ±2^25.

- **The cap created values.**
  - The saturated chain divided E downward, so `2^25/3^10 = 568.24725` arrived next to an ordinary 560 px track.
  - Seed 298, flat at 364 before the cap, rose to 1,536, 3,155 and 6,600.
  - A clamp at every boundary is not neutral: it is a new producer of distinct values.
- **The cap cost ×1.030 instructions,** against D448's ×1.003.
- **§15.1's system model was right, but §15 drew the wrong conclusion from it.** The model said R5's premise is a
  repeated numeric context, and that geometry growing with depth breaks it. The data now settles which chains are
  affected:
  - all 15 failures after the cap, and all 7 D446 failures before it, are chains whose geometry scales by 3–9 per
    level past E;
  - no chain that stays below E rises twice.

  So the premise fails exactly on chains outside the domain, and bounding their numbers cannot restore it. A
  scaling chain has no repeated context at any precision. This is measurement validity: on those chains R5
  measures arithmetic coincidence, not growth.

### 16.2 The ruling

1. **R5 is split by domain.**
   - (a) The four mutations stay on the stationary chains (`depth.rs:44-79`) and must fail.
   - (b) D446's rule, unchanged, gates the in-domain chains. A chain is in-domain when the referee's own walk of
     its lengths, with the referee's own literal E, sees every length finite and below E.
   - (c) Out-of-domain chains still run and are reported. They are gated on the by-construction properties:
     - one layout per node;
     - no repeated projected question;
     - no eviction within a pass;
     - R3 exact;
     - cold equality;
     - schedule invariance.
   - (d) Added by the architect: the out-of-domain set is an exact pinned list in the TSV, by pair, seed and limit.
     A chain that changes class in either direction fails. Without this, the classification is computed from
     engine output, and a bug that inflates lengths could move its own chain out of the growth gate (class 11, a
     referee that shares the path it checks).

   No seed is dropped and no threshold changes. An in-domain chain with two or more rises is a real finding.
2. **D447's contract stays; its implementation goes.** Every length is finite and within ±2^25. IMA-EXTENT
   delivers this by a producer audit: overflow is handled at the operation that produces it, as Blink does. Blink
   declines a saturated fr expansion (`grid_track_sizing_algorithm.cc:1298-1307`) and zeroes a saturated grid area
   (`grid_item.cc:495-497`). Each site is pinned by a Chrome control. IMA-EXTENT also owns:
   - independent boundary checks;
   - failure class 63;
   - the D448 budget;
   - the non-finite values that 160-level trees already produce on master;
   - seed 1000045's four Chrome boxes (root height 5,592,530 against 1,249), traced through descendant answers.

   Whether every node boundary still needs ±E, or only the producer sites once a range invariant is shown, is
   IMA-EXTENT's design question.
3. **IMA-COVER.** An exact meta-test that every adjacent pair of level kinds appears in some in-domain chain of
   depth 128, using a periodic variant where needed. It adds a fifth mutation planted through such a variant. This
   recovers the growth coverage that (c) gives up for scaling chains.
4. **IMA-GROWTH (conditional).** Architect research toward a symbolic proof of a universal bound, by closing over
   proposal roles. It starts only if IMA-COVER or the field data shows a gap.

### 16.3 Why this ends the loop and is not a fifth rewrite

- **The criterion is unchanged.** D446's rule keeps its window and threshold.
- **What changed is its scope.** The rule now applies only where its premise can hold, and the scope is decided
  independently and pinned.
- **Nothing is lost:**
  - the growth bugs found by D444–D446 (#1140, #1142) were on in-domain chains;
  - the four mutations run on stationary chains;
  - IMA-COVER proves that every kind pair stays under the growth gate.

**Revisit when:**
- an in-domain chain rises twice;
- a pinned chain changes class;
- IMA-COVER cannot place a pair in any in-domain chain;
- IMA-EXTENT's producer audit cannot meet D448.
