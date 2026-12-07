# K4d design: exit and presence under control nodes (ADR-0026 "Leaving")

Status: engineer draft, r0, 2026-11-27. Built so far: `crates/gui/src/component/presence.rs` (the leaving list,
std-only, 9 unit tests passing standalone under rustc and clippy with the workspace denies), and
`crates/gui/tests/k4d_presence.rs` (8 scenario tests; 7 `#[ignore]` until the staged edits land).

## Goal, invariant, owner, workload

- **User-visible goal.** An overlay, a `dynamic_view` branch or a list row with an exit animation stays painted at its
  place while the exit plays, takes no input and holds no focus, and, if it comes back before the exit ends, is the same
  instance with the same state. Its cleanups run exactly once, when the exit ends (or the node unmounts).
- **Invariant.** Every row of a control node is in exactly one of: present (in the source, live), leaving (in the
  node's exit list, frozen, scope alive), gone (scope disposed). Transitions: present→leaving (commit, with an exit),
  present→gone (commit, no exit), leaving→present (commit, revival), leaving→gone (exit ended, or node unmounted).
  Teardown runs once on entering gone.
- **Owner.** The control node that removed the row (`component/control.rs`, `Rows`). Motion owns *when* an exit ends;
  the layer stack and focus scopes (ADR-0024) own what closing means; layout owns frozen bindings.
- **Workload.** Toaster cleared with N toasts (N up to 1 000); `dynamic_view` switched every frame while exits play;
  a windowed list of 10 M rows scrolled at display rate, whose rows have **no** exit and must pay nothing (no extra
  layout pass, no allocation, no walk beyond today's unmount).
- **Evidence that would change the design.** (1) A profile where the per-removal walk "does this row declare an exit"
  shows on the windowed list: cache it per row at mount (the view runs once, so the declared set is fixed). (2) An exit
  whose end motion cannot see (exit declared only through a binding that gives `None`): costs one extra pass per such
  removal; if common, have motion report "no exit" in the pass that marks it. (3) Re-running every effect of a revived
  branch measurably costs (large revived subtrees): switch freeze to "keep deps, defer dirty runs" (Vue 3.5
  `EffectScope.pause`), which needs an ADR amendment.

## References read

- Floem `dyn_container.rs:144-189`: one leaving slot; a second change during an exit removes the wrong child and never
  disposes the middle one. Answered by a list per node and by identity anchors.
- Vue Vapor `fragment.ts:554-572`, `Transition.ts:356-358`: re-entering a leaving key forces the leave to finish and
  mounts anew. Answered by revival from the list.
- React Transition Group `mergeChildMappings`: leaving keys are placed before the next key that stays. Kept as the
  placement rule, but held by identity (the exit remembers what it stood before) instead of recomputed from two key
  lists every commit, so an exit keeps its place through any number of later commits.
- Vue 3.5 `EffectScope.pause/resume`: the alternative freeze (see evidence (3)).
- Our own legacy ghost (`motion.rs` `Leaving`, `splice`): kept per root path, re-inserted into the element tree every
  pass, scope disposed at once, so it cannot revive and its bindings can run on a dead scope.

## Mechanism

### 1. The leaving list (`component/presence.rs`, built)

`Exits<I, R>`: entries `Exit { id, row, before: Option<I>, since }` in the order they started.

- `leave(id, row, before, since)`; `before` is what followed the row in the node's last merged order
  (`successors(order, stays)`, one pass from the end, skipping rows torn down at once in the same commit).
- `revive_where(pick)`: first exit whose row `pick` takes; exits that stood before it take its old place.
- `end_where(ended)` / `end(id)`: one pass for any number (clear-all), same re-anchoring.
- `removed(gone)`: present rows torn down at once; exits that stood before one take its place.
- `order_into(present, out)`: the node's order, present rows in source order with each exit put back before what it
  stands before. O(present + exits), no recursion (a cleared 10 000-row list is one chain), each identity once even
  with a stale anchor or a cycle. With no exits: a copy (the windowed list's case).
- `take_all()`: the node unmounts.

### 2. The commit (`control.rs`, staged; K4g holds the file)

In `Rows` add `exits: Exits<Id, Kept<T, K>>` and `merged: Vec<Id>` (the last order given, exits included).

- **Removal.** For each gone row (the last placed first, as now): `has_exit(row.inst)` = exits play
  (`!motion.instant && !motion.reduced`, published by the pipeline each frame into a component engine-local) and the
  row's resolved output declares an exit on some node (fixed `MotionStyle::exit`, or a binding whose fields include the
  exit field). With an exit: teardown steps 1-2 happen through inertness (below), then `freeze(row.inst)` and
  `exits.leave(row.inst, row, next[i], clock::frame_nanos())`. Without: `remove_row` as today, collected into
  `gone_now` for `exits.removed`.
- **Revival.** Before `self.mount(...)` for a new (key, occ): `exits.revive_where(|r| r.key == key && r.occ == o)`;
  on a hit, `thaw(back.id)`, write its item and index signals if they differ, push it as present. Counted
  (`StructureStats::revives`). Never mounts anew.
- **Index.** Unchanged code path: `index` counts the rows pushed to `rows`, i.e. present rows only.
- **Order.** `order()` returns `exits.order_into(present)`; `commit_control`'s `children.reorder(&order)` then keeps
  leaving rows at their place in the instance's children, so "Teardown has one order" holds for them too.
- **Exit end.** `pub(crate) fn exits_ended(tokens: &[ExitToken])` (component engine-local queue, `ExitToken =
  (control Id, row Id)`), called by the pipeline after `Motion::finish`. It marks the control node `ending`; the next
  resolve runs `State::end_exits(me, &ended)` (no source read): `exits.end_where(..)`, then `remove_row` each, the last
  in merged order first. The frame loops back to step 2 under `LAYOUT_PASSES`, so the frame in which an exit ends shows
  it gone.
- **Node unmount.** Leaving rows stay in `Instance.children`, so `unmount_by` tears them down with the node, once, in
  children order. `exits.take_all()` is not needed for teardown; the referee checks no leaving instance outlives its
  node.

### 3. Resolve (`control.rs` `resolve_control`, staged)

For a leaving row, `resolve_into(row)` returns its cached range (its trackers are frozen, so it is never due), then
each root it gave is marked: `Common.leaving = Some(LeaveMark { since, token })` on a copy of the root (`Rc::make_mut`
of the root alone; children shared). Marked only when the node resolves, never per frame for a clean node.

### 4. Freeze and thaw (`reactive/`, unclaimed; to claim: `scope.rs`, `effect.rs`, `runtime.rs`)

`Scope::freeze(self)` / `Scope::thaw(self)`, `pub(crate)`.

- Freeze walks the scope's owned subtree once: every effect and render node (nested control nodes) gets `FROZEN` and
  its deps are unlinked (ADR text: "their trackers are disposed"); hooks queued by a frozen owner stay queued and are
  skipped by `run_post` (dropped if the owner is disposed); `Callback::call` of a frozen owner returns `None`, as for a
  disposed one.
- Thaw clears `FROZEN` and queues every effect and marks every render node of the subtree once: they subscribe again
  and run once against current state, parent first.
- Cost: O(owned nodes) per freeze and per thaw, the same order as the dispose it postpones. Zero on the hot path:
  `notify` never meets a frozen node because frozen nodes have no deps.
- Ordering, parent first (ADR "Freezing is ordered parent first"): a control node's source tracker is notified in the
  same flush as its descendants' effects. Proposal: when a flush meets a queued effect whose owner chain holds a marked
  control node, it runs that node's structure step first (the component layer registers a "structure first" hook with
  the runtime; the runtime calls it with the effect's owner). Without this, `show(|| sel.get().is_some(), ..)` with a
  child effect reading `sel.get().unwrap()` runs the effect before the branch freezes. This is a reactive-core change:
  propose to the architect before building (`guard.py propose --as engineer reactive ...`).

### 4b. As built (D037, reactive part)

- `runtime::state` byte on `Node` (beside the flag byte): `FROZEN`, `CONTROLLED`, `STRUCTURE`, `FREEZE_ROOT`.
- `Runtime { frozen, structure_pending, gate, parked }`; `gate = frozen > 0 || structure_pending`.
- `run(i)`: `(flags, held) = (rt.flags(i), rt.gate && rt.held(i))`: one branch while nothing is frozen or pending.
  `held`: frozen means skip; a controlled `Effect` while a commit is pending is parked (its `NodeId` saved).
- `notify`: a node with `STRUCTURE` sets `structure_pending` (one bit test on the node it already writes).
- `adopt`: `FROZEN | CONTROLLED` are inherited by an effect, scope or render node made under such an owner. An effect
  made frozen gets no first run; the thaw runs it.
- `Runtime::freeze(root)`: walks the owned tree once, parent first (`owned_tree`, no recursion), skipping subtrees that
  are already frozen. An effect unlinks its read deps (its child effects and scopes stay); a render node unlinks all its
  deps. Each node is marked `FROZEN`, the root also `FREEZE_ROOT`. Freezing a node inside a frozen tree only makes it a
  root.
- `Runtime::thaw(root)`: clears `FREEZE_ROOT`. If its owner is frozen, it stops there. Otherwise it walks the tree,
  pruning nested roots, clears `FROZEN`, sets each effect and render node `DIRTY` and queues it parent first, and flushes
  if no batch is open.
- `end_structure()`: clears pending, requeues the parked effects in order (live ones only), flushes.
- Dispose of a frozen node lowers `frozen`. A cold frame sets aside `frozen`, `structure_pending` and `parked` and
  rolls them back; every node or link write goes through `node_mut`, `set_flags` and `unlink` (logged).
- `pub(crate)` API: `Scope::{freeze, thaw, is_frozen, control}`, `RenderNode::structure`,
  `reactive::{end_structure, structure_pending, is_frozen(OwnerId)}`.
- Deviation from D037's wording: only render nodes marked `STRUCTURE` (control-node trackers) set
  `structure_pending`. Old-path component renders do not, so they never park controlled effects.

### 5. Layout, motion, focus, members (K4e's paths; staged, to ask the EM)

- **element.rs**: `Common.leaving: Option<LeaveMark>`; `LeaveMark { since: u64, token: ExitToken }`. A marked node and
  everything under it is inert, pass-through, unfocusable, handler-free for hit testing and dispatch.
- **layout**: a node under a mark is *frozen*: its bindings (`Tracked::update_over`) give their last value and do not
  run; the frame node is inert (`Look.dormant`, inert flag), so settle, hit testing and focus read inertness from the
  frame, not from a binding. A node whose mark goes (revival) re-runs each of its bindings once. Cold build: a frozen
  node's binding values are carried from the live node through the correspondence (a cold run of a frozen binding is
  exactly what freezing forbids).
- **motion**: `sample` gets `leaving: Option<u64>` from the mark (replacing `leaving_since` lookups for marked nodes);
  per mark, `until` = latest end of the exits under it, `since` if none plays; `finish` returns the marks whose
  `until <= now` as `ExitToken`s, and the pipeline hands them to `component::exits_ended`. A mark that goes before its
  end (revival) turns the exit into an entry from the exit's progress (ADR "enters from the progress its exit had
  reached"). The ghost (`Motion::splice`, `Leaving`) stays for legacy subtrees until K8; a marked node is never ghosted
  (it does not leave the tree).
- **focus / layers**: no new mechanism; a node turning inert closes its focus scopes and layers innermost first and
  runs ADR-0024's return once (as the ghost's `inert()` does today). Revival reopens them; auto-focus does not run
  again (not a new mount).
