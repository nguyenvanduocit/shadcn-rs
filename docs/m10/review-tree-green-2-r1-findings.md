# TREE-GREEN-2 r1: merged findings (Codex FAIL docs/m10/review-tree-green-2-r1-codex.md; Claude FAIL, below)

T1 [IMPORTANT, both, run repro] 979 class-23 regression: a list `Views` worker started during a replay
   (`crates/gui/src/list/view.rs:377`, `std::thread::spawn` in `Inner::ask`) does not carry replay membership, so the
   app's `keep`/`order` closures read the live clock and process seed (`clock::scripted()` false, `random::next_u64`
   from the process ORIGIN) while a `gui::spawn` job of the same replay reads the replay's. Before the change the
   process statics reached it. Root cause: each engine thread start carries membership by hand. Fix: one engine
   helper starts every engine thread that runs app code (carries `Member`); use it at view.rs:377, port.rs:402 and
   any other engine thread start that runs app code (grep `thread::spawn` / `Builder::new` in crates/gui/src).
   Extend `a_replays_clock_reaches_only_its_own_threads` with a Views-worker probe (Claude's repro below is a
   ready test) and show it red without the fix.
T2 [IMPORTANT, both, run] 636 / D375 contract tests: two more docs readers mix content and window coordinates
   (ADR-0048): `crates/shadcn/examples/docs/showcase_tests.rs` `table_rows` (:242, :252) and
   `recorded_chart_ticks_fit_in_the_viewport` (:822). `data_table_windows_its_rows` fails ("a row in view"),
   the chart test reads a tick at y=5164.75. Fix: `gui::testing::window_bounds` there; list both in the contract tests.
T3 [NIT, Claude] `assert_ne!(outsider.2, 7)` in the new 979 test can fail with p≈2^-64: compare against the replay's
   value instead.
T4 [doc, Claude] class 23 text: say that a raw `std::thread` the app starts during a replay does not read the
   replay's clock (only engine-started threads do).

Filed (out of scope): a gui::spawn job that outlives its replay keeps the replay's frozen clock (Claude filed it).
Filed for the ADR-0048 owner (orchestrator): ~65 test files still read `.bounds(OUTSIDE)`; which sit under a scroller.

Claude's repro for T1 (crates/gui/tests/repro_tg2_claude.rs, deleted):

```rust
use gui::field::{Replayed, replay};
use gui::list::{View, Views};
use gui::prelude::*;
use gui::reactive::Collection;
use std::sync::mpsc;
use std::time::Duration;
type Seen = (&'static str, bool, u64);
fn probe(who: &'static str) -> Seen { (who, gui::clock::scripted(), gui::random::next_u64()) }
#[test]
fn a_list_worker_and_a_job_of_one_replay_read_the_same_origin() {
    let (send, recv) = mpsc::channel::<Seen>();
    let log = "gui-input-log 3\nwindow 100 100 1\nseed 7\n";
    let job_send = send.clone();
    let result = replay(log, move || {
        let (jd, jw) = mpsc::channel();
        let task = gui::spawn(move |_| { job_send.send(probe("job")).ok(); jd.send(()).ok(); }, |()| {});
        jw.recv_timeout(Duration::from_secs(3)).expect("job ran");
        let list = gui::ListState::new(24.0);
        let views = Views::new(&list, View::identity(1), |_| {});
        let rows = Collection::new([1_u32]);
        let (ready, wait) = mpsc::channel();
        views.spawn(rows.snapshot(), |v| u64::from(*v),
            move |_| { send.send(probe("list worker")).ok(); ready.send(()).ok(); true },
            None::<fn(&u32, &u32) -> std::cmp::Ordering>);
        wait.recv_timeout(Duration::from_secs(3)).expect("worker ran");
        move || { let _keep = (&views, &list, &task); gui::div().into_element() }
    });
    assert_eq!(result, Replayed::Clean);
    let job = recv.recv().expect("job");
    let worker = recv.recv().expect("worker");
    assert_eq!((job.1, job.2), (worker.1, worker.2),
        "a list worker of the replay reads the replay's clock and seed, as its gui::spawn job does");
}
```
Output: job (true, 7191089600892374487), list worker (false, 3480752140099820823): FAILED.
