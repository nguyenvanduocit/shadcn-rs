You are an independent code reviewer. Repo: /Users/firegroup/projects/shadcn-rs (Rust GPU GUI library on wgpu; crates gui ← primitives ← shadcn; gui-display is the one crate allowed OS unsafe, ADR-0029), branch m10-style. The change is UNCOMMITTED in the working tree.

STRICTLY READ-ONLY. Do not edit files, change git state, run cargo clean, or create extra target dirs. Disk is tight; build only what you need. Other agents are editing now: GPU clip tree (clip.rs, gpu/*, devtools.rs, app.rs, compositor/mod.rs on_screen/Seen/timeline, compositor/thread.rs, window.rs rehover) and F1 registry (engine.rs, holder.rs, reactive/*, list/*, component.rs, focus.rs, primitives). If the build breaks briefly, wait and retry; failures/fmt/clippy in those areas are not this round's.

SCOPE. Wave C debt area (a), cold check and scroll: the wheel/touch scroll gesture owned by the compositor (WheelGesture: Unphased/Fingers/Lifted/Momentum), native phases from gui-display's NSEvent monitor (unsafe sites 13–15), ordering of program jumps vs input by one u64 HLC stamp (jumped_after), owed input clamped at apply, one dispatch_wheel, held target lookup cost, and that every scroll scenario step matches a cold rebuild. Rank IMPORTANT only real bugs (wrong offset/target/state, lost or doubled input, leaks, unbounded growth, unsoundness in unsafe sites), missed/partial fixes, real perf problems in scope. Out-of-scope: one line each. Minor: NIT. Verdict PASS when no IMPORTANT.

CLASS. Tag each finding systemic / architectural / long-term / minor; one-line root cause for systemic/architectural.

REVIEW ROUND 6 (fix round 5 after review r5). Round-5 findings: /tmp/m10/wavec-a-codex-r5.md; decisions: /tmp/m10/wavec-a-fix-r5.md. Rules: important issues get root-cause fixes with no round cap; judge whether the cited evidence supports the design.

Files: crates/gui/src/compositor/{scroll,latch,input_log,replay,tests}.rs, crates/gui/src/{scroll,clock,motion,interact,window,layer,edit,element}.rs, crates/gui/src/list/virtual_list.rs (ListState entry points), crates/gui-display/src/{scroll,macos,lib}.rs, crates/gui-display/tests/sites.rs, crates/gui/tests/{layers,interaction,presented_routing,process_state}.rs, crates/shadcn/src/message_scroller.rs, docs/adr/0028 (LOGICAL/COUNTS), docs/adr/0029 site table.

Claims:
1. A: every input carries its origin stamp end to end; each unphased precise sample its own stamp; touch pan and jumps made in handlers (wheel callback, thumb drag, arrow key) take their input's stamp. Tests a_smooth_sample_after_a_jump_survives_its_commit, a_pan_queued_before_a_jump_is_refused_by_it, a_jump_a_handler_makes_is_stamped_with_its_input.
2. B: one HLC clock (clock.rs LOGICAL) for jump generations and input stamps. Test a_jump_after_a_turn_on_another_list_is_after_it. LOGICAL is rolled back with a fork (argued: it is a compared time, not an identity; keeps live stamps equal with or without a cold check). Test a_fork_leaves_the_live_stamps_as_they_were.
3. C: a still touch / zero-delta Began without target keeps its start stamp. Test a_still_touch_before_a_jump_keeps_its_start_for_the_move_after.
4. D: held gesture one lookup on both threads (test a_held_gesture_over_a_large_page_costs_a_lookup_a_sample_on_both_threads, 20k nodes); owed input as running sum (a_stalled_ui_owed_ten_thousand_notches_costs_a_composition_a_notch). Admitted: memory O(inputs since last UI answer), not O(generations).
5. E: native pairing exact — event window check (an_event_is_never_taken_across_windows). Admitted degradation: when winit queued the event, currentEvent differs → fallback to winit's folded phase and arrival time.
6. Hang fix: HLC folds the counter into ns so program stamps 1 ns apart produced 1e10 px/s speed; Scrolls::speed and Gesture::lift_velocity ignore spans < MIN_DELTA (2 ms, Chromium kResampleMinDelta). Test notches_stamped_a_nanosecond_apart_measure_no_speed.

Look for:
- Is folding the HLC logical counter into the ns value sound elsewhere (any other place computing durations/velocity/animation time from stamps — momentum, fling, double-click, caret, motion timeline)? Should physical time and logical order be separate fields (Kulkarni's l and c)?
- Rolling LOGICAL back in a fork: can a live stamp ever be issued below one a kept structure already holds after rollback (non-monotonic live clock)?
- "current input" context: set/cleared on panic/unwind, nested dispatch, writes outside handlers (timers, effects, devtools) stamped correctly.
- Owed memory growth under a stalled UI with no jumps (unbounded?).
- Native monitor: unsafe sites soundness, pairing fallback correctness, events for other windows.
- Steady-frame allocation; whether each test would still pass with its fix removed.

You may run: cargo test -p gui --lib -- compositor scroll latch interact window motion clock list:: layer ; cargo test -p gui --test layers --test interaction --test presented_routing --test process_state ; cargo test -p gui-display ; cargo test -p primitives scroll_area ; cargo test -p shadcn message_scroller ; GUI_COLD_CHECK=1 on the gui lib filters.

Final answer: verdict PASS or FAIL, then findings ranked important / nit / out-of-scope, each with class, file:line and a concrete failure scenario. Be concise. Return the report as your final answer (do not write files).
