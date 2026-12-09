# REPLAY-TURN round 1 · Codex

**Verdict — FIX**

## IMPORTANT

### 1. Dropping the final mailbox sender runs app code outside a logged turn

**Systemic · classes 2, 3, 38.** The UI loop treats the absence of a value to deliver as the absence of app code. Dropping the final sender rings `Ended`. The UI queues `MailEnded` directly, skips `start_ui_turn`, and calls `Live::mail_ended`. The pipeline opens an engine turn and calls `let_go`, which releases the drain and drops the handler's captures. Those destructors can read time or call back into the engine. The UI records neither the elapsed sample nor which mailbox ended. D303's `MailEnded` exemption assumes the wake runs no app code. [Last sender](../../crates/gui/src/mailbox.rs#L125), [wake routing](../../crates/gui/src/window.rs#L1509), [UI arm](../../crates/gui/src/window.rs#L1088), [engine turn](../../crates/gui/src/app.rs#L1876), [release and drop](../../crates/gui/src/mailbox.rs#L386), [eligibility check](../../crates/gui/src/mailbox.rs#L673)

The first test below drops the last sender from the platform thread without sending a value. The destructor runs on the UI thread while the window is still open. Its two clock reads should match. Both runs failed.

| `GUI_COLD_CHECK` | First read (ns) | Second read (ns) |
| --- | ---: | ---: |
| 0 | 35,537,208 | 77,595,000 |
| 1 | 32,861,000 | 41,840,458 |

### 2. Window unmount callbacks outlive the quit turn

**Systemic · classes 1, 3, 38.** The told quit arm opens and records a turn, then returns. The elapsed guard drops as the loop returns. The UI thread drops its handler after the loop, which closes the pipeline and runs the unmount hooks. The direct quit arm also returns before closing the handler and has no turn of its own. Recorded replay closes the pipeline inside its told quit arm with the last logged sample still installed. [Told quit](../../crates/gui/src/window.rs#L1024), [quit exits](../../crates/gui/src/window.rs#L1067), [handler lifetime](../../crates/gui/src/window.rs#L1525), [pipeline close](../../crates/gui/src/app.rs#L250), [unmount contract](../../crates/gui/src/app.rs#L384), [replay quit](../../crates/gui/src/compositor/replay.rs#L1560)

The second test drops an offscreen app after the first presentation and reads the live unmount callback's samples. Both reads should equal the close turn sample. They differed in both modes. The corresponding recorded shutdown path was traced from `finish_field` through told quit. [Field shutdown](../../crates/gui/src/window.rs#L1192)

| `GUI_COLD_CHECK` | First read (ns) | Second read (ns) |
| --- | ---: | ---: |
| 0 | 290,843,167 | 310,945,833 |
| 1 | 254,090,458 | 296,450,917 |

Both tests ran in `crates/gui/tests/poc_replay_turn.rs` with the following command, once with `GUI_COLD_CHECK=0` and once with `GUI_COLD_CHECK=1`. Both runs exited 101 with two assertion failures.

```sh
SHADCN_RS_AGENT=REPLAY-TURN-REVIEW-CODEX cargo test -q -p gui --locked \
  --test poc_replay_turn -- mailbox_sender_drop_reads_one_turn_time \
  shutdown_unmount_reads_one_turn_time --exact --nocapture --test-threads=1
```

```rust
use gui::{IntoElement, RunOptions, Styled, div};
use std::sync::mpsc;
use std::time::{Duration, Instant};

#[test]
fn mailbox_sender_drop_reads_one_turn_time() {
    struct Capture(mpsc::Sender<(u64, u64)>);
    impl Drop for Capture {
        fn drop(&mut self) {
            let before = gui::clock::current_nanos();
            std::thread::sleep(Duration::from_millis(5));
            self.0.send((before, gui::clock::current_nanos())).unwrap();
        }
    }

    let (sample_tx, sample_rx) = mpsc::channel();
    let (mail_tx, mail_rx) = mpsc::channel();
    let app = gui::offscreen(
        move || {
            let capture = Capture(sample_tx);
            let mailbox = gui::mailbox::mailbox(move |(): ()| {
                std::hint::black_box(&capture);
            });
            mail_tx.send(mailbox).unwrap();
            || div().size(100.0).into_element()
        },
        RunOptions::default(),
        (100, 100),
        1.0,
        Duration::from_millis(16),
    )
    .unwrap();
    let mailbox = mail_rx.recv_timeout(Duration::from_secs(5)).unwrap();
    drop(mailbox);
    let (before, after) = sample_rx.recv_timeout(Duration::from_secs(5)).unwrap();
    assert!(app.field_writer_name().is_none());
    assert_eq!(before, after, "mailbox handler capture dropped outside the pinned turn");
}

#[test]
fn shutdown_unmount_reads_one_turn_time() {
    fn page(samples: mpsc::Sender<(u64, u64)>) -> impl FnOnce() -> gui::Element + Clone {
        move || {
            gui::component::on_unmounted(move || {
                let before = gui::clock::current_nanos();
                std::thread::sleep(Duration::from_millis(5));
                samples.send((before, gui::clock::current_nanos())).unwrap();
            });
            div().size(100.0).into_element()
        }
    }

    let (live_tx, live_rx) = mpsc::channel();
    let app = gui::offscreen(
        move || page(live_tx),
        RunOptions::default(),
        (100, 100),
        1.0,
        Duration::from_millis(16),
    )
    .unwrap();
    let deadline = Instant::now() + Duration::from_secs(5);
    while app.presented().commit == 0 {
        assert!(Instant::now() < deadline, "first presentation never arrived");
        std::thread::sleep(Duration::from_millis(1));
    }
    drop(app);
    let (before, after) = live_rx.recv_timeout(Duration::from_secs(5)).unwrap();
    assert_eq!(before, after, "unmount hook ran outside the pinned turn");
}
```

### 3. The real-time resize deadline change breaks the deadline tests

**Minor · class 25 · verification regression.** `Sync::publish` and `Sync::wait_with` now check the real process clock, as D303 requires. Existing fixtures arm requests using absolute scripted times and advance only the script. On both runs the freshly armed 33 ms deadline had already expired on the real clock, so both fixtures failed before exercising their intended wait paths. The timeout and reserve fixtures passed in those runs, but their script no longer controls when the slot expires. The tests need explicit control of the deadline clock or deadlines and waits on the real timebase. [Publish](../../crates/gui/src/compositor/resize.rs#L171), [wait](../../crates/gui/src/compositor/resize.rs#L223), [existing repros](../../crates/gui/src/compositor/resize.rs#L329)

```sh
SHADCN_RS_AGENT=REPLAY-TURN-REVIEW-CODEX cargo test -q -p gui --locked --lib -- \
  compositor_state::resize::tests::cleanup_reserve_learns_a_late_timeout_wake \
  compositor_state::resize::tests::expired_ready_drawable_is_declined \
  compositor_state::resize::tests::ready_drawable_that_cannot_fit_is_deferred \
  compositor_state::resize::tests::timeout_leaves_room_for_handler_cleanup \
  --exact --test-threads=1
```

```text
GUI_COLD_CHECK=0 and GUI_COLD_CHECK=1
expired_ready_drawable_is_declined ... FAILED (resize.rs:376)
ready_drawable_that_cannot_fit_is_deferred ... FAILED (resize.rs:335)
assertion failed: slot.publish(request, &mut Some(Drawn::Presented((96, 80))))
test result: FAILED. 2 passed; 2 failed
```

## PLAUSIBLE

- **Renderer handoff can dispatch a held drag outside any turn (systemic, class 38).** `Diverted` and `Restored` both call `held.flush()` and can invoke `handler.input` without a pin or a turn record. Replay flushes at the producer-side observations and inherits the last elapsed sample. `obs diverted` can also be emitted when no `FromRender::Diverted` is sent. The normal drag and wheel checks passed. I did not reproduce the renderer handoff with a held drag. [Producer](../../crates/gui/src/compositor/thread.rs#L898), [UI dispatch](../../crates/gui/src/window.rs#L937), [replay](../../crates/gui/src/compositor/replay.rs#L1601)
- **Devtools work can use a pinned sample that was never logged (systemic, class 38).** `Live::idle` logs only for due timers and hover. The later `Attached::run` can execute a click directly through `Showing::send`. A request delivered by mail queues the command, so the mail turn does not supply the idle command's sample. The offscreen attachment probe stopped earlier, when `attach` created its mailbox outside a scope or window, in both modes. That startup path is present in HEAD. I did not reach the idle command path at runtime. [Idle](../../crates/gui/src/app.rs#L2429), [attach](../../crates/gui/src/app.rs#L2582), [mailbox](../../crates/gui/src/app.rs#L2640), [command dispatch](../../crates/gui/src/devtools.rs#L533), [direct input](../../crates/gui/src/devtools.rs#L344)
- **Custom handler idle bypasses the pin (minor, class 38).** The low-level `WindowHandler::idle` is public and can execute caller code. The loop calls it directly and the custom adapter only forwards the handler. The pin in `Live::idle` covers the high-level app, and custom setup and ordinary messages have pins. I inspected the path without a custom-handler repro. [Public hook](../../crates/gui/src/window.rs#L244), [adapter](../../crates/gui/src/window.rs#L268), [idle call](../../crates/gui/src/window.rs#L733)

## NIT

- The clock generator independently computes its expected elapsed and frame times from the seeded schedule. It exercises the input-stamp and grant-stamp substitutions separately. The two variants are edits to the test log, so the supported claim is that each wrong sample is observable in the callback trace. The fixture has no shutdown, mailbox release, renderer recovery or devtools action. [Generator and alternatives](../../crates/gui/src/field/replay.rs#L1354)
- The ADR documents zero additional cost with telemetry off. The message path still calls `field::turn` and checks timer eligibility there. The allocation check establishes zero allocations for the measured recorder path. It does not measure this CPU cost. [Performance](../adr/0050-a-ui-turn-reads-one-logged-time.md#7-performance-d303), [message turn](../../crates/gui/src/window.rs#L471)

## Classes probed and verification

- **1 · Panic part-way and restoration.** The recorded click panic reproduced ten times in each mode. `Turn::drop` restores the previous TLS sample on scope exit or unwind, and timer and message guards are stack locals. The focused mailbox panic test passed. I did not run a direct nested-`Turn` unwind test because the guard is crate-private. [Guard](../../crates/gui/src/clock.rs#L354), [panic replay](../../crates/gui/tests/field_replay.rs#L1175)
- **2 and 3 · Re-entry, disposal and late answers.** Focused mailbox tests passed for panic, scope disposal and closing during delivery. The final-sender repro exposed the app destructor path and the shutdown repro exposed unmount outside the guard. Ordinary value delivery and replay's wait for mail run in their respective UI turns. [Live delivery](../../crates/gui/src/window.rs#L1072), [replay delivery](../../crates/gui/src/compositor/replay.rs#L1647)
- **23 · Worker origins.** The additional `worker_origin_matches_live_across_replay_processes` test was red in both modes. It still expects zero elapsed and bare epoch. The replay child reported `Clean`, the matching worker seed draw, and 705,292 ns plain or 701,417 ns cold, exactly its first logged turn. It reported wall epoch plus that sample in each run. This is an inherited assertion mismatch by source inspection. HEAD already initializes the shared replay origin from its setup stamp. I did not run a baseline checkout. [Assertion](../../crates/gui/tests/field_replay.rs#L590), [origin initialization](../../crates/gui/src/field/replay.rs#L716), [publication](../../crates/gui/src/field/replay.rs#L190)
- **25 · Queue delay and deadlines.** The replay queued behind a hung handler received its own budget in both runs. The live delayed-click trace matched exactly through the idle timer. The seeded late grant drains its timer at the consumer turn while retaining the preceding grant's frame time. On the live paths I inspected, window receive and own-frame pacing, render recovery and resize waits use `Instant` or process-origin elapsed real time. The resize deadline fixtures are addressed in finding 3. [Waits](../../crates/gui/src/window.rs#L741), [render expiry](../../crates/gui/src/compositor/thread.rs#L1356), [resize](../../crates/gui/src/compositor/resize.rs#L171)
- **38 · Consumer samples.** The 12 focused integration tests and eight focused library tests from the handoff passed in each mode. These cover setup, input, idle timer, hover, mail, grant, incident positions, replay of a presented form and the named format-3 refusal. Synthetic format 3 still replays. I traced both focus routes, IME, told resize, normal drag resampling and forwarded wheel through the message guard. The exact held-move and forwarded-wheel unit checks passed in each mode. I did not drive native IME or resize interactions. [Focus and resize](../../crates/gui/src/window.rs#L2584), [message arms](../../crates/gui/src/window.rs#L814), [format gate](../../crates/gui/src/field/replay.rs#L716)
- **D303.** Both arm64 compile-time size assertions held at 264 B. In each mode the recording fixture measured 0 UI allocations over each of the 120-frame steady, hover and drag batches, and the telemetry-on idle capture was unchanged over one steady second. The fixture uses a prefilled queue and a nonallocating handler. The normal input and setup pin and idle-only hover converge in both telemetry modes, with the documented draw-record readiness gate when recording. The handoff records 192 resize scoreboard cases and zero count regressions. I did not rerun the scoreboard because it appends to `measures.tsv`. [Size assertions](../../crates/gui/src/window.rs#L336), [allocation fixture](../../crates/gui/src/window.rs#L3922), [idle fixture](../../crates/gui/tests/field_replay.rs#L908), [readiness gate](../../crates/gui/src/field.rs#L1154), [recorded scoreboard](handoff-replay-turn.md#evidence)

All test runs used `SHADCN_RS_AGENT=REPLAY-TURN-REVIEW-CODEX` and exact filters. The temporary repro source was deleted after the runs.

## Round 2

**Verdict — PASS**

| Round 1 repro | Result | Evidence |
| --- | --- | --- |
| Final mailbox sender dropped | **FIXED** | The original repro passed plain and with `GUI_COLD_CHECK=1`. The destructor's two elapsed reads matched. The permanent live regression and the recorded mailbox-end replay test also passed in both modes. |
| Window closed | **FIXED** | The original repro passed in both modes. The unmount hook's two elapsed reads matched. The permanent regression additionally exercised close with recording enabled and passed in both modes. |
| `ready_drawable_that_cannot_fit_is_deferred` | **FIXED** | Passed in both modes. The test still publishes at 25 ms against a 33 ms deadline, rejects the 13 ms present with `PresentWouldOverrun`, and checks ownership through late present. |
| `expired_ready_drawable_is_declined` | **FIXED** | Passed in both modes. The test still publishes before the 33 ms deadline, advances to 34 ms, expects no immediate present, and checks ownership through late present. |

Both resize test bodies match their original versions after accounting for the switch to `Sync::scripted()`. All assertion expressions and deadlines are unchanged. The test-only clock drives the same publish and wait code, and the production clock reads real elapsed time. [Clock selection](../../crates/gui/src/compositor/resize.rs#L128), [overrun test](../../crates/gui/src/compositor/resize.rs#L348), [expiry test](../../crates/gui/src/compositor/resize.rs#L387)

On macOS arm64, the allocation fixture printed `ToUi=280 FromRender=280` in both modes, matching the compile-time assertions. Each enum grew 16 B from 264 B, within D303's 32 B limit per enum. The same fixture reported zero UI allocations in each 120-frame steady, hover and drag batch in both modes. [Size assertions](../../crates/gui/src/window.rs#L341), [D303](../decisions.tsv#L304)

The unchanged temporary repros passed 2/2, the two resize tests and allocation fixture passed 3/3, and the permanent cleanup regressions passed 3/3, in each mode. All runs used exact filters and `SHADCN_RS_AGENT=REPLAY-TURN-REVIEW-CODEX`. The temporary `poc_replay_turn.rs` was deleted.
