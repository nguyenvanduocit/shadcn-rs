You are an independent code reviewer. Repo: /Users/firegroup/projects/shadcn-rs (Rust GPU GUI library; crates gui ← primitives ← shadcn, plus crates/gui-telemetry which sends field data to Datadog), uncommitted working tree.

STRICTLY READ-ONLY, with one exception for repro tests (below). Do not edit any other file, change git state, run cargo clean, or create extra target dirs. Prefix every cargo command with SHADCN_RS_AGENT=REVIEW-SLEEP-EPOCH. Build only what you need. Never write to /tmp. Other agents are editing these areas right now: crates/gui/src/profile, crates/gui/src/engine/turn.rs, crates/gui/src/component.rs (TIMER-SPAN), crates/gui/src/canvas, crates/gui/src/chunk/plot.rs (CANVAS-TOPMOST), crates/gui/src/{interact.rs,focus.rs,element.rs,layout/*} (POINTER-SCOPE), crates/primitives (HIT-AUDIT), crates/gui/src/{app.rs,compositor,list,scroll.rs,testing*} (STEADY-INSTR). If the build breaks briefly, wait and retry. Failures in those areas are not this round's.

EVIDENCE. No finding may rest on reasoning alone. Every IMPORTANT finding must carry:
1. The code path: file:line for each step of the state transition or ordering that breaks the invariant.
2. A repro test, given in full as a code block, with its inputs, the expected result and the actual result.
3. A run of that repro, with the observed output pasted. You may create ONE file `crates/gui-telemetry/tests/repro_<your-tag>.rs` (or a Python snippet run from stdin, no file written), run only that target, paste the output, and DELETE the file before you finish. Touch nothing else. If the scenario needs crate-private API, give the repro as a unit test (with its module) and mark it "not run: needs private API"; it still needs the full code path.
A finding without a repro is at most PLAUSIBLE, never IMPORTANT. Drop findings whose repro does not reproduce.

SCOPE. This task's original scope is: (R3) RUM and window-log dates stay equal to wall time (± 1 s) after a macOS system sleep, where the monotonic clock stops, without making replay depend on wall time; (R4) a detector `rules_version` is sent in window logs and perf incidents and read by the investigator. Design input: docs/research-2026-12-10-gpui-hang-journal.md items R3, R4; decision D334. Rank a finding IMPORTANT only if it is a real bug or real performance/allocation problem INSIDE that scope. Report real problems outside the scope as OUT-OF-SCOPE, one line each. Minor issues are NIT. Verdict is PASS when there are no IMPORTANT findings.

USER CODE (AGENTS.md "Threat model for user code"): ordinary wrong app code (panic, re-entry, disposal mid-flight, late answer) is in scope; code built to defeat the engine is not.

CLASS. Tag every finding: systemic / architectural / long-term / minor; root cause in one line for systemic/architectural.

TINY NUMERIC DIFFERENCES are a NIT unless they accumulate, break determinism or flip a discrete outcome.

Review SLEEP-EPOCH round 1 (first review). Files: crates/gui-telemetry/src/{wall.rs (new), rum.rs, worker.rs, window.rs, incidents.rs, lib.rs, testkit.rs, measure.rs, worker/conserve.rs}, crates/gui-telemetry/README.md, tools/field.py, tools/field_profile.py, tools/fixtures/field/{README.md, make.py, a-logs.json, a-rum.jsonl, b-logs-api.jsonl, b-rum-api.jsonl} (see `git diff` on these paths).

Claims (from the engineer):
1. wall.rs reads both clocks together at every worker wake (worker.rs:646 `woke()`, and at `finish` :685). When they part by more than 1 s (JUMP_MS, wall.rs:22, same rule as gui::clock::WALL_JUMP), `take` (:76) starts a new anchor just after the previous reading. At most 64 anchors kept.
2. RUM dates come from that anchor history (rum.rs:113), so a pending input or an old view gets its own stretch's date. Every RUM event carries context.mono_ns (rum.rs:291, 311, 509). Record times stay monotonic; only dates move. Windows no longer holds an epoch; mono0_epoch_ms() removed.
3. Known limit (module doc): work in the last worker wake period before a sleep (at most 250 ms) gets the new anchor.
4. field_profile.py joins and orders RUM events on mono_ns (mono_of); the incident join uses session ms instead of dates; old data without mono_ns falls back to the session anchor.
5. R4: RULES_VERSION = 1 (incidents.rs:66) sent as rules_version in window logs (window.rs:606) and both perf incident kinds; not in field-recorder incidents (recording.gui names that build). field_profile.py reads it (rules_versions); `sessions` lists it and warns when shown sessions differ. Fixtures regenerated.
6. Tests red then green: rum::tests::dates_after_a_sleep_are_the_wall_time (red output "off by -3600000 ms" with re-anchoring off), window_logs_and_perf_incidents_name_their_rules_version, selftest-obs check "after a sleep RUM events join … on context.mono_ns" (149/150 red). wall:: (2), conserve, field_send_b_ pass. `python3 tools/field.py selftest-obs` 150/150.

Look for:
- Failure classes in docs/failure-classes.md this touches; say which you probed (at least: ordering and determinism, a late answer, bounded memory, panic in the worker).
- Anchor selection: an event whose mono time falls in an old stretch after 64 anchors were evicted; a wall clock set backwards or forwards by the user or NTP (not a sleep) — does it create a false anchor, and does a date jump break RUM ordering or Datadog dedupe; equal-mono events across an anchor boundary; wake periods longer than 250 ms when the worker is idle (D300: zero idle wakeups — does the worker wake only on work, so the "last period" can be much longer than 250 ms?).
- Does any new code make replay or the cold path depend on wall time (time only via gui::clock)?
- Volume: does context.mono_ns or rules_version push batches over the D310 daily cap or the per-log byte cap?
- Investigator: old data without mono_ns, mixed sessions, the incident join on session ms.
- Whether each test would still pass with the fix removed.

You may run: `SHADCN_RS_AGENT=REVIEW-SLEEP-EPOCH cargo test -p gui-telemetry --lib <filter>` with filters rum::, wall::, window::, incidents::, conserve; `python3 tools/field.py selftest-obs`; your own repro. No full suites, no --release measure runs.

Final answer: verdict PASS or FAIL, then findings ranked important / plausible / nit / out-of-scope. Each important finding: class, code path (file:line), repro code, repro output (or "not run: needs private API"). Confirm your repro_ file is deleted. Be concise.
