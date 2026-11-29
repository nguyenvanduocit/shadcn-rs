# K4d design step: one gate for all user code (architect ruling, 2026-11-27)

Input: `docs/m10/k4d-review-r2-merged.md`, `docs/m10/k4d-codex-r1.md`, `docs/m10/k4d-progress.txt` (r1),
D037, and the code as of the r1 tree. Standing decision: ADR-0036 (written with this ruling).

## The problem in one line

"Must this user code run now?" is answered in five places with four different answers: per queue at enqueue
(timers, mail, port, callbacks, post hooks), at thaw (`reactive::sweep_held` moves work to `RELEASED`
without its owner, `reactive/mod.rs:203-205`), at an effect's first run (`first_run_or_defer` checks only
FROZEN, `runtime.rs:2016`; the pending gate is in `run`, `runtime.rs:2034`), and not at all for hooks
registered on handles (`scroll.rs:577`, `scroll.rs:619`, `members.rs:121`, `list/virtual_list.rs:1799`,
`layer.rs:282`), because `engine::call_out(site, f)` (`engine/turn.rs:327`) carries no owner. Release order
is then chosen per row's thaw (`control.rs:948` thaws rows in source order; each thaw sweeps), not per
commit. Class 15 cannot close while the decision has more than one site.

## Invariant and owners

**Invariant.** User code whose owner is held runs at no moment. Held means one of:

- *Gone*: the owner was disposed (or was never of this thread);
- *Frozen*: the owner is a live node in a frozen subtree (ADR-0026 "Leaving");
- *Pending*: the owner sits under a control node whose source changed and whose structure commit has not ended
  (ADR-0026 "Freezing is ordered parent first", D037).

The check is made **at the moment the code would run**, never at enqueue, thaw or registration.

| Part | Owner |
|---|---|
| The predicate (`Hold` of a node) | reactive runtime: it owns the state bits (FROZEN, CONTROLLED, PENDING) |
| The gate (the one place user code is entered) | `engine::turn::reach` |
| When to freeze, thaw, mark pending, end | the control node (`component/control.rs`), as D037 |
| Where held work waits | the queue that already holds it (no queue decides) |

## 1. Gate location and owner plumbing

**Ruling.** Every engine-to-user call goes through `engine::turn::reach(site, owner, f)`, which asks the
predicate and returns a tri-state instead of running blindly:

```rust
pub(crate) enum Reached<R> { Ran(R), Panicked, Held(Hold), Forked }
pub(crate) enum Hold { Gone, Frozen, Pending }
```

- `call_out(site, f)` becomes `call_out(site, owner: Option<OwnerId>, f)`. No caller can enter user code
  without stating an owner; `None` is a stated choice (window-level code with no reactive owner) and is
  never held.
- `Stored<F>` (`engine/turn.rs:656`), the one constructor of kept user code, gains `owner: Option<OwnerId>`,
  captured at `Stored::new` beside the window it already captures. The owner is resolved by one helper,
  `component::handler_owner()` (the instance while a render or setup runs, else `reactive::owner()`),
  because a render's own scope is retired by later renders (`component.rs:3077-3085`). `Stored::run`,
  `call`, `call_once`, `run_once` pass it to `reach`. `call_once` hands the work back on `Held` so the queue
  can keep it.
- **Hooks registered on handles become `Stored`.** `ScrollHandle::on_layout`, `on_reveal`,
  `VirtualList::on_layout`, `Members` watchers and a layer's `on_dismiss` wrap the closure in
  `Stored::new(site, ..)` at registration, so the registering owner travels with the closure. Element
  handlers (`element.rs:140-160`, `in_owner`) already capture `handler_owner()`; their `is_live` check
  moves into the gate. `Callback::call`'s own `is_live || holds` (`component.rs:141-145`) is deleted.
