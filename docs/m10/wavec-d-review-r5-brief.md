You are an independent code reviewer. Repo: /Users/firegroup/projects/shadcn-rs (Rust GPU GUI library on wgpu; crates gui ← primitives ← shadcn), branch m10-style. The change under review is UNCOMMITTED in the working tree.

STRICTLY READ-ONLY. Do not edit files, change git state, run cargo clean, or create extra target dirs. Disk is tight; build only what you need. Other agents' uncommitted work shares the tree: cold-check/scroll gesture (compositor/scroll.rs, compositor/latch.rs, scroll.rs, clock.rs, interact.rs wheel parts, window*, gui-display, input_log/replay) and F1 registry (engine.rs, reactive/runtime.rs, list/*, focus.rs, mailbox.rs, primitives). Judge only the GPU clip-tree / presented-hit hunks. If the build breaks briefly, wait and retry. Known failures not this round's: compositor::tests::a_held_gesture_over_a_large_page_costs_a_lookup_a_sample_on_both_threads (scroll), app::tests::the_first_cold_check_on_a_thread_takes_no_signal_id_from_the_live_frames (likely F1), clippy owed_work unused in compositor/scroll.rs (scroll).

SCOPE. Wave C debt area (d), GPU clip tree: docs/open-issues-2026-11-23-wave-c.md §5.1–§5.14, i.e. the renderer's layer stages and clip tree, and the one hit rule on the presented frame (clip::hit_in / HitView used by click, devtools and wheel) with per-frame snapshot `Presented`. Contract: /tmp/m10/hit-routing-interface.md. Rank IMPORTANT only real bugs (wrong pixels, wrong hit/target, stale textures, missing damage), missed/partial fixes, real perf/alloc problems in scope, Chrome divergences not recorded. Out-of-scope: one line each. Minor: NIT. Verdict PASS when no IMPORTANT.

CLASS. Tag each finding systemic / architectural / long-term / minor; one-line root cause for systemic/architectural.

REVIEW ROUND 5 (fix round 5 after review r4). Round-4 findings: /tmp/m10/wavec-d-codex-r4.md (Codex FAIL 6) + Opus N1 (second hit rule chain_keeps), N2 (property copy per frame), N3, N4. Decisions: /tmp/m10/wavec-d-fix-r5.md. Rules: important issues get root-cause fixes with no round cap; judge whether cited evidence supports the design.

Files: crates/gui/src/{clip.rs, interact.rs, devtools.rs, app.rs, window.rs, paint.rs, scene.rs}, crates/gui/src/compositor/{mod.rs, compose.rs, thread.rs, tests.rs}, crates/gui/src/gpu/*, crates/gui/tests/{compose_alloc,presented_routing}.rs, docs/adr/0015*, 0016*, open-issues §5.

Claims:
1. A identity: hit_in returns HitTarget (key+owner); interact::node_of delivers only when both match; named devtools actions refused when the shown target is not the named node/inside/around it. Tests interact::tests::a_click_on_a_box_another_instance_replaced_since_it_was_shown_reaches_neither, devtools::tests::a_named_click_where_the_screen_shows_another_node_is_refused.
2. B: `Before` ring replaced by `kept` — last ROUTED frames that reached the screen. Render thread calls did_present() only on successful present; OnScreen promotes a frame at its target vblank (present_at); tables(seen) never falls back (unkept stamp routes nothing). Presented gains scrollers; properties plain field. Tests compositor::tests::{a_frame_presented_shows_from_its_vblank_not_from_its_present, failed_presents_never_push_out_the_frame_on_screen, a_wheel_is_routed_in_any_frame_kept_as_it_showed_and_one_no_longer_kept_nowhere}, thread::tests::five_failed_presents_leave_the_frame_shown_stamped_and_kept. Admitted limit: wgpu has no per-present feedback; target vblank stands in.
3. C: chain_keeps and the laid-out coverage path deleted; before first present Pipeline::on_screen builds a Presented from the painted scene (no stages) and uses hit_in; interact::hit paints cold and goes through it. Test clip::tests::input_before_the_first_present_lands_by_the_canvas_and_after_it_by_the_layer.
4. D: each compose records PropDelta ids; a recycled Presented catch_up copies only entries since its frame, whole copy into existing buffers if a compose is missing or trees rebuilt; pool reuses only unshared frames. Test compose_alloc::a_frames_property_trees_copy_what_changed_not_the_trees (≤16 of 20,003 entries, 0 allocs on compositor scroll). Levelled::shown caches texels per level; test clip::tests::twelve_resampling_layers_measure_each_texel_once (≤600 points vs 4.6M).
5. N3: devtools rerun waiting >2 s answered with error; test devtools::tests::a_rerun_a_stopped_window_never_presents_for_is_answered_with_an_error. N4: older frame's effect tree from its own Presented.

Look for:
- Identity: can owner match be satisfied falsely (owner id reuse across fork/rollback, same instance re-keyed)? Does pointer capture / press-release pairing still deliver release to the pressed target when the frame changed?
- did_present / OnScreen ordering vs the input stamp: race between render thread promote and UI thread reading; input arriving between present and vblank; frames that are presented but whose vblank is missed; memory of kept + pool (ROUTED+POOL property copies) at 20k-node scale.
- catch_up correctness: PropDelta lost when compose skipped, ring overflow, trees rebuilt; a recycled Presented with stale entries giving wrong hits/pixels.
- Frame-0 path: does it duplicate the hit rule anywhere; cost of painting cold in interact::hit per call.
- Levelled cache: unbounded growth, correctness vs uncached.
- Allocation on steady frames; whether each test would still pass with its fix removed.

You may run: cargo test -p gui --lib -- clip interact devtools compositor gpu:: ; cargo test -p gui --test presented_routing --test compose_alloc (compose_alloc ~160 s); GUI_COLD_CHECK=1 on the same.

Final answer: verdict PASS or FAIL, then findings ranked important / nit / out-of-scope, each with class, file:line and a concrete failure scenario. Be concise. Return the report as your final answer (do not write files).
