# GUI-ATTR-LABEL round 2 · Claude verify · PASS

The orchestrator saved this from the reviewer's returned text. The reviewer deleted its repro `crates/gui/tests/repro_claude_al2.rs`, which held four tests.

| Item | Result | Evidence |
|---|---|---|
| Codex 1: the control disables itself in its focus callback | FIXED | 0 clicks through the label, the same as direct. `focus_label_control`, then refresh, then `label_control_is_live` again in `finish_label_click` (`interact.rs` ~2560-2597, `app.rs` ~849-860). |
| Codex 2: a spin button nested in a label | FIXED | Control count is 0. `label_origin` rejects an interactive node on the path. |
| Codex 3: the handler is on a wrapper | FIXED | Count 1 after a direct click, then 2 after the label click. `click_target` from the control, then one `click_at`. |
| Claude 1: a label nested in its own control | FIXED | direct=1, after label=2, no Unhandled. `forwards_label` gates the target. |
| A, B and C conformance | FIXED | One `interactive` predicate (`interact.rs` ~291), used by `label_origin` and by `on_control` (~341). The forwarded click runs: focus, refresh, live check, `click_target`, press once. Both causes are logged, which also fixes r1 NIT 2. |

**Generator.** `check_label` compares every label click with a direct click in a freshly mounted scene that has no `label_for`, so the referee is independent of the forwarding path.

## Runs

Each plain and with `GUI_COLD_CHECK=1`:

| Test | Result |
|---|---|
| `attr_label` | 11/11 |
| `--lib interact` | 75/75 |
| `--lib access` | 52/52 |

Classes probed: 1, 2, 7. Nothing new is out of scope.
