You are an independent code reviewer. Repo: /Users/firegroup/projects/shadcn-rs (Rust GPU GUI library on wgpu; crates gui ← primitives ← shadcn; gui-display is the one crate allowed OS unsafe, ADR-0029), branch m10-style. The change is UNCOMMITTED in the working tree.

STRICTLY READ-ONLY, with one exception for proofs of concept (below). Do not edit any other file, change git state, run cargo clean, or create extra target dirs. Build only what you need. Other agents are editing now: GPU clip tree (clip.rs, gpu/*, devtools.rs, app.rs hover/converge, window.rs hover wake, compositor/mod.rs timeline/HitView, compose.rs, thread.rs hover, interact.rs event mapping) and F1 registry (engine.rs, reactive/*, component.rs, holder.rs, mailbox.rs, element.rs, interact.rs Interaction/Handles, tests/process_state.rs, tests/fork_doom.rs, primitives tooltip). If the build breaks briefly, wait and retry; red tests/clippy in those areas are not this round's.

EVIDENCE. No finding may rest on reasoning alone. Every IMPORTANT finding must carry:
1. The code path: file:line for each step of the state transition or ordering that breaks the invariant.
2. A proof of concept: a concrete test, given in full as a code block, with its inputs, the expected result and the actual result.
3. A run of that PoC, with the observed output pasted. To run it, you may create ONE file `crates/<crate>/tests/poc_<your-tag>.rs` (an integration test using the public API), run only that target (`cargo test -p <crate> --test poc_<your-tag>`), paste the output, and DELETE the file before you finish. Touch nothing else. If the scenario needs crate-private API, give the PoC as a unit test (with the module it belongs in) and mark it "PoC not run: needs private API"; it still needs the full code path.
A finding without a PoC is at most PLAUSIBLE, never IMPORTANT. Performance findings need a measured number, not an estimate. Say so plainly when a PoC did not reproduce; drop that finding.

SCOPE. Wave C debt area (a), scroll: ordering of program scroll writes vs user scroll input per docs/adr/0032-scroll-is-ordered-by-what-the-ui-has-seen.md (causal ordering like Chromium cc's synced scroll offset, plus a platform-thread cut), the compositor's wheel gesture/momentum/fling, owed motion, the native AppKit tap, scroll cost at 20k scrollers, input log/replay of scroll, and that every scroll scenario step matches a cold rebuild. Rank IMPORTANT only real bugs (wrong offset/target/rows, input lost or applied twice, input handled out of platform order, replay divergence, leaks, unbounded growth, unsoundness in unsafe sites, cold mismatch), real perf problems in scope, or an ADR-0032 claim the code does not deliver. Out-of-scope: one line each. Minor: NIT. Verdict PASS when no IMPORTANT.

CLASS. Tag each finding systemic / architectural / long-term / minor; one-line root cause for systemic/architectural.

REVIEW ROUND 9 (fix round 8 after review r8: /tmp/m10/wavec-a-codex-r8.md + Opus r8; decisions /tmp/m10/wavec-a-fix-r8.md).

Files: docs/adr/0032*; crates/gui/src/compositor/{outbox.rs, scroll.rs, latch.rs, mod.rs (scroll parts), thread.rs (Cut/Through/grant), input_log.rs, replay.rs, tests.rs (scroll tests)}, crates/gui/src/{scroll.rs, clock.rs, window.rs (Numbering, InOrder, input path), app.rs (input loop), interact.rs (scroll parts)}, crates/gui/src/list/virtual_list.rs (ListState::poke/absorb, jump/keep), crates/gui-display/src/{scroll.rs, macos.rs, lib.rs}, crates/gui-display/tests/sites.rs.

Claims:
1. RC1 grant is a cut: Outbox::grant() closes the open run at `applied` under the lock (thread.rs and Headless begin; applied() removed). Test outbox::a_frame_takes_the_wheels_before_its_grant_whatever_comes_after; million-row slice: granted frame takes exactly 100, continuous wheel stays one wheel behind.
2. RC2 platform order: FromRender::Through(w) sent when the render thread handles Cut(w); window::InOrder holds input numbered w until Through(w), a handed wheel goes before input sent after it, a Lost render thread releases what waits; ui_loop runs through it. Tests a_click_after_a_wheel_handed_to_the_ui_is_handled_after_it, window::input_from_both_producers_is_handled_in_the_platforms_order.
3. RC3 logs record observations (input_log::Observation: applied, cut, grant, take, built, commit, abort) as `obs` lines in lock order via an outbox hook; replay follows them (replay::Follow). Test a_replay_takes_in_what_the_live_threads_took_in.
4. RC4 ListState::poke folds the handle's take_added into the anchor before every list write (absorb). Tests a_splice_before_the_lists_hook_keeps_the_wheel_taken_on_its_jump, a_list_re_sorted_as_it_is_wheeled_scrolls_on.
5. RC5 a shrinking range cuts real and fling motion by the same share; prediction records what the edge accepted (ScrollPredictor::absorb); stopped() counts only edge stops. Tests a_fling_cut_by_a_range_that_shrank_is_still_the_flings, a_prediction_past_an_edge_rests_at_the_edge.
6. RC6 runs keyed by identity (hash map), commit collects ids into a set: a_commit_of_five_thousand_moved_containers_is_linear.
7. A jump is told from each outbox entry's generation (survives a panic rebuild): a_compositor_rebuilt_after_a_panic_still_tells_a_jump.
8. Tap: finds its NSWindow by address at install, holds it weakly; tap field drops first in WindowState; AppKit block catch_unwind hands the event back (a_panic_handling_a_tapped_scroll_hands_the_event_back). Address-reuse fix has no failing PoC.
Admitted: RC4 on the input-take path did not reproduce (kept as regression test); (key, owner) remount glitch noted in I4, not fixed.

Look for:
- InOrder: can input wait forever (Through never sent: render thread busy/blocked, window hidden, no compositor-scrollable content, cut numbers skipped), adding latency to clicks/keys? Measure added latency in the PoC if you claim it. Memory bound of what waits.
- Exactly-once after the grant-as-cut change: two main frames in flight, abort then re-take, panic rebuild, remount with the same key.
- Replay: does Follow reproduce live takes for every interleaving; does a log without obs lines (old/hand-written) still replay; log growth per frame.
- poke/absorb: every list write path really goes through poke (search for direct anchor writes); absorb on a disposed handle.
- The remount glitch: is it user-visible (wrong rows/offset)? If so with a PoC, it is IMPORTANT.
- Unsafe tap changes (weak NSWindow lookup by address, catch_unwind across the ObjC block) soundness and sites.rs accounting.
- Allocation on steady frames; whether each test would still pass with its fix removed.

You may run: cargo test -p gui --lib -- compositor scroll latch interact window motion clock list:: layer ; cargo test -p gui --test layers --test interaction --test presented_routing ; cargo test -p gui-display ; cargo test -p primitives scroll_area ; cargo test -p shadcn message_scroller ; GUI_COLD_CHECK=1 on the gui lib filters; your one poc_ target.

Final answer: verdict PASS or FAIL, then findings ranked important / plausible / nit / out-of-scope. Each important finding: class, code path (file:line), PoC code, PoC output (or "not run: needs private API"). Confirm your poc_ file is deleted. Be concise. Return the report as your final answer (do not write files other than the poc_ file).
