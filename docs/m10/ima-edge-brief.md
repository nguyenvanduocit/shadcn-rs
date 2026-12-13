# IMA-EDGE brief (engine lane, cap 3; engineer: codex gpt-6.3-astra xhigh)

**The decisions that govern this task:**
- D440, the edge law;
- [research-2026-12-13-measure-bound.md](../research-2026-12-13-measure-bound.md) §4–§5, which are canonical;
- ADR-0055 §1 and §3, unchanged;
- D420 (R5), D417 R1–R7, ADR-0052 §3 (class 50).

**What it supersedes:**
- §5's `2 + 2·e(v)` model;
- D421's cap text;
- D439's `e(v)`-per-axis clause.

**Prerequisite.** IMA-KEYS r1 is merged. This task starts after the merger answers (one writer at a time, D340).

**Issues:** #1127 and #1133, re-homed from IMA-KEYS and ARCHITECT. #1098's cap text is drafted here, and applied in
IMA-GATES.

## The invariant

For every pass, parent `P` and child `c`:
- **E1.** `W(c) ≤ W(P) + k_w(alg P)`
- **E2.** `Q(c) ≤ Q(P) + k_q(alg P)·W(P) + 1`

**`Q`** counts distinct runs in the pass store that can ask a child a `Measure` or a `Layout`. That is the
`Measure` and `Layout` runs, plus a column-wrap's `Intrinsic` traversal. **`W`** counts their distinct inline
components.

**`k_w`** counts the inline values the algorithm asks a child that do not vary with its own inline proposal.
**`k_q`** counts the probes per own inline size that do not vary with its own block proposal. Each table value
cites its code path and spec step. No value is set from an observed maximum.

## Work

**K0. Report only, with no engine change except the counters.**
- Add pass-scoped `Q` and `W` per node, behind the test feature, and the trace referee in
  `crates/gui/tests/typed_layout/`.
  - The referee keeps its own table, keyed by `Desc` kinds, and imports no engine modules (R2).
- Run E1 and E2 over 674 seeds × 24 edits × 4 schedules, plain and cold.
- Report every violation with:
  - the parent's algorithm;
  - both question lists;
  - the run that asked two proposal-dependent questions.
- Report seeds 2000001, 3000000, 45, 250 and 25 by name.
- **Stop if** a violation's two questions are both needed by the CSS spec *and* Chrome lays out both. That goes
  to the architect with the spec step (D440 revisit 1).

**K1. Fix each violation in its algorithm, never in the table.** The expected case is the flex row's baseline
question at the hypothetical height (`flex.rs:1942-1995`).
- Ask the hypothetical-cross probe as `Both` at an indefinite block size.
- Take the baseline from that answer, as Blink does (`flex_layout_algorithm.cc:1599-1609`).
- Any other violation is moved to an indefinite-block probe, or to `Intrinsic`, in the same way. Each fix gets a
  test that fails without it, on that edge.

**K2. The check when a question is asked.**
- `View::child_layout` checks E1 and E2 against the engine's own table.
- Debug and test builds fault with the algorithm, the call site and both lists.
- The generator compares the engine table with the referee table on every tree.
- Release-mode refusal (ADR-0052 cap, class 50) is IMA-GATES's work. Its counter budget goes to
  performance-dx-lead first.

**K3. Delete the model:**
- `reads.rs` `measure_bounds`/`collect_bounds`, and the `proposals` fields used only for them;
- `ima::bounds`, `walk`, `reads_block` and `reads_width_from_height` where only the model uses them;
- the model == engine assertion in `keys::generated_proposal_sources`. That test becomes the edge report.
- Then add ADR-0055 §5, §6 and revisit 3 text from the research note §10.

## Failure-class tests, red first

