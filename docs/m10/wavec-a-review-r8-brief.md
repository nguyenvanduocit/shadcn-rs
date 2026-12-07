You are an independent code reviewer. Repo: /Users/firegroup/projects/shadcn-rs (Rust GPU GUI library on wgpu; crates gui ← primitives ← shadcn; gui-display is the one crate allowed OS unsafe, ADR-0029), branch m10-style. The change is UNCOMMITTED in the working tree.

STRICTLY READ-ONLY. Do not edit files, change git state, run cargo clean, or create extra target dirs. Disk is tight; build only what you need. Other agents are editing now: GPU clip tree (clip.rs hit index, gpu/*, devtools.rs, app.rs hover/converge, window.rs hover wake, compositor/mod.rs timeline/HitView, compose.rs, thread.rs, interact.rs event mapping) and F1 registry (engine.rs, reactive/*, component.rs, holder.rs, element.rs, interact.rs Interaction/Handles, tests/process_state.rs). If the build breaks briefly, wait and retry; failures/fmt/clippy in those areas are not this round's (known: clippy process_state.rs:1523 is F1's).

SCOPE. Wave C debt area (a), scroll: ordering of program scroll writes vs user scroll input, now redesigned per the NEW docs/adr/0032-scroll-is-ordered-by-what-the-ui-has-seen.md (causal ordering like Chromium cc's synced scroll offset, plus a platform-thread cut), the compositor's wheel gesture/momentum/fling, owed motion, the native AppKit tap (gesture phases/times), scroll cost at 20k scrollers, and that every scroll scenario step matches a cold rebuild. Rank IMPORTANT only real bugs (wrong offset/target/rows, input lost or applied twice, leaks, unbounded growth, unsoundness in unsafe sites, cold mismatch), real perf problems in scope, or an ADR-0032 claim the code does not deliver. Out-of-scope: one line each. Minor: NIT. Verdict PASS when no IMPORTANT.

CLASS. Tag each finding systemic / architectural / long-term / minor; one-line root cause for systemic/architectural.

REVIEW ROUND 8 — first review of the redesign (round 7 replaced the event-time stamp design after 7 review rounds; decision brief /tmp/m10/wavec-a-fix-r7.md; committee reasoning /tmp/m10/committee-scroll-codex.md). Judge the design itself too: is ADR-0032 sound, simplest, and does it cite its evidence (references/chromium/cc/trees/property_tree.cc ~2108/2196/2282, property_tree_layer_tree_delegate.cc:38, commit_state.h:177, cc/input/input_handler.cc ~1347) correctly?

Files: docs/adr/0032*, docs/adr/0015* (status line), docs/adr/0028* (COUNTS text), docs/adr/README.md; crates/gui/src/compositor/{outbox.rs (new), scroll.rs, latch.rs, mod.rs (scroll parts), input_log.rs, replay.rs, tests.rs (scroll tests)}, crates/gui/src/{scroll.rs, clock.rs, edit.rs, window.rs (Numbering, input path), app.rs (Pipeline::input_on take), interact.rs (scroll parts)}, crates/gui/src/list/virtual_list.rs (jump/keep), crates/gui-display/src/{scroll.rs, macos.rs, lib.rs}, crates/gui-display/tests/sites.rs, crates/gui/tests/presented_routing.rs.

Claims (invariants I1–I7 of ADR-0032):
1. I1: the platform numbers its wheels (Numbering in window.rs, Headless::number_wheel/cut); ToRender::Cut(w); UI-bound inputs carry w; no clocks used for ordering.
2. I2: compositor/outbox.rs: runs of per-container sums closed at cuts; take(through); Pipeline::input_on takes before routing; a main frame takes through the render thread's last applied wheel. Tests outbox::a_take_is_of_the_wheels_sent_before_its_input_alone, scroll::a_turn_before_a_key_is_taken_before_it_however_late.
3. I3: moves clamp from where the container shows (edge push adds nothing); one sum per container per run; spare buffers keep commits allocation-free. Tests a_stalled_ui_owed_ten_thousand_notches_* (≤4 sums), a_scroll_stops_at_the_edges, a_range_change_re_clamps_what_is_owed_in_order.
4. I4: Commit.taken; committed(tables, taken_through, at) recomputes owed in order; an aborted commit keeps its takes; a jump zeroes only the compositor's own fling (differs from cc's clobber deliberately). Tests a_scroll_to_a_far_row_at_an_equal_local_offset_stops_a_fling, a_commit_that_never_came_leaves_its_takes_to_the_next.
5. I5: writes are assignments; a handle tracks scroll added since its last write; the virtual list lays that on its pending jump. Tests virtual_list::a_jump_during_fast_wheels_lands_them_on_it_with_its_rows, a_scroll_to_a_rows_bottom_is_one_jump.
6. I6: stop_gesture applies the gesture's whole real rest. Test a_gesture_ended_and_touched_again_before_a_tick_keeps_its_motion.
7. I7: work touches only moved containers, by identity; cost test counts visits on 20,000 scrollers (≤8).
8. Vertical slice compositor::tests::a_million_row_list_is_ordered_by_what_the_ui_saw (cold check every frame): input both sides of a cut, edge reversal, aborted commit, wheel-then-click-Top in a 500 ms stall ends at Top, wheel after the click moves from it, 2,001 wheels ≤4 sums, jump to row 5,000 with untaken wheels on top.
9. Behaviour change: gestures/momentum/notches continuing after a jump move on from the jump (12 old "refused" tests rewritten).
10. Tap: gui_display::Scroll gains inside/buttons/modifiers; tapped_events skips out-of-view moves with no button and sends modifier updates as winit's view does; tests a_tapped_scroll_moves_and_modifies_as_winits_view_would, a_tap_off_the_main_thread_installs_nothing, a_place_is_in_the_view_as_winit_tells_it. Real install untested (needs AppKit run loop).
11. Deleted: LOGICAL/tick/receive, Owed{since}/OWED_CAP/bound/merge/Runs/rebase/stop_gesture_unless, jumped_after refusals, CAUSE/lww/stamp API, stamps in Dispatched::Ui, held moves, slop, caret reveal.
Admitted open: replay logs no explicit takes or commit aborts (argued ordering follows from event order); residual race documented.

Look for:
- Exactly-once: can a delta be taken twice (take then abort then re-take; two main frames in flight; window close/reopen; remount of a scroller with the same key), or never (cut beyond what the render thread applied; outbox run closed with no input following)?
- Replay determinism: if takes/aborts are not logged, does replay reproduce the same takes when render-thread timing differs (the take depends on the render thread's last applied wheel)? Is "follows from event order" true?
- Non-wheel scroll sources: keyboard scroll, scrollbar drag, touch pan, devtools wheel, a11y ScrollIntoView — do they go through the same cut/outbox or bypass it (double application or lost)?
- Virtual list: anchor/rows coherence after a jump with untaken wheels on top; ExtentTree heights changing between take and commit.
- Range change re-clamp order; allocation on steady frames; cost per main frame with 20k mounted and N moving.
- Unsafe tap changes (new calls modifierFlags/pressedMouseButtons) soundness and sites.rs accounting.
- Whether each test would still pass with its fix removed.

You may run: cargo test -p gui --lib -- compositor scroll latch interact window motion clock list:: layer ; cargo test -p gui --test layers --test interaction --test presented_routing ; cargo test -p gui-display ; cargo test -p primitives scroll_area ; cargo test -p shadcn message_scroller ; GUI_COLD_CHECK=1 on the gui lib filters.

Final answer: verdict PASS or FAIL, then findings ranked important / nit / out-of-scope, each with class, file:line and a concrete failure scenario. Be concise. Return the report as your final answer (do not write files).
