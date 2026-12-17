# ADR-0058: An exit is local to its block

Status: accepted 2026-12-18 (agent, D486); built. Amends [ADR-0026](0026-a-component-runs-once.md) "Leaving" and
supersedes D144's "anywhere under its roots, including deferred layers". Research:
[research-2026-12-18-local-exit](../research-2026-12-18-local-exit.md).

## 1. Context

A branch or row a control node removes leaves while its exits play. D144 made its lifetime the longest finite exit
anywhere under its roots. That counted the exits of nested control nodes' branches too: an open tooltip (a `show`
inside the row) held a `dynamic_view` branch for its 150ms fade, so cove's sidebar showed the old pane and the new
one together for a moment. Nothing of the tooltip's exit played, because its own `show` never removed it.

## 2. Decision

1. **An exit is local to its block.** A removed branch or row waits for, and plays, the exits of its own elements
   only: its roots, their descendants and the layers they declare, through ordinary components. A nested control
   node's branch inside it is that node's block: its exits play only when that node removes it, and never hold the
   outer row. A nested row already leaving keeps its own ledger and exit, cut short if the outer row unmounts
   first.
2. **Nothing opts in.** There is no `|global` (Svelte) or `propagate` (Motion).
3. **A component whose close animation is a nested block's keeps its block mounted while its own exits play.**
   The toaster shows its stack while a toast is listed or a toast row is still mounted (as sonner keeps a deleted
   toast in its list until it unmounts). The navigation menu's panel does not fade on close, as in Radix.
4. **Mechanism.** `leaving_copy` stamps `Common::exit_of` with the row's owner on its own elements, stopping at the
   root of any instance below a nested control node (`nested_branches`, from the instance tree). Layout's lifetime
   walk counts only those nodes; `leave_style` and motion's exit stages follow `exit_of`. `held_by` still freezes
   every binding of the copy.

## 3. Alternatives

- **D144 as it was** (any exit under the row). Holds a row for an exit that never plays; the flash above.
- **Local with an opt-in** (Svelte `|global`, Motion `propagate`). Adds API for one known caller (sonner), which
  keeps its own block mounted instead. Revisit if several components need it.
- **The tooltip unmounts with its trigger** (Radix's shape) as a special case. Fixes one component, not the rule.

## 4. Revisit when

A component's close animation cannot be kept by keeping its own block mounted while its own exits play.
