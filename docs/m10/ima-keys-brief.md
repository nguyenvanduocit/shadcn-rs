# IMA-KEYS brief (engine lane, cap 3; engineer: codex gpt-6.3-astra xhigh)

**The decisions that govern this task:**
- ADR-0055 §3 (keys), §5 (gates) and §6 (cap);
- D416, D417, D419 (#1085's exit), D420, D421 (cap), D430 (the B key), D437 and D438;
- D439, this brief.

The rules this task works against stay in force until IMA-GATES (D417): D397, D403 and the D372 path as narrowed by
D430. Design background is in `docs/research-2026-12-12-layout-bridge-root.md`, §4.3 and §4.6.

## Why this is a loop, and what breaks it (D422)

Signs of the loop:
- #1085 has been re-homed four times: L2F → L2F-RATIO-DEPTH → IMA-KEYS, after the earlier L2-COUNTS rounds.
- L2F-RATIO-DEPTH is parked.
- Every count rule since D084 was rewritten once a deeper chain turned up.

IMA-TRACE's per-level diagnosis (`docs/m10/ima-trace-handoff.md` §"Issue 1085") classified each new question:
- **M1, a height at an intrinsic width.** IMA-INTRINSIC removed it: 0 intrinsic-origin overruns at b622107f.
- **M3, a partner question that differs only in an input the answer does not read.** This remains. At every level
  the inner flex column also runs a request that changes only the available-height keyword and gets the same
  answer. The model report shows the same thing: `[28, 0, 260, 0, 0, 0]`, that is 28 over-bound nodes and 260
  repeats or equal splits.

**Mental models.**
- **First principles.** A key may hold only what the answer reads. Everything else in the request is noise that
  costs a run.
- **Inversion.** Make an unread input impossible to key on: store and look up by a projected key compared with
  `==`. Today a predicate tries to recognise equivalent questions (`cache.rs:185-227`, `answers`, `same_width`,
  `answers_at_width`, the `free` flag). Make a read that the projection dropped impossible to miss: record each
  read where it happens, and fault when the node did not declare it.
- **Chesterton's fence.** Each conservative flag guards a real read. `heights_read` (`mod.rs:1565-1612`) says
  "anything else reads it" for block, every CSS container with a ratio, and the available height of a single-line
  flex column. They were added because a narrower guess once gave a wrong answer (issue 91, D084, D091). A
  replacement must keep their soundness, so a recorded read is checked against the declaration.
- **Single source of truth.** One function, `Key::project(input, reads)`, defines "the same question". It is used
  by the store, the lookup, D397(b)'s cell (D430) and the IMA model. No second judgement survives.
- **Theory of constraints.** The model has no other open overruns. Every remaining one is a key that holds an
  unread input. The bottleneck is the key, not the algorithms.
- **Independent oracle.** R3 already asks a fresh, uncached subtree the raw question. It needs no change. It is
  the referee for every merge this task creates.

**Peers, read for understanding.**
- **Blink** keys a cached result on the inputs the result recorded that it read. The available block size counts
  only when the box's block length stretches, or its block size is fixed (`layout_utils.cc:66-77, 79-111`). The
  percentage block size counts only when the fragment marked itself `DependsOnPercentageBlockSize`
  (`layout_utils.cc:103-108, 270-290`). The flag is set while laying out and propagated from children
  (`block_node.cc:1163-1166`). A flex column is measured with an indefinite available block size
  (`flex_layout_algorithm.cc:799-810`).
- **Taffy** keys on the full `known_dimensions + available_space` pair. It reuses an entry when a known dimension
  equals the cached size (`size_is_valid_for`), keeps 9 slots, and evicts them in round-robin order
  (`taffy/src/tree/cache.rs:10, 272-300, 343-351`).
- **The gap.** Blink's recorded dependencies are sound but checked one entry at a time, with no bound on distinct
  questions. Taffy bounds memory and admits repeats once its slots wrap. Neither gives "no repeat per pass" by
  construction. A projection compared with `==`, from declared reads that are checked against recorded reads,
  gives both.

## The work (round 1)

**K0. Re-diagnose first (no engine change).** Run these at HEAD:
- `ima_trace_ratio_chain_diagnosis` at depths 8, 12, 16, 20 and 24;
- the IMA slope harness on #1110's chain;
- `IMA_REPORT=1 ima_trace_seeded_model_report` on the four schedules.

Record the origin of each new question per level in the handoff. If any increment is M1, stop. That breaks
IMA-INTRINSIC's contract, and it goes to the architect with the raw request (D419 exit).

**K1. Store and look up by projection.**
- **One function.** `Key::project(input, reads) -> Key` zeroes every field the node's declared reads exclude:
  - the available height and its keyword kind, unless `available_height` is declared;
  - the parent size on each axis, unless `reads.parent` declares that axis;
  - the height of a width-only question, unless `width_reads_height` is declared;
  - the height of a both-axes question, unless `width_reads_height` or `baseline_reads_height` is declared (D430);
  - the block definiteness bit, unless the node reads a percentage block basis.
- **What it replaces.** Lookup becomes `==` on projected keys. `answers`, `same_width`, `answers_at_width`,
  `known_height`'s width-entry path and the `free` flag are replaced. D372's hit becomes a hit on the projected
  key.
- **A projected key can never repeat in a pass.** A second insert under an equal projected key is a debug fault,
  not an overwrite.

**K2. Declared reads, from the algorithm, checked against recorded reads.**
- **Declared.** Each algorithm declares what it reads, from its spec, in `heights_read`:
  - **Block:** the available height only when its block length stretches (Blink `layout_utils.cc:66-77`). Its
    width reads a height only through a child whose width does.
  - **Single-line flex column:** no available height (Blink `flex_layout_algorithm.cc:799-810`). Its width
    follows its items' (D084).
  - **Column-wrap:** reads the available height. This is the declared exception (ADR-0055 §3).
  - **Grid:** keeps today's rule.
  - **A ratio box:** declares its reads through `ratio.rs`. It is not "anything else" (§9.1 L7: it reads its own
    resolved inline size and the containing block).
- **Recorded.** In test and debug builds, each read is recorded where it happens: the available height consulted,
  a percentage resolved against the block basis, a child's recorded reads passed up. This follows Blink's
  `DependsOnPercentageBlockSize`.
- **The check.** A recorded read the node did not declare is a fault that names the node and the read. Release
  builds record nothing.

**K3. No eviction within a pass (ADR-0055 §3).**
- When the 16 slots are full mid-pass, entries go to a per-pass overflow and nothing is replaced. The second-chance
  hand runs only in `evict_sizes`, at the next invalidation.
- `Key` stays 24 bytes. `MEASURE_SLOTS` stays 16.

**K4. #1132 (item 0, done separately before K1).** Move `row.rs:881-905`'s flex-fraction arithmetic into
`flex_item.rs` beside D438's nine entries, and call it from both paths.
- **Why it stays in this task.** It is D438's class 58 hole, found by this engineer's last review, in files they
  just wrote. It is independent of keys. Re-homing it again would bounce an issue for no checkable gain.
- **Test.** A stale-copy variant in `row.rs` is caught by the MinContent/MaxContent referee or the Chrome goldens.

## Failure-class tests, red before the code

- **Class 59b (new, proposed): a key that disagrees with what the answer reads.** One test per direction.
  - (i) **Unread input kept.** A single-line flex column asked at the MinContent and then the MaxContent available
    height, same width. Today 2 runs; after the change, 1 run and 1 hit. Seeds 3 at width 66 and 1000000 at width
    6, from #1126.
  - (ii) **Read input dropped.** Broken variant `project_drops(available_height)` on a column-wrap, and
    `project_drops(baseline)` on a centred line (D430). R3 must catch both as unequal merges.
  - The class text lands in `docs/failure-classes.md` with the next free number. The tree already uses 59 for
    another class, so "59b" is a placeholder until then.
- **Class 13.** A node resized 1,000 times keeps at most 16 entries after each invalidation trim. A mid-pass
  overflow is drained at the trim.
- **Class 11 / 35.**
  - The undeclared-read fault must fire on a variant that declares a single-line column reads no available height
    while its algorithm consults it.
  - A variant that evicts mid-pass must be caught (the existing `ima_trace_variant_eviction`, kept red against the
    variant).
- **Repeat by construction.** A variant that inserts twice under one projected key hits the K1 debug fault.

## Generator edit (seeded layout generator, `typed_layout.rs`)

The generator gains:
- single-line flex columns asked under both keyword available heights;
- column-wrap beside them;
- centred-baseline lines (D430);
- percentage-height children toggled under ratio and baseline ancestors (#1127's shapes);
- #1110's `fr grid > flex row > flex column` and #1085's `RATIO_CHAIN` as chain shapes at depths 8 to 24.

Every step is judged by:
- R3, fresh-subtree answers;
- the undeclared-read fault;
- the IMA model;

each on the four schedules, plain and with `GUI_COLD_CHECK=1`.

## The cap this task sets (D421; it feeds #1098)

`M(v) ≤ 2 + 2·e(v)` distinct projected measures and 1 layout per node per pass.
- **The refinement this task adds:** `e(v)` counts only the ancestors that introduce proposals **on an axis v
  reads**, as recorded under K2. A ratio box or a baseline row adds block-size proposals. Under K1 those reach
  only descendants that read the block size. A width-only leaf under a `RATIO_CHAIN` therefore has `e(v) = 0`.
- **Where it runs.** The IMA model computes it per node. The engine computes it at settle, under the test feature,
  and the generator compares the two.
- **#1098 changes in one clause.** The ADR-0052 §3 cap is `2 + 2·e(v)` with `e(v)` per read axis, as above. It
  stays EXTEND-ADR's amendment, and nothing else in it changes.

## Per issue

| Issue | Canonical rule | Root cause at HEAD | Fixed by | Acceptance |
| --- | --- | --- | --- | --- |
| #1085 | §3, §5's R5 (D420); D419 | M3: the inner flex column keys the available-height keyword it does not read (`mod.rs:1608-1611`, `(true, width)`) | K1, K2 | R5 marginal growth ≤ 0 within resolution at depths 8/16/32/64, four schedules; `issue_1085_*` un-ignored; D403 tail still passes |
| #1110 | §3, R5 | Re-diagnose at K0. Expected: M3 through block's "reads everything" (`mod.rs:1584-1590`) under the flex row | K1, K2 | per-node and marginal slopes 0 within resolution, four schedules |
| #1126 | §3 | as #1085 (single-line column, available height) | K1, K2 | each affected node ≤ 2 distinct measures, 0 unequal merges, identical baselines |
| #1127 | §3, §5, e(v) refinement | Expected: an unread definiteness bit or available height on the ratio and baseline proposals | K1, K2, the cap refinement | all six nodes within `2 + 2·e(v)`, with exact cold answers. If a proposal stays distinct under recorded reads, go to the architect with the ancestor and the proposal (§5) |
| #1132 | D438 | the flex-fraction formula duplicated in `row.rs:881-905` | K4 | both paths call `flex_item.rs`; the stale-copy variant is caught |

**Numbers for the whole task:**
- **IMA report.** 0 over-bound nodes, from 28. 0 second layouts. 0 repeats, by construction. Every equal split is
  listed with the recorded read that keeps it apart. 0 unequal merges. 0 intrinsic-origin overruns. This holds
  over 674 seeds × 24 edits × 4 schedules, plain and cold.
- **`layout_bench` 5000 cold.** Misses at or below 145,005, on both schedules, through the `LAYOUT-BENCH-MEASURE`
  ratchet; a fall is expected. Single-thread instructions at or below ×1.01 of the before value (#1097,
  performance-dx-lead's margin). The before and after runs are interleaved, on a quiet machine.
- **Kept green:** the Chrome goldens, the 661-case ratio matrix, the 6,688 Taffy fixtures and the five Taffy-oracle
  tests.

## Out of scope

- **Making the model a gate and deleting D084–D095 and D397.** That is IMA-GATES (D417). This task leaves those
  rules running and must pass them.
- **#1121 (GRID-RATIO).** The general grid's ratio exception. Taffy fixes the item's size before the item answers
  (D434).

## r2 corrections (D441, after r1: Codex 5 IMPORTANT, Claude 1 IMPORTANT and 1 PLAUSIBLE)

D440 withdrew the cap section and #1127. K3, K4 and K1's single judgement stand. **K2 is replaced.** Its "declared
reads" were rebuilt from style (`reads.rs`, `heights_read`, `container_heights_read`, the `child_totals` flags), so
the debug check repeated the declaration (class 11). Reads made elsewhere slipped past both the key and the fault
(class 62). The examples:
- definiteness at `flex.rs:727-729, 1022, 1385` and `ratio.rs:240`;
- the available height that `inline.rs:87-96, 263-272, 301-313` forwards.

### (1) Reads are recorded by construction

**The input type.** The engine algorithms no longer see `LayoutInput`. They get an `In<'_>`:
- It wraps the raw input and a `Cell<Reads>`, a `u8` bitmask.
- It has one getter per masked field, and each getter sets its bit.
- The raw input is a private field, as `IntrinsicCx` hides measure and layout. The compiler finds every site
  (about 200 field reads across the engine).

**The masked fields.** Seven bits:
- the available height, value and kind;
- the block definiteness;
- the parent width;
- the parent height;
- each margin-collapse bit;
- the known height of a width-only or B question.

The known width, the available width, the width's definiteness, the axis, the run mode and the sizing mode stay in
every key.

**Forwarding is reading.**
- Copying a masked field into a child's input or a measure call goes through the getter, so it records. This is a
  sound over-approximation, and it needs no propagation logic. It covers inline's forwarded height and every
  "child reads it" case.
- A leaf is given only what its `MeasureReads` declares. The adapter passes a neutral value for anything else
  (`MaxContent`, `None`). A user leaf therefore cannot read an input it did not declare. This closes N2 by
  construction.
- Code that runs inside the Taffy crate (the root, absolute boxes, the general grid) sees the raw input, so its run
  records all bits.

**The key is what the run recorded, stored with the answer.** This follows Blink's per-result dependencies
(`layout_utils.cc:66-111`).
- Each entry keeps its `Key` and its run's `Reads`.
- A question hits an entry when `(key ^ entry.key) & mask(entry.reads) == 0`.
- **Why it is sound.** A run that did not read a field took the same code path for every value of that field.
- **It stays one judgement.** That one function serves the store, the lookup, retained placement (`stack.rs`
  `final_plan`, `final_answer`), D397's cells and the trace. It replaces K1's `project(input, reads)`.

**What is deleted:**
- K2's declarations: `heights_read`, `container_heights_read`, the `consume` check in `reads.rs`, and
  `child_totals[4,5,8]`;
- `Reads::{available_height, width_reads_height, baseline_reads_height, known_height}` and D430's flag logic. D430's
  rule becomes a consequence: a centred line's baseline reads the known height, so that bit is recorded;
- D372's separate path.

**Cost.**
- One `or` per getter call.
- One `u8` per entry, kept beside the 24-byte `Key`, not inside it.
- A masked compare over at most 16 entries plus the pass overflow. The current predicate already does about the
  same work.
- Gates: `layout_bench` 5000 cold misses at or below 145,005, and single-thread instructions within ×1.01 (#1097).
  Recording a forwarded field can cost a few misses where a child ignores it (Codex's efficiency note). That cost
  is accepted and recorded; it is not tuned with a declaration.

### (2) Keeping `definite[1]` in every key is not the r2 fix

It is sound for definiteness, as the base was, but it leaves the class open:
- inline's forwarded height (Codex 2);
- margin modes (Codex 3);
- every future read made outside a style rule.

That makes it the cheaper wrong shape that "Build the final shape" rules out. Under (1), a run that reads
definiteness records it, so the key keeps exactly the bits the code used.

### Also in r2

- **Codex 3.** D397's budget identity is the same masked identity, including both margin-collapse bits. Drop
  `BudgetQuestion::from_projection`'s `sizing_mode`-only identity.
- **Codex 4.** R3 compares both components of each collapsible margin set and the collapse-through bit for every B
  answer, in `trace.rs` and `typed_layout/ima.rs`.
- **Codex 5, D418.** Look up a B request at its exact proposal first. A final layout at the same known width and
  height answers it before any natural projection. An imposed height is never treated as the natural height of an
  open request.

### (3) Acceptance and generator edits (all four schedules, plain and with `GUI_COLD_CHECK=1`)

**Generator.**
- **Definiteness toggles at equal numbers.** A parent switches between `height`, `max-height` and a definite flex
  basis, so the child's numbers stay the same and only definiteness flips. The children are column-wrap, ratio
  and percentage-flex-basis. Run both as retained edits and as R3 questions that differ only in
  `known_dimensions_are_definite.height`.
- **A fixed paragraph in a resizing parent.** A known paragraph height, with only the available height changing.
- **Margin-mode pairs.** B questions differing only in a collapse bit, in one pass. They must be distinct answers
  with no repeat fault.
- **Placement then an exact B at the same proposal.** It must be a hit.

**Mutations that must go red.**
- A getter that forgets to record: definiteness and available height, one each.
- A store hit that corrupts only a margin set or the collapse-through bit (R3).
- A lookup that ignores the entry mask (R3).
- A `compile_fail` doctest proving an algorithm cannot reach `In`'s raw input.

**Repros to keep as tests.**
- Claude F1: the wrap column at 40 indefinite and then definite, and the `max-height` to `height` edit.
- Codex's `basis`, `wrap_layout`, `retained_inline`, `inline_limit`, `margin_cells`, `margin_oracle` and
  `after_layout`.

**Keep.** The R5 chain slopes, the Chrome goldens, the ratio matrix, the 6,688 Taffy fixtures and the five
Taffy-oracle tests.
