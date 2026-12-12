# IMA-INTRINSIC r3 verify (Claude): PASS

Reviewer: Claude subagent a590011f537a83abf. The orchestrator saved this file because the reviewer is read-only.

All four D438 checks hold, and the r1 findings stay fixed. Only the named tests were run, with `SHADCN_RS_AGENT=IMA-INTRINSIC`, both plain and with `GUI_COLD_CHECK=1`.

## (1) row.rs and intrinsic.rs hold no item basis, minimum or clamp arithmetic: holds

row.rs takes every D438 rule from `flex_item.rs`:

| Rule | row.rs line | Function |
|---|---|---|
| Adjustment | :586 | `adjustment` |
| Basis | :630, :747 | `adjusted_basis`, `flex_basis` |
| Minimum | :709, :753-759 | `minimum`, `resolved_minimum` |
| Hypothetical size | :774-783 | `hypothetical` |
| Line length | :860 | `line_length` |
| Target clamp | :1006 | `clamp_target` |

flex.rs calls the same functions at :834, :1032, :1108, :1323, :1330-1337, :1477 and :1802.

What remains in row.rs is outside D438:
- the container's own size arithmetic (:357-385, :468-525);
- free-space distribution (:925-1000).

The `maybe_clamp` calls left in intrinsic.rs are in `BoxWidths` (:388-457), which handles a node's own box-sizing and min/max. They do not compute a flex basis.

**NIT (not gating, filed as an issue):** the flex-fraction formula in row.rs's max-content branch (:881-905) still duplicates flex.rs.

## (2) The shared functions take the child's answers, ask no children, allocate nothing and use no dyn: holds

Every function in `flex_item.rs` is `#[inline]` and works on resolved scalars and limits. The module has no tree access, no Vec and no trait objects. Its only test hook is `TraceVariant`, behind `cfg(test)` (:66-68). The row still asks its own children, through `view.child_layout` at row.rs:745.

## (3) The stale-copy broken variant exists and is caught: holds

- `TraceVariant::StaleRowBasis` (trace.rs:127) is wired at row.rs:767-772.
- `intrinsic_chrome::intrinsic_generator_rejects_a_stale_row_basis` (intrinsic_chrome.rs:254-266) catches it with max=30 and 32 seeded maximums. The parent and both endpoints match, but the item is placed at 100.
- The shared-function perturbation `UnclampedFlexItem` moves the intrinsic pair, the row and the placed item together, as `d437_item_construction` (intrinsic_chrome.rs:240-251) asserts.

## (4) The r2 checks still hold

| Test | Plain | Cold |
|---|---|---|
| The five Taffy-oracle seeded tests (flex rows, flex columns, wrapping flex, grid rows, block flow) | ok | ok |
| `typed_layout intrinsic_chrome::` | 21/21 | 21/21 |
| r1 F1 repro, rebuilt then deleted | pass | pass |

## Verdict: PASS
