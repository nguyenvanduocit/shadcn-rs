You are an independent code reviewer. Repo: /Users/firegroup/projects/shadcn-rs (Rust GPU GUI library; crates gui ← primitives ← shadcn), branch m10-style. The change under review is commits ffe2c58 and the fix round on top (`git log --oneline -3`, `git show HEAD`).

STRICTLY READ-ONLY. Do not edit files, change git state, run cargo clean, or create extra target dirs. Disk is tight; build only what you need. Other agents are editing now: crates/gui/src/layout/patch.rs and V2 cold-check test files, crates/gui/src/gpu/* (shader check fixes), crates/gui-display. If the build breaks briefly, wait and retry; failures there are not this round's.

SCOPE. M15 "List và dữ liệu" (plan docs/plan-2026-11-21.md, M15 section; frontiers 4.1, 6.1, 7.3 in docs/): (1) layout cache accepting a colliding key pair; (2) set_estimate O(runs) on the scroll path; (3) stale average estimate when measured heights change; (4) off-screen heights attached to the wrong row after sort; (5) View sort returning in the wrong order on the same snapshot. Rank IMPORTANT only real bugs or real performance/allocation problems inside that scope. Out-of-scope: OUT-OF-SCOPE one line each. Minor: NIT. Verdict PASS when no IMPORTANT.

CLASS. Tag each finding systemic / architectural / long-term / minor; root cause in one line for systemic/architectural.

Review M15 list bugs round 2 (fix round after round 1). Round-1 decisions given to the agent: /tmp/m10/m15list-fix-r1.md (1–7); check each was applied correctly and introduced no new bug. Fix claims: reorder raises the same scroll request as scroll_to so the anchor wins until measured; reorder resolves focus from the current focus owner's key before clearing keys/pins; Views has one worker + one waiting slot, generation checked every 16,384 rows (chunked stable merge sort), superseded builds abandoned; ListState::lend_heights O(1) snapshot + measurement log, Heights::reorder on the worker, reorder_with swaps in and replays logged measurements, falls back to in-place if rows moved since the loan; View stores data ids + id→position, moved_to by id (binary search); sum_tree test-only visit counter (engine_local [Shared]). Admitted: Views needs the shown view at creation, ids unique; old view's Arc buffers may free on UI thread. Files: crates/gui/src/sum_tree.rs, crates/gui/src/layout/engine/cache.rs, list/{extent_tree,view,virtual_list,mod}.rs, crates/shadcn/examples/stress/scenes.rs, crates/gui/tests/extent_alloc.rs.

Claims:
1. Cache key: each axis stores a kind tag (known, definite, min-content, max-content) next to exact bits; absent parent size has its own flag; key stays 24 bytes (compile-time assert). Test a_known_size_and_an_available_space_never_share_a_key.
2. Extent tree: unmeasured rows hold no height; tree sums measured heights and counts unmeasured, lookups price unmeasured at the estimate; set_estimate removed. extent_alloc.rs: measuring a row on 20,000 runs < 64 allocations (old: 1,318).
3. Estimate = mean of heights held now; list's own count/sum removed. adjust_row_height now moves the mean (behaviour change; test updated). Test the_estimate_follows_measured_rows_that_change_height.
4. ExtentTree::reorder and ListState::reorder(rows, to): heights move with rows; anchor and focused row remapped; window/keys/pins rebuilt; cost ∝ measured rows. View stores data-row positions (worker thread), gains position/moved_to. Stress big_table calls reorder. Random test vs plain vector covers reorder and reset.
5. Views numbers each request and delivers only the latest result; View::spawn removed. Test of_two_sorts_of_one_snapshot_the_later_asked_wins_whichever_ends_first.
Admitted: reorder must be called by the owner (list can't detect permutations); +4 bytes per data row in a View; moved_to assumes data row numbers unchanged between snapshots (holds for sort/filter, not for a splice in between).

Look for:
- Lookup cost: does pricing unmeasured rows at lookup keep offset→row and row→offset O(log n), including on million-row lists? Float accumulation drift between paths.
- Scroll anchoring when the estimate changes (does the viewport jump?); reorder correctness with pins, focus, keyed rows, partially measured windows.
- Cache key: any remaining path where two different inputs share a key, or equal inputs get different keys (NaN, -0.0)?
- Views: memory/thread leaks of superseded requests; ordering under rapid requests.
- Whether the moved_to limit is a real visible bug in shipped code paths (data table with live updates).
- Whether each test would still pass with its fix removed.

You may run: cargo test -p gui --lib -- list:: layout::engine; cargo test -p gui --test extent_alloc; GUI_COLD_CHECK=1 for the lib filter.

Final answer: verdict PASS or FAIL, findings ranked important / nit / out-of-scope with class, file:line and a concrete failure scenario. Be concise.

