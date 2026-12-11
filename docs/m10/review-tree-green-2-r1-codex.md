# TREE-GREEN-2 round 1 · Codex review

## Verification

The filtered GUI library run passed all 12 tests with `GUI_COLD_CHECK=0` and again with `GUI_COLD_CHECK=1`. It covered field replay, concurrent wall-clock isolation, trace allocations, focus trim and fixture generation.

- **979.** Both requested integration tests passed individually: `worker_origin_matches_live_across_replay_processes` and `a_job_reading_the_real_clock_names_the_diverging_frame`. The field replay constructs a headless Scenario (`app.rs:2942`). Its UI turn drains timers. The live window's render and compositor launch path is separate. At `port.rs:400`, every successful `gui::spawn`, including a nested spawn, copies the caller's membership into a dedicated OS thread. A job that outlives the UI keeps its own session's origins, including its last published time. Thread exit releases membership on return or panic. The list worker below is another path that executes application code.
- **941.** `take_trace` returns the reads in order and clears their logical length. It also takes the writes and effect count. `start_trace` installs a fresh trace. The regression test measures actual allocations and successive read counts after warmup, independently of buffer capacity.
- **845.** `SlotChanges::end()` counts discarded plus retained entries. Subtracting discarded restores the retained length. The test still requires a repeated epoch and length, an advanced end cursor, and the correct focus target.
- **975.** All six fixture diffs change only `gui-input-log 2` to `gui-input-log 3`. The generator comparison passed.
- **636/827.** Window-space clicks in the two edited helpers implement ADR-0048. The data measure still checks that typing reached the draft. Two callers in the docs test module still mix coordinate spaces. The separately filtered command-groups pinned-heading test passed.

## Verdict

**FAIL**

[IMPORTANT] crates/gui/src/list/view.rs:377 — A field replay's list worker reads the process clock and seed. `Views::spawn` puts the caller's filter, ID and ordering functions in the worker job at line 737. The worker starts without replay membership. A filter can therefore select different rows when replaying the same input. Capture `Member::here()` when starting this dedicated worker and enter it before `work`. Cover this worker in the replay generator alongside ordinary spawn jobs.

Full temporary integration test, removed after the run:

```rust
use gui::field::{Replayed, replay};
use gui::list::{View, Views};
use gui::prelude::*;
use gui::reactive::Collection;
use std::sync::mpsc;
use std::time::Duration;

#[test]
fn replay_list_predicate_observes_recorded_origin() {
    let (send, recv) = mpsc::channel();
    let log = "gui-input-log 3\nwindow 100 100 1\nseed 0\nwall 1234\n";
    let result = replay(log, move || {
        let list = gui::ListState::new(24.0);
        let views = Views::new(&list, View::identity(1), |_| {});
        let rows = Collection::new([1_u32]);
        let (ready, wait) = mpsc::channel();
        views.spawn(rows.snapshot(), |v| u64::from(*v), move |_| {
            send.send((gui::clock::scripted(), gui::random::next_u64())).unwrap();
            ready.send(()).unwrap();
            true
        }, None::<fn(&u32, &u32) -> std::cmp::Ordering>);
        wait.recv_timeout(Duration::from_secs(3)).unwrap();
        move || {
            let _keep = (&views, &list);
            gui::div().into_element()
        }
    });
    assert_eq!(result, Replayed::Clean);
    assert_eq!(recv.recv().unwrap(), (true, 0xe220_a839_7b1d_cdaf));
}
```

```text
$ SHADCN_RS_AGENT=TREE-GREEN-2 cargo test -p gui --test poc_tg2_codex replay_list_predicate_observes_recorded_origin
test replay_list_predicate_observes_recorded_origin ... FAILED
assertion `left == right` failed
  left: (false, 5399980144996685141)
 right: (true, 16294208416658607535)
test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out
```

[IMPORTANT] crates/shadcn/examples/docs/showcase_tests.rs:242 and :822 — The table helper filters content-space row tops against the window-space body. The chart assertion compares content-space tick bounds with the window-space chart and reader. Both fail after scrolling. Convert each row and tick through `gui::testing::window_bounds(frame, node)` before its comparison. Keep the existing visibility assertions.

