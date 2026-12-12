# 0055. A node answers three questions, each bounded by construction

Status: **proposed** 2026-12-12 (architect; D416–D421). Section 2 is implemented by [L2F-BASELINE](../m10/l2f-baseline-handoff.md).

Consults before it is built:
- **performance-dx-lead** owns the hot-path margin (issue 1097).
- **product-manager** owns priority against the release. No shipped component is slow today.

Relations to other ADRs:
- **ADR-0027.** This ADR replaces the Counts amendments D084–D087, D091 rules 3 and 4, D093–D095 and D397 (b) and
  (c), and D403's tail rule. The replacement takes effect only when IMA-GATES lands (D417). Until then D397, D402
  and D403 stand as the gates.
- **ADR-0014.** It amends the cache: keys become projections onto what the node reads, and no answer is evicted
  within a pass.
- **ADR-0052 (proposed).** This ADR is the core of that protocol:
  - `Ask::Width` becomes `Ask::Intrinsic`;
  - P1's "guides in every answer" is §2 below;
  - the §3 cap becomes `2 + 2·e(v)` (D421, issue 1098).

Research: [research-2026-12-12-layout-bridge-root.md](../research-2026-12-12-layout-bridge-root.md). The five whys,
the peer citations, the mental models and the referee audit are there.

## Context

**The loop.** The count rules for the bridge region did not converge:
- the rule for how many distinct widths or heights a node may be asked changed seven times (D084, D085, D086, D087,
  D094, D095, D397);
- D398 was superseded the same day by D402;
- five tasks in a row (L2-COUNTS-A, -B, -C, BASELINE-STALE, L2F-GATES) each exposed new findings: 1027, 1031, 1033,
  1037, 1084, 1085, 1086, 1087.

**The structural cause.** We bounded an emergent quantity with calibrated constants. The quantity is the number of
distinct questions a node gets in a pass. Its size comes from the protocol we inherited from Taffy. Three
multipliers in that protocol produce every finding:

- **M1. Intrinsic size is computed by running layout.**
  - A CSS container finds its min-content or max-content width by running its algorithm under a keyword width.
  - That run asks for heights at intrinsic widths, and stretch carries those widths down every level.
  - Findings: D084, issue 1027, and `typed.rs:1371-1399`.
- **M2. Some information exists only in a final layout.**
  - `SizeAnswer` holds no baselines (`cache.rs:268-271`), so the baseline pass lays items out (`flex.rs:1819`).
  - `with_ratio` ran a layout to learn the content height.
  - There is one layout slot, so a second input lays out the subtree again: 2^k under nesting.
  - Findings: issues 98, 1031, 1033 and 1084.
- **M3. Keys hold inputs the answer does not read.**
  - Every CSS container is keyed on the available height (`engine/mod.rs:1381`).
  - Min-content and max-content are separate key kinds.
  - Slots are evicted within a pass (`cache.rs:1379-1400`).
  - Findings: 1084(c), and probably 1085.

**The referees shared the engine's rule** (failure classes 11, 28 and 45):
- the counters live in `NodeCache` and use its keys;
- `Below(R)` is derived from the root's observed counts;
- the constants were set above observed maxima;
- waivers were granted by seed and by subtree.

**Peers.** Each covers part of the problem; none bounds intrinsic multiplicity by construction.
- **Blink** keeps intrinsic widths as a separate, width-only, cached query. Its fragments carry baselines, and a
  measure's available block size is indefinite (`block_node.cc:968-1145`, `flex_layout_algorithm.cc:735-810`,
  `:3056-3104`). It still caps its caches at 8 and patches quadratic nesting (`block_node.cc:597-601`).
- **Compose** forbids measuring a child twice and carries baselines in every measurement
  (`LayoutNodeLayoutDelegate.kt:403-407`, `Measured.kt:32-35`).
- **Flutter** caches intrinsics and dry layout by their argument, and documents O(N²) for them (`box.dart:1647`,
  `:2116-2121`).
- **Taffy** fixed an exponential blowup by adding cache slots (`CHANGELOG.md:1206`).

