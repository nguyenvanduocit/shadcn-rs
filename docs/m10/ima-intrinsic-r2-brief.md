# IMA-INTRINSIC r2 brief (engine lane, round 2 of 3)

r1 failed on both reviews:
- `docs/m10/review-ima-intrinsic-r1-codex.md`: 9 IMPORTANT findings, all checked against Chrome 145.
- `docs/m10/review-ima-intrinsic-r1-claude.md`: F1, which has three instances, and F2, five red oracle tests.

The canonical sources are unchanged: ADR-0055 §1 and §4, and D416–D421.

## The root cause, shared by most findings: class 58, one rule computed twice

`intrinsic.rs` re-derives per-item facts that the layout path already computes, and it drops preconditions on the way.
Blink computes min/max-content by running the *same* item construction as layout with a phase parameter. It calls
`ConstructAndAppendFlexItems(Phase::kRowIntrinsicSize)` (`flex_layout_algorithm.cc:2925-2931`); it does not keep a
parallel copy of the rules. ADR-0055 §4 names Blink's `ComputeMinMaxSizes` as the answerer, so follow that shape.

**Rule for r2.** Each context has one item-construction function, and layout and the intrinsic query both call it,
with a phase or space argument. `intrinsic.rs` keeps no copy of these rules:
- stretch eligibility, including auto cross margins;
- the used flex basis, including box-sizing and the clamped hypothetical size;
- the item's own width keyword (min-content, max-content or fit-content);
- float clearance and new formatting contexts;
- margin calc resolved against an indefinite basis (the percentage term counts as zero, the constant term is kept);
- explicit grid tracks when the grid is empty;
- the root's width keyword before the viewport adapter.

Leave as a named, declared exception any rule that cannot be shared (column-wrap is already one).

**Architect corrections (D437, checked against ADR-0055 §1 and §4).** These are canonical where the text above
differs.

1. **What is shared depends on the context, and follows Blink.**
   - **Flex** shares the whole item construction: one `construct_items` that layout and `Intrinsic` both call
     (`flex_layout_algorithm.cc:2925-2931`, `:3056-3075`).
   - **Grid** shares track sizing: the pair is that sizing run in its intrinsic mode
     (`grid_layout_algorithm.cc:263-280`, `:617-620`).
   - **Block** keeps its own min/max loop, because float accounting differs from placement. Blink keeps it separate
     too (`block_layout_algorithm.cc:384-400`). That loop calls the same rule helpers layout calls: the
     clearance-past-floats predicate, the new-formatting-context predicate, and margin resolution.
   - Every rule in the list above is one helper with one definition, called from both paths. Blink's
     `flex_layout_algorithm.cc:917` comment, "mirrors the logic within `BlockNode::ComputeMinMaxSizes`", is the
     anti-pattern to avoid.
2. **The phase is the asking context's type, not a runtime flag.**
   - The shared function takes `cx: &mut impl Asks`. `IntrinsicCx` implements only the intrinsic question, so §1's
     "an `Intrinsic` run asks children only `Intrinsic`" stays a compile-time fact.
   - In the intrinsic phase, a fact that layout reads from a child's measure comes from the child's pair, or the
     item is a declared exception. The declared exceptions are column-wrap, and a `depends_on_block` item, which is
     keyed by its own definite block size.
   - The layout path keeps static dispatch: no `dyn` per item. Performance-dx-lead's margin (#1097) applies.
