LAYER-POLICY round 2 is verification only (engine lane): rerun the round-1 repros and confirm each fix. Do not hunt for new findings.

Rules: the same rules as `docs/m10/layer-policy-r1-review-brief.md`. Read-only, except ONE check file `crates/gui/tests/qa_layerpolicy_<tag>.rs`, which you delete after the runs. Run each check plain and with `GUI_COLD_CHECK=1`.

Items to check (from `docs/m10/layer-policy-r2-brief.md`):
1. The compositor follows an in-place modal toggle. Rerun Claude's three wheel cases: modal toggled on blocks, modal toggled off scrolls, mounted modal blocks. The cold check now compares the compositor floor, so confirm a broken variant would be caught.
4. Accessibility budget: sent entries equal the toggled region plus the roots whose hidden state changes. The count is constant in page size (4 vs 1,024 siblings). Rerun Codex's check with 8 deferred roots and assert the corrected budget, not `<= 2`.
5. NIT: a panic on the first evaluation holds the previous value and the cold build does not re-run the closure.

Items 2 and 3 (focus) moved to FOCUS-CHAIN round 2. Do not judge them here.

The engineer's notes are in the "Round 2" section of `docs/m10/layer-policy-r1-report.md`. To see the diff, run `git diff` on paint.rs, layer.rs, layout/patch.rs and layout/referee/tests.rs, and read `crates/gui/tests/layer_policy.rs`.

Allowed runs:
- `cargo test --locked -p gui --test layer_policy`
- `cargo test --locked -p gui --lib layout::referee`
- your check file

Each item gets FIXED or NOT FIXED, with the run output. Write `docs/m10/layer-policy-r2-<tag>.md` (Claude: return the text). The verdict is PASS only if items 1, 4 and 5 are all FIXED.