**Invariant and owner.** The layout engine owns two guarantees:
- work per pass is bounded per node and constant in depth;
- every step equals a cold rebuild.

**Workload:**
- ADR-0014's 60k-node table;
- generator trees with CSS chains 64 levels deep;
- nested baseline rows.

## Options

1. **Keep counting** (D397 plus a tripwire, and a scaling test). Rejected: seven amendments without convergence.
2. **A run-time cap at D095's maxima** (ADR-0052 §3 as written). Rejected: it refuses legal CSS in deep chains,
   which gives wrong boxes.
3. **Answer-equivalence cache rules only** (Blink's size-based reuse; D397's revisit candidate). These lower
   repeated work, but each needs its own flag and does not bound distinct inputs.
4. **IMA:** remove the three multipliers by construction, and judge what remains against a structural model. Chosen.

## Decision

### 1. Three questions (D416)

| Ask | Answer | May ask children | Key | Runs per node per pass |
| --- | --- | --- | --- | --- |
| `Intrinsic` | `(min, max)` inline widths, as a contribution, plus `depends_on_block` | `Intrinsic` only. `IntrinsicCx` has no `measure` or `layout`. Declared exceptions: column-wrap, and a box whose inline size depends on its block size, asked at its own definite block size | None; or its own definite block size where `depends_on_block` | 1, plus at most one per distinct own definite block size |
| `Measure(proposal)` | Size, margins, collapse-through, first and last baselines | `Intrinsic`, `Measure` | The projection (§3) | By the model (§5) |
| `Layout(proposal)` | The same answer, plus placements | All three, and `Layout` at most once per child per parent run | The projection | 1 |

- **Width-alone questions become reads of the pair.**
  - `W(U)` is `max`.
  - `M(min)` is `min`.
  - `W(<=w)` is `clamp(min, w, max)`: CSS Sizing 3 fit-content, for a box whose width does not depend on its block
    size.
- **A min-content or max-content inline limit** in a `Measure` or `Layout` resolves to `Exact(min)` or
  `Exact(max)` before keying. Chrome lays a box out at the width the keyword resolves to.
- **A layout at proposal `p` answers a later measure at `p`.** One proposal has one answer (Blink
  `layout_box_hot.cc:98-105`).