- **Class 50 (a question past the cap).** Each of these must fault at depth 3 in the engine and in the referee:
  - `2w`/`2w+1` per run (ADR-0052's generator case, depths 1–5);
  - `h`/`h+1` per run at one width.
- **Class 11/35 (a referee that agrees with the bug).** With `k_q(typed column) = 0` in the referee table,
  generated trees must fail. Golden trees pin each table row: a three-level chain per algorithm, with
  hand-computed `Q` and `W`.
- **Class 62.** Unchanged, and stays green.

## Generator edit

- `generated_chains` gains every ordered pair of container kinds:
  - typed row, column and stack;
  - flex row and column;
  - row-wrap and column-wrap;
  - grid and fr-grid;
  - ratio, baseline row, and a percentage-height child.
- Each pair runs at depths 8, 16, 32 and 64 on four schedules.
- R5 judges marginal slope, keeping its "+1 per 16 levels" variant.
- The generator also gets the two doubling test layouts as rare edits.

## Acceptance

- E1 and E2 report 0 violations over 674 × 24 × 4, plain and cold.
- The doubling variants fault at depth 3, and the table perturbation fails.
- R5: slope ≤ 0 within resolution on every chain pair, or an architect finding naming the growing edge.
- R3: 0 unequal merges. 0 repeats. 0 second layouts.
- `layout_bench` 5000 cold:
  - misses at or below the IMA-KEYS value;
  - instructions within ×1.01, interleaved, on a quiet machine.
- Chrome goldens, the 661-case ratio matrix, the 6,688 Taffy fixtures and the five Taffy oracles stay green.
- #1127 and #1133 are resolved with the K0 lines for their seeds.

## Out of scope

- Deleting D084–D095 and D397, and making the law a release cap: IMA-GATES.

## K0 corrections (D442, supersedes the invariant, K1, K2 and the acceptance above)

K0 shows that no count law is sound here: research note §11. Three things fail:
- transfer from block size to inline size (column-wrap, Flexbox §9.9.2; Chrome agrees);
- 739 live re-asks that have no parent run;
- 287 edges that multiply legally (mean 2.55) but do not compound.

E1 and E2 are withdrawn, and no count is gated.

**K0 (done).** The counters and the edge report stay as a diagnostic, not as a gate. Keep the TSV writer.

**K1 (replaces "fix violations").** Seeded deep random chains.
- A generator draws a sequence of container kinds, slots and styles, length 64. Use every kind the layout
  generator makes, including ratio, baseline and percentage-height edits.
- The referee lays out prefixes at depths 8, 16, 32 and 64 on four schedules, plain and with `GUI_COLD_CHECK=1`.
- The pass condition is a per-node work slope against depth of ≤ 0 within resolution. Keep the chain pairs.
- These broken variants must go red:
  - built-in `TraceVariant`s that ask `h`/`h+1` and `2w`/`2w+1` per run, caught by depth 16;
  - D420's "+1 per 16 levels".
- A positive slope stops the work and goes to the architect, with the edge report and a Chrome control.

**K2 (replaces the check when a question is asked).** Compose's rule on user layout edges only.
- One `Measure` and one `Layout` per child per user run, plus any number of reads of the `Intrinsic` pair.
- A second `Measure` is refused with the fault answer (class 50).
- `2w`/`2w+1` as a user layout faults at depth 1.
- Built-in algorithms are never refused.
- Before any code, consult performance-dx-lead: this changes ADR-0052's `Solver` API.

**K3 (unchanged).** Delete the `e(v)` model code (`reads.rs` `measure_bounds`, `ima::bounds`, the model == engine
assertion), and drop the old K2's engine-side E1/E2 check.

**Dropped.** The flex-row baseline change (old K1) goes to performance-dx-lead as a performance-only proposal.

**Acceptance:**
- The seeded deep-chain R5 passes, and catches its variants.
- The user-layout fault fires at depth 1.
- R3 exact, 0 repeats, 0 second layouts.
- The `layout_bench` misses and instructions hold.
- Goldens and fixtures stay green.
- #1127 and #1133 are resolved as legal CSS, citing the Chrome control and the deep-chain run over their seeds.
- Performance-only rules, such as Blink's size-based reuse of a fixed block size equal to the open answer. These
  are proposed separately to performance-dx-lead. They are not part of the bound.

## K1 corrections (D444, issue #1137; research note §12)

**Keep:**
- the deep-chain generator;
- the pair and seed drivers;
- the K0 edge report;
- the 244-box Chrome golden of the pair.

**Replace the prefix slope (8/16/32/64 as separate trees) with the block rule:**
- One tree per chain: a warm-up block, 4 repetitions of a 16-level block, then the bottom word.
  - For a pair, the block is the pair repeated to 16 levels.
  - For a seed, the block is the first 16 levels it draws.
- Lay each tree out under available width `MaxContent` and under available width 0, on four schedules, plain and
  with `GUI_COLD_CHECK=1`. 400 px and other limits are reported only.
- `work(r)` is the observer requests, hits included, to repetition r. The gate is `work(r+1) ≤ work(r)` for
  r = 2, 3. There is no fit and no tolerance.

**Broken variants (red first, in both regimes):**
- the "+1 per 16 levels" variant;
- `trace::branch` `h`/`h+1` and `2w`/`2w+1`;
- new: "+1 question per ancestor of the same kind".

**Expected results:**
- Typed row → column-wrap passes. Its blocks are (6, 24)×8 free and (9, 36)×8 constrained.
- Seed 0's block decides #1137's second case. If it fails, stop and report the edges where `Q` rises in the block,
  with K0's lists. That is an algorithm finding for the architect, not a referee change.

**#1139.** Cut the subtree under seed 0's level-13 fr grid into a pure-CSS fixture with no typed stack, and
compare it with Chrome 145. A box that still differs is filed as a layout correctness bug with a golden.
Otherwise the control documents the stack-translation limit.

**#1137** resolves when both drivers pass the block rule, with the row → column-wrap TSV lines as evidence.

## K1b corrections (D445; issues #1140, #1141)

### #1140: the root cause is an eager baseline in every measure

**What the trace shows** (`ima-edge-blocks.tsv` lines 354–389). Each node at block level k receives the open
probe and then the heights 20, 10, 5, 2.5 and so on, one per ancestor pair above it. The list grows by one value
per pair of levels, at one width (W = 1). Each value is created and then carried down:

1. **Creation at every level, in a measure run at open height.** Two paths ask the first or stretched child for a
   measure at the *stretched* line height (20, from the 20 px side word), only to read a baseline for the
   measure's own answer:
   - the single-line flex row in `row.rs:1297-1311` (`ComputeSize` → `final_input` → `child_layout`, first
     baseline);
   - the typed row's `need_line` re-ask in `typed.rs:1609-1628` (`need_line = q == Q::Both`).

   No ancestor in the chain aligns by baseline. That baseline is computed because D402 and D418 put baselines in
   *every* answer.
2. **Carried down, never collapsed.** The 50 % child resolves 20 → 10 (`typed.rs` `limits`/`resolve`). The next
   typed row receives the stretched known height (`typed.rs:1259-1270`, `across` at `:1534-1549`). Its own
   measure at that height repeats step 1. Every node reads its block size (a percentage descendant, D441's read
   bit, which is set correctly), so projection keeps every value apart.
3. **Result.** A node at depth d receives about d/2 distinct heights, so the total is quadratic. The percentage
   read is not the bug: it is the channel that faithfully carries the values. The bug is the unrequested baseline
   question that *creates* a new height at every level.

**Fix rule (D445, amends ADR-0055 §2 / D402, D418).** A baseline is computed on demand.
- **The question carries a "wants baselines" bit.** It is a `Measure` input, in `Key.mode`, and the key stays 24
  bytes.
- **When the bit is clear:**
  - the answer carries `Baselines::NONE`;
  - `baseline_reads_height` is not a read, so D430's height clause does not keep the height, and D372 may answer
    a both-known question;
  - the algorithm asks **no question whose only purpose is a baseline**. That covers `row.rs:1297-1311`, the
    typed `need_line` re-ask, and a typed `across` question whose two sizes are already known.
- **The bit is set only by these:**
  1. a parent that aligns those items by baseline: flex and grid `align-*: baseline`, typed baseline alignment,
     and inline formatting;
  2. a parent whose own question wants baselines, for the one child on its first- or last-baseline path (CSS
     Flexbox §8.5, CSS Box Alignment 3 §9.1).
- **`Layout` answers keep their baselines.** They come free from the children's layouts.
- **Peers do the same:**
  - Yoga computes baselines only for a baseline layout (`references/yoga/yoga/algorithm/Baseline.cpp:61-76`).
  - Flutter's baseline is a separate query, computed when a parent asks and cached per constraints
    (`references/flutter/packages/flutter/lib/src/rendering/box.dart:1077-1097`).
  - Blink synthesizes the baseline instead of laying out when there is no baseline alignment
    (`references/chromium/third_party/blink/renderer/core/layout/flex/flex_layout_algorithm.cc:1599-1609`).
- **Residual risk.** A chain that does align by baseline at every level and has percentage heights keeps its
  creation, because it is demanded. If the block rule still fails only on such chains, it goes to the architect
  with a Chrome comparison. It is not patched in the referee.

**Tests, red first:**
- **#1140 pair (class 62, "key disagrees with what the answer reads").** Block work must be flat in both regimes.
  The trace shows {open, one definite} per node.
- **Broken variant.** A baseline-aligning parent that asks with the bit clear must be caught by the cold rebuild
  and the Chrome baseline goldens, because the positions move.
- **Unchanged and green:** D430's centred-line test, the 1084/1031/1033 baseline tests, and `chrome_layout`
  baseline fixtures. Add a golden for a baseline row over a 50 %-height stretched child.

### #1141: the leaf boundary reaches into the last repetition (a different root)

The cause is in the referee's comparison, not shared with #1140.
- Only block 4, the repetition next to the bottom word, changes. It goes up under `MaxContent`
  (313 → 321) and *down* under 0 px (418 → 402). A real accumulation cannot shrink in one regime and grow in the
  other at the same block.
- **Under `MaxContent` the available width is the subtree's natural width, which grows with the remaining
  depth.** It is 5062 at block 3 and 122 at block 4.
- **Only next to the bottom** does the ratio box's transferred width (128 × 2 = 256) exceed that width. So the
  auto/fr grid below gets a third width, with equal answers (lines 543 and 559).
- **This is the leaf boundary, one block wider than D444 assumed.** The root boundary was already excluded
  (block 0, and block 1 compared only as the base).

**Rule fix.** Build 6 repetitions (blocks 0–5). Gate `work(3) ≤ work(2)` and `work(4) ≤ work(3)`. Blocks 0 and 1
form the root buffer, and block 5 is the leaf buffer.
- #1140 still fails before the fix, since its growth comes from the top.
- The four mutations still fail, since they grow in every block.
- A regime change that persists inside the gated blocks under a pinned limit is still a finding.

**Side note, not a gate.** The grid runs V at both the open and the min-content available height with equal
answers, because it still declares the available height (K2). It goes to performance-dx-lead as an
unread-input candidate, not to this task.

### Acceptance

- The block rule (6 repetitions) passes on all 256 pairs and all 674 seeds, under `MaxContent` and 0 px, on four
  schedules, plain and with `GUI_COLD_CHECK=1`.
- The four mutations and the new broken variant are caught.
- R3 exact, 0 repeats, 0 second layouts.
- The pair's 244 Chrome boxes, all baseline goldens, the 661-case ratio matrix and the 6,688 Taffy fixtures are
  green.
- `layout_bench` 5000 cold: misses at or below the current value, instructions within ×1.01.
- #1140 and #1141 are resolved with the block lines. Then #1137, #1127 and #1133 close per D444, and #1139 runs.

## K1c corrections (D446; issues #1142, #1143; standing rule)

### #1142: forwarding was counted as reading (the D441/D445 family)

**What the trace shows** (`ima-edge-d445.tsv` lines 386–481, levels 32–34 at 0 px). Each node at width `w` gets
V at the available heights `<U`, `<980`, `<960`, … down to `<700`, one per wrapping row above it, plus one
layout. Every one of them answers 660. W = 1, and Q grows by one per pair of levels. The answers are equal, so no
reader consumes the limit.

**Code path:**
- `flex.rs:438` reads the whole available size up front (`inputs.available()` → `reads.rs:192-200`, which records
  `Reads::LIMIT`).
- `flex.rs:1799-1846` (`determine_hypothetical_cross_size`) forwards the container's available cross size into
  each item's V probe (`child_available_cross`).
- The single-line row records the read the same way whenever any child is a container (`row.rs:1095-1110`).
- So each container on the chain "reads" the limit only to forward it. Its key keeps the value. Its own child
  receives it, forwards it, and keys it again. At the bottom the word does not read it at all.
- Each wrapping row's layout at its definite height adds a new limit (980, 960, …), and every node below keeps
  it. That is additive accumulation, quadratic in total.

**Fix rule (within D441 and D445): forwarding is not reading.**
- A container records `LIMIT` on itself only in two cases:
  - its own arithmetic consumes the available height (column-wrap line breaking, a stretch or clamp against it);
  - a child that received the forwarded limit recorded `LIMIT` in its answer, propagated up as D441 already
    propagates percentage reads.
- This means `flex.rs:438`, `block.rs:394`, `stack.rs:688` and `grid.rs:435` read the width eagerly and the
  height lazily.
- Blink keys the available block size only when the block length stretches against it
  (`references/chromium/third_party/blink/renderer/core/layout/layout_utils.cc:66-77`).
- **Test, red first.** The #1142 pair must be flat in both regimes. Add a broken variant that records `LIMIT` on
  forwarding and must split again. A column-wrap item under a flex row must still split by limit; this is
  `keys::wrapped_column_reads_available_height`.

### #1143: a size coincidence that depends on remaining depth (a referee artifact)

**What the trace shows** (`ima-edge-d445.tsv` lines 482–673, levels 49–51 against 65–67).
- At level 49 the baseline row's child answers 158 under both the min-content and the open probe. So its two
  baseline B probes (`=158/min`, `=158/U`) project to one known height.
- At level 65 the same child answers 112 and 126, because its subtree is shallower. That gives two B probes, and
  the column-wrap below runs one more B.
- The work goes 402, 402, 402, 408, 408: **one step, then flat.** Accumulation would keep rising. The count
  depends on whether two content-derived heights happen to coincide, and that changes with the depth below every
  block. This is the same kind of boundary as #1141, not a new engine multiplier.

**Engine improvement (within D445 and ADR-0055 §2, optional for the gate).**
- The baseline-alignment pass asks a V probe and then a B at the probe's answer height, only for the baseline.
- With baselines in answers, the hypothetical cross probe can be asked as a `Both` with baselines wanted, and the
  second question dropped. That is one question, as in Blink's line sizing (`flex_layout_algorithm.cc:1599-1609`).
- This removes the coincidence dependence at this edge.

**Referee rule (D446 amends D445's block rule).**
- 8 repetitions: blocks 0–1 are the root buffer, block 7 is the leaf buffer, and blocks 2–6 are gated.
- **Fail when work rises on at least 2 of the 4 gated transitions.** A single step that does not recur is
  reported in the edge report as a diagnostic cluster. It is not a gate failure.
- What still fails, and why:
  - #1140, #1142 and all four mutations rise on every transition.
  - Accumulation of one question per 32 levels rises on 2 of 4 transitions.
- The stated limit: growth slower than one question per node per 64 levels is below the resolution of this
  referee.

### Grid baseline limitation (handoff, within D445)

When the grid itself must supply a line, it asks for lines only from its baseline contributors. These are the
items in the first row that holds an item and participate in baseline alignment, or else the first such item in
grid order (CSS Grid 1, "Grid Container Baselines"). It does not ask from all final cells. Add a test with a
3 × 3 grid under a baseline row: only the contributor gets demand, and the line matches Chrome.

### Standing rule for this sweep (D446)

1. **Run to completion.** Both drivers run all 256 pairs and all 674 seeds, plain and cold, on four schedules.
   Collect every gate failure, every single-step diagnostic, every R3 merge and every Chrome difference into one
   TSV. Do not stop at the first failure.
2. **Cluster** the failures by their first differing request. That is the first request present in block r+1 and
   absent in block r, keyed by:
   - the parent algorithm and the child algorithm;
   - the differing field: inline, available block, known block, percentage, definiteness, baseline demand or
     intrinsic;
   - the code path that sends it.
3. **Diagnose each cluster from its trace with four questions:**
   1. Which value is new per block?
   2. Which run first sends it, and at which code path?
   3. Who keeps it apart? That is, which recorded read keys it.
   4. Does any reader consume it? Equal answers across its values mean no.
4. **Fix the cluster directly** when the fix stays inside the existing rules:
   - D441: reads are recorded where they are consumed; forwarding is not reading; reads propagate from children.
   - D445: ask only what a reader consumes; baselines on demand.
   - ADR-0055 §1–§3: the `Intrinsic` channel, baselines in answers, projection.
   - D437 and D438: one rule, one definition.

   Every fix needs a red test on its cluster first. The Chrome goldens and the `depth_chrome` boxes stay
   unchanged, and R3 stays exact.
5. **Escalate to the architect only when one of these holds:**
   - the fix would change a contract: a new question kind, a new read bit, a change to what an answer carries, a
     user-facing API, a box moved off Chrome, or any constant or tolerance;
   - the values are consumed (the answers differ) and the growth persists, which is possible genuine CSS cost;
     bring a Chrome control;
   - the cluster is a referee artifact that the single-step rule does not cover;
   - two fix attempts on one cluster failed.
6. **Report clusters** in the handoff as a table: cluster, cause, fix, test, and before/after block work. Escalate
   in one batch per sweep, not one cluster at a time.

**Acceptance (unchanged in substance).**
- The 8-block rule passes on all 256 pairs and 674 seeds, plain and cold, on four schedules.
- All mutations and broken variants are caught. R3 is exact.
- The Chrome goldens, `depth_chrome` and the baseline fixtures are green.
- `layout_bench` misses are at or below the current value, with instructions within ×1.01.
- #1142 and #1143 are resolved. Then #1137, #1127 and #1133 close as D444 says.
