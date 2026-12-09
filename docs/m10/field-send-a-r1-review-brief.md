You are an independent code reviewer. Repo: /Users/firegroup/projects/shadcn-rs (Rust GPU GUI library; crates gui ← primitives ← shadcn; crates/gui-telemetry sends the app's field data to Datadog), uncommitted working tree.

STRICTLY READ-ONLY, with one exception for repro tests (below). Do not edit any other file, change git state, run cargo clean, or create extra target dirs. Prefix every cargo command with SHADCN_RS_AGENT=REVIEW-SEND-A-<your tag>. Disk is tight; build only what you need. Never print, copy or send the contents of `.env` or any token. Make no network request to Datadog: the tests use local fake intakes. Another agent is editing crates/gui/src/{app.rs,clock.rs,mailbox.rs,compositor/,field.rs,field/,window.rs} (REPLAY-TURN) right now; `cargo clippy -p gui` currently fails on its mid-edit at mailbox.rs:119, which is not this round's. If a build breaks briefly there, wait and retry.

EVIDENCE. No finding may rest on reasoning alone. Every IMPORTANT finding must carry:
1. The code path: file:line for each step of the state transition or ordering that breaks the invariant.
2. A repro test, given in full as a code block, with its inputs, the expected result and the actual result.
3. A run of that repro, with the observed output pasted. You may create ONE file `crates/gui-telemetry/tests/repro_<your-tag>.rs` (integration test, public API), run only that target (`cargo test -p gui-telemetry --test repro_<your-tag>`), paste the output, and DELETE the file before you finish. If the scenario needs crate-private API, give it as a unit test (with its module) and mark it "not run: needs private API"; it still needs the full code path.
A finding without a repro is at most PLAUSIBLE. Performance or volume findings need a measured number. Say plainly when a repro did not reproduce; drop that finding.

SCOPE. FIELD-SEND-A (ADR-0051 §7 and §14 row 8; decisions D307, D310, D311, D313 in docs/decisions.tsv — read them): gui-telemetry's sender. It drains gui::profile's Feed on one worker thread, builds the session, window and frames logs (D310: every frame's record within 500 KB per active minute and 125 MB per install per day, priority order when it does not fit, drops counted), spools every log to disk before sending and deletes it on 2xx, retries otherwise, caps the spool at 50 MB, deflates bodies, caps batches at 5 MB and 1,000 logs, cuts a log near 1,000,000 B and marks `cut`, and sends the gui version (D312). Rank a finding IMPORTANT only if it is a real bug inside that scope: data lost or duplicated without being counted, a log or batch past the intake limits, the volume caps broken, a spool that grows without bound or loses logs across a restart, a hang or a lost wake on the worker, a wake while idle (D300: zero wakeups with nothing pending), work or allocation added on the UI thread, a panic, a secret written to a log or the spool, or a body the investigator (tools/field.py) cannot read. Real problems outside that scope: OUT-OF-SCOPE, one line each. Minor: NIT. Verdict PASS when there are no IMPORTANT findings.

USER CODE (AGENTS.md "Threat model for user code"). App code wrong in ordinary ways (panics, calls back, is disposed while running, exits mid-send, answers late) is in scope. Code built to defeat the engine is not.

CLASS. Tag each finding systemic / architectural / long-term / minor; for systemic or architectural name the root cause in one line.

Review FIELD-SEND-A round 1 (first review). Files (see `git diff -- crates/gui-telemetry Cargo.lock` and the untracked files): crates/gui-telemetry/src/{lib,worker,window,volume,spool,encode,measure,rum,incidents}.rs, tests/{intake,send,cost}.rs, examples/send_check.rs, README.md, Cargo.toml, Cargo.lock (miniz_oxide only).

Claims:
1. One worker thread owns the Feed. It waits on the feed (wait() with nothing pending, wait_timeout to the interval deadline while it holds unsent RUM or app events, D313). App events and stop wake it through FeedWaker; inputs do not (they come from the UI thread). Once the UI side is gone it waits on its queue with the interval timeout. No collector thread, no STOP_GRACE.
2. Stop drains the pool once more and closes the open window before the last send, even while the UI side still draws.
3. A session log once per run (gui = "<gui::VERSION> <commit or ->"); a window log per 10 s window with frames; frames logs of about 48 KB holding every frame's record and attribution block. A window and its frames logs take at most one sixth of 500 KB; when frames do not fit they are kept in the order detector, jank, input-to-shown over 50 ms, one baseline frame per second, the rest; the rest are counted (`frames_unsent`, `dropped.volume_frames`).
4. Daily cap 125 MB: the window log is admitted before its frames; once one log of a window is refused, the rest of that window is refused too, and all of it is counted.
5. Every log is spooled before sending and deleted on 2xx; 400/413 drop and count; anything else retries at the next wake (no timer). The spool is capped at 50 MB, oldest windows dropped first, counted; leftovers go out on the next run.
6. Bodies are zlib with Content-Encoding: deflate, at most 5 MB of JSON and 1,000 logs; a log near 1,000,000 B has its largest non-key attribute cut and carries `cut`; keys are never cut.
7. Telemetry::wakes counts every return from the worker's wait; no_wakeups_while_idle reads 0.
8. Measured: frames drawn with no change 225–300 KB/min with every frame sent; a busy 120 Hz minute stays at about 503 KB with 68–97% of frames sent.
9. Tests (red first where stated by the engineer): the_spool_survives_a_restart, the_investigator_reads_what_the_sender_sent, a_log_never_passes_the_hard_stop, an_app_that_exits_mid_send_sends_its_logs_next_run, requests_stay_under_five_megabytes_and_a_thousand_logs, the_daily_cap_never_keeps_frames_without_their_window, frames_logs_keep_the_interesting_frames_within_the_volume, every_frame_goes_when_the_share_holds, measure::a_busy_120_hz_minute_stays_within_the_cap, a_stop_while_the_window_draws_sends_its_open_window, an_event_while_the_window_idles_goes_out_within_the_interval, a_stop_ends_a_pending_timed_wait_at_once, no_wakeups_while_idle. Not shown red: a_server_error_is_retried_until_the_intake_takes_it; an_input_is_queued_with_no_allocation was not run against the old code.

Look for:
- docs/failure-classes.md classes this touches (conservation through repair and folding; wire bounds before decode; per-window accounting; lost wake; disposal mid-flight; ordering); say which you probed.
- Conservation: does every frame end up exactly once as sent, unsent-counted or dropped-counted, across window close, volume cut, daily cap, spool cap, 400/413, retry, restart, and stop? Can a log be sent twice (spooled, sent, not yet deleted, process exits)? Is that counted or deduped by the investigator?
- Spool on disk: partial writes, a crash mid-write, unreadable files, file names that collide across runs or windows, growth past 50 MB, ordering of leftovers.
- Bounds: a single frames log or window log that can exceed 1,000,000 B or a batch over 5 MB / 1,000 logs; the cut never touching keys; deflate of an oversized body.
- The worker's wait: lost wake between drain and wait, a stop that waits out a timeout, a timed wait armed while nothing is pending (idle wakeups), behaviour after the UI side is gone, the Feed handed to the worker.
- UI-thread cost: anything on the input path or Sink side that allocates or blocks.
- Whether each named test would still pass with its fix removed.
- Secrets: is the client token or the PAT ever in a spooled file, a log attribute, or a panic message?

You may run: `cargo test -p gui-telemetry --lib`, `cargo test -p gui-telemetry --test intake`, `--test send`, `--test cost` (filter by test name where possible), `python3 tools/field.py selftest-obs`, plus your repro target.

Final answer: verdict PASS or FAIL, then findings ranked important / plausible / nit / out-of-scope. Each important finding: class, code path (file:line), repro code, repro output (or "not run: needs private API"). Confirm your repro file is deleted. Be concise.
