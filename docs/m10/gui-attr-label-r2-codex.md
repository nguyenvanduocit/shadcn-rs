# GUI-ATTR-LABEL round 2 verification

**PASS.** All three original Codex repros passed plain and with `GUI_COLD_CHECK=1`.

| Repro | Verdict | Observed in both modes |
|---|---|---|
| `focus_policy_disables_control` | FIXED | Both direct and label clicks disabled the carrier during focus and produced zero click callbacks. |
| `nested_keyboard_control` | FIXED | Clicking the nested keyboard-operated spin button produced zero clicks on the associated control. |
| `activation_on_button_wrapper` | FIXED | The direct click raised the wrapper count to one. The label click raised it to two. |

Claude’s nested-label finding is also **FIXED**. The permanent regression for a label inside its own checkbox passed in both modes. The click reaches the enclosing control once.

The label guard checks both press endpoints before choosing the label. An excluded label allows the ancestor search to continue. The label guard and drag guard both call `interactive`. [click_target](../../crates/gui/src/interact.rs#L1569) · [label_origin](../../crates/gui/src/interact.rs#L2544) · [on_control](../../crates/gui/src/interact.rs#L341)

The pipeline refreshes after the label handler, focuses the carrier, then refreshes after focus callbacks. Forwarding resolves the carrier by identity, rechecks visibility, disabled state and modal blocking, and uses ordinary activation ancestry and click delivery. [Pipeline::route](../../crates/gui/src/app.rs#L849) · [finish_label_click](../../crates/gui/src/interact.rs#L2581)

The generator compares the edited scene against a direct pointer click in a freshly mounted scene with no forwarding association. It compares the handler sequence, both focus handles and disabled state. [check_label](../../crates/gui/tests/attr_label.rs#L478)

Each mode passed all 3 temporary repros, 11 `attr_label` tests, 75 `--lib interact` tests and 52 `--lib access` tests. The temporary repro file was removed.
