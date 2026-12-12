# HANDLE-WORKLIST r2 brief (engine lane, round 2 of 3)

r1 results:
- Codex FAIL: 3 IMPORTANT findings, 5 repros, plain and cold (`docs/m10/review-handle-worklist-r1-codex.md`).
- Claude PASS with 3 NITs (`docs/m10/review-handle-worklist-r1-claude.md`).

Canonical: ADR-0054 §2.4 (D414), together with D431 and D432.

## Root cause, one rule

A feedback job inserted into the worklist must be complete and must take part in the frame's busy decision. Fix it once,
at the worklist, not per caller.

1. **A mark made during feedback outlives the frame (Codex 1).** Inserting a job (`focus.rs:463-465`) neither marks
   layout work nor requests a pass, so the frame ends with work still queued.
   - Rule: a mark that needs another pass (one that invalidates a settled plan or leaves a request) must make the frame
     busy, under D431/D432. `fit_rows` on a clean later sibling, and an edge request, must settle in the same frame.
   - Repros:
     - `hw_fit_sibling`: viewport 60 in the reaction frame, not 100.
     - `hw_edge_request`: B stays at 200 whether growth comes in the same turn or a later one, with no idle frame
       needed.
   - Cover both sibling orders.
2. **A subscribed handle loses its route to feedback (Codex 2).** Marks are accepted only from
   `Attachment::Mounted`, which tracks one placed scroller.
   - Rule: feedback eligibility lives as long as the subscription. Removing one of two duplicate mounts, or a scroller
     that turns into overflow:visible, keeps the handle reachable. The late-command checks for an actually unmounted
     scroller stay.
   - Repros:
     - `hw_duplicate`: `wheels()` must be 1 after the first wheel.
     - `hw_reset_after_overflow`: `h.layout()` must be empty after reset.
3. **Pressing the thumb releases a row hold silently (Codex 3).** `show_thumb` on drag start changes `Stick::Row` to
   `Free` without marking. Any policy write must mark the handle (class 57). The published `stick()` must read `Free`
   in the same frame.

## NITs (Claude)

- `scroll_work` drain: use `clear()`.
- Add `owner_runs`, `handle_visits`, `list_steps` and `plan_visits` to `EXACT` in `tools/score.py`. Claim the file.
- Run the 0-visit idle check inside the broader seeded list generators: splice, follow, end space, resize. Also add
  the r1 repros' input kinds to the worklist generator. Broken variants to catch:
  - a mark that does not make the frame busy;
  - eligibility tied to one mount;
  - a policy write that does not mark.

## Process

- Each Codex repro becomes a permanent test, red then green, plain and cold.
- Keep 0 owner runs, 0 handle visits and 0 list steps at rest at 1k and 100k rows.
- No measure REGRESS.
- Scoped `check.sh` passes.
- Do not touch the IMA-INTRINSIC layout engine files.
- Add an "r2" section to `docs/m10/handle-worklist-handoff.md`.
