You are an independent code reviewer. Repo: /Users/firegroup/projects/shadcn-rs (Rust GPU GUI library on wgpu; crates gui ← primitives ← shadcn), branch m10-style. The change under review is UNCOMMITTED in the working tree.

STRICTLY READ-ONLY, with one exception for proofs of concept (below). Do not edit any other file, change git state, run cargo clean, or create extra target dirs. Build only what you need. Other agents' uncommitted work shares the tree: scroll / input routing (ADR-0033: all input through the render thread — compositor/thread.rs render loop, outbox.rs, scroll.rs, input_log.rs, replay.rs, window.rs input path, app.rs input loop, paint.rs mount_scrollers, list/virtual_list.rs) and F1 registry (engine.rs, reactive/*, component.rs, mailbox.rs, holder.rs, tests/process_state.rs, tests/fork_doom.rs, primitives tooltip). Judge only the GPU clip-tree / presented-hit / hover / text-hit hunks. If the build breaks briefly, wait and retry; red tests in those areas are not this round's.

EVIDENCE. No finding may rest on reasoning alone. Every IMPORTANT finding must carry:
1. The code path: file:line for each step of the state transition or ordering that breaks the invariant.
2. A proof of concept: a concrete test, given in full as a code block, with its inputs, the expected result and the actual result.
3. A run of that PoC, with the observed output pasted. To run it, you may create ONE file `crates/<crate>/tests/poc_<your-tag>.rs` (an integration test using the public API), run only that target (`cargo test -p <crate> --test poc_<your-tag>`), paste the output, and DELETE the file before you finish. Touch nothing else. If the scenario needs crate-private API, give the PoC as a unit test (with the module it belongs in) and mark it "PoC not run: needs private API"; it still needs the full code path.
A finding without a PoC is at most PLAUSIBLE, never IMPORTANT. Performance/energy findings need a measured number, not an estimate. Say so plainly when a PoC did not reproduce; drop that finding.

SCOPE. Wave C debt area (d), GPU clip tree: docs/open-issues-2026-11-23-wave-c.md §5.1–§5.14 — the renderer's layer stages and clip tree, the one hit rule on the presented frame (space R-tree index / HitView used by click, hover, devtools, wheel), per-frame snapshot `Presented` (now with a `texts` table), hover and cursor as a function of (pointer position, frame on screen), and text span/caret hits in the routed frame. Rank IMPORTANT only real bugs (wrong pixels, wrong hit/target/hover/cursor/caret, stale textures, missing damage, missed or spurious wakes), missed/partial fixes, real perf/alloc/energy problems in scope, Chrome divergences not recorded. Out-of-scope: one line each. Minor: NIT. Verdict PASS when no IMPORTANT.

CLASS. Tag each finding systemic / architectural / long-term / minor; one-line root cause for systemic/architectural.

REVIEW ROUND 10 (fix round 9 after review r9: /tmp/m10/wavec-d-codex-r9.md + Opus r9). Decisions: /tmp/m10/wavec-d-fix-r9.md; research: /tmp/m10/research-clip.md (judge whether it supports the design and whether its citations say what it claims).

Files: crates/gui/src/{clip.rs (SpaceTree, hit_place/local), interact.rs (route_in/routed, text hit sites), app.rs (converge/hover), window.rs (cursor after idle), paint.rs (texts table)}, crates/gui/src/compositor/{mod.rs (Timeline, OnScreen::sample, next_change, Under, texts), tests.rs (clip/hover tests)}, crates/gui/tests/{shown_frames.rs (new), presented_routing.rs, compose_alloc.rs}, docs/adr/0015*.

Claims:
1. Timeline.moves removed; next_change(pointer, frame on screen, frames waiting) evaluated in OnScreen::sample from current state; the render thread's entry check is only a wake hint. Tests shown_frames::a_frame_entered_before_the_pointer_moved_onto_its_box_is_hovered_at_its_vblank, compositor::tests::a_frame_entered_before_the_pointer_moved_onto_its_box_is_rechecked_at_its_vblank.
2. Under = box + span + modal flag; window loop reads the cursor after every idle. Test another_span_of_one_paragraph_under_a_resting_pointer_wakes_the_ui.
3. InputState::route_in/routed: dispatch frame scoped to one dispatch; hover/cursor read the frame last worked out, moved only by move/leave. Test shown_frames::a_late_modifier_leaves_the_cursor_of_the_frame_on_screen.
4. Each frame carries a `texts` table (inputs the text was laid out from, Arc-shared); span and caret hits re-run the text hit test on the routed frame's inputs. Codex delayed_span / delayed_caret + two tests. Limits admitted: caret applied to the live edit (typed text since may shift it); autoscroll hits live layout; text shown through an ancestor's box gets no span/caret. Steady frames 0 allocations.
5. Space tree repacked on membership change or refit cost > 2× packed; per-frame `always` list. Tests recovered_space, spaces_that_scattered_since_the_tree_was_packed_are_packed_again. 20k spaces release: first hit 3.9–9.5 ms, refit 0.3–0.8 ms, repack 0.94–1.8 ms.
6. Frames hit-tested outside the timeline lock: a_frame_entering_hits_its_boxes_outside_the_timelines_lock (stamp wait 35–53 ms → ≤1.7 ms).
7. Retention test holds two frames and a stalled queue.
Admitted open: a move samples waiting frames against the frame on screen now (converges in the same idle); repack O(S log S); ancestor-only change seen at next input.

Look for:
- Hover/cursor under the NEW input flow (ADR-0033: every input passes the render thread first): is the pointer still recorded before its input reaches the UI; any wake missed or spurious; energy with a resting pointer during compositor scroll (measure wakes).
- texts table: re-running the hit test on recorded inputs — does it really equal what was painted (font fallback, shaping cache eviction, DPI/scale change, field scroll offset, IME preedit)? Memory per frame and sharing; allocation on steady frames.
- route_in scoping under panics/reentrancy (nested dispatch, a handler that opens a modal).
- SpaceTree: 2× trigger oscillation (repack every frame), cost at 20k spaces per frame during a compositor scroll of many transformed nodes.
- Whether each test would still pass with its fix removed.

You may run: cargo test -p gui --lib -- clip interact devtools compositor gpu:: app:: window:: ; cargo test -p gui --test shown_frames --test presented_routing --test compose_alloc --test layers --test interaction ; GUI_COLD_CHECK=1 on the same; your one poc_ target (release allowed for measurements).

Final answer: verdict PASS or FAIL, then findings ranked important / plausible / nit / out-of-scope. Each important finding: class, code path (file:line), PoC code, PoC output (or "not run: needs private API"). Confirm your poc_ file is deleted. Be concise. Return the report as your final answer (do not write files other than the poc_ file).
