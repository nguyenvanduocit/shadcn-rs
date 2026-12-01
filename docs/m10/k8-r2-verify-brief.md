# K8 round 2: verify only

Read these first:
- `docs/m10/k8-r2-brief.md`;
- the "Round 2" section of `docs/m10/k8-r1-report.md` (line 578 on);
- D158 and D159 in `docs/decisions.tsv`.

Do not hunt for new problems.

## Check

1. **Your round 1 repros.** Rebuild each one from your own round 1 review and mark it FIXED or NOT FIXED, with the observed values.
   - Claude: I1, a restyle on a range root, where a stateful sibling keeps setups at 1. I2, the shown_frames tests: all 34 must pass, and the 3 formerly hollow tests must now exercise their branch.
   - Codex: (1) a decorated first-mount panic retries, giving (true, 2, true); (2) a `Role::Note` row raises no fault; (3) a faulted row with a nested option announces one item.
2. **D159 `text_spans`.**
   - A keyed span keeps its identity through an insert before it.
   - Only the paragraph re-shapes.
   - A panic keeps the last runs, and its fault names the call site.
   - Mixing static spans with `text_spans` faults.
   - `text_bound` now uses the same mechanism; there is no second path (class 26).
3. **Stale-read fixes.** Sample 5 of the newly fixed stale reads. Is each now a real binding or control, with its assertion kept?
4. **New problems.** Raise a new IMPORTANT finding only if round 2 caused it, with a repro that was run.

## Rules

- Read-only on source.
- PoC files: `poc_<tag>.rs` (Codex) or `repro_<tag>.rs` (Claude). Create them only with Write/Edit, and delete them before replying.
- Run narrow tests, plain and with `GUI_COLD_CHECK=1`.
- Verdict: PASS or FAIL.
- Codex writes `docs/m10/k8-r2-codex.md`.
