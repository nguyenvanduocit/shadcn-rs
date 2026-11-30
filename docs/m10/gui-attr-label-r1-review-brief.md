# GUI-ATTR-LABEL round 1: review brief (engine lane, cap 3)

## Scope

Issues 191, 192, 193 and 198 are implemented and uncommitted in the shared tree on master:

- **191, 193, 198:** these accessibility properties can become absent again on the same retained node:
  - `aria_checked`, `aria_pressed`, `aria_selected` and `aria_expanded`;
  - `aria_current`;
  - `aria_label`.
- **192:** `label.label_for(control_ref)` activates the current live carrier of a control, using the ordinary focus and press path, after a refresh that follows the label's own click handler.

Read these:

- `docs/m10/gui-attr-label-brief.md`
- `docs/research-2026-11-30-gui-attr-label.md`
- `docs/m10/gui-attr-label-r1-report.md`, which lists the hunks.

## This task's hunks

The task's hunks are spread across `crates/gui/src/element.rs`, `interact.rs` and `app.rs`; the report lists them:
- `label_for`, the Convert impls and the aria setters;
- in `interact.rs`: `on_control`, the Pointer `dragged_label` flag, `click_target`, `focus_on_press`, `release` / `activate_label`, `Outcome.label_click` and `finish_label_click`;
- in `app.rs`: the `label_click` hunk in `Pipeline::route`.

Also in scope:
- `crates/gui/tests/attr_label.rs`;
- `crates/shadcn/src/button.rs`: the aria forwarders;
- `crates/shadcn/src/tabs.rs`: only the body of `TabsListCx::trigger_with`.

GUI-TEXT-INPUT is already committed (c33f5eff). Its key-dispatch code is not in scope. Port callers in primitives and shadcn belong to PORT-form and PORT-data and are not in scope.

## Hunt for

- **Presence.** A bound property moves true → false → absent → true on one node. Does AccessKit get every delta? Is there any stale `Some(false)` after a closure panic? Is absent kept distinct from `False` and from an empty label?
- **Label activation**, failure classes 2, 6, 8 and 11:
  - the label's handler removes, replaces, disables or hides the control;
  - a drag past the slop distance, including one that comes back to the start;
  - nested interactive descendants;
  - modal or layer blocking;
  - a control in another layer;
  - a label with both a click handler and `label_for`;
  - re-entry from the activated control's press handler.

  Activation must happen exactly once, or not at all.
- **Cold check.** Does the cold check or the generator referee compute its answer independently? Would a broken variant be caught?
- **Budgets.** Is any per-row or O(N) work added per click? The `bindings`, `setups` and `unmounts` counts must not rise. BIND-COUNT is separately widening the counter under D140; ignore those deltas.

## Rules

- Read-only: edit no source.
- An IMPORTANT finding needs a code path and a repro that was run. Name the file `crates/gui/tests/poc_<tag>.rs` and delete it before you reply.
- Run only narrow tests, each plain and with `GUI_COLD_CHECK=1`:
  - `cargo test -p gui --test attr_label`;
  - `cargo test -p gui --lib access`;
  - `cargo test -p gui --lib interact`.
- Classify each finding as IMPORTANT, NIT or OUT-OF-SCOPE.
- Verdict: PASS or FAIL.
