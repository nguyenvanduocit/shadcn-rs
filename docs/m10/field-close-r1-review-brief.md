You are an independent code reviewer. Repo: /Users/firegroup/projects/shadcn-rs, a Rust GUI library. The crate gui-telemetry uploads an app's field logs and RUM events to an HTTP intake. Review the uncommitted working tree.

READ-ONLY, with one exception for repro tests (below).
- Do not edit any other file, change git state, run cargo clean, or create extra target dirs.
- Prefix every cargo command with `SHADCN_RS_AGENT=REVIEW-CLOSE-<your tag>`.
- Never read `.env` or print a token. The only network use allowed is the localhost intake stubs the tests use.
- Leave alone the uncommitted diffs in crates/gui/src/mailbox.rs, refx.toml and docs/m10/measures.tsv; they belong to other agents. crates/shadcn/src/run.rs has an older doc-comment diff about the shared client token, which is not this task's.

EVIDENCE. No finding may rest on reasoning alone. Every IMPORTANT finding must carry:
1. The code path: file:line for each step.
2. A repro test, given in full, with its inputs, the expected result and the actual result.
3. A run of it, with the observed output pasted.

Create ONE file, `crates/gui-telemetry/tests/repro_<your tag>.rs` (or `crates/gui/tests/repro_<tag>.rs` for gui-side issues). Run only that target, paste the output, then DELETE it. If the repro needs private API, give it as a unit test and mark it "not run: needs private API". A finding without a run is at most PLAUSIBLE. Drop any finding whose repro did not reproduce.

SCOPE. FIELD-CLOSE's original scope covers issues 849, 884 and 883, under decisions D322 and D323 in docs/decisions.tsv, ADR-0051 §7, and failure class 22 (close never waits on the network). Every real run of an app keeps its last field window and its pending RUM and app events, and closing never waits on the network:
- `shadcn::run` and `run_with` use `gui::run_until_closed`, close telemetry, then exit with the right status.
- gui-telemetry is split into two threads. The owner thread owns the Feed, the spool, the windows and the counters, and never blocks on the network. The send thread does the POSTs.
- On close, the owner spools first, then waits at most 100 ms in total for answers, then returns. Delivery is at-least-once.
- A compositor-only scroll gesture names its scroller through the `scroller_site` profile site id (D323), even after the scroller unmounts.

Rank a finding IMPORTANT only if it is a real bug inside that scope:
- data lost at close, or a counter that moves without a 2xx;
- a group sent twice in a way other than the documented ACK-lost resend;
- close waiting beyond the bound, or a deadlock between the owner and the send thread;
- a spool file written or deleted by two threads;
- wrong exit status;
- a scroller misnamed or blamed on the wrong node;
- a render-thread allocation.

Report problems outside the scope as OUT-OF-SCOPE, one line each. Minor issues are NIT. The verdict is PASS when there are no IMPORTANT findings.

USER CODE. App code that is wrong in ordinary ways is in scope: it panics, drops Telemetry twice, closes during a send, or answers late.

CLASS. Tag each finding systemic, architectural, long-term or minor. For a systemic or architectural finding, give the root cause in one line.

Review FIELD-CLOSE round 1 (first review). The engineer's report, with files and tests, is in docs/m10/handoff-field-close.md under "Engineer report", plus the live close check output near line 119.

Files:
- crates/shadcn/src/run.rs, crates/shadcn/examples/live_close_check.rs
- crates/gui-telemetry/src/{lib,worker,rum,spool,window}.rs, src/worker/conserve.rs, tests/{delivery,intake,send}.rs, README.md
- crates/gui/src/{app,observe,paint}.rs, src/compositor/{latch,mod,present,tests}.rs, src/compositor/present/tests.rs, docs/api/gui.txt

Claims:
1. `run_with` calls `run_until_closed`, drops telemetry, then exits 0, or prints the error and exits 1. A child-process test covers both statuses.
2. The D322 split: the owner alone touches the spool and counters, and the send thread gets owned bytes plus a group id. Close stages locally, then waits at most 100 ms for answers, rechecking a monotonic deadline in parks of at most 5 ms.
   - A held POST closes in under 200 ms, and after a restart exactly one acceptance arrives.
   - A held POST does not stop frame collection: at least 96 frames, 0 pool drops.
3. Claims on spool files are held through acknowledgement and partial rewrites. The two-process lock tests still pass.
4. `ScrollGesture::scroller_site` is copied when the scroll node is built, and the compositor takes it on first movement. RUM resolves it through name deltas, even after the feed closes. An unnamed action is counted in `dropped.scroll_targets`.
5. The live close check (macOS) clicks the native close button. The process exits 0 in 171.5 ms while the stub holds the ACK, and the spool holds the closing window, the frames, the final RUM view and the click.

Look for:
- Ordering between the owner and the send thread:
  - an answer arriving after close gave up;
  - an answer for a group that was rewritten or evicted meanwhile;
  - two groups in flight;
  - the send thread blocked forever, so process exit is the only end. Is anything left in a bad state for the next start, such as a stale claim lock?
- Conservation: does any counter or dropped.* move without a 2xx, or double on a resend?
- Close paths other than `shadcn::run`: an app calling `gui::run` plus `Telemetry::attach` (see the README guidance), and `Telemetry` dropped from a panic unwind.
- The spool on a crash between staging and exit.
- `scroller_site`: two scrollers nested, a scroller replaced in the same slot (generation), and a gesture with no movement.
- Whether each test would still pass with its fix removed.

You may run filtered tests: `cargo test -p gui-telemetry --test <intake|send|delivery> <filter>`, `cargo test -p gui-telemetry --lib <filter>`, `cargo test -p shadcn --lib window_exit_persists`, `cargo test -p gui --lib seeded_gesture_keeps`. You may run the example `live_close_check` once, if your session can drive the macOS UI. You may also run your repro. Do not run full suites.

Final answer: the verdict PASS or FAIL, then the findings ranked important, plausible, nit, out-of-scope. For each important finding give its class, the code path, the repro and the output. Confirm the repro is deleted. Be concise.
