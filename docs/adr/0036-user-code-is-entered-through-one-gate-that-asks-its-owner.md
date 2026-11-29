# ADR-0036: User code is entered through one gate that asks its owner

Status: accepted 2026-11-27 (architect, K4d design step after review round 2); built in K4d r3–r5 (see "As built"), landed in 496487e; K4d closed 2026-11-29 (D060). The workspace-wide
green run and the D045 benchmark A/B are task K4GREEN.
Supersedes D037's "freeze unlinks deps, thaw requeues the subtree" and its per-control parked queue, and
ADR-0026 "Leaving"'s "their trackers are disposed … subscribe again and run once against current state".
Detail and test plan: `docs/m10/arch-k4d-one-gate.md`.

## Goal

A leaving (frozen) row runs no user code until its exit ends or it is revived. A row under a control node
whose structure commit is pending runs no scheduled code until that commit ends. Both hold for every kind of
user code, including kinds added later.

## Decision

1. **One gate.** Every engine-to-user call is entered through `engine::turn::reach(site, owner, f)`.
   `call_out` takes an owner. `Stored<F>` captures its owner at construction (`handler_owner()`), and
   handle hooks (scroll, list, members, layer) are stored as `Stored`. The gate asks one predicate, owned
   by the reactive runtime, and answers `Ran`, `Panicked`, `Held(Gone | Frozen | Pending)` or `Forked`.
   Renders, setups and bound attributes are `Site`s too.
2. **Each `Site` declares how it is held**, in an exhaustive match: `Answer` (sync; held when Frozen or
   Gone, with its absent answer; runs under Pending), `Observe` (layout reports; skipped while held,
   re-fired with current values after revival), `Defer` (timers, mail, ports, hooks after layout, effects,
   renders, bindings; wait in their own queue), `Teardown` (cleanups), `Inline` (derive).
3. **Checked when the code would run, released per commit.** Freeze, thaw and structure begin/end only
   flip state bits and bump an epoch. Every queue keeps its held work in place and re-asks the gate at its
   next drain. Within a mechanism, release follows due order across rows. Across mechanisms it follows
   frame-step order. Mail, port and after-layout work share one place counter.
4. **Freeze keeps dependencies** (Vue 3.5 `pause`). Revival re-runs only what was notified while frozen
   and whose sources changed. Effects that were not notified keep running state and their jobs.

## Invariant and owners

User code whose owner is gone, frozen or pending (for `Defer`) never starts. The predicate belongs to the
reactive runtime, the gate to `engine::turn`, and the policy (when to freeze, thaw, end) to the control node.

## Alternatives

- **A check per queue at enqueue** (K4d r0/r1): failed twice (failure class 15). Every new queue or hook
  needs its own check, and work released at thaw loses its owner.
- **A global released queue drained after thaw**: order is chosen per thaw, and work runs after a
  re-freeze (Codex r2 1, 3).
- **React Activity's disconnect** (cleanups on hide, effects re-made on show): right for hidden state
  without a bound, wrong for a bounded exit that must revive the same instance.
- **Per-owner held queues** for class 16: unnecessary once every run re-asks the predicate.

## Cost

