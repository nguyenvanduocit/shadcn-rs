# REPLAY-DOCS round 1 Codex review

**Verdict FIX.** The focus repaint regression passes. A setup timer still makes a valid field capture diverge on its first frame.

## IMPORTANT · Replay fires setup timers before the first live frame

A normal app calls `gui::clock::after(700 ms, …)` in window setup to add a child. Start the live window 950 ms after the process clock starts and capture its first frame. The live app draws before the timer is due. Replay fires the timer before drawing that frame, adds the child, and fails the recorded digest.

Live setup runs in the window's first turn, and `clock::after` computes the deadline from the current process time. The recorder stamps its lines against that same process origin. Replay runs setup while the replay origin is still zero, so the deadline is 700 ms. The first recorded resize advances elapsed time to about 1506 ms in the plain repro and drains the timer. The previous implementation initialized the setup clock to zero explicitly, so this survives the clock split. [Live setup](../../crates/gui/src/app.rs#L2439), [recorder origin](../../crates/gui/src/field.rs#L287), [timer deadline](../../crates/gui/src/clock.rs#L581), [replay origin](../../crates/gui/src/field/replay.rs#L741), [replay setup](../../crates/gui/src/field/replay.rs#L801), [first event advance](../../crates/gui/src/compositor/replay.rs#L1474), [timer drain](../../crates/gui/src/clock.rs#L519).

```sh
SHADCN_RS_AGENT=REPLAY-REVIEW-CODEX cargo test -q -p gui --test review_replay_docs_timer_repro --locked -- setup_timer_keeps_its_delay_after_a_late_window_start --exact
GUI_COLD_CHECK=1 SHADCN_RS_AGENT=REPLAY-REVIEW-CODEX cargo test -q -p gui --test review_replay_docs_timer_repro --locked -- setup_timer_keeps_its_delay_after_a_late_window_start --exact
```

The plain Cargo run and the cold run of its built test binary both exited 101 with the same digest mismatch.

```text
1506.059417 resize 100 100 1
1699.828709 obs grant 1730.521750
1703.316709 obs frame 1 5ac544d07f6bdf45
Diverged { frame: 1, line: 16, why: "expected frame 1 digest 5ac544d07f6bdf45, got frame 1 digest 022c194e04a95ac3 (content redacted)" }
```

## PLAUSIBLE · Presentation-triggered hover can arm a timer against stale elapsed time

