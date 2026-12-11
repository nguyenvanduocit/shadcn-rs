# TREE-GREEN-2 round 2 · Codex verification

The four merged findings are fixed. The separately requested end-of-replay check still fails on a surviving job, as tracked in issue 990. Each runtime result below was reproduced locally with `GUI_COLD_CHECK=0` and `GUI_COLD_CHECK=1`, using `SHADCN_RS_AGENT=TREE-GREEN-2`.

| Finding | Status | Verification |
|---|---|---|
| T1 · Views worker | FIXED | The original filter repro observed a scripted clock and the expected first draw for seed zero. Output: `test replay_list_predicate_observes_recorded_origin ... ok`. The expanded engine test compares the UI, job and list worker directly: `test field::replay::tests::a_replays_clock_reaches_only_its_own_threads ... ok`. |
| T2 · Docs readers | FIXED | `showcase_tests.rs:243`, `:253` and `:820` convert row y, cell x and tick bounds to window coordinates. Output: `test showcase_tests::data_table_windows_its_rows ... ok` and `test showcase_tests::recorded_chart_ticks_fit_in_the_viewport ... ok`. |
| T3 · Outsider seed | FIXED | The membership test asserts equality with the process origin sampled on the test thread. This also works when the process seed happens to equal the fixture seed. Output: `test field::replay::tests::a_replays_clock_reaches_only_its_own_threads ... ok`. |
| T4 · Raw app thread | FIXED | Class 23 in `docs/failure-classes.md:129` describes the raw-thread boundary. A raw child started inside replay setup observed an unscripted clock while its parent observed a scripted one. Output: `test raw_child_is_outside_replay ... ok`. |

**Helper call sites.** All three start threads that run application code: the supplied job at `port.rs:399`, list callbacks at `list/view.rs:380`, and window setup and turns at `window.rs:1626`. The adjacent render thread at `window.rs:1604` starts directly. The helper creates a dedicated OS thread each time, so a panic ends the thread and its thread-local membership.

**End-of-replay membership — NOT FIXED (existing issue 990).** `port.rs:430` enters the replay before running the closure. `field/replay.rs:187` stores a strong reference in thread-local storage, and `origins()` at line 167 returns it for the thread's remaining lifetime. The success path at line 686 returns the playback without revoking that reference. The test below releases the job only after a clean replay has returned. Its subsequent clock read still reports scripted time. A fix for issue 990 needs to make membership lookup observe session completion on every replay exit path.

```rust
use gui::field::{Replayed, replay};
use gui::prelude::*;
use std::sync::mpsc;
use std::time::Duration;
#[test]
fn job_leaves_membership_when_replay_returns() {
    let (release, wait) = mpsc::channel();
    let (report, result) = mpsc::channel();
    let playback = replay("gui-input-log 3\nwindow 100 100 1\nseed 0\n", move || {
        let (ready, started) = mpsc::channel();
        let task = gui::spawn(move |_| {
            ready.send(()).unwrap();
            wait.recv_timeout(Duration::from_secs(10)).unwrap();
            report.send(gui::clock::scripted()).unwrap();
        }, |_| {});
        started.recv_timeout(Duration::from_secs(3)).unwrap();
        move || { let _keep = &task; gui::div().into_element() }
    });
    assert_eq!(playback, Replayed::Clean);
    release.send(()).unwrap();
    assert_eq!(result.recv_timeout(Duration::from_secs(3)).unwrap(), false,
               "job still sees replay clock after replay returned");
}
```

```text
test job_leaves_membership_when_replay_returns ... FAILED
assertion `left == right` failed: job still sees replay clock after replay returned
  left: true
 right: false
```

The filtered release-mode docs showcase run returned `26 passed; 0 failed; 1 ignored` in each mode.

Both named field-replay integration tests passed in each mode: `worker_origin_matches_live_across_replay_processes` and `a_job_reading_the_real_clock_names_the_diverging_frame`. The filtered GUI library checks returned `12 passed; 0 failed` in each mode.

Outside T1–T4, the round-one message-scroller repro still fails at `flow_content.rs:57` (filed issue 879). The filtered command-groups pinned-heading test passed in both modes. The temporary reviewer test file was removed.

**FAIL**