- **members.rs**: publication in tree order skips inert (leaving) members.
- **app.rs (K4g)**: `pass()` releases captures of frozen owners as it does for disposed ones (`Leaving::holds` also
  answers for owners frozen this pass), publishes `exits_play` before resolve, and after `motion.finish` passes the
  ended tokens to `component::exits_ended`; `take_due()` makes the frame loop.

### 6. Cold frame and referee

- The ledger is engine state: `Rows` is cloned whole by `clone_box`, exits included. `Rows::cold` emits
  `exits.order_into(cold_present)`; a leaving row is taken as the live instance is (never mounted cold), its frozen
  output marked as live does.
- Referee additions (independent of the commit; listing only): every exit names a live, frozen instance under the node;
  no exit's (key, occ) is in the source (a missed revival); no instance is both present and leaving; every leaving
  instance's first node is in the physical tree, marked; it stands before the node of its `before` when that is in the
  tree; every child instance of the node is present or leaving (extends today's "mounted and not in rows").
- Proofs (tests, `Suppress`): `Revive` (a returning key mounts anew) and `DropExit` (an exit dropped from the ledger,
  instance left mounted) each fail the cold check, and pass with the break reverted.

### 7. Counts and devtools

`StructureStats` gains `leaves`, `revives`, `exits_ended`. K4f emits leave and revive events from the same sites.

## Staged edits, by file and owner

| File | Holder | Edit |
|---|---|---|
| `component.rs` (D037 part) | K4g | `Root::resolve` ends with `reactive::end_structure()` after the root resolve (and in the pass loop of app.rs, which goes back to step 2 under LAYOUT_PASSES); `expand_control`: control node scope `.control()`, its `RenderNode` `.structure()`; `Callback::call` returns `None` when `reactive::is_frozen(owner)`; `run_post` keeps (does not run, does not drop) hooks whose owner is frozen; control.rs debug_assert `!engine::is_cold()` around freeze/thaw |
| `component.rs` | K4g | `mod presence;`; `Instance` gains nothing (rows stay children); `exits_ended` queue + `ending` mark processed in `resolve_control`; `Leaving` also lists frozen owners for capture release; publish `exits_play`; `Callback::call` returns `None` for a frozen owner; `run_post` keeps hooks of frozen owners queued |
| `component/control.rs` | K4g | §2, §3, §6 above: `exits`/`merged` in `Rows`, `has_exit`, revive branch, `order()` merged, `State::end_exits`, referee additions, `Suppress::{Revive, DropExit}`, stats |
| `app.rs` | K4g | §5 last bullet |
| `reactive/{scope,effect,runtime}.rs` | unclaimed | §4; the parent-first flush hook goes to the architect first |
| `element.rs`, `layout/*`, `motion.rs`, `focus.rs`, `members.rs` | K4e (members unclaimed) | §5 |

## CLIP P1 (issues.tsv rows 2 and 8): queues taken out whole

Root cause: `component::run_post` and `mailbox::run` take their whole queue out (`mem::take`) before running items, so
`cancel_hooks(window)` at a close made by an earlier item cannot see the later items of that window; they are then
dropped in another window's turn. Fix (one mechanism for both queues): drain item by item from the queue in place,
bounded by the sequence number of the last item present when the run started (items queued during the run wait for the
next run, as now). A close then cancels exactly what is still queued, in its own close turn. Regression: the confirmed
repro `/tmp/m10/repro-clip-p1-confirmed.rs` becomes a permanent test; one for mailboxes alike. Both files are K4g's:
staged. P2 (row 4) is the architect's to rule on ADR-0015; nothing to build until then.

## ADR-0026 text for "Leaving", As built (to add when built)

> *As built (K4d).* Each control node's state holds an `Exits` list (`component/presence.rs`): the rows that left with
> an exit, in the order they started, each standing before the identity that followed it when it left (React
> Transition Group's rule, held by identity). The node's order is its present rows with each exit put back before what
> it stands before; its instance children follow that order, so teardown keeps one order. A removed row has an exit
> when exits play (not instant, not reduced) and its output declares one; it is frozen (`Scope::freeze`: its effects
> and render nodes unlinked, its hooks held, its callbacks answering `None`), its roots carry a leave mark that makes
> layout keep its bindings' last values and the frame inert. Motion ends a mark's exit and the pipeline gives the
> tokens back to the node, whose next resolve tears the rows down, in the same frame. A key back before that is taken
> from the list, thawed (every effect and binding runs once against current state) and is present again: no mount.
> The cold frame replays the list with the node's state; the referee checks the list against the source and the
> physical tree.
