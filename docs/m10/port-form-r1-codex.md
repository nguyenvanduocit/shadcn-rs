# PORT-form round 1 Codex review

**Verdict: FAIL.** One IMPORTANT finding affects four styled controls under C4.

## Controlled inputs silently drop a valid change

Checkbox, switch and toggle cannot turn off through their caller-controlled value APIs. Native select cannot return to an enabled option whose value is the empty string. In each case the caller supplies the displayed value and updates it in `on_change`, but the callback never receives the requested change.

The port separates the displayed prop from the value used for equality checks. Checkbox, switch and toggle construct a bind holding `false` at `crates/shadcn/src/checkbox.rs:66`, `switch.rs:59` and `toggle.rs:74`. Native select constructs one holding an empty string at `native_select.rs:132`. Activation calls `UseModel::set` at lines 138, 117, 119 and 345 in those files, respectively. Its equality check at `crates/gui/src/component/once.rs:138` therefore suppresses the write before callback dispatch. The pre-port controlled paths in all four components emitted the chosen value directly.

| Repro in a mounted styled control | Expected | Observed |
|---|---|---|
| Start a signal at true. Bind checkbox through `checked`, switch through `checked`, or toggle through `pressed`. Write each callback back to its signal. Tab to the control, confirm focus, press Space and settle. | Signal becomes false. | All three signals stayed true in separate scenarios. |
| Give native select the options Any status (`""`) and Paid (`"paid"`). Bind `value` to a signal starting at `"paid"` and write the callback back to it. Tab, confirm focus, press ArrowUp and settle. | Signal becomes empty. | Signal stayed `"paid"`. |

All four repro tests failed plain and with `GUI_COLD_CHECK=1`. Regression coverage should drive these public value APIs and assert the owner receives the transition exactly once.

The five requested scenario targets passed plain and cold, including the item-aligned select cases. Separate styled probes passed in both modes for a mounted slider switching from LTR to RTL and a 250-item combobox navigating to and selecting its last item with fewer than 40 item nodes mounted. Release `form_measure` reported 0 setups, 0 unmounts and 0 bindings for typing, and 0 setups, 0 unmounts and 4 bindings for checkbox activation at both field counts.
