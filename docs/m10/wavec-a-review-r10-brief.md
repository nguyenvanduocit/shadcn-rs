You are an independent code reviewer. Repo: /Users/firegroup/projects/shadcn-rs (Rust GPU GUI library on wgpu; crates gui ← primitives ← shadcn; gui-display is the one crate allowed OS unsafe, ADR-0029), branch m10-style. The change is UNCOMMITTED in the working tree.

STRICTLY READ-ONLY, with one exception for proofs of concept (below). Do not edit any other file, change git state, run cargo clean, or create extra target dirs. Build only what you need. Other agents are editing now: GPU clip tree (clip.rs, gpu/*, devtools.rs, app.rs hover/converge, compositor/mod.rs timeline/hover wake, compose.rs, interact.rs event mapping/text hit) and F1 registry (engine.rs, reactive/*, component.rs, holder.rs, mailbox.rs, element.rs, tests/process_state.rs, tests/fork_doom.rs, primitives tooltip). If the build breaks briefly, wait and retry; red tests/clippy in those areas are not this round's (known: interact::tests::a_click_routed_in_a_frame_maps_into_the_span_that_frame_showed is the clip agent's).

EVIDENCE. No finding may rest on reasoning alone. Every IMPORTANT finding must carry:
1. The code path: file:line for each step of the state transition or ordering that breaks the invariant.
2. A proof of concept: a concrete test, given in full as a code block, with its inputs, the expected result and the actual result.
3. A run of that PoC, with the observed output pasted. To run it, you may create ONE file `crates/<crate>/tests/poc_<your-tag>.rs` (an integration test using the public API), run only that target (`cargo test -p <crate> --test poc_<your-tag>`), paste the output, and DELETE the file before you finish. Touch nothing else. If the scenario needs crate-private API, give the PoC as a unit test (with the module it belongs in) and mark it "PoC not run: needs private API"; it still needs the full code path.
A finding without a PoC is at most PLAUSIBLE, never IMPORTANT. Performance/latency findings need a measured number, not an estimate. Say so plainly when a PoC did not reproduce; drop that finding.

SCOPE. Wave C debt area (a), scroll and input ordering: ADR-0033 (NEW: all input goes through the render thread — one producer, as Chromium cc / Android / Flutter; render thread waits on queue + frame pacing, acquires only when the vblank is due; fallback to direct UI delivery when the render thread panics/is lost) and what remains of ADR-0032 (causal scroll ordering, one synced sum per container, mount ids, writes are assignments, gesture rest). Also the compositor's wheel gesture/momentum/fling, the AppKit tap, scroll cost at 20k scrollers, the input log/replay, and cold-rebuild equality for every scroll scenario. Rank IMPORTANT only real bugs (wrong offset/target/rows, input lost/duplicated/reordered, added input latency beyond ADR-0033's budget, replay divergence, deadlock, leaks, unbounded growth, unsoundness in unsafe sites, cold mismatch), real perf problems in scope, or an ADR claim the code does not deliver. Out-of-scope: one line each. Minor: NIT. Verdict PASS when no IMPORTANT.

CLASS. Tag each finding systemic / architectural / long-term / minor; one-line root cause for systemic/architectural.

REVIEW ROUND 10 — first review of the one-producer redesign (research: /tmp/m10/research-scroll.md; decision in /tmp/m10/progress.md and ADR-0033). Judge the design too: is ADR-0033 sound and simplest, do its citations (references/chromium widget_input_handler_manager.cc, property_tree.cc, Android Choreographer, Flutter gestures/binding.dart, rr/ReVirt) say what it claims?

Files: docs/adr/0033*, docs/adr/0032*, docs/adr/README.md; crates/gui/src/compositor/{outbox.rs, scroll.rs, mod.rs (scroll/forwarding parts), thread.rs (render loop, wait_vsync, Forwarding, fallback), input_log.rs, replay.rs, tests.rs (scroll tests)}, crates/gui/src/{window.rs, app.rs (input loop), paint.rs (Painter::mount_scrollers), clock.rs, scroll.rs}, crates/gui/src/list/virtual_list.rs (poke), crates/gui/tests/shown_frames.rs, crates/shadcn/examples/stress/threads.rs.

Claims:
1. Platform sends all input to the render thread; it hands each UI-bound input on in order with the scroll applied since the last hand-off; a grant does the same into MainFrame::taken. Deleted: Numbering, InOrder, ToRender::Cut, FromRender::Through, outbox runs/cuts/applied/through/open_due and its mutex, send_after, number_wheel, Follow/obs pairing.
2. Outbox: one sum per container plus one per hand-off the UI hasn't committed; render-thread owned; commit linear. Test a_wheel_between_a_grant_and_its_commit_is_kept.
3. Replay: render thread writes the log in its order (obs grant|commit|abort); replay_observed reads in sequence, holds drag moves as the UI does. Tests a_replay_takes_in_what_the_live_threads_took_in, top_release_after_two_coalesced_moves_is_replayed, a_click_after_three_coalesced_drag_moves_is_replayed.
4. Mount ids: ScrollNode::instance refreshed after every layout pass (Painter::mount_scrollers), never reused. Test remounted_list_does_not_take_previous_lists_wheel.
5. Remedy (a): wait_vsync waits on queue + pacing, acquires only when the vblank is due (1.5 ms early when the phase is unknown), re-checks after each message; ticker waits on the queue. Tests moved_to_120_hz_while_a_frame_waits_*.
6. Fallback: one Forwarding lock; on panic/device rebuild the render thread sends unsent scroll, hands on queued input and wheels in order (wheels as Input::Wheel), then switches the platform to direct UI delivery. Test input_diverted_from_a_render_thread_that_panicked_keeps_its_order.
7. Latency (release stress threads, offscreen): click-after-wheel p99 60 Hz 21–27 → 7.6–10.9 ms; render hop idle p99 0.02–0.03 ms, drawing 0.16–0.42 ms. Not measured on a real display surface.

Look for:
- Input latency: any path where UI-bound input waits behind GPU work (acquire, present, readback, shader compile, surface reconfigure on resize, device lost), or behind a long compositor frame. Measure if you claim it.
- Ordering and exactly-once across the fallback switch (input in flight on both paths; a wheel converted to Input::Wheel double-applied after the compositor already moved), across window close/reopen, across a panic during a hand-off.
- The Forwarding lock: contention or deadlock with the platform thread (AppKit main thread must never block long), lock held across sends.
- Replay: does every live interleaving produce a log replay reproduces; log growth.
- Mount ids refreshed per layout pass: cost at 20k scrollers; a remount between layout and paint.
- Allocation on steady frames; whether each test would still pass with its fix removed.

You may run: cargo test -p gui --lib -- compositor scroll latch interact window motion clock list:: layer replay input_log ; cargo test -p gui --test layers --test interaction --test presented_routing --test shown_frames ; cargo test -p gui-display ; cargo test -p primitives scroll_area ; cargo test -p shadcn message_scroller ; the stress threads example in release ; GUI_COLD_CHECK=1 on the gui lib filters; your one poc_ target.

Final answer: verdict PASS or FAIL, then findings ranked important / plausible / nit / out-of-scope. Each important finding: class, code path (file:line), PoC code, PoC output (or "not run: needs private API"). Confirm your poc_ file is deleted. Be concise. Return the report as your final answer (do not write files other than the poc_ file).
