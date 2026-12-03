# STY-MIRA review brief (port lane: one Codex review, IMPORTANT findings only)

**Task.** Read `docs/m10/sty-mira-brief.md` (with "Round 1 implementation" and "Round 1 verdict"),
`docs/m10/styles-brief.md` (stage 2 and the 2026-12-03 update), `docs/m10/styles-fields.md`, D186 and
`crates/shadcn/src/design/residual.tsv`.

**Orchestrator rulings (do not re-open).** `parts.input_group.icon_sm_size` and the twelve 357/359/360 fields are
approved D186 residuals. STY-MIRA wrote their Design side; STY-API owns their component readers (out of scope here).
Vega's 356 corrections (code-block action inset 12/8, number-field shadow Xs) follow the pinned sheets.

**Scope.** STY-MIRA's uncommitted changes: `crates/shadcn/src/design*`, `crates/shadcn/src/lib.rs`,
`crates/shadcn/src/input_group.rs`, `crates/shadcn/verdict/baseline/mira.tsv`, mira's floor line and better rows.

**Rules.** Read-only. Repros go in a new `crates/shadcn/tests/repro_mira_<tag>.rs`, deleted before you report. No stash,
restore, reset, clean, `checkout --`, branches, worktrees, /tmp or another target dir. Narrow tests, plain and with
`GUI_COLD_CHECK=1`. Verdict reruns only on one or two pages, `VERDICT_PORT=5760`. No `score.py --measure`.

**Report IMPORTANT findings only**, each with a code path and a repro you ran. Probe:
1. **Values.** Sample about 15 MIRA values (scales, switches, residuals) against `style-mira.css` at pin 45bbf9ba. Is
   any wrong, or set where mira should read a shared role?
2. **Residual rows.** Do the new rows hold the right eight values and sheet lines, and does the shape test fail if
   one is removed or wrong?
3. **Input group.** The icon-size mapping across all five built styles: correct sizes, no hardcoded value left,
   and a live switch follows it.
4. **Other styles unchanged.** vega byte-identical on a touched page except the deliberate 356 change; nova, maia and
   lyra at or above floor on input-group.
5. **Switch.** A run-time switch vega → mira does 0 renders, setups and unmounts, plain and cold.
6. **Baseline.** `baseline/mira.tsv` rows come from the final run (not a best-of across binaries); mira's floor line
   matches.

**Verdict:** PASS, or findings. Write `docs/m10/sty-mira-review-codex.md`.
