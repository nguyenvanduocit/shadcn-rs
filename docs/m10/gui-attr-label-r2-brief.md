# GUI-ATTR-LABEL r2: fix brief (orchestrator, 2026-11-30)

## Round 1

Both reviewers returned FAIL, and every finding is in issue 192 (label activation):
- Codex: 3 IMPORTANT (`docs/m10/gui-attr-label-r1-codex.md`).
- Claude: 1 IMPORTANT (`docs/m10/gui-attr-label-r1-claude.md`).

Presence (191, 193, 198) passed in both reviews. This is an engine-lane task with cap 3, now in round 2. Each fix needs a test that fails without it, run plain and with `GUI_COLD_CHECK=1`.

The four findings share one root: forwarding has its own partial path instead of reusing the path a direct click on the control takes. Fix the class, not four cases.

## One rule (as the HTML label activation behaviour)

**A. When a label is the click target.** A `label_for` node is the click target only when it would forward. It does not forward when:
- the press started or ended inside the control (Claude 1: a label nested in its own control);
- the press started or ended inside interactive content.

In those cases the target search goes on to the next ancestor with a click handler, as before.

**B. What interactive content means.** Use one shared predicate, used by both the label guard and `on_control`. A node counts as interactive content if it is any of these:
- focusable;
- has a click or key-down handler;
- has a control role, including spinbutton, slider, textbox, combobox, listbox, switch, tab and menuitem.

This fixes Codex 2 (a spin button nested in a label). Check the drag guard `on_control` still behaves the same, or say why it should change.

**C. How a forwarded activation runs.** It runs exactly as a direct click on the control would:
1. Focus.
2. A refresh after app code. Reuse the `label_click` and refresh step in `Pipeline::route`.
3. Check eligibility again on the refreshed frame: disabled, shown, layer, modal.
4. Resolve the click target from the control through the same activation ancestry (`click_target`), so a parent's handler runs (Codex 3: a wrapper).
5. Press once.

This fixes Codex 1: a control that disables itself in its focus callback gets no click.

## Tests

- The four repros from the reports. Each must pass with exactly one activation, or none where the direct click gives none.
- Extend the attr_label generator with label edits: nest the label in the control, put a control role or a focusable node inside the label, move the handler to a wrapper, and disable the control in focus. The referee is "label click ≡ direct click on the control", computed by running the direct click in a fresh scene.

## NITs (fix if cheap)

- **Claude NIT 2.** When a label has both its own click handler and `label_for`, keep both causes in the log rather than overwriting the first.
- **Claude NIT 1** (a row's handler hidden by a label with no handler) fits the single-target model. Leave it, and note it in the report.

## Out of scope

The screen-reader Click on a `label_for` node is filed with owner RELEASE.

## Rules

- Stay inside your claims: `element.rs`, `interact.rs`, `app.rs`, `attr_label.rs` and `button.rs`.
- Run `cargo check` after each edit.
- Run only these tests, plain and cold:
  - `attr_label`;
  - `--lib interact access`;
  - PORT-form's radio-label flow.
- Then run `python3 tools/score.py --measure`. BIND-COUNT is committed, so the baseline is current.
- Add a "Round 2" section to `docs/m10/gui-attr-label-r1-report.md` and reply. Don't commit.
- If C needs a dispatch redesign beyond reusing the direct-click path, stop and say so.
