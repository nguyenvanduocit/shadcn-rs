# GUI-ATTR-LABEL round 1 · Claude · FAIL

The orchestrator saved this from the reviewer's returned text. The reviewer deleted its repro `crates/gui/tests/repro_claude_al.rs`.

## IMPORTANT 1 (class 2, nesting)

A `label_for` node inside its own control swallows the press.

**Code path.**
- `click_target` (`interact.rs` ~1518) stops at the label.
- `release` (~2434) finds no click handler on the label and calls `activate_label`.
- `activate_label` (~2484) returns None because of `is_below(i, control)`.
- The press is dropped: `handled_by` is None, and neither the control nor the label acts.

Before this change the press reached the control. HTML gives one activation here.

**Repro.** `label_inside_its_own_control_runs_the_control_once`: a checkbox div with `node_ref` and `on_click`, holding the text "Control" and a child `div().role(Label).label_for(r)` with the text "Choice".
- Expected: the count is 2 after clicking "Control" and then "Choice".
- Got: `direct=1 after label=1`, `Err(Unhandled("click on \"Choice\" reached no handler"))`.
- Failed plain and cold.

**Rule.** A `label_for` node is the click target only when it would forward. Otherwise the search goes on to the next ancestor with a click handler.

## NIT

1. A label with no handler inside a clickable row hides the row's `on_click` (`control=1 row=0`). This fits the single-target model and matches the old label primitive.
2. In `Pipeline::route`, a label with both a click handler and `label_for` loses its own click cause in the log.

## OUT-OF-SCOPE (filed, owner RELEASE)

A screen reader's Click action on a `label_for` node does nothing: `act` → `press` runs only the node's own handler.

## Passed

All plain and cold:
- a touch tap on a label activates the control once;
- if the label's handler panics, the control is still activated once and the engine stays usable.

Checked by reading the code:
- drag and return;
- layers and modals;
- a disabled or unavailable replacement;
- a label removed by its own handler.

**Presence (191, 193, 198): no defect.**
- Absent stays distinct from false, from `AriaCurrent::False` and from `""`.
- The generator's referee is independent and would catch a `Some(false)` variant.

**Budget.** O(depth) per click, with no per-row work.

## Runs

Each plain and with `GUI_COLD_CHECK=1`:

| Test | Result |
|---|---|
| `attr_label` | 6/6 |
| `--lib access` | 52/52 |
| `--lib interact` | 75/75 |

Classes probed: 1, 2, 3, 6, 8, 10, 11, 13.
