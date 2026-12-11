# HEAD-SCROLL-FAILS · Codex review, round 1

The drag fixture verifies that the target keeps its node ID, changes slot, and leaves a different gesture handler in the old slot. The press and wheel tests still assert which node receives input. The layout, clipping, alpha and format-4 fixture changes match their cited contracts. Class 38 describes the scripted idle failure accurately. The supplied green logs show 22 passes each, plain and cold. The handoff reports a later 23-test run.

**FAIL**

[IMPORTANT] crates/gui/src/clock.rs:420 — A measuring Scenario created and dropped during real window setup leaves the next live frame reading zero. `Scenario::create` installs the script at `app.rs:2930`. The live grant takes and records its own instant at `window.rs:489–493,934`, then calls the frame handler at line 950. `Turn::at` discards that instant whenever the UI thread still has a script cursor. The new guard test covers only a thread that starts unscripted. Format-4 replay advances at the logged turn (`compositor/replay.rs:1471`), so that log sample differs from what the live frame read. The repro verifies the live read directly. Fix the selection at the turn boundary so a live window pins the instant it records and a Scenario driving the loop selects its scripted clock explicitly.

```rust
use gui::prelude::*;
use std::time::{Duration, Instant};

#[test]
fn live_frame_reads_its_turn_sample_after_setup_used_a_script() {
    let (send, recv) = std::sync::mpsc::channel();
    let window = gui::offscreen(
        move || {
            drop(gui::Scenario::measuring(gui::div, 16, 16, 1.0).unwrap());
            std::thread::sleep(Duration::from_millis(5));
            let setup_finished = Instant::now().duration_since(gui::clock::instant_of(0));
            move || {
                send.send((setup_finished, gui::clock::current_time())).unwrap();
                gui::div().into_element()
            }
        },
        gui::RunOptions::default().field(None),
        (64, 64),
        1.0,
        Duration::from_millis(16),
    )
    .unwrap();
    let (setup_finished, read) = recv.recv_timeout(Duration::from_secs(10)).unwrap();
    drop(window);
    assert!(read >= setup_finished, "frame read {read:?}, setup finished at {setup_finished:?}");
}
```

Run on macOS with `SHADCN_RS_AGENT=REVIEW-HSF-codex cargo test -p gui --test poc_hsf_codex live_frame_reads_its_turn_sample_after_setup_used_a_script -- --exact`. Output excerpt, exit 101:

```text
thread 'live_frame_reads_its_turn_sample_after_setup_used_a_script' (4128545) panicked at crates/gui/tests/poc_hsf_codex.rs:25:5:
frame read 0ns, setup finished at 306.144334ms

test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.53s
```

[NIT] crates/gui/src/list/virtual_list.rs:3804 — `rows()` verifies logical alignment but cancels the applied translation whose pixel error its comment bounds. For one scroller at scale 1, `window_bounds` adds `applied` and the helper subtracts `offset + applied`. An erroneous whole-pixel shift therefore leaves the assertion green. This is a coverage finding from inspection. Keep the exact logical assertion and check the unadjusted window edge against the independently floored logical offset, as the neighbouring test does at `windowed/tests.rs:2311`.
