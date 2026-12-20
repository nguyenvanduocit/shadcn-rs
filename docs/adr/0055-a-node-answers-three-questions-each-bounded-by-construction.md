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
  - P1 uses the baseline demand in §2 below,
  - §6 gives the user rule for §3 (D442–D443 supersede D421, issue 1098).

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
4. **IMA:** remove the three multipliers by construction, and check remaining growth on repeated chains. Chosen.

## Decision

### 1. Three questions (D416)

| Ask | Answer | May ask children | Key | Runs per node per pass |
| --- | --- | --- | --- | --- |
| `Intrinsic` | `(min, max)` inline widths, as a contribution, plus `depends_on_block` | `Intrinsic` only. `IntrinsicCx` has no `measure` or `layout`. Declared exceptions: column-wrap, and a box whose inline size depends on its block size, asked at its own definite block size | None; or its own definite block size where `depends_on_block` | 1, plus at most one per distinct own definite block size |
| `Measure(proposal)` | Size, margins, collapse-through and requested baselines | `Intrinsic`, `Measure` | The projection (§3) | Once per projected question (§5) |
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

### 2. Baselines on demand (D402, D418, D430, D445)

A placement supplies alignment lines. A measure requests them only for alignment or to
supply a line its caller requested. The demand belongs to the question. With demand
clear, the answer has no lines and no child is probed solely to supply a line.
A placement may satisfy a measure at the same projection. Strip its lines for a
size-only caller. Verification compares both requested lines, the margin sets and
collapse-through as well as size.

A centred line can move from 11 to 21 as its height goes from 20 to 40.
Keep that height in the key when a line consumes it. A custom leaf declares this
through `MeasureReads`. D397(b) uses the same projection during the transition.

- Flex measures the participating children for line alignment. A grid supplying
  its own first line uses the baseline group of the first occupied row or, without
  a group, the first item there. Placement order comes from track sizing.
- **A ratio.** `with_ratio` measures the node itself at the ratio's height, then lays it out once at the settled
  height.
- **Deleted:**
  - the ratio stop: `Report::Until`, `Laid`, `runs_may_stop`, `baselines_move_lines`, and the stop paths of
    `row_content`;
  - the baseline waivers: `relaid_by_baseline` and the 1084 waivers.
- **What follows.** One layout per node per pass holds by induction: the root is laid out once, each layout lays
  each child out once, and nothing else lays anything out.

### 3. The key is the projection onto declared reads (D416)

- **One projection per answer (D441, D446).** Record optional inputs at the point
  of use. Compare with the stored answer's mask. A container that merely passes
  along the available block limit inherits the received answer's limit read,
  including on hits. A local use such as column-wrap line breaking records a read
  directly. Leaves receive neutral values for undeclared inputs. External Taffy
  code conservatively records every input. D372 uses this same projection.
- **A forwarded limit is a typed token (D454, after IMA-EDGE-A r1, class 62 a second time).**
  - **The problem.** D446's untracked `forwarded_height()`, its manual `consume_limit()`, and propagation from the
    child's `last_reads` let three uses escape in one round:
    - a stretched item handed the forward as its known height (`flex.rs:1018-1035`, `1059-1119`);
    - a probe whose read was dropped when only the main size was kept (`flex.rs:1180-1189`, `1330`);
    - a keyword substitution that skipped propagation (`flex.rs:1928-1933`).
  - **The token.** `In::forward_height()` returns `Fwd`, a newtype with no getter and no `Deref`, `PartialEq` or
    `Into`. It can be used in three ways only:
    1. **Passed into a child's question unchanged**, by a single constructor, `ChildQ::forwarding(fwd)`.
       `View::child_layout` is the only function that answers a child. When the answer it uses (a run, or a hit
       entry's stored `Reads`, never the node's `last_reads`) has `LIMIT`, and the question carried a forward,
       it ORs `LIMIT` into the running parent's reads. This one place covers every probe, basis, minimum and
       cross question, on hits too. It is Blink's shape: a result carries its dependency, and the parent that
       uses it inherits it (`block_node.cc:1163-1166`).
    2. **Transformed and kept a token**, by a closed set of pure methods that take only child-local values:
       `clamp_by(min, max)`, `minus(edges)`, `or_keyword(kind)`. A transformed forward is still a forward, so
       the child's read of it still propagates.
    3. **Turned into a number** by `fwd.value(parent_in)`, which records the parent's `LIMIT` there. Stretch,
       known-height substitution, arithmetic that leaves the token, comparison and line forming all use this.
  - **A forward used as a child's known height** is case 3: the parent records `LIMIT` when it makes the number.
    The child records `HEIGHT` as usual. No HEIGHT-to-LIMIT mapping exists afterwards, because a mapping would be
    one more step a call site can forget.
  - **What stays the same.** D446's property holds: a forward no child reads and no local code turns into a number
    splits no key.
  - **What is deleted:** `forwarded_height`, `consume_limit`, and every `last_reads.has(LIMIT)` decision
    (`flex.rs:1930`, `2046`; `row.rs:1055`; `grid.rs:1037`). Code that needs a child's reads takes them from
    that child's answer.
  - **Cost.** `Fwd` is a zero-cost newtype. Each answer costs one branch, and there is no allocation, inside
    D443's ×1.002.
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