- The **hold follows the code's owner, not the node it observes.** A parent's `on_layout` on a
  `ScrollHandle` that a leaving row's div tracks is the parent's code and runs. The Opus repros register
  in the row, so they are held.
- Effects and render nodes are reached through the same `reach`; the runtime passes the node itself as the
  owner. The runtime's `held(i)` and `reactive::holds(owner)` become one function,
  `Runtime::hold_of(i) -> Option<Hold>`, called by node index from `run`/`first_run_or_defer` and by
  `OwnerId` from `reach`. There is one predicate and one entry. `unless_held`, `holds`, `hold`, `sweep_held`,
  `RELEASED`, `take_released`, `has_released` are removed.
- **User code that is not a `Site` today is a class-15 hole.** Add `Site::Render` (render and setup) and
  `Site::Binding` (K4b bound attributes; `layout/binding.rs:362` makes them `detached`, so they have no
  reactive owner). A binding stores the owner of the element it was built in (`handler_owner()`), as
  handlers do. The render step asks the gate instead of `scope.is_frozen()` (`control.rs:1527`, `:1621`).

**Each `Site` declares how it is held**, in an exhaustive `match` (`Site::held_as`, no wildcard), so a new
kind cannot compile without a rule:

| `HeldAs` | Sites | On `Frozen` | On `Pending` | On `Gone` |
|---|---|---|---|---|
| `Answer` (sync, answers now or never) | Click, MouseDown, Drag, KeyDown, WindowKey, SecondaryClick, Hover, PointerMove, Wheel, FocusOnPress, PressFocuses, LongPress, Release, Touch, Ime, SpanClick, Dismiss, Reveal, Callback | not run; the site's absent answer (`InFork`-style, stated per site) | **runs** | not run, absent answer |
| `Observe` (level-triggered layout reports) | Measured, ScrollLayout, ListLayout, LaidOut | not run (no relayout asked) | runs (layout comes after the commit anyway) | not run |
| `Defer` (event-triggered, queued) | Timer, Mail, AfterLayout, Effect, Render, Binding | waits in its queue | waits in its queue | dropped (under a catch) |
| `Teardown` | Cleanup | runs only as the owner is disposed or its effect reruns (both already gated) | same | runs (that is its purpose) |
| `Inline` | Derive | runs inside a render, which is itself gated | same | same |

Why `Answer` runs under `Pending`: a sync handler answers an input that already happened, against state the
same dispatch just wrote. This is the event-handler rule in Solid, React and the DOM. Dropping it would lose
input. Pending exists so that *scheduled* code never sees the branch's leaving state before its parent
commits. Why `Observe` re-delivers: it reports the current layout, so on revival the next layout calls it
once with current values (Flutter unmuted tickers report the time elapsed, not missed ticks). Measured is
pushed per layout of the node (`layout/place.rs:305`), so it re-fires by itself; the test asserts it.

## 2. What "held" means per mechanism, and the order on revival

**Release is per commit, never per thaw.** `freeze`, `thaw`, `begin_structure` and `end_structure` only flip
state bits and bump a runtime `hold_epoch`. Nothing moves between queues. Each queue re-asks the gate for
each entry at its next drain. A queue skips the re-scan when `hold_epoch` has not moved and nothing in it is
held.

| Mechanism | Where held work waits | Drain and re-check |
|---|---|---|
| Effects, render nodes, bindings | One runtime `held: Vec<NodeId>` (generation-checked ids), appended in the order the run fell due. Alien flags already dedupe (a DIRTY/PENDING node is not re-notified). Replaces `parked: HashMap<NodeId, Vec<NodeId>>` | At the flush that follows a hold-state change: once per batch, at most once per commit. Entries still held stay in place; released ones go to the normal queue in held order (its owner-first rule still applies). |
| Timers | In `TIMERS` at their due time; `take_due`/`next_deadline`/`last_due_by` skip held ones (as r1) | At the timer step. Overdue timers fire in due order. A repeating timer fires once and then re-phases from now (no burst). |
| Hooks after layout | In `POST` at their place (as r1) | `run_post`, re-checked per hook |
| Mail deliveries, port posts | One per-thread `HELD: Vec<(place, owner, Site, work)>`, at places from **the same counter as `POST`** | In `run_post`, merged with `POST` by place: one two-way merge of two place-ordered queues. Re-checked per entry; entries still held keep their place. |
| `Answer`, `Observe` | Not stored | n/a |

