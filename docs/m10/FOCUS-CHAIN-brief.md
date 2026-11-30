# FOCUS-CHAIN brief (engine lane, cap 3, owner architect; closes issue 182)

## Goal
A dropdown item opens a modal dialog and the menu closes in the same frame. When the dialog closes, focus
returns to the dropdown trigger. Today `focused()` is None
(`cargo test --locked -p shadcn --test flow_menu dropdown_dialog_toast_returns_focus_to_the_menu_trigger`,
plain and `GUI_COLD_CHECK=1`).

## Cause (crates/gui/src/focus.rs, `FocusManager::settle`)
- The closed pass drops the menu from `self.open`. Its targets (`return_to`, `to` = trigger, `near_owner`) are
  all filtered out by `live` because the dialog opening in this frame already blocks them. Nothing is kept.
- The opened pass saves `to = held` = the focused menu item, which is in the closing scope and is gone by the
  time the dialog closes. The dialog's `owner` fallback is gone or unrelated. Result: None.

## Rule (D-number in docs/decisions.tsv, "FOCUS-CHAIN")
`Open::to` becomes a return chain (`Vec<FocusId>`, deduplicated), built once when the scope opens:
1. `scope.return_to`, if given; then the node that held focus as it opened (`held`, or `self.last` when its
   own code already focused inside).
2. If that node lies inside another scope that is open *or closing in this same settle*, append that scope's
   chain. Its chain already includes its own `return_to`, `to` and inherited links, so depth > 2 composes.
3. On close: restore the first chain entry that is live (present and not blocked), else `near_owner`, else
   nothing (unchanged behaviour). `pressed_outside` and `restore: false` keep their current meaning.

Order independence: closing scopes are kept (not dropped) until the opened pass has run, and the chain is
read from the frame's state before this settle moved anything. The result must not depend on whether the
closed pass or the opened pass runs first, nor on stack order among scopes that close together.
Cost: allocation happens only when a scope opens. Steady frames are unchanged and the early return still
applies.

Peers: Reka `FocusScope` (references/reka-ui/packages/core/src/FocusScope/FocusScope.vue:259-290) saves only
`previouslyFocusedElement` and falls back to `document.body`. That is the Radix/Reka bug where a dialog opened
from a DropdownMenu loses focus; apps work around it with `modal={false}` or `onCloseAutoFocus`. Its
`hasFocusLeftScope` (utils.ts:26-63) matches our `gone` test and is kept as-is. React Aria `FocusScope`
`useRestoreFocus` walks `nodeToRestore` up the scope tree when the node was removed. It is not in
references/, so cite it from its source in the research note. Our version builds the chain at open time
instead of walking a cloned tree at close. WAI-ARIA APG: return focus to the invoker, or to a logical place
if the invoker is gone.

## Failure-class tests (red first; crates/gui/tests, plus the flow_menu test going green)
- 4 order independence: the same scenario with the close/open order swapped within the settle, and with the
  stack order permuted, gives the same restored node.
- 3 disposal mid-flight: the trigger is disposed while the dialog is open, so the next live chain entry or
  `near_owner` wins. The dialog is disposed in the same frame as the menu close.
- 7 nesting depth > 2: menu, submenu, dialog, then a nested alert dialog. Close them one at a time and all
  at once; each close lands on the right live ancestor.
- 8 identity: the trigger is removed and a new trigger is mounted under the same key/position. The chain
  must not resolve to a recycled id; the new node gets focus only via `near_owner`.
- 11 independent referee: a referee recomputes the expected focus from the scope open/close history and
  the live/blocked set, without reading `Open`. A broken variant (chain disabled) must fail it.
- Generator edit: the focus/presence generator gains "open scope from an action inside a closing scope" and
  "close k scopes in one frame" edits, judged by the referee above.

## Scope
Only `crates/gui/src/focus.rs` and new tests under `crates/gui/tests/`. It does not overlap with the
LAYER-POLICY claim. No primitives or shadcn API change, and no change to `FocusScope`'s public fields.
