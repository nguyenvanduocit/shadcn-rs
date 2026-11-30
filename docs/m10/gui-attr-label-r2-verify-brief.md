# GUI-ATTR-LABEL round 2: verify only

This round checks fixes. Do not hunt for new problems.

## Read

- `docs/m10/gui-attr-label-r2-brief.md`: the single rule, A, B and C.
- `docs/m10/gui-attr-label-r1-report.md`, section "Round 2".
- `docs/m10/gui-attr-label-r1-codex.md` and `gui-attr-label-r1-claude.md`.

## Check

1. **Codex 1.** A control that disables itself in its focus callback gets no click through its label, the same as a direct click gives.
2. **Codex 2.** A keyboard-operated spin button inside a label does not activate the label's control.
3. **Codex 3.** When the click handler sits on a wrapper around the control, clicking the label runs that wrapper handler once, the same as a direct click.
4. **Claude 1.** A label nested in its own control: clicking the label's text runs the control's click once.
5. **Conformance with A, B and C.**
   - One shared interactive-content predicate is used by the label guard and by `on_control`.
   - A forwarded activation takes the direct-click path: focus, refresh, a fresh eligibility check, `click_target` from the control, then one press.
   - The generator's referee is "label click ≡ direct click", and it is computed independently.

Rerun your own round-1 repros, plain and with `GUI_COLD_CHECK=1`, and mark each FIXED or NOT FIXED.

## Rules

- Read-only: edit no source.
- Name your repro `crates/gui/tests/poc_<tag>.rs` (Claude: `repro_<tag>.rs`) and delete it before you reply.
- Run only narrow tests, each plain and cold:
  - `cargo test -p gui --test attr_label`;
  - `--lib interact`;
  - `--lib access`.
- Verdict: PASS, or FAIL with the item that is NOT FIXED, its code path and the repro that was run.
- Raise a new IMPORTANT finding only if the round-2 change caused it, and only with a repro that was run.
