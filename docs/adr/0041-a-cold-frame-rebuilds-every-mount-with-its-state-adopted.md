# 0041. A cold frame rebuilds every mount, its state adopted

Status: accepted 2026-12-11 (architect, D351, issue 126) with the amendments at the end; built by task COLD-REMOUNT.
Was proposed 2026-11-30 (architect, SLICE r2 design step for F3, issue 122). Deferred to K8 by the orchestrator:
a second architect consult made decision D118 at the same time. D118 uses a fresh-Scenario comparator at test level,
which the SLICE r2 engineer built and which caught class 18 on select and the combobox rows. That covers the ports,
because each family writes scheme-switch scenarios (release standard C1). This ADR's generic referee, which adopts
state into a rebuilt mount, is revisited at K8, where the shared mount is rewritten. Revisit sooner if a port ships
a class 18 capture that no family scenario exercises.
Supersedes in ADR-0026 "What a cold frame runs" (stated identically in ADR-0028): "Never runs: the body of a live
mount", the "Why not the bodies" detail, the rule that a row the live tree has is mounted from its kept description
"without running its body", and, under a typed container, "the view is not called again". Amends ADR-0026's line
"caught where it is made, not by the cold check": the body-read report is the locator, the cold check is the referee.

## Context

Failure class 18 ("read once where it used to be read again"): a body or setup captures a value (`theme()` colours,
a prop read untracked, a row builder's `t`) and keeps it after the source changes. SLICE r1 found it in the run-once
select and in the combobox rows; `GUI_COLD_CHECK=1` passed both, because a cold frame renders a live instance again
(`component.rs:748-751`, the render a run-once instance returns is `built.clone()`, `once.rs:31`) and never runs its
setup or body, so the cold output is the live capture. ADR-0026 forbade running a live body in a cold frame for one
stated reason: "its signals hold state the user changed, so running it again from nothing would give another
program". That reason holds against a mount from nothing; it does not hold against a mount whose state is the live
one. Every PORT family moves code into setup and bodies, so without this the referee is blind to the most likely
porting bug.

## Decision

1. **A cold frame mounts every instance and every control row again inside the fork**: a component's setup (old
   form) or body (run-once), a `show`/`dynamic_view` branch's or `each` row's view, each in a fresh cold scope whose
   parent is its parent's cold scope (so context provided by a rebuilt body is what its rebuilt children read). The
   tree slot's scope is swapped under the tree's undo log and restored at the switch. Frozen (leaving) subtrees and
   instances that hold a fault stay as today: their last output, not rebuilt.
2. **State is adopted by position, never made from nothing.** While a live setup, body or view runs (debug builds,
   while the thread's cold check is on), the engine records its *setup ledger*: in order, each mutable reactive
   source it makes (`Signal::create`, which `Collection` and `UseModel` go through) with its creation site, and each
   `engine::unique_id` it takes with its `IdKind`. In the rebuild the same calls walk the ledger: an entry with the
   same kind and site returns the live node (or the live id), and the initial value passed is dropped. A different
   site, a call past the end, or entries left over fail the check as a mismatch naming the instance and both sites
   ("made its state in another order").
3. **Writes in a rebuilt setup:** a write to an adopted cell is dropped (the live mount already made it; the cell
   holds what followed). A write to any other live cell is recorded as today (`Mismatch::Wrote`): a setup writes only
   what it made (ADR-0026). Effects, watches, hooks, cleanups and timers registered by a rebuild never run (ADR-0028).
4. **Everything else is fresh:** computeds, bindings, descriptions, provided context. Then the existing comparison
   (structural referee, frame nodes, scene, accessibility) decides. A captured value whose source changed differs.
5. An instance mounted before the check was on has no ledger: it is rendered again as before and counted; a scenario
   turns the check on before its first mount, so the count is 0 there (asserted).

Invariant: *the cold frame's output equals a mount of the current description over the current state.* Owner:
`gui::component` (ledger, rebuild) with the reactive arena and `engine::unique_id` as adoption hooks.

## Alternatives

- **Fresh detached copy, no adoption** (the brief's (a)): false mismatch whenever state moved (an opened select, a
  chosen value under a default model, a highlight): ADR-0026's own objection. Rejected.
- **Body-read report only** (ADR-0026's standing lint, Leptos's untracked-read warning,
  `references/leptos/reactive_graph/src/traits.rs:112-150`): misses `get_untracked` captures (command.rs:393),
  legacy setups (not a body context) and row builders; Leptos needed `SpecialNonReactiveZone` carve-outs for noise. It
  stays as the DX locator (it names the read), not the gate. Unbuilt; not required for SLICE.
- **Version check** (sources read at setup changed since): judges by reads, not output; flags reads that do not reach
  the output. Rejected: a referee reads the real output (AGENTS.md).
- Prior art for the chosen rule: React StrictMode calls a component body a second time with the same hook state and
  discards the result; Compose's slot table gives state to a re-run by position. We take positional state and add a
  site check, so a body whose state order depends on a captured value fails instead of being misaligned.

## Consequences

- Release: unchanged (all of it is `cfg(debug_assertions)`). Debug: a ledger per mount while the check is on; a cold
  frame costs setups as well as renders. Consult performance-dx-lead before changing the debug alloc tests' setup.
- Known gap: a value captured *into state* (`Signal::new(theme().x)`) is adopted and so not caught. The body-read
  report catches its tracked form.
- User code outside the engine (a static counting setups) sees setup run again under the check, as under StrictMode.
  Tests count mounts through `on_mounted` or with the check off.

## Revisit when

- PORT reviews find more than two false "another order" mismatches in real components (then key the ledger by site,
  not position).
- A class-18 bug through state seeded from a capture is found: record each adopted cell's initial value in the ledger
  and compare it with the rebuild's.
- The debug cold check misses performance-dx-lead's budget for scenario runs.
- K8: the render-again fallback (item 5) and the old `Mount::update` cold branch go with the old path.

## Amendments (2026-12-11, acceptance, D351)

- **K8 has landed** (`score.py` legacy sites 0). Item 5's render-again path stays only for instances mounted before
  the check was on. Any `Mount::update` cold branch still in the tree is deleted by COLD-REMOUNT. The code anchors in
  Context (`component.rs:748-751`, `once.rs:31`) predate K8. Today the reuse is `Instance::cold_copy` and the tree's
  undo log in `component.rs`. The task re-locates them in its research note.
- **The referee is shown to catch the bug.** A broken variant must pass `GUI_COLD_CHECK=1` before the change and fail
  after it: a run-once body that captures a theme colour at setup, and one that captures a value with `get_untracked`.
  This covers failure classes 18 and 27.
- **Side effects outside the engine.** A rebuilt body runs user code again, so a write to an `Rc<Cell>` or a static
  happens twice, as under StrictMode. Such a write is outside the fork's rollback. The task lists every test that
  counts through such a cell and moves it to `on_mounted` or to a run with the check off. A rebuilt body that
  registers effects, timers or cleanups still never runs them (Decision 3).
- **Adopted state holding closures.** A cell that holds a callback or props adopts the live value. That is the
  current state, so no false mismatch. A closure that captured a stale value into state is the known gap stated in
  Consequences, and this acceptance does not close it.
- **Budget.** performance-dx-lead sets the debug scenario-run budget for cold steps before merge. `score.py`
  process cost records it.
