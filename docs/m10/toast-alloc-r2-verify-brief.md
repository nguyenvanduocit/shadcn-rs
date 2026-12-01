# TOAST-ALLOC round 2: verify only (engine lane, cap 3)

Read first:
- `docs/m10/toast-alloc-r2-brief.md`;
- the round 1 reviews `docs/m10/toast-alloc-r1-codex.md` and `toast-alloc-r1-claude.md`;
- the "Round 2" section of `docs/m10/toast-alloc-r1-report.md`;
- D160 in `docs/decisions.tsv`.

Do not hunt for new problems.

## Check

1. **The ratchet locks the step** (round 1 Codex IMPORTANT).
   - The Burst 30 assertion has a 2,150 ceiling. It passes at the new count of 2,146.
   - With the round 1 announcer restored, it fails (reported: 2,626). Reproduce the green half yourself in release.
   - The red half: confirm from the report and the code that the assertion is strict and is the one that fails.
2. **Toast speech goes through `gui::access::announce`** (class 26: one path).
   - No per-toast live node or off-screen announcer is left.
   - Dismissal withdraws the handle.
   - `sensitivity` maps to polite or assertive.
   - The reka reading order holds: label, text, then the action alternative.
   - Updates re-announce only where reka does.
   - The adapter's Log region carries the speech in the snapshots and tests.
3. **The typed stack with an overlay slot.**
   - CSS grid is gone.
   - Gather and expand show zero setups, mounts and unmounts, and focus stays on the action.
   - The in-flow overlap scenario passes.
   - Sonner verdict is 100.
   - If an inner flex region remains, the report says why typed slots can't express it.
4. **Promise completion from outside the window** still announces once, in the right window.
5. **New problems.** Raise a new IMPORTANT finding only if round 2 caused it, with a repro that was run.

Out of scope: issue 238 (row signals, rehomed to API with its count).

## Rules

- Read-only on source.
- PoC files: `poc_<tag>.rs` (Codex) or `repro_<tag>.rs` (Claude). Create them only with Write/Edit, and delete them before replying. No Bash file writes, no logs.
- Run narrow tests, plain and with `GUI_COLD_CHECK=1`. Take allocation counts in release.
- Verdict: PASS or FAIL.
- Codex writes `docs/m10/toast-alloc-r2-codex.md`. Claude replies in text.
