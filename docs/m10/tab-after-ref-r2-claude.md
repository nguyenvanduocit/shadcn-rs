# TAB-AFTER-REF round 2 · Claude verify · PASS (items 1 and 3)

The orchestrator saved this from the reviewer's returned text. The reviewer deleted its check file. Item 2 belongs to Codex.

## Item 1, a reversed group places an external panel by its declarer: FIXED

Plain and cold gave the same output:

| Case | Direction | Order |
|---|---|---|
| Claude | Tab from x2 | `[x2, panel, x1, owner, x2]` |
| Claude | Shift+Tab | `[x2, owner, x1, panel, x2]` |
| Codex | Shift+Tab from tail | `[tail, panel, first, second, tail]` |
| Codex | Tab from second | `[second, first, panel, tail, second]` |

`tab_order_in` now builds one `TabLinks` tree:
- each layer root sits under `target.or(owner)`, after `break_tab_cycles`;
- a reversed parent prepends its children;
- one depth-first walk produces the order.

`child_holding` and `reverse_children` are gone.

The generator `seeded_dispatch_follows_carriers_across_presence_edits` sets reversal from its own seed bit, and its cold model reverses the children too.

## Item 3, NITs: FIXED

- The leaving-carrier test has a `gap` stop between the leaving and live carriers.
- `layers_alloc` has `bound_tab_target_adds_no_steady_frame_allocations`.

## Runs

All passed plain and cold:
- `tab_after` 9/9;
- `layers` 12/12;
- `layers_alloc` 2/2;
- `focus_chain` 9/9;
- `menus` acceptance 1/1.
