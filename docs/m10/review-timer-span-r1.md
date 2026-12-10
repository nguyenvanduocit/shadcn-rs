You are an independent code reviewer. Repo: /Users/firegroup/projects/shadcn-rs (Rust GPU GUI library; crates gui ← primitives ← shadcn), uncommitted working tree.

STRICTLY READ-ONLY, with one exception for repro tests (below). Do not edit any other file, change git state, run cargo clean, or create extra target dirs. Prefix every cargo command with SHADCN_RS_AGENT=REVIEW-TIMER-SPAN. Disk is tight, so build only what you need. Never write to /tmp. Other agents are editing these areas right now: crates/gui/src/canvas, crates/gui/src/chunk/plot.rs (CANVAS-TOPMOST), crates/gui-telemetry (SLEEP-EPOCH), crates/gui/src/{interact.rs,focus.rs,element.rs,layout/*} (POINTER-SCOPE), crates/primitives (HIT-AUDIT), crates/gui/src/{app.rs,compositor,list,scroll.rs,testing*} (STEADY-INSTR). If the build breaks briefly, wait and retry. Failures in those areas are not this round's.

EVIDENCE. No finding may rest on reasoning alone. Every IMPORTANT finding must carry:
1. The code path: file:line for each step of the state transition or ordering that breaks the invariant.
2. A repro test, given in full as a code block, with its inputs, the expected result and the actual result.
3. A run of that repro, with the observed output pasted. To run it, you may create ONE file `crates/gui/tests/repro_<your-tag>.rs` (integration test, public API), run only that target, paste the output, and DELETE the file before you finish. Touch nothing else. If the scenario needs crate-private API, give the repro as a unit test (with the module it belongs in) and mark it "not run: needs private API"; it still needs the full code path.
A finding without a repro is at most PLAUSIBLE, never IMPORTANT. Performance findings need a measured number. Say so plainly when a repro did not reproduce; drop that finding.

SCOPE. This task's original scope is: time timer and mail deliveries in the field profile (they opened no span, so timers_mail was always 0), and make a UI turn of >= 50 ms that makes no frame end one commit-0 field record through the existing "unshown" path (D318), without adding idle wakeups or steady-frame cost (D300). Design input: docs/research-2026-12-10-gpui-hang-journal.md items R1, R2; decision D334; ADR-0051 §3.4. Rank a finding IMPORTANT only if it is a real bug or real performance/allocation problem INSIDE that scope. Report real problems outside the scope as OUT-OF-SCOPE, one line each. Minor issues are NIT. Verdict is PASS when there are no IMPORTANT findings.

USER CODE (AGENTS.md "Threat model for user code"). App code that is wrong in ordinary ways is in scope: it panics, calls back into the engine, is disposed while running, or answers late. App code built to defeat the engine is not (mem::forget on an engine guard, checks inside PartialEq/Debug/Hash, hidden interior mutability, self-rescheduling destructors); for those only check that a fault names the cause.

CLASS. Tag every finding: systemic / architectural / long-term / minor. For systemic or architectural, name the root cause in one line.

TINY NUMERIC DIFFERENCES are a NIT unless they accumulate, break determinism (live vs replay, incremental vs cold) or flip a discrete outcome.

Review TIMER-SPAN round 1 (first review). Files: crates/gui/src/profile/wire.rs, crates/gui/src/profile/span.rs, crates/gui/src/profile/wire/turn_tests.rs, crates/gui/src/engine/turn.rs, crates/gui/src/component.rs (see `git diff` for these paths; turn_tests.rs is new).

Claims (from the engineer):
1. R1: `deliver` (wire.rs ~:1098) opens a timed TimerRun or MailAnswer span at the owner's or mailbox's site; a guard `Delivery` (~:1133, drop ~:1145) adds the outermost delivery's whole time to the window's timers_mail_ns (~:47); the record writes it (~:1376). span.rs gains `close_took` (~:410) and a test-only `set_clock` (~:194).
2. Turn-end hook `turn_end` (wire.rs ~:1179) runs from engine/turn.rs:255 after effects flush at the outermost turn end; reads no clock; does nothing unless a delivery ran.
3. R2: `resolve` (~:1209): if a frame is due (`component::is_due`, a read-only twin of `take_due`, component.rs:993) the next frame record carries the time; if not, a turn >= 50 ms ends a commit-0 record through the shared `finish` (~:1306), skipping frame-end detectors, and the worker's Joiner::unshown sets over-budget; under 50 ms the time is dropped (op counts kept) so idle wakeups never add up (gpui zed#65057). A timer of another window that ran in this turn resolves in its own window.
4. Live app: a frame is always drawn after any timer/mail, so a no-op handler still gets a commit-0 record and the following steady frame has timers_mail = 0 (charged once).
5. Tests (fake span clock, no sleeps), red before the fix, green after: timer_span_r2_a_long_timer_that_changes_nothing_ends_one_unshown_record, timer_span_r2_a_long_mail_answer_that_changes_nothing_ends_one_unshown_record, timer_span_r1_a_timer_that_changes_the_screen_is_its_frames_time, timer_span_class1_a_panicking_long_timer_still_ends_its_record, timer_span_class2_a_nested_delivery_is_timed_once, timer_span_class16_another_windows_timer_ends_its_own_record, timer_span_seeded_turns_match_the_referee; guard test timer_span_class20_short_idle_timers_never_add_up; referee proof timer_span_seeded_referee_catches_kept_idle_time (deliberately broken variant).
6. FIELD-OBS-MEASURE still prints timed_ops 0 and idle_wakeups 0 on steady idle.

Look for:
- Every class in docs/failure-classes.md this change touches (at least panic/unwind inside a delivery, re-entry: a timer that delivers mail or runs a nested turn, disposal of the owner mid-delivery, multiple windows, fork/replay determinism: does any new code read a real clock outside gui::clock or the profiler's clock, and do replay and cold runs agree). Say which you probed.
- Double counting: time charged both to timers_mail and to a frame's other UI phases, or charged twice across the commit-0 record and the next frame (claim 4).
- The `is_due` vs `take_due` twin: can they disagree, so the time is neither carried nor recorded, or recorded twice?
- Cost on the steady path: does turn_end add work, allocation or a borrow on every turn when no delivery ran? Does any change add a wakeup?
- The engineer's open question: the commit-0 record reuses the window's last drawn frame number — does that break consumers (frame-number contiguity used to detect gaps, the investigator, tools/field.py, gui-telemetry Joiner)?
- Whether each test would still pass with the fix removed.
- Any new fn generic over a closure in gui: does it erase at the edge (D262, D269)?

You may run: `SHADCN_RS_AGENT=REVIEW-TIMER-SPAN cargo test -p gui --lib profile::wire::turn_tests`, other `cargo test -p gui --lib profile::` filters, the same with GUI_COLD_CHECK=1, and your own repro target. No full suites.

Final answer: verdict PASS or FAIL, then findings ranked important / plausible / nit / out-of-scope. Each important finding: class, code path (file:line), repro code, repro output (or "not run: needs private API"). Confirm your repro_ file is deleted. Be concise.
