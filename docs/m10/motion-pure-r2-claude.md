# MOTION-PURE round 2: Claude verify

**Verdict: PASS.** All four round 1 repros are fixed. Round 2 introduced nothing new.

## Round 1 repros, rerun

Values are the red channel of the background.

| Repro | Result | Observed |
|---|---|---|
| Negative-delay reversal at the same clock | FIXED | On frame 0.389. Off frame 0.681, then 0.806 → 0.934 → 1.0 over about 250 ms. |
| Zero duration with a 200 ms delay | FIXED | Start value through 200 ms, target from 201 ms. |
| Negative delay near clock 0 | FIXED | On frame 0.389. In round 1 the clamp at clock 0 showed 1.0. |
| Overshooting curves, mixed delays, optional ends | Holds | Every frame passed the cold check and ended exactly on the target. |

## Generator

- **The referee is independent.** `CssSegment` is a separate model of CSS transitions. It keeps its own signed start, deadline and reversal factor.
- **Coverage.** Random steps cover negative, zero and positive delays, zero and tiny durations, an overshooting cubic and absent ends.
- **Limit (NIT).** Colour mixing is not exercised across hues.

## Commands run

- `cargo test --locked -p gui --lib motion`: 17 of 17 passed, plain and cold.
- The repro files passed, plain and cold. They were created with Write and have been deleted.
