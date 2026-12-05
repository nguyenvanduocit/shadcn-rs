You are an independent code reviewer. Repo: /Users/firegroup/projects/shadcn-rs (Rust GPU GUI library; crates gui ← primitives ← shadcn), uncommitted working tree.

STRICTLY READ-ONLY, with one exception for repro tests (below). Do not edit any other file, change git state, run cargo clean, or create extra target dirs. Disk is tight, so build only what you need. Other agents are editing crates/chatcn, crates/shadcn, crates/primitives, crates/gui/src/text, crates/gui/src/layout, crates/gui/src/style.rs and other gui files right now; in crates/gui/src/compositor/input_log.rs the Submitted/PresentPending hunks belong to another session. If the build breaks briefly, wait and retry. Failures in those areas are not this round's.

EVIDENCE. No finding may rest on reasoning alone. Every IMPORTANT finding must carry:
1. The code path: file:line for each step of the state transition or ordering that breaks the invariant.
2. A repro test: a concrete test, given in full as a code block, with its inputs, the expected result and the actual result.
3. A run of that repro, with the observed output pasted. To run it, you may create ONE file `crates/gui-pbt/tests/repro_<your-tag>.rs` (an integration test using gui's public API; gui-pbt depends on gui with feature "testing"), run only that target (`cargo test -p gui-pbt --test repro_<your-tag>`), paste the output, and DELETE the file before you finish. Touch nothing else. If the scenario needs crate-private API, give the repro as a unit test (with the module it belongs in) and mark it "not run: needs private API"; it still needs the full code path.
A finding without a repro is at most PLAUSIBLE, never IMPORTANT. Performance findings need a measured number, not an estimate. Say so plainly when a repro did not reproduce; drop that finding.

SCOPE. This task's original scope is: fix four bugs the ephyra property tests found — (1) a reactive computed whose body panicked must compute again on its next read and its readers must converge (issues 434); (2) Signal::trigger/update/replace must not leave state that makes a later written-back batch wake readers (435, 438); (3) gui::list::Selection::splice must not select inserted rows (436); (4) InputLog source text must read back exactly (439). Rank a finding IMPORTANT only if it is a real bug or real performance/allocation problem INSIDE that scope (including regressions the fix introduces in the reactive core). Report real problems outside the scope as OUT-OF-SCOPE, one line each. Minor issues are NIT. Verdict is PASS when there are no IMPORTANT findings.

USER CODE (AGENTS.md "Threat model for user code"). App code that is wrong in ordinary ways is in scope: it panics, calls back into the engine, is disposed while running, or answers late. App code built to defeat the engine is not: mem::forget on an engine guard, a check opened inside PartialEq/Debug/Hash, interior mutability hidden in a value the engine was told is immutable, a destructor that reschedules itself without end. For those, check only that the engine reports a fault naming the cause; a wrong result behind such code is a NIT.

TEMPORARY CODE (AGENTS.md "Bridge rule"). A defect that exists only on the legacy render path, or only where the legacy and run-once paths meet, is OUT-OF-SCOPE with the note "bridge, K8", unless it blocks a migrated component, corrupts state the run-once path reads, or fails a test.

CLASS. Tag every finding: systemic / architectural / long-term / minor. For each systemic or architectural finding, name the root cause in one line.

TINY NUMERIC DIFFERENCES are a NIT unless they accumulate, break determinism or flip a discrete outcome.

Review EPHYRA-FIX round 1 (first review). Files (see `git diff` for each): crates/gui/src/reactive/runtime.rs, computed.rs, signal.rs, tests.rs; crates/gui/src/list/view.rs; crates/gui/src/compositor/input_log.rs (header_text / parse source hunks only); crates/gui-pbt/tests/repros.rs, reactive_graph.rs, selection.rs; docs/research-2026-12-04-ephyra-fix.md. Issue texts: docs/issues.tsv rows containing "EPHYRA".

Claims:
1. New flag::FAILED (runtime.rs): a computed whose run panics gets FAILED with DIRTY|PENDING cleared; refresh_computed and check_dirty recompute it on next read/check; update_computed reports a change when it was FAILED.
2. FollowOnPanic (computed.rs): a reader whose read of a computed panicked stays linked to that computed and hears its next change.
3. CheckGuard in check_dirty: a panic while checking whether an effect must run marks the computeds on that check FAILED and makes the checked effect watch again (a later variant fixed a computed left DIRTY by a panicking check). Read sets stay exact via the existing purge in RunGuard.
4. Slot::forced removed; trigger/update/replace go through Runtime::forced_signal, which marks readers dirty at once and leaves no mark on the signal (like alien-signals trigger / Vue 3.6 triggerRef).
5. Selection::splice splits each range at the cut (rows before `at` stay, rows from the cut's end shift by inserted-removed), merged through `add`; inserted rows (at, after, or inside a selected range) are never selected; "all but some" mode leaves them out.
6. InputLog header_text writes a plain `source` line when the source is one clean line, otherwise one quoted line; parse reads quoted lines exactly; old v2/v3 logs parse as before.
7. Tests: reactive tests a_computed_read_again_after_its_panic_computes_again, a_computed_that_panicked_in_an_effect_computes_again_when_read, an_effect_whose_check_panicked_runs_on_the_next_change, a_reader_that_caught_a_computeds_panic_follows_the_computed, an_effect_that_panicked_mid_flush_runs_once_the_flush_settles, a_trigger_with_no_reader_does_not_wake_a_later_written_back_batch, a_forced_write_that_woke_its_reader_does_not_wake_a_later_written_back_batch, a_trigger_in_a_written_back_batch_still_runs_its_readers_once; seeded generator seeded_panics_and_forced_writes_match_a_full_recompute_after_every_step (300 graphs), shown to fail on four broken variants; list rows_inserted_at_or_inside_a_selected_range_are_not_selected, seeded_splices_match_a_row_by_row_model; input log any_source_reads_back_the_same. gui-pbt repros un-ignored and passing; ephyra reactive_graph, selection, input_log pass on seeds 11/22/33 at 50k tests.
8. The gui-pbt reactive_graph model was changed: for an effect-written copy whose source panics it now reads the stored value instead of predicting it (claimed a model limit, not an engine defect).

Look for:
- docs/failure-classes.md classes touched: panic part-way (class 1), re-entry, disposal mid-flight, stale reads, lost wakeups, extra runs. Say which you probed.
- FAILED flag interactions: a FAILED computed that is disposed; a FAILED computed read inside a batch; a FAILED computed whose sources do not change — does every read re-run the panicking body (acceptable) and does anything loop forever; FAILED inside nested computeds (computed → computed → effect) where the inner panics and the outer catches; panic in an effect that is itself inside a flush, with other effects queued (are they still run, exactly once?); effect run counts staying minimal (no extra runs introduced when nothing panics).
- FollowOnPanic: could it leave a stale or duplicated link, or a link from a reader that did not actually depend on the computed in its last successful run (over-subscription => extra runs)?
- CheckGuard: does it touch nodes outside the panicking check path; correctness when check_dirty recursion unwinds through several levels.
- Forced writes: trigger inside a batch, inside an effect, on a signal with computed readers several levels deep; equal-value set after trigger; that removing Slot::forced changes no existing semantics (e.g. `update` with an unchanged value still notifies?). Check the signal.rs docs match behaviour.
- Hot path: extra work per read/write when nothing panics (the claim is one panic-state check on drop and no allocation).
- Selection::splice: removed > 0 and inserted > 0 together, cuts spanning several ranges, at beyond the end, the except mode, ranges staying sorted/disjoint/apart.
- InputLog: quoting of quotes/backslashes/newlines/leading or trailing spaces/empty source; a plain line that happens to start with a quote in an old log.
- Whether each test would fail with its fix removed, and whether change 8 weakens the property beyond the stated case.

You may run: `cargo test -p gui --features testing --lib reactive`, `cargo test -p gui --features testing --lib list::view`, `cargo test -p gui --features testing --lib input_log` (check crates/gui/Cargo.toml for the exact feature name), `cargo test -p gui-pbt` (single targets with --test), and the same with GUI_COLD_CHECK=1. Short ephyra runs: EPHYRA_TESTS=5000 EPHYRA_SEED=<n>.

Final answer: verdict PASS or FAIL, then findings ranked important / plausible / nit / out-of-scope. Each important finding: class, code path (file:line), repro code, repro output (or "not run: needs private API"). Confirm your repro_ file is deleted. Be concise.
