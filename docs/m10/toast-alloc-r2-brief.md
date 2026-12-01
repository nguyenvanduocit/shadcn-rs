# TOAST-ALLOC round 2: fix brief (engine lane, cap 3)

Round 1 verdicts:
- Claude: PASS (`docs/m10/toast-alloc-r1-claude.md`).
- Codex: FAIL (`docs/m10/toast-alloc-r1-codex.md`), with 1 IMPORTANT finding.

Read both. ANNOUNCE (D160, commit 7836f9e7) has landed: `gui::access::announce(text, Live) -> Announcement` is the engine's per-window speech queue. The target stays **Burst 30 ≤ 2,150 UI-thread allocations** (intent; round 1 measured 2,611).

## Fix

1. **The ratchet must lock the step** (Codex IMPORTANT, Claude minor).
   - The ceiling of 2,650 also accepts the pre-change 2,641.
   - Fix it with a deterministic check that passes at the new count and fails at the old one, on the same assertion. Show both outcomes in the report: revert the saving, see red, then restore it.
   - After step 3 lands, set the ceiling just above the final count (headroom ≤ 1.5%). The count before the step must fail it.
2. **Move the toast announcer to `announce`** (D160).
   - The toaster's off-screen live nodes (`announcer`, `toast.rs:683-707`) are replaced by a call to `gui::access::announce` with the toast's announcement text when the toast is shown.
   - The handle is held by the toast's scope, so dismissal withdraws it.
   - Keep reka's reading: the toaster label, then the text and the action alternative; `sensitivity` maps to `Live` polite or assertive.
   - Keep `updates` re-announcing. Re-announce on a content update only where reka does.
   - Delete the per-toast live node subtree and the `first`/`rest` split.
   - Update the toast tests and snapshots: the announcer nodes go away, and the speech is checked through the adapter's Log region.
3. **The gathered stack uses a typed `stack` with an `overlay` slot** (Claude NIT, ADR-0027) instead of CSS grid. This removes the 29 `fallback_layout` allocations. Keep the visuals: Sonner's expanded and collapsed offsets and its in-flow overlap scenario. Run verdict on the sonner demos only.
4. **Rows allocate eagerly** (issue 238, rehomed here). `Rows::mount` creates a row scope plus item and place signals even when the body never reads them. Measure how much of Burst 30 this costs.
   - If it is needed to reach 2,150, fix it in `component/control.rs` once SNAPSHOT-READ commits, and ask me for the claim.
   - Otherwise record the number in the report and rehome the issue to API with it.
5. **`STRESS_DHAT_ACTION`** (Claude NIT): warn when no script line matches.

## Generator and failure classes

- Extend the access/announcement generator, or add steps to it, for toasts: show, update, dismiss and limit eviction interleaved. The referee reads the adapter's spoken order.
- Probe class 26 (one path): the toast must have no second speech path.
- New failure class proposal: "a ratchet looser than the step it locks". The gate must fail when the round's change is reverted. Add it to `docs/failure-classes.md` with this round as its example. I'm granting `docs/failure-classes.md` once SNAPSHOT-READ commits; until then, write the text in the report.

## Run

Run each of these plain and cold:
- the primitive toast tests;
- `overlay_measure`;
- the sonner flows;
- the stress Burst 30 count, in release, three times. Report the median.

Then run `tools/check.sh` once the tree is settled.

Write the "Round 2" section in `docs/m10/toast-alloc-r1-report.md`. Don't commit.
