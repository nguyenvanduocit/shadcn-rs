# R7-FIX round 2: verify only (engine lane, cap 3)

Read first:
- `docs/m10/r7-fix-r2-brief.md`;
- the "Round 2" section of `docs/m10/r7-fix-r1-report.md`;
- the round 1 reviews: `docs/m10/r7-fix-r1-codex.md`, and the Claude finding quoted in the r2 brief.

Do not hunt for new problems.

## Check

1. **Round 1 repros.** Rebuild each one and mark it FIXED or NOT FIXED, with the observed values. Run each plain and with `GUI_COLD_CHECK=1`.
   - Codex 197-1: stops A–D with focus on A. In one callback, focus C, blur C and remove C's parent. Tab must go to D.
   - Codex 197-2 and Claude 1: remove rows 1 and 2 of 0–3 with focus on 2, and Tab must go to 3. Remove x and b from `[a, x, b, c]` with focus on b: Tab must go to c, and Shift+Tab to a.
   - Codex 206: a focusable label's own callback sees the label focused under both pointer and AT Click, and the control is activated exactly once.
2. **The starting-point model.**
   - It behaves as a live range that collapses on removal and is resolved by direction.
   - It is updated on blur inside a callback, not only at settle.
   - It is per window and bounded.
3. **The AT label path.**
   - It shares the pointer's focus-then-callback sequence and refresh boundary in `app.rs`, with no second path (class 26).
   - A label with an unresolvable or disabled control and no `on_click` no longer advertises Click.
4. **Generators.**
   - The focus generator adds multi-sibling removal, previous-sibling replacement and focus/blur/remove in one callback.
   - `attr_label` compares pointer and AT on a focusable label.
   - Each catches the round 1 code.
5. **New problems.** Raise a new IMPORTANT finding only if round 2 caused it, with a repro that was run.

Out of scope:
- the doc comments and cfg gates added in `access.rs` and `app.rs` for API;
- other tasks' formatting.

## Rules

- Read-only on source.
- PoC files: `poc_<tag>.rs` (Codex) or `repro_<tag>.rs` (Claude). Create them only with Write/Edit, and delete them before replying. No Bash file writes, no logs.
- Run narrow tests, plain and with `GUI_COLD_CHECK=1`.
- Verdict: PASS or FAIL.
- Codex writes `docs/m10/r7-fix-r2-codex.md`. Claude replies in text.