3. **Codex 8.** A leaf that declares it reads the available height is `depends_on_block`. Its width questions are
   not reads of the pair, because §1's fit-content reduction holds only for widths that read no height. Its
   horizontal answer is keyed on the height it reads (§3's projection). It is not given a height at answer time.
4. **Codex 9.** The pair store follows §3:
   - one entry for a node that does not read its block size;
   - one entry per distinct own definite block size for a node that does;
   - no eviction within a pass;
   - trimmed by second chance at the next invalidation, as the measure cache is.
   The class 13 test resizes 1,000 times and holds the store at or below 16 entries per node.
5. **The cold referee for the pair** must not call `intrinsic.rs`.
   - It derives the pair independently: the node laid out under `MinContent` and under `MaxContent` available
     width, the pre-IMA path that Taffy also takes.
   - Where that disagrees with Chrome, the Chrome golden decides, and the case is recorded with its evidence.
   - Broken variant: a stale copy of one rule helper inside `intrinsic.rs` must be caught by this referee, by the
     Chrome goldens, or by both.
6. **The row.rs fast path (D438, for r3). Option (a); row.rs is not an exception.**
   - **Why not (b).** A declared exception is for a rule that cannot be shared: column-wrap's layout-dependent
     lines, or a size that reads its own block size. row.rs's basis, minimum and hypothetical size are the same CSS
     rules over the same item facts. Keeping a second copy equal with a referee is the arrangement that failed in
     r1 and again in r2 (class 58, and class 11 where the referee shares code).
   - **The change.** r3 moves three rules into shared functions in one module, which `flex.rs`
     (`construct_items` and its phases) and `row.rs` (`generate`, `flex_base_size`) both call:
     - the box-sizing-adjusted basis (`row.rs:591-599, 639-641` / `flex.rs:833-842`);
     - the automatic and resolved minimum main size (`row.rs:765-786` / `flex.rs:1031-1042`);
     - the hypothetical inner and outer size (`row.rs:787-798` / `flex.rs:1330-1366`).
   - **What the shared functions are.** Plain functions over the item's resolved scalars and limits. They take
     what a child answered as an argument, so they never ask the child themselves. They are `#[inline]`, and they
     neither allocate nor dispatch dynamically.
   - **What row.rs keeps.** Its own scratch storage and its own child questions (`view.child_layout`). It keeps no
     rule arithmetic.
   - **Acceptance for r3.**
     1. Codex's r2 call-path repro shows the inflexible-basis case being built and placed through the same
        functions, and it matches Chrome 145 on both paths.
     2. A broken variant that perturbs one shared function changes `row::compute`'s placement and the intrinsic
        pair together. A stale local copy of that rule in `row.rs` must be caught by the pre-IMA `MinContent` /
        `MaxContent` referee or by the Chrome goldens.
     3. Grepping `row.rs` and `intrinsic.rs` finds no box-sizing, minimum or clamp arithmetic on a flex basis.
     4. `layout_bench` 5000 cold stays at or under 145,006 misses. Single-thread instructions stay within
        performance-dx-lead's #1097 margin of the before value.
     5. The r2 gates still hold: 674 seeds × 24 edits × 4 schedules, plain and cold; the Chrome goldens; the 6,688
        Taffy fixtures; and the five Taffy-oracle tests.

## Findings, grouped
- **Shared item construction**, the rule above:
  - Codex 2 (inflexible item basis) and Claude F1(b): 30 / 50 / 50, and 70.
  - Codex 3 and Claude F1(c): an item's own keyword, giving [40, 40] and [60, 60], and 21 and 77.
  - Claude F1(a): an auto cross margin is not stretched, giving 0.
  - Codex 4: floats with clear and with a new formatting context, giving [80, 80] and [70, 120].
  - Codex 5: an empty grid keeps its explicit columns, giving [94, 94].
  - Codex 6: margin calc, giving [35, 35].
  - Codex 7: the root keyword before the viewport adapter, giving [40, 60] for block, flex and grid.
- **Ratio:**
  - Codex 1: the reverse transfer keeps the content floor, giving [120, 120]. That rule is in `ratio.rs`, so call it;
    do not re-derive it (§9.1 L3).
- **Height-reading leaf:**
  - Codex 8: a leaf that declares it reads available height must get that height in its horizontal answer, or it must
    be keyed on it, so the horizontal answer equals the both-axis answer.
- **Bounded history:**
  - Codex 9: the intrinsic pair store must not grow with resizes. Use a bounded store, for example one entry per
    projected key, as the measure cache does, or clear it on the input change. Add a growth-per-resize test (class 13).
- **Oracle tests:**
  - Claude F2: run the five seeded Taffy-oracle tests and make them green: `flex_rows`, `flex_columns`, `flex_wrap`,
    `grid_rows` and `block`, each `*_lay_out_as_taffy_after_every_change`. Where Chrome differs from Taffy, record the
    exception with Chrome evidence instead of loosening the test. Add all five to contract-tests.

## Referee lesson (class 11)

`cold_answer` runs the same `intrinsic::width`, so it cannot catch algorithm errors. Add an external referee for the
intrinsic pair: Chrome goldens for the reviewers' cases, plus the Taffy oracle where Taffy matches Chrome.

## Generator

Make the generator cover the reviewers' cases:
- item keywords;
- content-box bases;
- auto margins;
- floats with clear;
- empty grids;
- calc margins;
- root keywords.

The generator must also catch a broken variant in which `intrinsic.rs` re-derives a rule. One way: a test hook that
swaps in a stale copy of a rule.

## Keep
- 674 seeds x 24 edits x 4 schedules, plain and cold.
- Chrome goldens and all 6,688 Taffy fixtures.
- `layout_bench` at 145,006 misses or fewer.
- Zero intrinsic-origin overruns.

Add an "r2" section to `docs/m10/ima-intrinsic-handoff.md`.
