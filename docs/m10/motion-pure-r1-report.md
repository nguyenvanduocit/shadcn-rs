# MOTION-PURE round 1

D150, issue 229. The production change is confined to `Run` and `transition` in `crates/gui/src/motion.rs`. The run returns the stored endpoint at easing output zero or one. At input zero and one it uses the known easing endpoint directly. Before boxing and scheduling a new run, the transition checks its final end on the nanosecond clock, after applying the reversal factor and delay.

## Reproduction and detector

`GUI_COLD_CHECK=1 cargo test --locked -p gui --lib motion::tests::same_clock` failed all four new tests before the change. The div with a hover-bound background and `Properties::ALL` produced one repaint on cold frame 3, the leave frame. The repeat sample changed the red channel from 0.99999994 to 1.0. The endpoint test also exercises the absent optional color at the far end.

The seeded test repeats each target at the same instant and compares its value, target, complete run and deadline. Known immediate and expired reversals have an independent expected result (exact requested color and idle track). These cover a run that becomes expired on creation (failure class 9) and a referee that could repeat faulty interpolation (class 11). The actual frame referee also caught the original defect.

Seed 0 failed at step 2 before the change. An intermediate variant with only exact endpoints failed at step 4: the reversed run had 250 ms remaining duration and a −500 ms delay. It already showed the target but retained a dead run. This distinguishes the scheduling fix from the color fix.

## Verification

- `cargo test --locked -p gui --lib motion::tests` passed 10 tests in each mode, plain and `GUI_COLD_CHECK=1`, including all 32 default seeds.
- `cargo clippy --locked -p gui --all-targets -- -D warnings`, file-local rustfmt and `git diff --check` passed.
- The debug docs example rebuilt successfully. The macOS linker emitted its compact-unwind size advisory on the lib-test and docs binaries.
- All five requested pages completed in both shot modes under `target/motion-pure/{plain,cold}`. The two directories contain the same 178 relative PNG paths, and every pair is byte-identical.
- `python3 tools/score.py --measure` exited 0 both plain and with `GUI_COLD_CHECK=1`. Each run recorded 57 cases, zero regressions and zero failed commands in the shared checkout. Measure harnesses run in release mode. The debug shots and library runs exercised the cold referee. Both scoreboards displayed the existing 40-hour-old Vega verdict (85/100, floor 96) and a workspace engine-debt warning (22 to 25).

## Round 2

The round 1 step 4 expectation was wrong. CSS scales a negative delay by the reversal factor along with the duration. The model now expects a live return trip. In that step a 250 ms reversal with a −125 ms effective delay shows black at alpha 0.125 and has 125 ms left.

The width regression for issue 231 starts at 2 s and shows 60 px on entry, then 40 px on reversal with 250 ms remaining. Issue 232 holds 20 px through the last nanosecond of a positive delay before switching to 100 px at the deadline. A third test reproduces a −500 ms delay at clock zero. The clamp was incorrect because the initial sample and deadline depended on application uptime. Motion now represents the logical start as signed nanoseconds and converts the final deadline to a frame-clock instant. Paint and compositor liveness use that same deadline.

Before the fix, all three regressions failed plain and cold, returning 20, 100 and 20 px respectively. The new generator also failed against the unscaled-delay implementation at seed 0, step 4: it returned an absent color. The independent model tracks optional black alpha, signed start, duration, easing and reversal history. Random steps include both signs of delay, zero duration, an absent endpoint and an overshooting cubic. Each sample and deadline must match exactly, then a repeated sample must preserve the track.

- `cargo test --locked -p gui --lib motion` passed all 17 tests in both modes after the final motion edit. This includes the previously failing keyed-move regression.
- Rustfmt and `git diff --check` passed. GUI all-target Clippy reported four findings outside motion after its motion diagnostics were fixed. Filed as K8 issue 233 (redundant clones in app and interact, and remainder arithmetic in testing).
- The five overlay scripts completed plain and cold under `target/motion-pure/r2`. All 178 PNG pairs matched byte-for-byte.
- Both `score.py --measure` runs recorded 57 cases, zero measure regressions and zero failed commands. The harnesses use the release profile. Both summaries displayed the cached Vega verdict of 85/100 (floor 96) and the workspace engine-debt warning.