When nothing is frozen or pending: one thread-local bool per user call, no allocation, no walk. Frozen is
O(1) (the owner's bit). Pending is O(owner depth), only while a commit is pending. Drains cost O(held) once
per hold-state change. Freeze and thaw are a bit flip over the subtree.

## As built (K4d r3)

- **The gate.** `engine::turn::hold(site, owner)` asks `reactive::hold_of` (the runtime's state bits and
  the pending walk) and applies the site's rule through `ruled(HeldAs, Hold)`, the one table. The
  runtime's own queued runs (an effect's, a render node's) ask the same table as `Defer`
  (`Runtime::hold_of_run`). `Stored::{owned, by_runtime}` keep the owner; `Stored::run`, `call_once`
  (held: given back, in place) and `run_once` ask as they would run. `call_out(site, f)` stays public
  with no owner (window-level code and tests); `call_out_of(site, owner, f)` is the owned form.
  `engine::Kept { site, owner }` is what a handle stores beside its hook (scroll `on_layout` and
  `on_reveal`, `VirtualList::on_layout`, `Members` watchers, a layer's dismiss answer, every element
  handler via `in_owner`); `LayerHandle::dismiss` was ungated before and now asks too.
- **Sites.** `Site::Render` and `Site::Binding` added. `Site::held_as` is an exhaustive match (no
  wildcard): Answer (19 input and callback sites, `Dismiss`, `Reveal`), Observe (`Measured`,
  `ScrollLayout`, `ListLayout`, `LaidOut`), Defer (`Timer`, `Mail`, `AfterLayout`, `Effect`, `Render`,
  `Binding`), Teardown (`Cleanup`), Inline (`Derive`).
- **Held work stays in its queue.** Timers stay in the clock's list (skipped while held); mail, port
  posts and hooks after layout share `component::POST`, ordered by one place counter, and a held entry
  is put back at its place. `POST_HELD (epoch, n)` lets `run_post` and `take_due` skip the front entries
  known held while the hold epoch has not moved (class 13: idle frames ask nothing per held entry).
  Runtime runs go to `Runtime::held` (a `HELD` state bit dedupes) and are re-asked once per epoch at the
  next flush (`release_held`), in the order they were held. A disposed node's held runs go at `settle`.
- **Bits only.** `freeze` and `thaw` flip `FROZEN` over the subtree and bump the epoch; dependencies stay
  linked, so a revival runs exactly the effects notified while frozen (`DIRTY` kept). `PENDING` is set when
  the control node's source tracker is notified and cleared at `end_structure` (not at its begin); a
  notification during the commit sets `AGAIN`, which keeps it pending past the end.
- **Renders and bindings.** A frozen instance's render is held (`engine::hold(Site::Render, ..)` in
  `resolve` and `commit_control`); its render node is put in `held` if marked, so it renders at revival.
  A leaving copy carries its row's owner (`Common.held_by`); its node's bindings ask the gate as they
  resolve (`layout::binding::Holding`) and, held, keep what they gave (`frozen`), which a cold build reuses
  as it does a panicked run's (`HeldNode`). `leaving_copy` keeps `handlers.instance`, so the copy is the
  same retained node (`Evidence`) and its bindings are not made anew.
- **Hidden leaving rows (D058, clarifying D046 §4).** Each spliced output root carries a placement stamp,
  including the content root of an independent deferred entry. Quiet or unplaced roots, an ancestor
  hiding, and roots gaining or losing a stamp nominate their row. After successful placement, layout
  checks each nominee's sparse index of stamped slots against the frame, including clean siblings.
  `component::leaving_hidden` reports rows with no placed roots. The frame's next pass tears them down.
  For an unbuilt deferred layer, layout inspects the changed content declaration for stamped roots
  through nested boxes and layers. The control pass matches reported owners through a set and marks
  their indexed exits due. Ordered teardown still follows the control node's merged range.
- **Proofs.** `tests/k4d_gate.rs` drives every `Site::ALL` through a leaving row (a portal built in the
  row's scope keeps input sites reachable), in live, frozen, revived, torn-down and pending passes;
  `GateFault::Gate` fails every Answer, Observe and Defer arm; `GateFault::ReleaseAtThaw` fails Codex 3.
  The gate allocates nothing per call or per idle frame with work held (`a_steady_frame_allocates_nothing`;
  an allocation in `reach` or in `ruled` fails it). `component_lints::no_component_names_the_gate` bans
  the gate's names in `primitives` and `shadcn`.

## Revisit when

- a trace shows the Pending walk or the per-call load (then a control-chain link on the node);
- a hidden or keep-alive state without a bound is added (that state gets the disconnect model in its own ADR);
- a contract needs exact due order across timers and effects (today frame-step order, as live frames have).
