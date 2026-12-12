# IMA-TRACE round 2

The four-schedule seeded report found **zero unequal delivered answers**. The round 1 figure of 144 compared outputs across proposals, including dimensions the caller discarded. Round 2 checks every delivery, even the first hit in a pass. With broken cache precision, a tall leaf returns 21 px for a request whose cold width is 84 px. Normal precision passes the same probe.

| Four-schedule seed report | Observations |
| --- | ---: |
| Nodes above the structural measure bound | 8 |
| Nodes laid out more than once | 36 |
| Repeated runs and different executed requests with equal cold answers on the requested fields | 904 |
| Delivered answers that differ from fresh replay on the requested fields | 0 |

IMA-INTRINSIC tracks the row-wrap at seed 1 in #1111 and the flow-root at seed 1000000 in #1112. Each ran six distinct measures against a bound of two on all four schedules. Four measures at each node arose under intrinsic work. The report produced no unequal merge for IMA-KEYS. The orchestrator owns tracking of the typed-first fr-grid depth finding.

## Round 2 referee changes and evidence

The pass observer compares the raw axis, run and sizing modes, known and available sizes, definiteness, parent sizes and collapse flags. Numeric values retain their exact bits. D397 still budgets projected width and height cells until IMA-GATES. The observed measure count and the repeat verdict use the raw requests that actually ran. The trace records the entry input selected by the store, including the source of a derived known-height answer before that answer is stored. The model uses the source only to describe a mismatch.

For each delivery R3 asks a fresh, uncached subtree the raw question. It checks width for a horizontal probe, height for a vertical probe, both dimensions for a both-axis probe, and size and descendant placements for layout. Live placements are captured when the request returns. Hidden layout replays the hidden operation and checks the placements it writes. R2's import test covers grouped and aliased imports of engine keys, pass summaries and counters. Inline children inherit the intrinsic origin of the enclosing request. Unwind clears pending raw and source inputs.

| Filtered regression | Red before the fix, plain and cold | Corrected result |
| --- | --- | --- |
| Broken D372 derived hit | R3 accepted 21 px for the 84 px request | One unequal delivery under Broken, zero under On, including when only the hit is captured |
| Sound horizontal probe at heights 100 and 200 | R3 reported one unequal merge | Both width deliveries pass |
| InherentSize then ContentSize | One measure reported as running twice | Two measures pass, a third execution of the first request trips the repeat rule |
| Uncached probes with known width 40 and available widths 40 and 80 | The pass summary counted one distinct measure | Two requests count separately and repeating the first trips the rule |
| One extra counted request | A single extra request produced positive growth | A one-off at each sampled depth passes, one extra request per node per 16 levels still trips R5 |
| Grouped import from the adapter | `use super::{Key as Alias}` passed | The lint rejects each forbidden import |
| Hidden placement | Cold replay performed visible layout, producing 264 apparent mismatches | The hidden operation agrees in the isolated repro and throughout the seed report |

R5 tests whether a straight line for total requests versus node count can pass within one request of every sample. Each pair constrains the slope to the observed difference plus or minus two requests divided by its node increment. When the intervals intersect, growth is below count resolution. Otherwise it takes the median fixed cost across all pairs and fits per-node and marginal growth across the sampled depths.

The release benchmark with 5,000 rows and 60,003 nodes returned 170,007 misses and 60,000 leaf measures on both schedules. The benchmark links the testing feature and includes the pass observer. Placement snapshots require explicit detailed tracing. Only deterministic counts were measured.

The extra-question variant gives marginal growth of +0.083705 per added node per level. The control gives −0.028646. The grid(auto 1fr) and nested column–row–column controls now have negative slopes for both per-node and marginal work. The typed-first fr-grid still shows marginal growth of +0.079985.

The round 2 scoped `tools/check.sh` passed. The four-schedule edit generator, filtered referee and allocation tests, D397 regression cases, bridge scaling harness, Taffy fixtures and Chrome fixtures passed plain and with `GUI_COLD_CHECK=1`. The #1085 growth assertion remains an explicitly ignored regression owned by IMA-KEYS. The diagnosis ran at all five depths.

## Round 1 evidence