**Order rule on revival.** Held work runs as if it fell due at the first drain after the commit that
released it:

- within a mechanism, in the order it fell due, across rows (queues are shared across rows and ordered by
  due time or place);
- across mechanisms, in frame-step order (effects at the commit's batch end, then layout and its
  observers, then `run_post`), which is the order a live frame gives work that falls due in one frame
  interval;
- mail, port and after-layout hooks share one place counter, so they keep exact due order among
  themselves. This settles the Opus `["post","hook"]` minor.

A re-freeze between release and drain is caught by the re-check (Codex 1). One commit that revives several
rows releases them all before any drain runs, so due order holds across rows (Codex 3, expected `[2,1]`).

**Disposal.** An entry whose owner is `Gone` is dropped at the next drain under `engine::contained`.
`dispose` and `retire` bump `hold_epoch`, so that drain happens in the same frame (the Opus "plausible":
entries no longer outlive their owner past the frame). A mailbox with held values stays open until they are
delivered or dropped (as r1).

**Class 16 stays closed by the predicate, not by per-owner queues.** An unrelated root's
`end_structure` can drain the shared `held` list, but each entry re-asks `hold_of`, which still answers
`Pending` from its own control scope's PENDING bit. `Root::resolve` may therefore drain (one scan) without
releasing anything early. PENDING stays set from the source's notification until that control's
`end_structure`, so a flush inside the commit cannot release its children.

## 3. Effect first runs under a pending ancestor

