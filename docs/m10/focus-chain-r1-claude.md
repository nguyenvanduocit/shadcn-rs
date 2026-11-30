# FOCUS-CHAIN round 1 · Claude · FAIL

The orchestrator saved this from the reviewer's returned text. The reviewer deleted its repro file `crates/gui/tests/repro_focuschain_claude.rs`.

The acceptance test `flow_menu dropdown_dialog_toast_returns_focus_to_the_menu_trigger` passes plain and cold. `gui --test focus_chain --test layers` is green both ways.

## IMPORTANT 1: nested scopes opening in one settle (class 7)

**Setup.** An outer scope and an inner scope inside it open in the same settle, from a trigger. Only the inner scope then closes.

**Result.**
- Non-modal: focus returns to the trigger, outside the outer scope, which is still open.
- Modal: focus goes to the outer region node instead of the outer button.

Before the change, the inner scope saved the focus the outer scope had just taken, so focus returned to the outer button.

**Code path.** `focus.rs` settle reads `opening_focus = focused_now()` once, before the closed pass (around line 1448). The opened pass (about 1510-1515) uses `opener = opening_focus`, so the chain is `[trigger]`.

**Root cause.** The opener is read from the focus before the settle, not from the focus the lower scopes in the same pass left.

**Runs** (plain and cold):
- `got Some(FocusId(524288)), outer FocusId(524289), trigger FocusId(524288)`: "focus left the still-open outer scope".
- Modal: `got Some(FocusId(14527680063686611273)), outer FocusId(65537)`.

## IMPORTANT 2: the chain grows without bound when a dialog is replaced from inside itself (class 13)

**Setup.** Dialog A closes and dialog B opens in the same settle, then B is replaced by A, and so on.

**Result.** Each chain copies the closing scope's whole chain, so dead handles pile up. The duplicate check is also quadratic.

**Code path.** `focus.rs` `inherited` chain build (about 1537-1549).

**Runs.** Bytes per swap settle over 1200 swaps:

| Case | Early | Late |
|---|---|---|
| Chained swap, plain | 59874 | 73626 |
| Chained swap, cold | 177721 | 191364 |
| Control | 50844 | 46894 (flat) |

## PLAUSIBLE (not run)

- `publish` overwrites `prior_scope` on every run (around line 1035). A frame published twice loses the closing-scope link when the app moved focus and closed the menu in the same action.
- The chain inherits from a closing scope with `restore: false` or `pressed_outside`.

## NIT

`focus_chain.rs` judges one fixed fixture. Its history model does not cover nesting or scopes that open together. It needs a generator edit.

## OUT-OF-SCOPE

`primitives --test menus` fails `menus.rs:2655` (viewport owner 9 vs trigger 4) and `menus.rs:2077` (screen-reader menu filter). PORT-menu is working on these.

Classes probed: 3, 4, 7, 8, 11, 13, 19.
