# GUI-MOTION-TEXT · Codex round 1

**FAIL. One IMPORTANT finding (systemic, failure class 26).** A text panel rotating through ten turns in two seconds still fails declared-projection at exactly one second with the valid easing `cubic-bezier(1, 0, 0, 1)`. Two pixels exceed the two-level limit. At glyph pixel (76, 36), playback gives RGB (38, 38, 38) and the declaration gives (34, 34, 34). The same test failed plain and cold.

**Root cause.** For these control points, x(t) = 0.5 + 4(t − 0.5)³. The exact inverse at x = 0.5 is t = 0.5, with y = 0.5. Both solvers evaluate that midpoint exactly on their first iteration, then move the upper bound on equality. Near this stationary point, multiple parameter values evaluate to the same binary64 abscissa. The two polynomial forms round differently along this plateau. After 48 iterations playback reports 0.49999687. Evaluating the declaration’s independent arithmetic gives 0.49999714. These values change raster coverage at the same timestamp on the same machine.

**Code path.** Projection samples the rotation run at `crates/gui/src/compositor/mod.rs:580` and `crates/gui/src/motion.rs:1726,1739`. The run uses the interior progress at `motion.rs:769`, inverts the Bernstein polynomial at `motion.rs:59–75`, and mixes the angle at `motion.rs:611–612,777`. The declared scene calls the reference at `crates/gui/src/compositor/compose.rs:420` and `crates/gui/src/motion/referee.rs:233,102,73`, whose De Casteljau solver and equality branch are at `referee.rs:15–30`. The GPU captures are compared at `crates/gui/src/app.rs:2797–2811`.

**Repro.** Expected the midpoint GPU captures to agree within two levels per channel.

```rust
use gui::prelude::*;
use gui::testing::MotionCheck;

#[test]
fn stationary_midpoint() {
    let easing = gui::Easing::CubicBezier(1.0, 0.0, 0.0, 1.0);
    println!("playback progress {:?}", easing.at(0.5));
    let angle = gui::Signal::new(0.0);
    let mut s = gui::Scenario::measuring(move || {
        gui::div().background(gui::Color::WHITE).child(
            gui::div().position(gui::Position::Absolute).left(8.49).top(8.25)
                .size(120.5).radius(8.0).overflow(gui::Overflow::Hidden)
                .background(gui::Color::BLACK).duration_ms(2000.0)
                .ease(easing).transition(gui::Properties::TRANSFORM)
                .rotate(move || angle.get())
                .child(gui::div().size(92.49).background(gui::Color::WHITE).text_size(40.0)
                    .child(gui::text("Abc"))))
    }, 144, 144, 1.0).unwrap();
    s.play_motion();
    s.settle().unwrap();
    angle.set(3600.0);
    s.settle().unwrap();
    let at = gui::clock::current_nanos() + 1_000_000_000;
    s.check_motion_tick(&mut MotionCheck::new("review", "text", 17), at).unwrap();
}
```

Observed output from `cargo test -p gui --test repro_mtext_codex` and the same binary under `GUI_COLD_CHECK=1` (path shortened):

```text
test stationary_midpoint ... FAILED
playback progress 0.49999687
called `Result::unwrap()` on an `Err` value: "review text seed 17 frame 1000000000ns declared-projection: …/review-text-17-1000000000-declared-projection.png"
test result: FAILED. 0 passed; 1 failed
```

**Controls.** With 40 px text, every integer millisecond through retirement passed for a 150 ms standard-eased turn and a 300 ms ease zoom from 1× to 8×, plain and cold. The two original fixtures and the four-seed generator also passed both ways. Linking the current fixtures and generator against the earlier GUI library (`libgui-7a38358dafe7f075`) independently reproduced the 49 ms zoom, 35 ms rotation, and seed 17 / 35 ms generator failures. The new generator varies poses and interior times but keeps the default transition easing. Include the stationary midpoint as a generated sample.

Class 31 retirement passed in those scans. Transition endpoints short-circuit at `motion.rs:767–769`. Opacity, colour and layout share the run sampler. Scroll fades use `EASE_IN_OUT.at` at `style.rs:803–805`. The changed solver uses basic f64 arithmetic and one final conversion. The reproduced failure is deterministic. The engineer’s docs motion gate results are recorded in the task brief.

The temporary integration test source was deleted.

## Merge (orchestrator, round 1)

Claude: PASS. Its scan of 11 curves, at four durations each with 1 ms steps, gave bit-identical progress between playback and referee. Its GPU scans of zoom, rotate and translate all passed. The scan did not include a stationary-plateau curve at its midpoint with a large angle. Codex's finding stands: it has a code path and a repro that ran plain and cold. Claude's PLAUSIBLE note (a progress change of 1e-7 moves glyph coverage) is the same amplification: a parameter error times 36,000° is a sub-pixel move of a glyph edge.

Round 2 goal: playback and the referee give bit-identical progress for every valid cubic, including ill-conditioned inversions. Each keeps its own code, but both follow one specified arithmetic. The generator draws easings, including stationary and steep curves, and samples their midpoints at large angles.

## Round 2

**PASS. The round-one stationary midpoint is FIXED.** I recreated the test above verbatim. At one second the ten-turn rotation produced exact progress 0.5 and passed the GPU declared-projection check. The permanent regression at `crates/gui/tests/motion_check.rs:116` exercises the same panel, easing, rotation and timestamp. Both runs of the original repro printed the following lines.

```text
playback progress 0.5
test stationary_midpoint ... ok
```

**Independent progress calculation (class 11).** Playback at `crates/gui/src/motion.rs:55` and the declaration at `crates/gui/src/motion/referee.rs:8` each implement the written Bernstein operation order, binary64 midpoint bisection, immediate return on equality and final binary32 rounding. Both preserve normalized endpoints. The declaration reads the rotation run and evaluates its own elapsed fraction and easing at `referee.rs:66` and `referee.rs:227`. Only the comparison test calls playback. The production unit test `seeded_cubic_progress_matches_playback_bits` passed all 2,304 bit comparisons and the exact midpoint assertion.

**Broken playback control.** In the temporary test I copied the declaration evaluator and the seeded comparison and changed the playback operand to `(easing.at(x) + 0.0001).to_bits()`. The comparison caught the stationary midpoint on the first draw. I also rendered the ten-turn fixture and seed 17’s first generated large rotation through the public API. At midpoint, multiplying the requested angle increment by `1 + 2 * 0.0001` adds 0.0001 of that increment to the displayed pose. I supplied the unmodified capture, which had passed `check_motion_tick`, as the pose reference to `MotionCheck::frame`. A second unmodified render passed for each scene. Both offset renders exceeded the pixel tolerance. Plain and cold runs gave the same results.

```text
assertion `left == right` failed: CubicBezier(1.0, 0.0, 0.0, 1.0) at 0.5
  left: 1056966286
 right: 1056964608
fixture offset rejected: review fixture seed 17 frame 1ns pop
generator offset rejected: review generator seed 17 frame 1ns pop
```

**Generator coverage.** At `crates/gui/tests/presence_exit.rs:743`, every seed runs the stationary curve, the steep curve and a generated curve. The seed rotates their order. For each curve the generator changes the easing signal and increments the angle by 100–163 full turns with zoom and translation held fixed. Each 150 ms flight gets a GPU check at 75 ms and again at 151 ms. `seeded_exit_sequences` passed for seeds 17, 73, 191 and 997 both plain and with `GUI_COLD_CHECK=1`. The temporary repro source was deleted.