### 5. Gates (D417, D420, D442, D444–D446)

**By construction.** One layout per node per pass. Each distinct projected
question runs once and remains available throughout the pass. The intrinsic
phase has only the pair capability and the exceptions in §1. R3 compares the
requested fields and placements with a fresh subtree at the original proposal.

**Growth on built-in chains.** R5 counts requests including hits on the main
path of one tree. Repeat a 16-level pattern eight times with a word at the
bottom. Exercise all ordered kind pairs and the seeded patterns on four
schedules, plain and cold. Pin the available width at MaxContent and at zero.
Report 400 px separately. For each pinned run compare work in blocks 2 through
6, numbered from zero. Two or more increases across these four transitions
fail. Report a single increase for diagnosis. The buffers limit root and leaf
effects. Growth slower than one extra request per node per 64 levels can escape
this test, as can a pattern outside the generator.

An extra question per block or per same-kind ancestor and branching on
`2w/2w+1` or `h/h+1` must all fail. The pass trace (R1) and independent
referee (R2) retain per-node and per-edge counts for diagnosis only. No
calibrated bounds or waivers apply. Keep G4 schedule invariance, cold rebuilds,
the G1(a) misses ratchet, Chrome controls and broken variants (R4).
See [the evidence and rule changes](../research-2026-12-13-measure-bound.md#11-k0-result-no-count-law-is-sound-here-the-guarantee-is-checked-as-growth-d442-supersedes-46-and-10).

### 6. User layouts in ADR-0052 §3 (D442, D443)

One projected question per child per user run. A caller may escalate from width
to size to placement at that proposal. Compare against the first answer's read
mask even if a different proposal is already warm. Only the cached intrinsic
pair via `content_widths` is exempt. The engine alone selects built-ins.

Refuse a different proposal before work in every build. Exact axes answer their
exact sizes and other axes answer their floors. Discard the run's placements,
hide its children for the frame and report class 50 with layout, child, both
questions and caller location. Report once until value, slots or children change.
The child stamp resets lazily with the pass. A run starts without scanning children.
Public dispatch and fault publication belong to ADR-0052 P0/P2 (#1138).

### 7. The numeric domain of a length (D447 contract, D449 R5 by domain, D462 membrane)

**Contract (D447, kept).** A layout length is finite and lies in `[−E, E]`, where `E = 2^25 px` (33,554,432).
That is Blink's `LayoutUnit` maximum as f32, the same extent as WebKit and Ladybird, and the size D358 names.
NaN is outside the domain. At every channel it becomes 0, and a user layout that returns it also gets §6's fault,
which names the node.

**Implementation: a membrane at the node boundary (D462; supersedes D460's producer coverage and D449's producer
rule; keeps D449's R5 by domain).** The contract holds at the channels, not at producers. A value moves between
nodes only through three channels: the question (parent to child), the answer (child to parent) and the published
placement. A producer is any expression whose result reaches a channel, and that set is open. It grew with every
round of IMA-EXTENT: 25 chains, then auto margins, `inner − margins`, `line_cross + margins` and `Edge::Span`, then
the `Lay` inputs. The channels form a closed set. Growth that compounds with depth must cross the question (down) or
the answer (up) at every level. Inside one run the operands are admitted channel values, entry-clamped styles and
entry-clamped scalars, so a run cannot reach ∞ or NaN (headroom: about 2^107 against f32 max 2^128, Servo `Au`'s
idea, `geom.rs:836-840`). Flutter puts its boundary at the same place, the single `layout()` entry and exit
(`object.dart:2817-2830`, `box.dart:2593`), but asserts only in debug. We saturate in every build. Research:
[layout-extent-root](../research-2026-12-13-layout-extent-root.md).

- **One function.** `domain::admit(x)` leaves x unchanged when |x| ≤ E. Otherwise ±∞ and |x| > E go to ±E, and
  NaN goes to 0, as Blink's `saturated_cast` does.
  - Each saturation is counted on the cold path (`Stats::saturated`).
  - It behaves the same in every build. There are no debug-only crossing assertions, so ordinary CSS cannot panic
    a debug build.
  - A struct is judged by one integer-max reduction and is repaired field by field on a `#[cold]` path.
- **Three newtypes with private constructors** (`engine/domain.rs`). A path that skips admission does not compile.
  - **`Asked`: a question, admitted where it becomes state.**
    - It is admitted after projection (`intrinsic::resolve`, `Node::asked`), which puts the node's style-derived
      own size into the question.
    - `In::new` takes it (the only way a run reads its question), and so does `NodeCache::store_for` (the only way
      a key is stored).
    - A lookup that misses re-probes with the admitted question, and only when the raw one is out of domain (the
      cold path). This keeps a NaN or a split beyond E from missing every time (#1147).
    - A hit creates no state. It returns a sealed answer, and a raw field it matched without reading cannot change
      that answer.
    - Every miss runs one sequence: lookup, admit, re-probe, run, store. That covers `compute_missed`,
      `compute_against` (which stops using `taffy::compute_cached_layout`), the floats path and `leaf_width`.
    - The intrinsic pair admits in `BoxWidths::resolve`.
  - **`Sealed`: an answer, sealed where a run returns it.**
    - It covers size, baselines, overflow, the margin sets and the out-of-flow area, for every arm.
    - It is applied once at the end of `run_own`, at `leaf_width`'s store, and at the intrinsic pair's outer sum.
    - `NodeCache::store_for` takes `Sealed`.
  - **`Published`: a placement, admitted where it is written.**
    - `Node.layout` is `Published`, and its only writers are `set` and `set_overflow`.
    - Every length of a changed placement is admitted. The check is fused with the comparison that sets `moved`.
    - The writers of block, flex, typed, row, stack, own grid, inline and Taffy's `set_unrounded_layout` all go
      through it.
- **The fixed point (seed 261; each algorithm owns it).** A container lays its children out in the size it will
  answer. Otherwise a re-layout at its answer does not reproduce its subtree, which breaks R3. The own-size sources
  are a closed list from CSS Sizing 3:
  - (a) a definite size from the parent, admitted by `Asked`;
  - (b) the specified style, clamped at entry, where a percentage over 1 is a saturating calc;
  - (c) a ratio transfer;
  - (d) the content: the `Sum` sites of block, flex and typed. Row, stack, own grid and inline get theirs;
  - (e) min and max, bounded by (b).

  If the fixed-point referee finds an escape, the remedy is a missing source in this list, found from Chrome.
  A re-layout at the sealed size is no remedy: it treats a size that is known but not definite as definite
  (CSS Sizing 3 §5.1), and broke 5 Chrome fixtures when tried (D490).
- **Entry clamps (off the layout path).**
  - `BoxStyle::settled` clamps every absolute length, including grid `Track::Px` in `grid_template_*` and
    `grid_auto_rows`. Writes after `settled()` go through the same clamp.
  - Scalars are bounded: percent |p| ≤ 2^25, aspect ratio within [2^-25, 2^25], flex grow and shrink and fr within
    [0, 2^25].
  - `Lay` inputs:
    - `Slot::Fixed`, `Item::min`, `Item::max` and `Offset::px` take a bounded `Px`;
    - `Offset::fraction` takes a bounded `Fraction`;
    - both are clamped at construction.
  - Leaf measures enter through `domain::measured`.
  - An app's own `NodeStyle` and raw `taffy::Style` are outside the entry guarantee and still bounded at the
    channels.
- **Removed.**
  - The producer guards: `Site::{Placement, Size, ForeignQuestion, ForeignPlacement, GridAnswer}` and their
    functions.
  - The per-arm run-exit rule (the `sized` flag).
  - The debug crossing assertions.

  `Site::Percent` and `Site::Ratio` remain, as fixed-point sources.
- **Referee.**
  - **(R-a) Hostile magnitudes.** Every numeric input field is drawn from {0, −0, 1e-45, 1, E−1, E, E+1, 2E, 3E,
    1e30, f32 max, ±∞, NaN}, in both signs.
    - The fields are `BoxStyle`, the grid templates, `Slot`, `Item`, `Offset`, `Edge`, `Measured` and the
      user-layout answer.
    - Margins are also drawn negative, auto and as percentages.
    - The values sit at depth 1–4 under every container kind, and are spliced into the depth chains.
    - In release and in debug, every question, answer, published field and kept leaf measure is finite and within
      the referee's own literal `E`.
    - The debug output equals the release output bitwise. Cold equals live, the schedule changes nothing, and each
      node is laid out once.
  - **(R-b) Sufficiency.** A build in which only the membrane, the fixed-point sources and the entries are active
    passes R-a. Each of those, made the identity, turns R-a or R-d red, or adds escapes to a probe that asks
    each node at its published size on both axes. The trees are drawn again under the broken piece, so an entry
    that admits at construction (`Lay`) is broken where the draw makes its values.
  - **(R-c) Coverage.** The generator destructures each input type exhaustively, so a new field fails to compile
    until it is drawn.
  - **(R-d) Fixed point.** A cold layout of each node's subtree reproduces its children's placements bitwise,
    asked as the live run asked it: known on the axes the parent fixed, unknown on the others, with the live
    run's definiteness. An axis the node sized itself is not asked again at that size (D490). A height that is
    known but not definite (one from content, or from min = max) is a separate project.
- **Budget.** performance-dx-lead owns it (D461 is under review for this mechanism). The r1 per-field rates give
  ×1.0055 to ×1.010 over the guards-off tree as an upper bound.

**Where saturation changes the answer, Blink is followed.** Blink declines a saturated fr expansion
(`grid_track_sizing_algorithm.cc:1298-1307`), and Taffy expands into it. That is a Chrome control and a known bug
(#1163, GRID-RATIO). This is a matter of meaning, separate from the domain.

**Rejected.**
- **D447's clamp on every field of every crossing** (#1148, ×1.030). Its E/3^k ladder also appears under producer
  guards (#1149), and D449's pinned R5 handles it.
- **Per-producer guards (D449, D460).** They cannot be listed completely, and debug and release diverge at every
  missed site.
- **A saturating length type in every operation (WebKit, Blink, Ladybird).** It breaks the `f32::INFINITY` sentinels
  inside runs, it costs far more, and float mixing still escapes it (`LayoutUnit.h:294-302`, `PixelUnits.h:317-323`).

Arithmetic inside a run stays f32, in Taffy's order, so the membrane is the identity in the domain and the Taffy
fixtures stay bit-identical. Failure class 63.

**Chrome beyond E.** Chrome controls attribute every differing box. A box whose path never reached `E` is a
correctness bug, and it is filed with its golden. Seed 1000045's boxes were traced (#1149). Its max-content sum
saturates at `E`, as in Blink. The boxes differ where a 1fr/2fr grid, asked a fit-content width, expands to its
item's max-content contribution (Taffy `track_sizing.rs:339-349`). Blink lays the grid out at a definite
fit-content width (`grid_layout_algorithm.cc:332-345, 367`). That is filed as #1164 on GRID-RATIO.

**R5 by domain (D449, amends §5).**
- The four mutations on the stationary chains must fail.
- D446's rule, unchanged, gates in-domain chains. A chain is in-domain when the referee's own walk of its lengths
  sees every length finite and below `E`.
- Out-of-domain chains still run. They are gated on the by-construction properties: one layout, no repeated
  projected question, no eviction within a pass, R3, cold equality and schedule invariance.
- The out-of-domain set is pinned as an exact list. A chain that changes class fails.
- IMA-COVER proves that every adjacent kind pair occurs in some in-domain chain of depth 128, and adds a fifth
  mutation through such a chain.

Evidence: [research §15–§16](../research-2026-12-13-measure-bound.md#16-d447-falsified-r5-gates-in-domain-chains-and-finiteness-is-a-producer-audit-d449-supersedes-d447s-implementation).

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
- **CSS stays on the built-in growth gate.**

## Alternatives rejected

- **Options 1–3** (above).
- **Flutter's unbounded intrinsics.** They are O(N²) by Flutter's own documentation.
- **Blink's LRU of 8 alone.** It bounds memory, not work.

## Revisit when

1. IMA-TRACE's diagnosis classifies 1085's new per-level question as a measure or layout at an actual width. Then
   it goes back to the architect with the spec citation and Chrome's count (D419).
2. A Chrome golden needs a height at an intrinsic width outside the declared exceptions. Then the exceptions grow
   by a spec citation, never by a constant.
3. A deep chain shows recurring growth unexplained by Chrome, a shipped user
   layout needs distinct questions in one run, or the referee misses a compounding variant.
4. `layout_bench` instructions exceed issue 1097's margin, or its misses rise.
5. A pass store passes 64 entries on any node in a shipped demo or in the generator.
6. (D449) Any of the following happens:
   - an in-domain chain rises twice under D446's rule. That is a real growth finding, and the single-computation
     design of research §15.5 (b) is the first candidate;
   - a pinned chain changes domain class;
   - IMA-COVER cannot place a kind pair in any in-domain chain;
   - (D462) R-b's membrane-only build finds an out-of-domain crossing: a fourth channel exists, and it gets a
     newtype, never a producer guard;
   - (D462) R-d finds a fixed-point escape: find the own-size source the list misses, measured in Chrome (D490);
   - (D462) a NaN or ∞ appears inside a run under entry-bounded scalars: find the division and decide whether it is
     a spec case or a missing entry bound;
   - (D462) the membrane's measured cost exceeds performance-dx-lead's ruling;
   - Chrome sub-pixel identity becomes a requirement. That reopens Blink's `LayoutUnit` as the internal domain.
