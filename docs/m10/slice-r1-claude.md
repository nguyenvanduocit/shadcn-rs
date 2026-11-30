# SLICE r1 review: Claude (Opus). Verdict FAIL

The reviewer could not write files, so the orchestrator saved its final answer here. The full text is in the orchestrator's
transcript; the summary is below.

## IMPORTANT
**I1. A run-once select and command list keep values captured at mount (systemic; failure class 18).**
- **(a) Select.** `crates/shadcn/src/select.rs` reads `theme()` once at setup and keeps fixed colours:
  - trigger colours at :128-134;
  - root `component(flags, …)` at :244 keeps only `Flags`;
  - `built` is built once at :262/:269;
  - list colours at :311-323 and item colours at :545-559.

  After the switch to the dark scheme the trigger border keeps the light value, while tabs follow the scheme.
  The repro was run; it passes the cold check (`settle: Ok`) and fails the assertion.
- **(b) Command list.** `crates/shadcn/src/command.rs` reads `max_h` and `names` untracked at :393, the row
  builder at :425 and the footer at :463. Rows are keyed `(row, place, lit)`, so a new row closure never
  rebuilds a row. The combobox demo's rows capture `t` and go stale on a scheme switch.
- **Why the cold check missed both:** `component.rs:748-751` makes a cold frame store props and render again,
  but it never re-runs the setup of a live instance, and a run-once body is all setup (`once.rs:31`).
  This is issue 122.

## NIT
- `cargo test -p gui --test process_state` fails, on `every_kept_closure_is_reviewed` and
  `every_shared_handle_has_a_fork_policy`. The unregistered items are Deferred.bound, members::ValueOf,
  SelectRoot.body, SelectContent.items and TabsRoot.body; SelectContext should come off SHARED_CELLS.
  This is issue 119.
- An idle open select makes about 7 more allocations per frame than a plain page. The number is bounded and
  0 bindings run (filed against K5).
- `Collection::item_bound` builds the whole `Item` three times per change (filed against PORT-base).

## Probed and clean (repros run)
- **Class 1:** a panicking `on_change`.
- **Class 3:** unmount while open.
- **Classes 8 and 9:** an outside write while the list sleeps; item-aligned placement after an outside write;
  an item added later in an `each` that names the chosen value.
- **Class 10:** focus leaves a kept panel when its tab is switched away.
- **Class 13:** an idle open select runs 0 bindings and its graph stays flat.
- **Multiple select:** toggling items on and off.
- **Typeahead** on a closed trigger.

## Proposed failure class
18, "Read once where it used to be read again" (added to docs/failure-classes.md).
