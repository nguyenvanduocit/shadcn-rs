# PORT-form r2: fix brief (orchestrator, 2026-11-30). This is the last round (cap 2).

## The finding

The Codex review returned FAIL with one IMPORTANT finding (`docs/m10/port-form-r1-codex.md`). A caller-controlled checkbox, switch or toggle can't be turned off, and a native select can't go back to its `""` option.

**Cause.** Each control builds its model's bind holding a fixed default:
- checkbox.rs:66, switch.rs:59 and toggle.rs:74 hold `false`;
- native_select.rs:132 holds `""`.

`UseModel::set` (`gui/src/component/once.rs:138`) then compares the requested value with that default, not with the displayed value, and drops the write.

## Fix the class, not four lines

A controlled model must compare against the value the caller currently supplies.

1. Find every styled or primitive control in the form family that builds a `UseModel` or bind from a fixed default while the caller supplies the value. Grep the family for the same pattern; don't stop at these four.
2. Make each one use the controlled-model path that gui already has: the bind reads the caller's prop, and `on_change` gets the requested value exactly once.
3. If gui has no correct controlled path, and `once.rs`'s equality needs to change, stop and file it with `guard.py issue`. Do not patch gui; that would be engine lane.

## Tests

- Each test fails before the fix and is run plain and with `GUI_COLD_CHECK=1`.
- Use Codex's four repros, driven through the public value APIs:
  - checkbox, switch and toggle turning off;
  - native select going to `""`.
- Assert that the owner receives the transition exactly once.
- Add the same test for every other control step 1 finds.
- If cheap, add a flow_form step that toggles a controlled checkbox off and on.

## Also in this round

Issue 211: migrate the six dates.rs fixtures, as already asked.

## Rules

- Stay inside your claims. Run `cargo check` after each edit.
- Run only the touched targets, plain and cold: `form_controls`, `flow_form` and `dates`. Then run `score.py --measure`, where `form_measure` must not rise.
- Add a "Round 2" section to `docs/m10/port-form-r1-report.md` and reply. Don't commit.
