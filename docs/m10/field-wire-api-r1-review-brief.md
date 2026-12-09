You are an independent code reviewer. Repo: /Users/firegroup/projects/shadcn-rs (Rust GPU GUI library; crates gui ← primitives ← shadcn), uncommitted working tree.

STRICTLY READ-ONLY, with one exception for repro tests (below). Do not edit any other file, change git state, run cargo clean, or create extra target dirs. Prefix every cargo command with SHADCN_RS_AGENT=REVIEW-WIRE-API-<your tag>. Disk is tight; build only what you need. Other agents are editing crates/gui-telemetry (FIELD-SEND-A) and crates/gui/src/{clock.rs,compositor/,field.rs,field/,window.rs} (REPLAY-TURN) right now. If the build breaks briefly there, wait and retry; failures in those areas are not this round's.

EVIDENCE. No finding may rest on reasoning alone. Every IMPORTANT finding must carry:
1. The code path: file:line for each step of the state transition or ordering that breaks the invariant.
2. A repro test, given in full as a code block, with its inputs, the expected result and the actual result.
3. A run of that repro, with the observed output pasted. You may create ONE file `crates/gui/tests/repro_<your-tag>.rs` (integration test, public API), run only that target (`cargo test -p gui --features testing --test repro_<your-tag>`), paste the output, and DELETE the file before you finish. If the scenario needs crate-private API, give the repro as a unit test (with its module) and mark it "not run: needs private API"; it still needs the full code path.
A finding without a repro is at most PLAUSIBLE. Say plainly when a repro did not reproduce; drop that finding.

SCOPE. The task FIELD-WIRE-API adds two public API items per docs/decisions.tsv D311 and D312 (read both rows in full, including the architect's "approved with changes" text): `pub const gui::VERSION`, and a consumer-side waker for the field profile feed, `gui::profile::Feed::waker() -> FeedWaker` with `FeedWaker::wake()`. Rank a finding IMPORTANT only if it is a real bug inside that scope: a lost wake, a wake counted as a UI wake (D300's Feed::wakes / idle_wakeups must stay UI-only), a hang in Feed::wait, a wake after the Feed is dropped that does something, a panic, an allocation or a blocking lock on the UI thread, or an API that does not match D311/D312. Real problems outside that scope: OUT-OF-SCOPE, one line each. Minor: NIT. Verdict PASS when there are no IMPORTANT findings.

USER CODE (AGENTS.md "Threat model for user code"). App code wrong in ordinary ways (panics, calls back, disposed while running, late answer) is in scope. Code built to defeat the engine (mem::forget on an engine guard, etc.) is not; check only that it is reported.

CLASS. Tag each finding systemic / architectural / long-term / minor; for systemic or architectural name the root cause in one line.

Review FIELD-WIRE-API round 1 (first review). Files: crates/gui/src/profile/pool.rs (Shared, Shared::wake, Out::drop, Feed::wait, Feed::waker, FeedWaker, Drop for Feed, its tests module), crates/gui/src/profile/wire/tests.rs (new tests at the end), crates/gui/src/profile.rs (re-export), crates/gui/src/lib.rs (VERSION), docs/api/gui.txt. See `git diff -- crates/gui/src/profile crates/gui/src/profile.rs crates/gui/src/lib.rs docs/api/gui.txt`.

Claims:
1. `pub const VERSION: &str = env!("CARGO_PKG_VERSION")` at the gui crate root, one api line.
2. `FeedWaker` is non-generic, Clone + Send + Sync + Debug, holds the Feed's Arc<Shared>. `wake()` sets the `woken` latch, then takes the waiter lock (blocking; never on the UI thread) and unparks the waiter. It never touches `Shared.wakes`.
3. `Drop for Feed` sets `feed_gone`; a wake after that is a no-op.
4. `Feed::wait` returns true for either wake.
5. Tests, each shown failing against a stub: `profile::wire::tests::a_consumer_wake_does_not_count_as_a_ui_wake`, `profile::wire::tests::a_consumer_wake_never_loses_a_racing_ui_wake` (2000 rounds, real threads, barrier), `profile::wire::tests::wait_returns_after_a_consumer_wake`, `profile::pool::tests::a_wake_after_the_feed_is_dropped_does_nothing`.
6. FIELD-OBS-MEASURE still reads field_alloc 0, idle_wakeups 0, dropped_blocks 0.

Look for:
- docs/failure-classes.md classes this touches (ordering/concurrency, lost wake, per-window accounting, disposal mid-flight); say which you probed.
- Interleavings of FeedWaker::wake with Shared::wake (the UI side only try_locks the waiter), with Feed::wait registering and parking, and with Out::drop (it stores woken=false then wakes): can any interleaving lose a UI wake, lose a consumer wake, or leave wait() parked forever? Can a consumer wake make wait() return true after the UI side is gone in a way that makes a consumer loop forever?
- A FeedWaker that outlives the Feed, or a Feed handed to another thread: what does wake() do; any race between the feed_gone check and Drop that matters?
- Whether the race test would still pass with the fix removed or with a lost-wake bug introduced (is 2000 rounds with a barrier meaningful?).
- Poisoned waiter mutex handling.

You may run: `cargo test -p gui --lib profile::` and `cargo test -p gui --features testing --test field_obs_measure`, plus your repro target.

Final answer: verdict PASS or FAIL, then findings ranked important / plausible / nit / out-of-scope. Each important finding: class, code path (file:line), repro code, repro output (or "not run: needs private API"). Confirm your repro file is deleted. Be concise.