- **A second `Layout` to one child in one parent run is refused and faulted** (Compose's rule).

### 2. Baselines are in every answer (D402, D418)

- **The answer.** `SizeAnswer` carries the first and last baselines. They are compared by `verify`, the cold check
  and `cache::moved`.
- **The key (D430).**
  - A baseline-carrying answer is keyed on what the whole answer reads. Its height is dropped only when neither
    the size nor the baselines read the block size. Example: a centred line's baseline is 11 at height 20 and 21
    at height 40.
  - `Reads::baseline_reads_height` is:
    - false for Text, Input and Image. A custom leaf declares the dependency in
      `MeasureReads`. Without a declaration the engine assumes it reads height.
    - false for a typed container whose block-axis content is start-aligned and has no child on its baseline path
      sized from its height;
    - true for every CSS container, until IMA-KEYS declares it.
  - D372's known-height answer applies only where both `width_reads_height` and `baseline_reads_height` are false.
  - D397(b)'s cell is this projected key.
  - The cold `Precision::Off` referee is judged by its own question identity: no repeat, one layout, strict mode
    and the tripwire. It is not judged against the live cell or `Below(R)`.
- **The flex and grid baseline passes** ask a `Measure` at the item's provisional proposal.
- **A ratio.** `with_ratio` measures the node itself at the ratio's height, then lays it out once at the settled
  height.
- **Deleted:**
  - the ratio stop: `Report::Until`, `Laid`, `runs_may_stop`, `baselines_move_lines`, and the stop paths of
    `row_content`;
  - the baseline waivers: `relaid_by_baseline` and the 1084 waivers.
- **What follows.** One layout per node per pass holds by induction: the root is laid out once, each layout lays
  each child out once, and nothing else lays anything out.

### 3. The key is the projection onto declared reads (D416)

- **One projection for every node.** `Node::asked` projects typed nodes only today. It becomes the projection for
  every node, driven by flags each layout declares and propagates up from its descendants:
  - `depends_on_block` replaces the heuristic `width_reads_height`;
  - `reads_percent_block` and `reads_percent_inline` mean the percentage basis is keyed only on such an axis.
- **The available block size is not a measure input** unless the layout declares that it reads it. Column-wrap is
  the only CSS case (Blink `flex_layout_algorithm.cc:799-810`). `Reads::available_height` is deleted.
- **D372 stays** as one projection rule.
- **No eviction within a pass.** Entries past the 16 slots are trimmed by second chance at the next invalidation,
  not during the pass. A question repeated within a pass is a hit by construction.

### 4. Who answers what

| Layout | `Intrinsic` | `Measure` and `Layout` |
| --- | --- | --- |
| Typed | One run of today's `Q::Width` paths (`typed.rs:1318-1393`): a row's min is Σ of fixed sizes, hug contents, and fit and fill floors; a row's max is Σ of the contents; a column takes the largest of each | Unchanged: one measure plus one layout |
| Leaf, text | The shaped min-content and max-content widths | Unchanged |
| Block | The largest child contribution, plus insets | Unchanged |
| Flex | Blink's `ComputeMinMaxSizes`: a row sums its item contributions; a single-line column takes the largest; column-wrap is the declared exception. A width-alone question never runs `preliminary` | Taffy port, with the baseline from measures |
| Grid | Taffy 0.15.1 column sizing, pinned. Its width-alone item probes are answered from the pair by the adapter in `View::child_layout` | Rows measured at the resolved column widths. The CSS Grid §12.1 re-resolution and the estimate step only for `depends_on_block` items |

**One rule, one definition (D437, after IMA-INTRINSIC r1, class 58).** `Intrinsic` re-derives no rule that layout
already computes.
- **What each context shares** (following Blink):
  - flex shares item construction (`ConstructAndAppendFlexItems(Phase::kRowIntrinsicSize)`);
  - grid shares track sizing;
  - block keeps its own min/max loop, but calls the same rule helpers as layout: clearance, new formatting
    context, and margins.
- **The phase is the type of the asking context.** `IntrinsicCx` offers only `Intrinsic`, so §1's bound stays a
  compile-time fact.
- **The pair's cold referee** is the node laid out under `MinContent` and `MaxContent` widths, never
  `intrinsic.rs`. Chrome's goldens decide where it and Chrome disagree.

### 5. Gates (D417, D420)

**By construction**, checked by engine debug asserts and compile-fail tests:
- one layout per node per pass;
- no question repeated in a pass;
- no measure or layout inside an `Intrinsic` run;
- the bound on `Intrinsic` runs per node.

**Referees**, computed outside the engine:
- **The structural model.**
  - The bound is `M(v) ≤ 2 + 2·e(v)` distinct measures.
  - `e(v)` counts the ancestors that introduce a proposal under the spec, up to the nearest ancestor whose
    proposals all project to one (a fixed size on both axes, or the root). These are:
    - a grid with an intrinsic track and a `depends_on_block` item;
    - a column-wrap;
    - a ratio box with a content minimum;
    - a user layout that declares more than one measure per child.
  - The constants are derived from the protocol, never calibrated.
  - A node past the bound with no repeat is an architect finding with its named source.
- **The complexity referee.**
  - Depths 8, 16, 32 and 64; widths 10, 100 and 1,000.
  - The same labels at every level.
  - Judged by the marginal slope.
  - A broken variant that adds one extra question per node per 16 levels must be caught.
- **Unchanged:**
  - the cold rebuild;
  - G4, schedule invariance;
  - G1(a), the `layout_bench` misses ratchet;
  - the Chrome goldens.

**How referees are built** (research note §5, R1–R7):
- **R1.** A pass-scoped `Trace`, outside `NodeCache` (issue 1087).
- **R2.** A model independent of the engine's modules.
- **R3.** Merges are judged by their cold answers.
- **R4.** Every gate goes red on an engine variant.
- **R5.** The complexity referee above.
- **R6.** No waivers.
- **R7.** Derived constants.

### 6. The cap of ADR-0052 §3 (D421)

The cap is:
- `2 + 2·e(v)` measures;
- 1 layout;
- the allowed `Intrinsic` runs.

The engine computes it at settle. The generator compares it with the referee's `e(v)`. It is set after IMA-KEYS,
and is not D095's maxima.

## Migration (one engineer at a time, D340)

Order: **L2F-FIX → IMA-TRACE → L2F-BASELINE → IMA-INTRINSIC → IMA-KEYS → IMA-GATES.**

| Task | Lane and engineer | Content | Closes |
| --- | --- | --- | --- |
| L2F-FIX (D400) | engine, cap 3 | The ratio box's automatic minimum at the root (1034); the hidden layout written in full (1040). First, because 1034 changes the ratio sizing that IMA-TRACE's 1085 diagnosis measures and that L2F-BASELINE rewrites | 1034, 1040 |
| IMA-TRACE | engine, cap 3; ordinary engineer | R1–R5. The model runs as a report on today's engine. D403's per-level 1085 diagnosis (D419) | 1086, 1087 |
| L2F-BASELINE (D402, D418) | engine, cap 3; gpt-6.3-astra xhigh | §2 | 1084, 1088 |
| IMA-INTRINSIC | engine, cap 3; gpt-6.3-astra xhigh; may split into adapter, typed, leaf and block, then flex and grid | §1, §4 | 1027's class |
| IMA-KEYS | engine, cap 3; gpt-6.3-astra xhigh | §3 | 1085 (re-homed, D419) |
| IMA-GATES | engine, cap 2; ordinary engineer | §5: deletes the D084–D095 and D397 rules, constants and waivers; rewrites ADR-0027 Counts; sets ADR-0052 §3's cap | 1098 with EXTEND-ADR's amendment |

**Gates on every task:**
- the generator, plain and with `GUI_COLD_CHECK=1`, on four schedules;
- `taffy_fixtures` (1,689), `chrome_layout` and `chrome_one_pass`;
- verdict on the affected demos;
- `layout_bench` misses at or below the before value;
- instructions within the margin of issue 1097.

**Transition rule.** A rule is removed only in the task that lands the property replacing it.

## Consequences

- **Removed:**
  - `Bound`, `ROOT_WIDTHS`, `ROOT_FINITE_CEILING`;
  - the cells and the tripwire;
  - `KEPT` and `PROBES` as limits;
  - the 1084 waivers;
  - `check_passes_split`;
  - `Reads::available_height`;
  - the ratio stop machinery;
  - about 250 lines of ADR-0027 amendments.
- **Boxes move toward Chrome where Taffy differs from it:**
  - a column's intrinsic width with ratio items;
  - layouts under a keyword width.
  - Each moved shape gets a Chrome golden, and deliberate changes go in `better.tsv`.
- **Hot path:**
  - one classification branch per child question;
  - the pair per node;
  - a per-pass store past 16 entries, only on nodes past 16 questions.
  - The expected direction is fewer misses.
- **ADR-0052's cap becomes safe for CSS.**

## Alternatives rejected

- **Options 1–3** (above).
- **Flutter's unbounded intrinsics.** They are O(N²) by Flutter's own documentation.
- **Blink's LRU of 8 alone.** It bounds memory, not work.

## Revisit when

1. IMA-TRACE's diagnosis classifies 1085's new per-level question as a measure or layout at an actual width. Then
   it goes back to the architect with the spec citation and Chrome's count (D419).
2. A Chrome golden needs a height at an intrinsic width outside the declared exceptions. Then the exceptions grow
   by a spec citation, never by a constant.
3. After IMA-KEYS, a generated node exceeds `2 + 2·e(v)` with no repeat.
4. `layout_bench` instructions exceed issue 1097's margin, or its misses rise.
5. A pass store passes 64 entries on any node in a shipped demo or in the generator.