The observer and referees were built on d17b382f, including the L2F-FIX ratio change. Production sizing and cache policy retain their original paths. The test feature samples raw requests before projection, the selected store key, the answer, and whether the request ran. Each root pass has its own identity. A steady pass advances the identity without visiting children. Worker jobs inherit the parent's trace scope.

## Referee proofs

- #1087 went red before instrumentation. An unchanged second root pass returned one previous layout. The pass-scoped summary reads zero. The absolute child in the two-width baseline fixture now records one layout in the second pass.
- Variant 1 used today's flex baseline pass, which already performs the deliberately broken operation. The one-layout assertion failed on the nested flex-column fixture.
- Variant 2 retained only the most recent measure. Asking widths 35, 175 and 35 produced one repeated run. The ordinary store produced zero.
- Variant 3 projected widths 35 and 175 to width 1. The referee ran both original requests against fresh, uncached subtrees and detected one unequal pair under the same key.
- Variant 4 required equal available height. Changing only that height from 100 to 200 produced one cold-equal split. The ordinary store hit.
- With the same text at every level, the depth workload made 95, 207, 345 and 697 requests. A diagnostic parent issuing one additional real request per node per 16 levels changed those totals to 95, 240, 475 and 1,213. Marginal work per added node turned upward. The sibling control made exactly four additional requests per added node from 10 to 100 to 1,000 siblings.
- The five clean-engine assertions were first run against the broken operations. All five failed before the proofs were wired to require these detections.

## Issue 1085

The fixture uses the CSS-first order of `RATIO_CHAIN`, a 400 px viewport, unconstrained block space and the same word at every level. Each entry below counts algorithm runs on the innermost ratio column, its inner flex column and the deepest text leaf respectively. The triples in those columns give M1 / M3 / actual. M2 is absent by construction because RATIO_CHAIN contains no baseline alignment or baseline-only layout request. The reproducible `ASK` output records the raw input, classification and hit or run at every level on the nesting path.

| Depth | Final width | Ratio column | Inner flex column | Text |
| ---: | ---: | ---: | ---: | ---: |
| 8 | 104 | 5 / 0 / 1 | 8 / 6 / 1 | 8 / 0 / 1 |
| 12 | 128 | 7 / 0 / 1 | 10 / 8 / 1 | 10 / 0 / 1 |
| 16 | 152 | 9 / 0 / 1 | 12 / 10 / 1 | 12 / 0 / 1 |
| 20 | 120 | 11 / 0 / 2 | 14 / 13 / 2 | 14 / 0 / 2 |
| 24 | 64 | 13 / 0 / 2 | 16 / 15 / 2 | 16 / 0 / 2 |

The recurring increment is a height probe at a width produced inside an ancestor's intrinsic computation (M1). The inner flex column also runs a partner with only the available height keyword changed and the same answer (M3). At depth 24, for example, the typed node at path level 15 ran vertical measures at 360, 372, 384 and 396 px inside intrinsic work. It measured and placed at its single final width of 260 px.

There is a one-time change between the 16- and 20-level samples. At 16 the deepest leaf already holds the vertical measure at its final width of 152 px from an intrinsic run, and the final-context measure hits. At 20 the final width of 120 px falls outside the intrinsic sequence and its vertical measure runs. The child still measures and places at a single actual width. The 20-to-24 increment remains intrinsic and keyword-driven. This distinction matters to D419, which returns a growing number of genuinely required widths to the architect.

Comparing adjacent repetitions within each tree gives the following marginal runs. One repetition contains the ratio column, the inner column and their typed-row or leaf child. The inner column's side leaf has the same marginal counts as that child. Each row applies through the last repetition present at the listed depths.

| Tree depths | Repetition | Ratio column increment | Inner column increment | Typed row or leaf increment |
| --- | --- | --- | --- | --- |
| 8, 12, 16 | First to second | +1 M1 | +3 M1, +1 M3, −1 actual | +3 M1, −1 actual |
| 8, 12, 16 | Second to third | +2 M1, −1 actual | +2 M1, +2 M3 | +2 M1 |
| 20, 24 | First to second | +1 M1 | +3 M1, +2 M3 | +3 M1 |
| 20, 24 | Second to third | +2 M1 | +2 M1, +2 M3 | +2 M1 |
| All five | Each repetition after the third | +1 M1 | +1 M1, +1 M3 | +1 M1 |

