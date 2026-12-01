# MOTION-PURE round 2: fix brief (engine lane, cap 3)

## Round 1 verdicts

- **Claude:** PASS (`docs/m10/motion-pure-r1-claude.md`).
- **Codex:** FAIL (`docs/m10/motion-pure-r1-codex.md`).

Both reviewers reproduced the same two timing defects. Both defects sit in `transition`/`Run`, the code this task owns, so they are fixed here. They are issues 231 and 232, rehomed to MOTION-PURE.

The keyed-move layout failure, issue 230, belongs to K8 and K8 has fixed it.

## Fix

1. **A reversal with a negative delay (issue 231).** Follow CSS Transitions Level 1 §3.4, as adopted by ADR-0007, and Blink `css/css_animations.cc:3000-3003`. On a reversal, scale both the duration and a negative delay by the shortening factor before computing the end.
   - Repro: at 2 s, start a linear 20 → 100 px transition, 1 s duration, −500 ms delay. Expect 60 px.
   - Reverse to 20 px at the same clock. The reverse run has duration 500 ms and delay −250 ms. It shows 40 px with 250 ms left, and its deadline is scheduled.
   - Today the result is 20 px.
2. **A delayed zero-duration transition (issue 232).** `Run::output` (`motion.rs:667`) returns 1.0 for a duration of 0 or less before the delay has elapsed.
   - Hold the start value until start plus delay, then show the target.
   - Repro: 20 → 100 px, duration 0, delay +500 ms. Expect 20 px at the change and before the deadline, and 100 px at and after it.
3. **The clock clamp.** `clock::shifted` clamps a negative delay at the clock's start time, so a −500 ms delay acts as 0 during the first 0.5 s. Decide whether that is correct. If the clamp is outside your claims, file it instead.

## Tests

- **Regressions.** Add one per defect above. Each must fail before its fix and pass after, plain and with `GUI_COLD_CHECK=1`.
- **Seeded generator.**
  - Replace the step 4 expectation with the live sample and deadline calculated independently from the CSS formula. Do not compute them by calling `transition()`.
  - Generate positive and negative delays, a zero duration, overshooting curves (spring or back), and an optional or absent colour end.
  - For random steps, the referee is an independent model of CSS transition sampling (start, end, delay and the reversal rule), not only "same result twice".
  - Show one broken variant failing it: the reversal factor not applied to a negative delay.

## Run

Run each of these plain and with `GUI_COLD_CHECK=1`:
- `cargo test --locked -p gui --lib motion`;
- the five overlay docs shots: alert-dialog, dialog, drawer, dropdown-menu and sheet;
- `score.py --measure`.

Run gui clippy and rustfmt on your files.

Add a "Round 2" section to the report. Don't commit. Claims are unchanged: `motion.rs`, `color.rs` and your docs.
