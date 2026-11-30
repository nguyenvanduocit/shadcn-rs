# GUI-ATTR-LABEL brief (orchestrator, 2026-11-30)

This is an engine-lane task (D112), cap 3. It closes two contracts the form and data ports need:
- issue 191 (from PORT-data);
- issue 192 (from PORT-form, for issue 110).

It starts after GUI-TEXT-INPUT hands round 1 to review, because it shares `element.rs` and `interact.rs`.

## 1. Optional bound accessibility attributes (issue 191)

**Problem.** A bound setter such as `Div::aria_selected(move || ...)` writes `Some(false)` when the value is false. Native table, grid and tree semantics need the attribute *absent*, not false:
- a table row that is not selected;
- a tree item that is a leaf, with no `aria-expanded`.

Replacing the node to drop the attribute would lose identity.

**Rule.** Each tri-state accessibility attribute (selected, expanded, checked, pressed, and any other `Option<bool>`) has a bound form that takes `IntoValue<Option<bool>>`. `None` removes the attribute in place, on the same node. The a11y delta sends a removal.

**Acceptance.** PORT-data's reproducer `clearing_selection_restores_the_native_table_row_semantics` (`crates/shadcn/tests/flow_data.rs`) passes plain and cold. The tree case also passes: a branch that loses its children becomes a leaf with no expanded state, keeping its node.

## 2. A label activates its control (issue 192, for 110)

**Rule.** This follows HTML's label activation behaviour.
- A press on a label associated with a control, through `labelled_by` or a `for`-style `NodeRef`, runs the control's activation through the normal dispatch path: the same handler, the same inherited disabled or unavailable checks, and focus as a click on the control would give.
- The control resolves through the current frame by `NodeRef` (D132: the first live carrier).
- A disabled or missing control does nothing.
- A press on interactive content inside the label (a link, a button) does not forward.
- A drag or a text selection that starts on the label does not activate.
- Activation happens once per press, never twice when the control is inside the label.

**Acceptance.**
- Pressing the label beside a checkbox, a switch or a radio item toggles it and focuses it as a direct click would.
- A disabled control does not toggle.
- A remounted control under the same ref is the one activated.

**Peer research.** Read Chromium `HTMLLabelElement::DefaultEventHandler` (its nested-interactive and double-activation rules) and Radix Label. Cite them in `docs/research-2026-11-30-gui-attr-label.md`.

## Failure classes

Write red tests first, in `crates/gui/tests/attr_label.rs`:
- 1: panic in a bound attribute;
- 3 and 8: stale or replaced control;
- 4: label declared before or after its control;
- 6: value then closure;
- 10: disabled turned on during the press;
- 11: the cold check compares attribute absence;
- 13: O(1) per press.

## Generator

Add attribute presence/absence toggles to an existing seeded generator, judged against a cold `access::tree`.

## Claims and rules

**Claims.** I set these when the task starts.
- `element.rs`
- `interact.rs`
- `access.rs`
- `layout/binding.rs`
- `crates/gui/tests/attr_label.rs`
- the research note
- `docs/m10/gui-attr-label-r1-report.md`

**Rules.**
- Run `cargo check` after every edit.
- Run only what you touched, plain and cold.
- Then run `python3 tools/score.py --measure`.
- Don't commit.
