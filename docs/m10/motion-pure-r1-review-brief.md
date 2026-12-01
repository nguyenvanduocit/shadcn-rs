# MOTION-PURE round 1: review brief (engine lane, cap 3; this round hunts)

## Read

- D150 in `docs/decisions.tsv`;
- `docs/m10/motion-pure-r1-brief.md`;
- `docs/m10/motion-pure-r1-report.md`;
- `docs/research-2026-12-01-motion-pure.md`;
- `git diff crates/gui/src/motion.rs crates/gui/src/color.rs`.

K8 edits other gui files at the same time. Review only the motion and color diff.

## Check

1. **Purity.** `transition()` at the same `now`, called twice, gives the same value, track and deadline, for every path: start, retarget, reversal at elapsed 0, delay, a run expired at creation and a zero duration. Find any input that still differs.
2. **Exact ends.** Every `Mix` type returns `from` at output 0 and `to` at output 1, including an optional colour and absent ends. Can an easing whose output overshoots, such as a spring or a back curve, still reach exactly 0 or 1 mid-run and snap wrongly?
3. **The dropped run.** Can dropping a run whose end is at or before `now` lose a wake? Can it leave a deadline scheduled, or cut a run that should still play? Cover a negative delay and a reversal factor.
4. **Tests.**
   - Do the four regressions fail without the fix?
   - Is the seeded generator's referee independent of `transition()`?
   - Is the broken variant real?
5. **Steady frame.** No added per-frame work or allocation while idle.

## Rules

- Read-only on source.
- PoC files: `crates/gui/tests/poc_<tag>.rs` (Codex) or `repro_<tag>.rs` (Claude). Delete them before replying.
- Run `cargo test --locked -p gui --lib motion`, plain and with `GUI_COLD_CHECK=1`.
- An IMPORTANT finding needs a code path and a repro that was run. Everything else is NIT.
- Verdict: PASS or FAIL.
- Codex writes `docs/m10/motion-pure-r1-codex.md`.
