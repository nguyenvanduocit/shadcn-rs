# STY-FRAME-A/B/C r1 review brief (one Codex review, IMPORTANT findings only, cap 3)

**Scope.** The uncommitted work of three tasks (D177), all in one working tree:
- **STY-FRAME-A:** accordion.rs and drawer.rs. Maia, mira, luma and rhea get a boxed accordion and a floating drawer.
- **STY-FRAME-B:** card.rs, dialog.rs, alert_dialog.rs and base_parts.rs. Nova and lyra get a footer treatment.
- **STY-FRAME-C:** field, input, textarea, input_otp, pin_input, dropdown_menu, context_menu, command, select, combobox, input_group, native_select and form (.rs). Luma and rhea get filled fields, sera gets underlines and underlined OTP slots, and lyra gets flush menus.
- The shared hunks in design.rs, design/parts.rs and design/vega.rs.
- `docs/api/shadcn.txt`.

The handoffs are in `docs/m10/styles-fields.md`; the brief is `docs/m10/styles-brief.md`. Upstream sheets are in `crates/shadcn/verdict/.shadcn-vue` (pin d1bf1b3).

**Rules**
- Read-only.
- No shell rewrites. No stash, restore, reset, clean, branch, worktree, /tmp or other target dir.
- A PoC goes in a new `crates/shadcn/tests/poc_<tag>.rs` and is deleted before you report.
- Narrow tests only.
- Use `VERDICT_PORT=5310` for any verdict run.

**IMPORTANT findings only.** Each needs a code path and a repro you ran. Probe:

1. **VEGA is unchanged** on the touched families. Sample a verdict run against `baseline/vega.tsv`.
2. **Each variant matches upstream.** Check geometry, fill and border in light and dark, and under focus, invalid and disabled where they apply. Compare at least two variants per task with the pinned sheet.
3. **A run-time style switch is live.** It keeps state (open item, focus, typed value) with 0 setups and 0 unmounts. Look for values captured at setup (class 18 and class 27).
4. **Counts.** `score.py --measure` showed binding rises in one run while the three were mid-edit: dialog-open 12→14, app/navigate 868→902, app/dialog 32→42. The orchestrator is rerunning it. Check whether any FRAME change adds bindings per mounted part (class 13), for example a binding per row in menus or the command list.
5. **The shared Design hunks and the API diff.** Are they consistent across the three tasks (no duplicated or conflicting fields), and is the API diff purely additive and D165-shaped?

**Verdict:** PASS, or IMPORTANT findings tagged with their task (A, B or C). Write it to `docs/m10/sty-frame-review-codex.md`.
