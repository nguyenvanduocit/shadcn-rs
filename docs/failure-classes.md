# Failure classes

The kinds of bugs that review has found in code that passed its own author's tests. An engineer writes a test
for every class that touches the change **before** writing the fix or feature, and shows it fails first. A
reviewer probes every class that applies. When a review finds a bug that fits no class here, add the class
with its first example in the same round.

Each class names the question to ask and where it bit us.

## Interruption

1. **Panic part-way.** A user closure (binding, callback, body, cleanup, `Drop`, `PartialEq`, `Debug`) panics
   in the middle of an engine operation. Does every structure stay consistent, and does the next frame behave
   as if the panicking piece were absent?
   *K4b: a panicking binding showed another attribute's old value, and a panicked binding reran on unrelated
   updates. K4b: a panicking role closure lost a virtual row's index. K4g: a panic broke FIFO order in a queue.*
2. **Re-entry.** User code called by the engine calls back into the engine: it writes a signal, opens a check,
   sets an active row, drains a queue, disposes a scope. Which borrows and half-done states are live at that
   moment? This includes trait methods the engine calls implicitly (`PartialEq`, `Debug`, `Drop`, `Hash`).
   *F1b: a check opened inside `PartialEq::eq` during `Signal::set` and inside `Debug`. K4g: a nested layout
   drain ran the next hook before the current one returned. K4c: a sibling's `on_layout` changed
   `active_from` before the list committed.*
3. **Disposal mid-flight and after.** The owner is disposed while its work is running, queued, or about to
   answer. Is the work cancelled exactly once, and is a late answer dropped, not delivered or miscounted?
   *K4g: disposal during mailbox delivery left the worker running and the sender open; an answered job was
   marked cancelled. K4c: a duplicate-key effect ran after its list state was disposed. Leptos #4457, #4847.*

## Order and values

4. **Unordered iteration.** Does any observable order (teardown, cleanup, events, reports) come from a
   `HashMap`, a `HashSet`, thread timing or an address? It must come from insertion order or the tree.
   *K4a: teardown order of an `each` followed `HashMap` order and changed from run to run.*
5. **Laws the bound does not promise.** `PartialEq` need not be reflexive (`NaN`). A `&T` need not be
   immutable (`Cell`, `RefCell`, atomics). `Clone` need not be cheap. `Send` work may run on another thread.
   *K4a: an unchanged `NaN` item failed the cold check. F1b: a `Cell` row written through a collection
   snapshot. F1b: a lend counter was per thread, and a Rayon job crossed threads.*
6. **Repeated and mixed setters.** The same attribute set several times, as a value and as a closure, in
   different orders. Is the documented rule (replace or merge) what happens?
   *K4b: `controls(A).controls(|| B).controls(C)` gave `[A, C]`.*

## Structure

7. **Nesting and wrappers.** A control node inside another control node, as a component's root, inside
   `deferred`, a layer, or a hidden ancestor. Does every rule that holds at the top level still hold?
   *K4a: `show { each }` lost every row after the first. K4a: a component whose root was `show` lost its
   key. K4a and K4e: `deferred` wrappers broke the referee and layer identity.*
8. **Identity across change.** A node keeps its identity only if its key, kind and parent's identity all
   match (React's reconciliation, Flutter's `Widget.canUpdate`). Do unkeyed siblings keep theirs when
   something is inserted before them? Can a stale id ever name a replacement?
   *K4a: a sibling's path changed when a branch before it opened. K4e: a stale AccessKit id resolved to a
   child of the replacing component; a layer got a new id when its anchor hid and returned.*
9. **Introduced later, not only at mount.** A condition checked at mount (duplicate key, invalid state)
   can also arise from a later edit, an in-place replacement, or a count-preserving change.
   *K4c: a duplicate key present at mount was reported; one created by a later edit was not.*
10. **State that switches off its own way back.** A node whose bound attribute hides or disables it, so
    the event or binding that would restore it no longer runs.
    *K4b: a node hidden by its own bound `disabled` never came back.*

## Verification and scale

11. **A referee that shares the path it checks.** The cold check or referee computes its answer with the
    same function, the same records, or at the same moment as the live path, so it repeats the bug. It must
    compute independently, read the real output (the tree, not the commit's notes), run after the commit,
    and be shown to catch a deliberately broken variant.
    *K4a: the referee read the commit's own records and missed lost rows. K4e: the cold check accepted two
    layers swapping ids. K4c: the pin check ran before the new plan committed.*
12. **Check or cold work touching live work.** A check, fork or cold frame cancels, writes or advances
    something live.
    *K4g: a cold check cancelled a live worker. F1b: a check wrote a live value through a lent borrow.*
13. **Growth per frame and quadratic scans.** Anything appended on every commit must be drained or bounded.
    Any scan over N items done for each of N items is quadratic.
    *K4a: duplicate-key reports grew by one per commit. K4g: idle frames scanned mailboxes quadratically.
    K4e: parking N hidden siblings scanned N(N−1)/2 entries.*
14. **Lint holes.** A lint that bans a call must also catch it through `use` aliases, renames, sibling
    modules, relative paths and macros, and its test must include each of those forms.
    *K4g: `Instant::now()` was missed under an alias, a sibling import, a relative path and a macro.*
15. **State gated per mechanism.** When a node gains a state that must stop all of its user code (frozen,
    disposed, poisoned), is the state checked at the one gate every engine-to-user call passes through, or
    separately in each queue (effects, callbacks, hooks, timers, mail, tasks), so a queue without the check
    still runs it? The test must drive every kind of engine-to-user call against that state.
    *K4d: a leaving (frozen) row's `clock::after` timer ran while its exit played; mail and port answers
    had no check either.*
16. **Shared flag across owners.** A flag or queue meant for one owner (a root, a window, a control node) is
    kept once per runtime, so another owner's step clears or drains it early.
    *K4d: one runtime-wide "structure pending" flag and parked queue; resolving an unrelated root released
    a removed branch's effect before its own control node froze it.*