The recorded-draw arm runs hover convergence without advancing elapsed time. If a compositor-only presentation moves a hover target under a stationary pointer after a gap with no UI events, a delay started by that convergence may be dated to the previous UI turn. Live convergence runs from idle, where a new timer reads the current process time. This path predates the split. I inspected the call paths without running a compositor-only hover repro. [Recorded draw](../../crates/gui/src/compositor/replay.rs#L1682), [hover convergence](../../crates/gui/src/app.rs#L841), [live idle](../../crates/gui/src/window.rs#L658), [hover delay](../../crates/primitives/src/hover.rs#L372).

## Clock and regression checks

- The GUI form regression passed 12/12 plain and 12/12 cold, with one isolated capture per seed (`SEED=0..11 ITERATIONS=1`). Every process exited 0. The fixture waits for presented focus and presented `Ada` before testing the submit incident. [Form test](../../crates/gui/tests/field_replay.rs#L1061).
- The generated recorded-turn test passed all eight seeds in each mode. It computes expected samples from the generated press stamp, timer delay and preceding grant, and compares them to clock reads taken inside the actual click and timer callbacks. Its schedule covers a click and its timer between grants. Setup-time timers fall outside that schedule. [Generator and assertions](../../crates/gui/src/field/replay.rs#L1334).
- The exact docs submission test passed plain via Cargo and cold via the built docs test binary, one test each. [Docs driver](../../crates/shadcn/tests/support/field_submission.rs#L75).
- The clock change is confined to replay and scripted clock helpers. Live input layout still samples the previous grant for motion, and live frames still install their own presentation sample. The caret samples the frame clock and wakes via `clock::after`. Hover delays, typeahead reset, and toast dismissal and pause use the elapsed clock. No app-visible time source or panic path was added. The new form fixture uses real time in its external offscreen driver to wait for presentation. [Input refresh](../../crates/gui/src/app.rs#L1003), [main-frame sample](../../crates/gui/src/app.rs#L1260), [motion](../../crates/gui/src/motion.rs#L1298), [caret](../../crates/gui/src/paint.rs#L3268), [hover delay](../../crates/primitives/src/hover.rs#L372), [typeahead](../../crates/primitives/src/typeahead.rs#L84), [toast](../../crates/primitives/src/toast.rs#L714).

```sh
SHADCN_RS_AGENT=REPLAY-REVIEW-CODEX cargo test -q -p gui --test field_replay --locked -- form_replay_waits_for_presented_focus_and_text --exact
SHADCN_RS_AGENT=REPLAY-REVIEW-CODEX cargo test -q -p gui --lib --locked -- field::replay::tests::generated_recorded_turns_keep_the_last_granted_frame_time --exact
SHADCN_RS_AGENT=REPLAY-REVIEW-CODEX cargo test -q -p shadcn --example docs --locked -- field_submission::field_replays_a_form_submission --exact
# For the repetitions, run the built field_replay binary with the same exact filter,
# GUI_COLD_CHECK=0 or 1, and ITERATIONS=1 SEED=<0 through 11>.
```

### Broken clock variant

In a temporary copy of the arm64 GUI unit-test executable, I used `nm` and `otool -l` to locate the functions, changed the entry of `clock::advance_recorded` to branch to `clock::advance_to`, and signed the executable with `codesign --force --sign -`. This ran the old setter behaviour with the current generator and without a source change. I removed the copy after both runs.

```sh
GUI_COLD_CHECK=0 SEED=0 ITERATIONS=1 "$mutant" --exact field::replay::tests::generated_recorded_turns_keep_the_last_granted_frame_time
GUI_COLD_CHECK=1 SEED=0 ITERATIONS=1 "$mutant" --exact field::replay::tests::generated_recorded_turns_keep_the_last_granted_frame_time
```

Both runs exited 101 at the timestamp assertion. The input and timer elapsed times were correct, but their frame samples advanced to 63 ms and 64 ms, respectively, instead of holding the 37 ms grant.

```text
left: [(63000000, 63000000), (64000000, 64000000)]
right: [(63000000, 37000000), (64000000, 37000000)]
```

### Archived issue 292 capture

The current docs executable diverged on the December 3 capture at frame 1 in both modes. The current checkout has intervening app and engine changes and the CLI runs the production docs entry point. This comparison cannot isolate the change to the replay clock or reach the archived submit probe at frame 6.

```sh
GUI_COLD_CHECK=1 GUI_REPLAY="$PWD/target/docs-field-72532/gui-field-01796231351446961000-72532-0.log" \
  SHADCN_RS_AGENT=REPLAY-REVIEW-CODEX cargo run -q -p shadcn --example docs --locked
# Also ran the built docs executable with GUI_COLD_CHECK=0 and the same GUI_REPLAY.
```

```text
diverged at frame 1 (line 16): expected frame 1 digest cb8a952711127f85, got frame 1 digest 037b6ff7eeb89edf
```

## Temporary repro source

The test captures the live prefix through the first digest. Restore it as `crates/gui/tests/review_replay_docs_timer_repro.rs` to run the commands above.

```rust
use gui::prelude::*;
use gui::div;
use std::time::{Duration, Instant};

fn timer_page() -> impl Fn() -> gui::Element + Clone {
    let expanded = gui::Signal::new(false);
    gui::clock::after(Duration::from_millis(700), move || expanded.set(true));
    move || {
        let root = div().size(100.0);
        if expanded.get() {
            root.child(div().size(20.0)).into_element()
        } else {
            root.into_element()
        }
    }
}

#[test]
fn setup_timer_keeps_its_delay_after_a_late_window_start() {
    let _ = gui::clock::current_nanos();
    std::thread::sleep(Duration::from_millis(950));
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target")
        .join(format!("review-replay-docs-timer-{}", std::process::id()));
    let config = gui::field::FieldConfig::new(&dir, gui::field::app!());
    let app = gui::offscreen(
        timer_page,
        gui::RunOptions::default().field(Some(config)),
        (100, 100),
        1.0,
        Duration::from_millis(16),
    )
    .expect("offscreen window");
    let start = Instant::now();
    let log = loop {
        let log = std::fs::read_dir(&dir).ok().into_iter().flatten().flatten().find_map(|entry| {
            let text = std::fs::read_to_string(entry.path()).ok()?;
            let (prefix, rest) = text.split_once(" obs frame 1 ")?;
            let (digest, _) = rest.split_once('\n')?;
            Some(format!("{prefix} obs frame 1 {digest}\n"))
        });
        if let Some(log) = log {
            break log;
        }
        assert!(start.elapsed() < Duration::from_secs(5), "first frame was not recorded");
        std::thread::sleep(Duration::from_millis(5));
    };
    drop(app);
    std::fs::remove_dir_all(dir).expect("remove own fixture");

    let replayed = gui::field::replay(&log, timer_page);
    assert_eq!(replayed, gui::field::Replayed::Clean, "{log}");
}
```

## Round 2

- **IMPORTANT — FIXED.** The permanent late-window test captured `setup-ns` and replayed the first-frame digest cleanly in both modes. Replay initializes elapsed time from the setup stamp and defaults to zero when the metadata is absent. [Permanent regression](../../crates/gui/tests/field_replay.rs#L668), [setup clock origin](../../crates/gui/src/field/replay.rs#L716).
- **PLAUSIBLE — FIXED.** The hover regression passed in both modes. Its timer fired once at 1,034 ms, 30 ms after the recorded 1,004 ms UI hover turn. The form repetitions also required a hover observation in each live capture. [Hover regression](../../crates/gui/tests/field_replay.rs#L687), [replay hover turn](../../crates/gui/src/compositor/replay.rs#L1706), [live capture assertion](../../crates/gui/tests/field_replay.rs#L1190).

Both test targets were built with `--locked`. I ran each exact filter on its built test binary with `GUI_COLD_CHECK=0` and `GUI_COLD_CHECK=1`. Each form repetition used `ITERATIONS=1` and one seed from 0 through 11.

```sh
SHADCN_RS_AGENT=REPLAY-REVIEW-CODEX cargo test --locked -p gui --test field_replay --no-run --message-format=json
SHADCN_RS_AGENT=REPLAY-REVIEW-CODEX cargo test --locked -p shadcn --example docs --no-run --message-format=json
```

```text
GUI_COLD_CHECK=0 setup_timer_keeps_its_delay_after_a_late_window_start     1 passed; 0 failed
GUI_COLD_CHECK=1 setup_timer_keeps_its_delay_after_a_late_window_start     1 passed; 0 failed
GUI_COLD_CHECK=0 presentation_hover_starts_its_timer_at_the_ui_turn     1 passed; 0 failed
GUI_COLD_CHECK=1 presentation_hover_starts_its_timer_at_the_ui_turn     1 passed; 0 failed
GUI_COLD_CHECK=0 form_replay_waits_for_presented_focus_and_text        12/12 passed, each exit 0
GUI_COLD_CHECK=1 form_replay_waits_for_presented_focus_and_text        12/12 passed, each exit 0
GUI_COLD_CHECK=0 field_submission::field_replays_a_form_submission      1 passed; 0 failed
GUI_COLD_CHECK=1 field_submission::field_replays_a_form_submission      1 passed; 0 failed
```

The first docs build stopped with `E0063` at `crates/gui/src/window.rs:1122` because a concurrent RESIZE-SYNC edit had added a required `resize` field to `ToRender::Told`. After the initializer edit landed, the locked build and both docs runs passed.

## Round 3

**Verdict PASS.** Claude's PLAUSIBLE 2 is fixed. Live setup pins elapsed time unconditionally, and live frames leave hover convergence to idle. Idle hover takes the same elapsed sample with telemetry on or off. With a recorder, `hover_ready` can defer convergence until the draw record reaches the UI queue, as D289 and ADR-0050 §3.5 allow. The requested checks passed. Claude's IMPORTANT 1 and PLAUSIBLE 1 are tracked under REPLAY-TURN, issue 810. [Live setup](../../crates/gui/src/app.rs#L2463), [live frame](../../crates/gui/src/app.rs#L2184), [idle hover](../../crates/gui/src/app.rs#L845), [record and sample](../../crates/gui/src/field.rs#L1139), [ADR-0050](../adr/0050-a-ui-turn-reads-one-logged-time.md), [issue 810](../issues.tsv#L810).

The exact tests ran on binaries built with the locked commands below. Plain used `GUI_COLD_CHECK=0` and cold used `GUI_COLD_CHECK=1`. The form fixture ran in a fresh process for each seed from 0 through 11 with `ITERATIONS=1`.

```sh
SHADCN_RS_AGENT=REPLAY-REVIEW-CODEX cargo test --locked -p gui --lib --no-run --message-format=json -- app::tests::live_
SHADCN_RS_AGENT=REPLAY-REVIEW-CODEX cargo test --locked -p gui --test field_replay --no-run --message-format=json
SHADCN_RS_AGENT=REPLAY-REVIEW-CODEX cargo test --locked -p shadcn --example docs --no-run --message-format=json -- field_submission::field_replays_a_form_submission
```

| Exact test filter | Plain | Cold |
| --- | --- | --- |
| `app::tests::live_setup_reads_one_elapsed_time_without_telemetry` | 1 passed, exit 0 | 1 passed, exit 0 |
| `app::tests::live_hover_converges_in_idle_without_telemetry` | 1 passed, exit 0 | 1 passed, exit 0 |
| `setup_timer_keeps_its_delay_after_a_late_window_start` | 1 passed, exit 0 | 1 passed, exit 0 |
| `presentation_hover_starts_its_timer_at_the_ui_turn` | 1 passed, exit 0 | 1 passed, exit 0 |
| `form_replay_waits_for_presented_focus_and_text` | 12/12 passed, all exit 0 | 12/12 passed, all exit 0 |
| `field_submission::field_replays_a_form_submission` | 1 passed, exit 0 | 1 passed, exit 0 |

I disabled each fix in a separate temporary copy of the arm64 GUI unit-test binary. I located the instructions with `nm` and `llvm-objdump`, then signed the copies with `codesign --force --sign -`. For the setup check I replaced the sampled clock write in `clock::sample_elapsed` with a NOP. For the hover check I set the live `draw_frame` call's `hover_inline` argument to true. I ran the same exact telemetry-off filters in both modes and removed both copies.

```text
setup, plain  exit 101 at app.rs:5158: setup uses its turn's elapsed time
              before=2436041 ns, after=34024375 ns
setup, cold   exit 101 at app.rs:5158: setup uses its turn's elapsed time
              before=570958 ns, after=42420375 ns
hover, plain  exit 101 at app.rs:5182: frame converged hover: ["A false", "B true"]
hover, cold   exit 101 at app.rs:5182: frame converged hover: ["A false", "B true"]
```

The first unit and docs builds hit `E0599` on my checkout at `crates/gui-display/src/macos.rs:1120` for the missing `NSEvent::mouseEventWithType_…` API during RESIZE-SYNC. The locked retry built both targets after the concurrent edit landed.