Full test functions from the docs example:

```rust
/// The table holds 100,000 rows but builds only a window of them.
#[test]
fn data_table_windows_its_rows() {
    let mut s = fixture("table");

    let rows = table_rows(&s);
    assert!(!rows.is_empty(), "rows are shown");
    assert!(built_rows(&s) < 100, "{} rows built of {ROWS}", built_rows(&s));
    assert_eq!(rows.first().and_then(|r| r.first()).map(String::as_str), Some("#0"));
    let c = customer(0);
    assert_eq!(
        rows.first().cloned(),
        Some(vec![
            "#0".to_owned(),
            c.name,
            c.email,
            money(c.spent),
            c.status.label().to_owned()
        ])
    );
    // Scrolling far down shows later rows and still builds a window.
    let b = bounds_of(&s, "data-body");
    s.hover(b.x + b.width / 2.0, b.y + b.height / 2.0);
    for _ in 0..20 {
        s.wheel(2000.0);
        settle(&mut s);
    }
    let first = table_rows(&s);
    let id = first
        .first()
        .and_then(|r| r.first())
        .and_then(|t| t.trim_start_matches('#').parse::<u32>().ok())
        .expect("a row in view");
    assert!(id > 100, "scrolled to row {id}");
    assert!(built_rows(&s) < 100, "{} rows built", built_rows(&s));
}
#[test]
fn recorded_chart_ticks_fit_in_the_viewport() {
    let mut s = docs_scene();
    search_page(&mut s, "Chart");
    crate::docs::click_toc(&mut s, "Telemetry explorer").expect("telemetry example");
    settle(&mut s);

    let check = |s: &Scenario, labels: [&str; 2]| {
        let page = bounds_of(s, "showcase");
        let viewport = bounds_of(s, "docs-main");
        for label in labels {
            let tick = s
                .last()
                .walk()
                .find(|node| gui::inspect::find_text(std::slice::from_ref(*node), label).is_some())
                .expect("request tick")
                .bounds(OUTSIDE);
            assert!(
                tick.y >= page.y.max(viewport.y)
                    && tick.y + tick.height <= (page.y + page.height).min(viewport.y + viewport.height),
                "tick {label} at {tick:?} outside chart {page:?} or reader {viewport:?}"
            );
        }
    };
    check(&s, ["0k", "800k"]);
    click_text(&mut s, "Zoom in");
    click_text(&mut s, "Next interval");
    check(&s, ["250k", "450k"]);
}
```

```text
$ SHADCN_RS_AGENT=TREE-GREEN-2 cargo test --release --locked -p shadcn --example docs data_table_windows_its_rows
test showcase_tests::data_table_windows_its_rows ... FAILED
panicked at crates/shadcn/examples/docs/showcase_tests.rs:644:10:
a row in view
test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 62 filtered out

$ SHADCN_RS_AGENT=TREE-GREEN-2 cargo test --release --locked -p shadcn --example docs recorded_chart_ticks_fit_in_the_viewport
test showcase_tests::recorded_chart_ticks_fit_in_the_viewport ... FAILED
panicked at crates/shadcn/examples/docs/showcase_tests.rs:823:13:
tick 0k at Bounds { x: 389.42188, y: 5164.75, width: 14.15625, height: 16.0 } outside chart Bounds { x: 326.0, y: 88.75, width: 820.0, height: 680.0 } or reader Bounds { x: 256.0, y: 56.0, width: 960.0, height: 844.0 }
test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 62 filtered out
```

## Out of scope

- Issue 879, `crates/shadcn/tests/flow_content.rs:52` — The message y helper returns content coordinates. The filtered `reader_keeps_position_while_reply_grows_then_returns_to_tail` run failed at line 57, which checks the last message against the 0–300 window viewport.
- Issue 961 — The take-latency budget decision remains with the performance-DX lead under issue 986.
