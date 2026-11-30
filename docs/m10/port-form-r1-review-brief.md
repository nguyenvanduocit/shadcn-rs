# PORT-form round 1: review brief (port lane, one Codex review, cap 2)

## Scope

The form family is moved to run-once, `Lay` and typed parts. Form legacy is now 0. The work is uncommitted in the shared tree on master.

Read:
- `docs/m10/port-form-r1-report.md`, which lists the claims and the shared hunks;
- `docs/release-standard.md`, the C1–C10 checks for each component.

The family covers these components:
- checkbox, combobox, field, form, input, input_group, input_otp, label, native_select;
- number_field, pin_input, radio_group, select (aligned positioning), slider, switch;
- tags_input, textarea, toggle, toggle_group;
- date_field, time_field, date_picker, autocomplete;
- the primitives `listbox.rs`, `command.rs` and `direction.rs` (`tracked`).

Engine changes are already committed and are not in scope:
- GUI-TEXT-INPUT, GUI-ATTR-LABEL and BIND-COUNT;
- GUI-RESTYLE, which is in its own review.

## Report IMPORTANT findings only

An IMPORTANT finding is a bug the port added or made worse, with a code path and a repro that was run. Look for:
- **Lost state:** a remount that loses state, focus or selection.
- **List cost:** per-row work in a long list, such as select, combobox or command at large N.
- **Steady frames:** a redraw in a steady frame.
- **Cold mismatches:** a scenario that differs from its cold rebuild. Spot-check aligned select at frame 1, slider direction flips, and the combobox virtual viewport.
- **Accessibility:** a double-announced option, a stale `aria_current` or `aria_label` left behind, and label activation in the real styled controls.
- **Behaviour:** a behaviour that reka or shadcn-vue has but the port lost. Compare the docs demos against the shadcn-vue reference where cheap.
- **Measure regressions:** `setups`, `unmounts` or `bindings` rising in form_measure. Type is 0/0/0. Toggle is 0/0/4 with 1 or 50 fields.

Known and already filed, so don't re-raise them:
- #207: a virtual row wrapper inside a `dynamic_view`, owner K8;
- FieldResponsiveDemo's old Vega score of 36.7;
- #200: the full Vega ratchet, owned by the orchestrator.

## Rules

- Read-only: edit no source. No stash, restore, reset or clean. No /tmp and no other target dir.
- A repro goes in `crates/shadcn/tests/poc_codex_pf.rs` or `crates/primitives/tests/poc_codex_pf.rs`. Delete it before you reply.
- Run only narrow tests, plain and with `GUI_COLD_CHECK=1`. Use the touched targets: `flow_form`, `form_controls`, `select_lists`, `dates`, `form_time_field` and `form_measure`.
- Verdict: PASS, or FAIL with the list of IMPORTANT findings. Note NITs briefly.
