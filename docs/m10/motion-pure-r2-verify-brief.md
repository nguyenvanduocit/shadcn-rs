# MOTION-PURE round 2: verify only

Read `docs/m10/motion-pure-r2-brief.md` and the "Round 2" section of `docs/m10/motion-pure-r1-report.md`. Review only `git diff crates/gui/src/motion.rs`. Do not hunt for new problems.

## Check

1. **Rerun your round 1 repros.** Mark each one FIXED or NOT FIXED and give the observed values.
   - Negative-delay reversal: expect 40 px with 250 ms left, and a deadline scheduled.
   - Delayed zero-duration: expect the start value until the deadline and the target from then on.
   - Negative delay near clock 0.
   - Same-clock purity: your earlier cases must still hold.
2. **Generator.** Is its referee now an independent CSS model? Do the random steps cover positive and negative delays, zero duration, overshooting curves and optional ends? Is the broken variant (factor not applied to a negative delay) real?
3. **New problems.** Raise a new IMPORTANT finding only if round 2 caused it, with a repro that was run.

## Rules

- Read-only.
- PoC files: `poc_<tag>.rs` (Codex) or `repro_<tag>.rs` (Claude). Delete them before you reply. Edit only with Edit/Write.
- Run `cargo test --locked -p gui --lib motion`, plain and with `GUI_COLD_CHECK=1`.
- Verdict: PASS or FAIL.
- Codex writes `docs/m10/motion-pure-r2-codex.md`.
