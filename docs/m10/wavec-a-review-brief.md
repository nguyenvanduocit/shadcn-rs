You are an independent code reviewer. Repo: /Users/firegroup/projects/shadcn-rs (Rust GPU GUI library; crates gui ← primitives ← shadcn), branch m10-style. The change under review is UNCOMMITTED in the working tree.

STRICTLY READ-ONLY. Do not edit files, change git state, run cargo clean, or create extra target dirs. Other agents are editing now: crates/gui/src/gpu/*, clip.rs (GPU clip tree), text/* (pretty), registry files (F1). Their hunks in shared files (paint.rs, interact.rs, compositor/*, scene.rs, layout/*) are NOT under review — the GPU clip-tree agent also edits paint.rs/interact.rs/compositor/scene.rs; judge only the cold-check/scroll hunks. If the build breaks briefly, wait and retry.

SCOPE. Wave C debt area (a), cold check & scroll: docs/open-issues-2026-11-23-wave-c.md §2.1–§2.12 except §2.7, §2.9, §2.12 (assigned to M13/F2 by the plan's triage "Sắp xếp lại 2026-11-23"), plus two findings of the previous re-review:
- cold paint comparison recorded only the leaf clip + transform, so a wrong retained rounded parent passed (paint.rs scene_differs);
- one compositor delta scanned every frame node (interact.rs apply_scroll).
Rank IMPORTANT only real bugs, missed/partial fixes of those items, real perf/alloc problems in scope, Chrome divergences not recorded. Out-of-scope: one line each. Minor: NIT. Verdict PASS when no IMPORTANT.

CLASS. Tag each finding systemic / architectural / long-term / minor; one-line root cause for systemic/architectural.

Fix claims (agent report):
- scene.rs `Properties::depends(state)` lists what a chunk paints under (transform chain, each clip in the clip chain with its transform chain, effect chain); scene_differs compares it. Test paint::tests::the_cold_check_sees_a_clip_ancestor_that_differs.
- interact.rs `ScrollIndex`: scroll containers sorted by key, maintained from frame.changes (full walk after rebuild); apply_scroll binary-searches, refreshes layers only; kept scratch buffer. Test interact::tests::a_compositor_delta_costs_its_container_not_the_frame (1 node visited, 0 allocs on 2,000-node frame).
- 2.1 text field owns a scroll generation; UI scrolls and caret reveal bump it, compositor scroll and clamp don't; offset holders share one `Holder` type. Test a_caret_brought_into_view_wins_over_the_compositors_scroll_in_flight.
- 2.2 gesture remembers start generation; program scroll stops it and its fling. Test a_fling_stops_when_the_program_scrolls_its_list.
- 2.3 test scroll::tests::a_scroll_asked_for_drops_the_reach_at_once.
- 2.4 wheel against an edge shows overlay scrollbar (Chrome); new ScrollDelta::wheeled; a_scroll_stops_at_the_edges changed expectation; wheel at edge counts as user scroll for the message scroller.
- 2.5 keep_at pub(crate); "held at end" stored state applied by each layout against its own end; no new generation. Test a_list_held_at_its_end_stays_there_as_rows_come.
- 2.6 test a_new_compositors_first_commit_at_rest_allocates_nothing.
- 2.8 series `start` ignored by cold compare. Test a_series_built_again_from_its_points_holds_the_same_content.
- 2.10 redundant `detached` removed in environment.rs, focus.rs, interact.rs. Test engine::tests::a_shared_inits_signal_outlives_the_scope_that_first_touched_it.
- 2.11 public recommit_scrollers deleted; heap.rs installs counting allocator under cfg(test), heap::allocations; bookkeeping test moved to compositor::tests.
Admitted open: GPU doesn't use depends yet; wheel_at still walks the frame.
Files: crates/gui/src/{scene,paint,interact,scroll,edit,heap,environment,focus,engine}.rs, layout/place.rs, compositor/{scroll,mod,tests}.rs, chunk/series.rs, crates/gui/tests/compose_alloc.rs.

Look for: is depends complete (anything else a chunk's pixels depend on? is it what the GPU actually uses?); ScrollIndex staleness (changes that add/remove/re-key containers without a full rebuild); generation races between UI and compositor (field, list, window); wheeled semantics on non-scrolling axis / nested scrollers (does the outer scroller still get chained wheel when inner is at edge? Chrome scroll chaining!); cfg(test) global allocator effects; each test failing without its fix.

You may run: cargo test -p gui --lib -- <filters>; GUI_COLD_CHECK=1 for the same.

Final answer: verdict PASS or FAIL, findings ranked important / nit / out-of-scope with class, file:line and a concrete failure scenario. Be concise.