`first_run_or_defer` asks `hold_of(i)` like `run` does. A held first run sets the node DIRTY, is appended
to `held`, and runs the body on release. If the commit froze the row, the run waits for revival. If the
commit disposed it, the run never happens. Codex 2 (`first_effect_while_parent_commit_pending`) is
therefore the same rule as every later run. Effects deferred because a render is running keep their
current path (`deferred`, Vue's pre-flush). Their eventual first run asks the gate again.

## 4. Cost

- **Steady frames:** no allocation. `held` and `HELD` are empty `Vec`s, `POST` merge is a no-op, and the
  per-queue skip tests `hold_epoch` (one integer).
- **Per call:** `reach` reads the runtime's existing `gate` bool (`frozen != 0 || structure_pending != 0`)
  and does nothing else when it is false. That is one thread-local load per user call. `Callback::call`
  drops from two runtime borrows to one. With `gate` set: Frozen is O(1) (FROZEN is set on every node of a
  frozen subtree, so the owner's own bit answers). Pending is an owner walk, O(depth), only for nodes
  carrying CONTROLLED and only while a structure commit is pending (between a source write and its commit,
  inside one frame). Revisit with a control-chain link on the node only if a trace shows the walk.
- **`Stored`** grows by one `Option<OwnerId>`, paid once per registration.
- **Freeze/thaw** get cheaper: with §6, no unlink and no relink, only a bit flip over the owned subtree,
  once per leave or revive.
- **Drain scans** are O(held) per hold-state change, at most once per flush. Class 13 guard: N nested
  pending controls each holding work, committed in one frame, must stay linear (test below).
- performance-dx-lead is consulted on the per-call bool load in `reach` (hot path: every handler, effect
  and hook). The expectation is "within noise" on `effect_run_timing` and the shadcn bench.

## 5. Test plan (engineer writes these red first)

1. **`tests/k4d_gate.rs`, generated from `Site::ALL`.** `for site in Site::ALL { match site { .. } }` with no
   wildcard. Each arm registers that kind of user code inside a leaving row (rows `[1,2]`, exit 200 ms,
   rows→`[1]`) and drives its trigger every frame of the exit. Triggers: input dispatched to the node's id
   directly (inertness must not be what saves it), a `Callback` called from a live sibling, a timer, mail,
   a port post, `after_layout`, `on_updated`, an effect write, a render-dependency write, a bound attribute,
   `on_layout`/`on_reveal`/`LaidOut`/`ListLayout`/`Measured`, `on_dismiss`. The arm asserts its `HeldAs`
   contract:
   - **Answer/Observe:** 0 calls during the exit; after revival, called as live (Observe: exactly one call
     with current values on the next layout).
   - **Defer:** 0 calls during the exit; after revival, every held item exactly once, in due order; after
     the exit ends, 0 calls and each captured value dropped exactly once within that frame.
   - **Teardown:** runs once at teardown, never during the exit.
   - **Inline:** the frozen render never calls it.

   The test ends with `stored_kinds() == Site::ALL` (every arm really stored its kind). A second pass runs
   the Defer arms against Pending (source write, then the trigger before the control commits).
2. **Referee proof.** A test-only `Suppress::Gate` makes `reach` ignore `Frozen` and `Pending`: every arm of
   (1) fails. `Suppress::ReleaseAtThaw` (the r1 behaviour) makes the Codex 1 and Codex 3 repros fail.
3. **Repros** (permanent, in `tests/k4d_r2.rs`): Codex `refrozen_before_delivery`,
   `first_effect_while_parent_commit_pending`, `revival_delivery_order` (expect `[2,1]`); Opus
   `scroll_on_layout_in_a_leaving_row` and `members_on_laid_out_in_a_leaving_row` (expect 0 calls over
   5×20 ms waits and a resize); plus by-reading siblings `list_on_layout_*`, `on_reveal_*`. Keep r1's 13 in
   `k4d_r1.rs`.
4. **Classes touched** (one test each, red first): 1 (a released item panics: the rest still run, in order,
   and the queue stays whole); 2 (a released item re-freezes another row, or thaws one, during the drain:
   each later entry re-asks); 3 (owner disposed while held: dropped once, its drop observed in the same
   frame); 4 (`held` is a `Vec`; no order from a `HashMap`); 12 (a fork drains nothing and holds nothing:
   `held` and `HELD` are Fork-local or Fresh, and rollback restores `held` and `hold_epoch`); 13 (1000
   leaving rows each holding work, revived in one commit; and N nested pending controls in one frame: work
   counted, linear); 15 (= item 1); 16 (r1's `another_root_*` stays green with the shared `held` list).
5. **Seeded oracle.** `seeded_freezing` (1000 graphs) is extended with "notified while frozen → runs once on
   thaw iff a source changed, owner first". The oracle recomputes this from the write log, not from the
   runtime's flags.
6. **Bench:** `effect_run_timing` and `crates/shadcn/bench.sh` on a quiet machine (load < CPU count)
   before and after.

## 6. D037 "revival re-runs all effects": changed

**Ruling: freeze keeps dependencies linked. Revival re-runs only what was notified while frozen and whose
sources really changed. An effect that was not notified neither reruns nor cleans up, and the jobs it
started survive the revival.** This supersedes D037's "freeze unlinks deps… thaw requeues the subtree" and
ADR-0026's "their trackers are disposed… subscribe again and run once against current state" (ADR-0036).

- Today a revived row reruns every effect. The rerun calls its cleanup, which cancels the jobs the effect
  started and that kept running through the exit, then starts them again. This is the worst of both
  models: resources are kept through the exit (no cleanup at freeze) and thrown away at the moment the
  user brought the row back.
- **Vue 3.5 `pause`/`resume`** (`references/vuejs/packages/reactivity/src/effect.ts:133-145`, `:206-209`;
  `effectScope.ts:68-95`) keeps deps and re-triggers on resume only the effects triggered while paused
  (`pausedQueueEffects`). We adopt that rule. Vue's gap, which we close: resume order is the scope walk
  (`effectScope.ts:86-95`), the same per-thaw ordering as Codex 3. Our release is per commit, in due order.
- **Flutter `TickerMode`** (`references/flutter/packages/flutter/lib/src/widgets/ticker_provider.dart:397`,
  `:493-495`; `scheduler/ticker.dart:119-129`, `:270`) mutes tickers by subtree. Time passes and callbacks
  do not run. Unmuting resumes with the time elapsed. This matches `Observe` and timers (one catch-up, no
  burst).
- **React `<Activity mode="hidden">`** (React 19, not vendored in `references/`) disconnects effects
  (runs cleanups) on hide and reconnects on show. React needs this because a hidden subtree may stay hidden
  without bound. Our leaving state is bounded by an exit duration and ends in teardown or revival, and
  ADR-0026 requires revival to keep "the same instance". **Revisit:** if a state without a bound is added
  (keep-alive, an offscreen tab cache), it gets React's disconnect model in its own ADR. It must not stretch
  freezing.
- With deps linked, a write during the exit notifies a frozen effect or render node once (alien flags
  dedupe), and `run` appends it to `held` instead of running or marking it. A frozen render node is
  therefore not marked dirty every frame (no frame-due loop). Fork/cold: freeze/thaw now write only state
  bits through the logged flag primitive. A cold frame still never freezes or thaws (D037).

## 7. The +7 allocations per frame (K4e bench, load 7.3)

**Unlikely to be K4d's held/release machinery.** Every K4d per-frame path is guarded by an emptiness test
and returns before allocating: `publish_exits_play` (a bool), `end_exits_due` (`Vec::new()` when `DUE` is
empty, `control.rs:1805-1809`), `exits_froze`, `take_due`'s `POST` scan, `run_post`'s early return,
`take_released` (`mem::take`), and the runtime's `parked`/`structures` maps (written only when a control node
is made or its source changes). Badge and card have no leaving rows. Two stronger suspects:

- **Baseline drift.** `crates/shadcn/bench.baseline.json` was last written at `1010dd0` (2026-11-24),
  before K4a, K4b, K4c, F1b and K4g landed. "1 → 8" compares against a tree four tasks old, not against
  K4e's parent.
- **K4e's per-frame identity work** (`layout/identity.rs`, `layout/patch.rs`, `layout/write.rs`), which
  runs on every page.

Allocation counts do not depend on load, so load 7.3 does not explain the +7 (it only invalidates the
timings). **To confirm:**

1. A/B on like builds: export `047638b` with `git archive 047638b | tar -x -C /Volumes/Build/ab-047638b`
   (an export, not a worktree or a checkout), then run `crates/shadcn/bench.sh` for badge, card and button
   in both, same profile.
2. If the tree is higher, attribute each steady-frame allocation to a stack. Use macOS
   `MallocStackLogging=1` with `malloc_history`, or Instruments Allocations, restricted to the steady frame
   window. No new crate is needed. Optionally use `gui::heap`'s per-thread counters around `pass()`,
   `run_post()` and the layout write to split by phase.
3. Re-baseline `bench.baseline.json` only after (1) shows which commit added what.

## Handoff notes for the engineering manager

- The ruling needs paths K4e holds: `scroll.rs`, `layer.rs`, `element.rs`, `layout/` (binding owner,
  `place.rs` Measured). `list/virtual_list.rs` is unclaimed. ADR-0026's text is under K4e's claim, so the
  change lands as ADR-0036, which supersedes the clause. K4e copies a one-line pointer into 0026 when it
  releases the claim.
- This is a redesign of the hold rule, justified because the class repeated twice with the per-queue design.
  It does not touch exits, presence order, revival lookup or the referee from r1. Those stay.
