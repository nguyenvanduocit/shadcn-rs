# MOTION-PURE round 2 verification

**PASS.** Both round-one width reproductions passed through public scenario frames, plain and with `GUI_COLD_CHECK=1`. The motion unit tests also verified the scheduled deadlines.

| Case | Result | Observed values |
|---|---|---|
| Negative-delay reversal at 2 s | FIXED | Width was 60 px on entry and 40 px on same-clock reversal. The scheduled deadline was 2.250 s. Width reached 30 px after 125 ms and 20 px after 250 ms. |
| Zero duration with +500 ms delay | FIXED | Width held at 20 px on change and 1 ns before the deadline. It was 100 px at the deadline and 1 ns later. The unit test observed the deadline while waiting and its removal at expiry. |
| Negative delay at clock zero | FIXED | A −500 ms delay on a 1 s transition produced 60 px at time zero with a 500 ms deadline. Reversing immediately produced the same 40, 30 and 20 px samples as at 2 s. |
| Same-clock purity | FIXED | Hover enter and leave settled in the leave frame with no deadline. The immediate color reversal returned exact white. Across 32 seeds, every repeat preserved the sampled value, target, run and deadline. |

The generator independently tracks the previous target, signed start, duration, reversal history and optional black alpha. It calculates expected samples and deadlines before calling production. It shares the cubic easing evaluator. Random steps include positive and negative delays, zero duration, an overshooting cubic and absent color ends. At step 4 the CSS model gives alpha 0.125 and 125 ms remaining. Applying the full −500 ms delay would exhaust the 250 ms return trip and yield the absent target. That is the actual round-one implementation error. The engineer recorded its seed 0 failure in the round report. This verify-only run exercised the corrected source.

`cargo test --locked -p gui --lib motion` passed all 17 tests in each mode, including the keyed-move test. Both temporary public scenario tests passed in each mode. The PoC file was removed after verification.