The ignored 1085 complexity gate went red on 298, 850, 2,820 and 9,272 requests at depths 8, 16, 32 and 64. Its fitted marginal growth was +1.45 questions per added node per level.

## Model and migration

The model walks generated descriptions and resets its ancestor count at fixed two-axis boxes. It counts proposal-introducing ratio, wrap and intrinsic-grid ancestors. The generator has no custom user-layout descriptor yet. A source-level test guards the referee module's independence. The adapter uses fresh subtrees for answer comparisons and captures descendants' placements on final layouts. Set `IMA_REPORT=1` on the normal filtered generator to collect the report after edits on all four schedules. Today's model findings are diagnostic. The old D397/D403 gates remain active through IMA-GATES as specified in D417.

Peer tests used for comparison include Blink's `references/chromium/third_party/blink/renderer/core/layout/layout_result_caching_test.cc:51` and Taffy's `references/taffy/src/tree/cache.rs:485`. Both exercise hits and misses through concrete input pairs.

The existing bridge scaling harness also prints IMA slopes for every depth shape on all four schedules under `IMA_REPORT=1`. The typed-first fr-grid shape, for example, had marginal growth of +0.080 on the sequential schedule. The ordinary D403 harness passed. The named 1085 regression checks both the legacy tail and the new marginal judge when run explicitly.

## Round 1 verification

The dedicated seed report exercised the generator's ordinary and special seed families on four schedules. Eight node observations exceeded the structural bound. In every case the bound was two and the node ran six distinct measures, four inside intrinsic work (M1). There were 36 observations with multiple layouts, and 5,660 repeats or cold-equal split pairs. The answer referee also reported 144 cold-unequal merged pairs in today's store. The first unequal pair at each affected node involved a horizontal question. Those counts include observations on multiple schedules. `IMA_REPORT=1` prints the raw pair for diagnosis. These comparisons use the full answer, including fields the current single-axis caller may discard.

The plain and cold four-schedule generator passed. The Taffy fixture test, Chrome layout and Chrome one-pass fixtures passed plain and cold. The steady allocation and first-layout allocation checks passed. The release benchmark counted 170,007 misses and 60,000 leaf measures both sequentially and in parallel on 60,003 nodes.

The scoped `SHADCN_RS_AGENT=IMA-TRACE tools/check.sh` passed on the claimed layout paths. Guard issues #1086 and #1087 are resolved. Issue #1085 remains with IMA-KEYS.

## Merge paths

- `crates/gui/src/layout/engine/cache.rs`
- `crates/gui/src/layout/engine/inline.rs`
- `crates/gui/src/layout/engine/mod.rs`
- `crates/gui/src/layout/engine/trace.rs`
- `crates/gui/src/layout/engine/typed.rs`
- `crates/gui/tests/typed_layout.rs`
- `crates/gui/tests/typed_layout/ima.rs`
- `docs/m10/ima-trace-handoff.md`

contract-tests: ima_trace_review_distinct_available_widths, ima_trace_review_derived_hit, ima_trace_review_sound_width_probe, ima_trace_review_observer_modes, ima_trace_review_integer_resolution, ima_trace_review_lint_super_imports, ima_trace_review_hidden_placement, ima_trace_steady_pass_has_no_questions, ima_trace_variant_drop_read_width, ima_trace_variant_eviction, ima_trace_variant_unused_height, ima_trace_variant_baseline_layout, ima_trace_fixed_columns_keep_the_same_marginal_work, ima_trace_sibling_slope, ima_trace_variant_extra_question_per_sixteen_levels, ima_trace_model_resets_at_a_fixed_ancestor, ima_trace_observes_worker_questions_and_steady_children, ima_trace_referee_imports, ima_trace_seeded_model_report, ima_trace_ratio_chain_diagnosis, the_pass_gate_catches_a_second_layout, the_gate_catches_a_node_that_ran_more_than_its_root_was_asked, an_out_of_flow_child_of_a_baseline_row_is_held_to_one_layout, typed_trees_match_a_cold_rebuild_and_the_model_after_every_edit, the_bridge_region_scales_by_a_constant_factor, layout_allocates_nothing_steady_and_a_constant_on_change, a_first_layout_allocates_no_more_with_the_known_height_answer, taffy_fixtures_lay_out_on_the_retained_tree_as_on_taffy_tree, layout_matches_chrome, one_pass_fixtures_match_chrome
