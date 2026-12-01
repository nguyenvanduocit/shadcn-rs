# K8-PORT round 1: review brief (port lane, D112, cap 2; D146, D147, D148)

## Scope

K8-PORT moves the remaining legacy callers to run-once:
- slice: `shadcn/src/command.rs`, `select.rs` and `primitives/src/listbox.rs` (`UseModel<P,T>` loses its P parameter at the callers);
- the portable test sites: `gui/tests/{components, dispatch_turn, dispatch_kinds, k4d_gate, k4d_r1, window_owns_work, chrome_oklch, cell_fields, component_lints}.rs`, `shadcn/tests/{callbacks.rs, support/scheme.rs}`;
- the D147 rows in `cell_fields` and the D148(3) carousel row in `component_lints`;
- `docs/m10/k8-delete-list.md`, which lists the legacy-only tests K8 will delete.

The docs-app gallery belongs to the separate task GALLERY (D148(2)) and is out of scope. BIND-VALUE, PLOT-HOVER and FIELD-GATE hunks in the tree are also out of scope.

Read `docs/m10/k8-port-r1-report.md` and D146 to D148.

## Report IMPORTANT findings only

A finding is IMPORTANT when it breaks app behaviour, or when a ported test lost its meaning. Look for:
- **Weakened tests.** Does every ported test assert the same behaviour as before? Compare each changed test with HEAD.
  - A removed assertion, a loosened bound, or a scenario that no longer reaches the path it tested counts as IMPORTANT.
  - The counter's change from 21 to 23 is ruled by D148(1). Check that its comment states the rule.
- **The delete list.** Does each listed test really exercise only legacy mechanics: render counting, `Why`, `Rendered`, `take_rendered`, `on_updated` or `is_cold_render`? A listed test that guards a behaviour the run-once path also has, and that should have been ported, is IMPORTANT.
- **Removed exemptions.** Four obsolete `component_lints` exemptions were removed. Confirm that each one is truly dead.
- **Command and select behaviour.** Compare with the legacy versions:
  - command: filtering, keyboard navigation, groups, empty state, run action, ⌘K flow;
  - select: open, close, typeahead and value binding;
  - a11y.

  The `flow_menu` and slice tests must still cover them.

## Rules

- Read-only.
- An IMPORTANT finding needs a code path and a repro that was run, plain and with `GUI_COLD_CHECK=1`. Name it `poc_<tag>.rs` and delete it before you reply.
- Run only narrow tests: the touched test targets, `flow_menu`, `slice`, and `component_lints`.
- Verdict: PASS or FAIL. Write `docs/m10/k8-port-r1-codex.md`.
