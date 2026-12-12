# L2F-BASELINE r2 Codex verification

I verified the four r1 findings, the ADR correction and the requested deferral mechanism on macOS. All 23 filtered checks per mode passed, including five r1 appendix tests and two temporary negative controls. I ran the ADR lookup in both modes too. Engine paths below are relative to `crates/gui/src/layout/engine/`.

| r1 item | Plain | `GUI_COLD_CHECK=1` | Evidence |
| --- | --- | --- | --- |
| 1. Padded text | FIXED | FIXED | `actual_text` and `padded_wrap` agree with fresh measures. Both question orders give height 48 and lines 18 and 42 for “test test”. The fixed-height fixture retains last line 13. Both paths use the inset-adjusted constraints at `leaf.rs:268–272`. |
| 2. Sibling placement | FIXED | FIXED | `both_dirty` recorded exactly one fill placement at 60 × 20. The earlier 80 × 20 placement is gone. See `mod.rs:2302–2316`. |
| 3. Height-dependent custom line | FIXED | FIXED | `leaf_reads_height` agrees with the fresh line at 20 after height changes from 20 to 40. The appendix needed the new `baseline_reads_height: true` field. An undeclared measure also keeps both lines at 20. See `mod.rs:353–380,1515,1805`. |
| 4. Projected repeat | FIXED | FIXED | `projected_repeat` still executes all three requests. The gate now faults on the second execution of the first projected B. The generated test checks both region bounds and distinguishes raw repetition under `Precision::Off`. See `cache.rs:779–812,906–913` and `crates/gui/tests/typed_layout.rs:5462`. |
| ADR-0027 NIT | FIXED | FIXED | Line 45 restores the historical count of zero. Lines 518 and 659 agree on withdrawal of the exception and one placement per pass. |

## Deferral mechanism

- **Proposal ownership.** At `mod.rs:2305–2316` an empty cache or multiple dirty slots with any in-flow non-boundary child defers the pending paths before jobs run. The predicate examines all dirty slots regardless of edit order. A fixed boundary requires both dimensions and coverage of the probes that the parent used (`mod.rs:1700–1715,3096–3122`). Independent boundaries can run locally. A viewport change invalidates the pending root, whose final placement stays with the viewport pass (`mod.rs:2024–2055,2406–2413`).
- **Obligations.** Both paths call `collect_child_work` (`mod.rs:2239–2288,2358`). It routes `reposition` to a valid hoisted slot or propagates it upward, translates `anchor_moves` through `move_anchor` with a stale fallback, and transfers `place_slots` and `overflow_deltas` to the parent. The owner consumes matching work and forwards unmatched work. Remaining root work forces a fresh pass. A successful size verification cannot cancel repositioning (`mod.rs:1040–1076,2029–2039,2373–2396,2427`, `overflow.rs:344–357`). The anchor, hoisted overflow and shrink checks passed.
- **Generator sensitivity.** The paired generators at `crates/gui/tests/typed_layout/baseline_edits.rs:85,140` exercise 24 pairs each across four schedules and alternate edit order. They compare the final proposals and geometry with fresh trees and check pass counts. I independently injected the two r1 failure behaviors at the test boundary. Running the fill at its prior proposal before the root in the same trace produced `2 layouts (1 allowed)` despite correct final width. Withholding the inset notification while delivering the equal-width text edit produced x 10 against cold x 30. The same pass and box checks used by the generators rejected both controls. These were temporary harness controls. The permanent paired tests exercise production code, with their red runs against r1 recorded in the handoff. The permanent broken precision, stale slot, provisional placement, dropped line, ratio and boundary checks also passed.

## Reproduction

I used `SHADCN_RS_AGENT=L2F-BASELINE` for every build. I ran each command with `GUI_COLD_CHECK` unset and again with it set to `1`. I removed the temporary appendix and control file after verification.

```sh
export SHADCN_RS_AGENT=L2F-BASELINE
rg -n '^\| Baseline alignment|D398 withdrawn' docs/adr/0027-*
cargo test -p gui --features testing --test poc_l2f_r1_codex -- actual_text padded_wrap both_dirty leaf_reads_height projected_repeat --nocapture
cargo test -p gui --features testing --test typed_layout -- baseline_edits:: baseline_cells_use_the_projected_proposal --nocapture
cargo test -p gui --features testing --test overflow_measure hoisted_shrink_keeps_the_fixed_row_budget -- --exact
cargo test -p gui --features testing --test overflow_measure static_position_move_survives_an_intermediate_cache_hit -- --exact
cargo test -p gui --features testing --test typed_layout -- an_escaping_label_in_a_hoisted_box_updates_its_containing_block positioned_generator_detects_a_stale_slot_after_reorder positioned_overflow_follows_its_owner_after_reorders_and_edits baseline_generator_catches_provisional_placement baseline_generator_catches_a_dropped_answer the_referees_catch_a_ratio_run_that_lays_out_what_it_drops the_referees_catch_a_boundary_judged_by_its_size_only
cargo test -p gui --features testing --test poc_l2f_r1_codex control_ -- --nocapture
```

PASS
