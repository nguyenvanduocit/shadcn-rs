# PORT-content round 2: verify only

This round checks fixes. Do not hunt for new problems.

Read `docs/m10/port-content-r2-brief.md` and `docs/m10/port-content-r1-report.md`, section "Round 2".

## Check

1. **Finding 2, the code-block padding.** Rerun your round-1 repro and mark it FIXED or NOT FIXED with the observed values. Also try the reverse builder order: the header first, then `content_style`.
2. **The class audit.** Spot-check the audit table. The default must be a layer under the caller's writes in:
   - the code-block footer and floating actions;
   - the attachment trigger;
   - the questionnaire's active-item display.

   Report a finding only with a repro that was run.
3. **Finding 1, the tooltip.** Do not verify it. It moved to the engine task PLOT-HOVER (issue 220). Confirm only that its two tests are `#[ignore = "issue 220 ..."]`, with their bodies unchanged.

## Rules

- Read-only.
- A PoC goes in `crates/shadcn/tests/poc_<tag>.rs`. Delete it before you reply.
- Run each check plain and with `GUI_COLD_CHECK=1`.
- Verdict: PASS, or FAIL with the item that is NOT FIXED, its code path and the repro that was run.
- Raise a new IMPORTANT finding only if round 2 caused it, and only with a repro that was run.
- Write `docs/m10/port-content-r2-codex.md`.
