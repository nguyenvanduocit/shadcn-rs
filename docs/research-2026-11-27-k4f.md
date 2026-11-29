# Research 2026-11-27: K4f, devtools events and binding reasons

Task K4f (plan `docs/plan-2026-11-21.md:813`, ADR-0026 "Devtools and inspect (K4f)"): devtools and inspect get
mount, unmount, move, leave and revive events, and the reason a binding ran. These must exist before the render
counter goes (`renders` in `devtools.rs` 10 times; `FrameReport::rendered`, `inspect.rs:762`). Acceptance:
command snapshots.

This note covers the peers that answered the same questions, where they break, the rule adopted for each
sub-problem, what prior art does not cover for this project, and the bounded-memory design. Its companion is the
failure-class test plan, `docs/m10/k4f-test-plan.md`.

## What the tree has today

- **Render events.** `component::render` (`component.rs:2909`) pushes a `Rendered { name, why }` to `RENDERED`, a
  `[Fresh]` engine-local (`component.rs:1140`). `Why` is `Mount | Signal(SignalRef) | Props`
  (`component.rs:1283`). The pipeline drains it once per frame (`app.rs:1199`). It is per thread.
- **Binding counts.** There is no reason, only a count. `count_binding` (`component.rs:1322`) is called at two
  sites, `layout/binding.rs:87` (`Tracked`: text, draw, attrs) and `:491` (`StyleBinding`). It goes into
  `FrameReport::bindings` (`app.rs:1200`).
- **The reason today.** `notify` stores the signal being written as the node's `woken_by`
  (`reactive/runtime.rs:1548-1550`). When a render node's mark runs, `waking` is set to it (`:2140-2141`), and a
  component reads it (`component.rs:2102`). Binding trackers are render nodes too (`layout/binding.rs:176-186`),
  but their marks push `(u, need)` and drop the reason.
- **Structure counts.** `StructureStats { commits, mounts, unmounts, moves }` (`component/control.rs:1685`) and
  `PresenceStats { leaves, revives, exits_ended }` (`:1700`, "until K4f folds both into its devtools events") are
  both `[Fork]`, so a fork's changes are rolled back (`:1784-1789`).
- **Layout diff.** `inspect::diff` (`inspect.rs:214`) matches two frames by `NodeId` and finds reorders with its
  own LIS (`increasing_run`, `:330`). It is the live path behind `diff` and `FrameReport::diff`.
- **Identity.** `NodeId` is slot | generation | domain (`geometry.rs:146-159`). It is minted at layout, where
  retained nodes are built (ADR-0026 "As built (K4e)"). The commit that mounts a row knows the instance `Id`
  (slot + generation, `component.rs:871`), the row's key and its occurrence. It does not know the row's `NodeId`s
  yet.
- **structure_pending** (`reactive/runtime.rs:528`, `:2459`) is one runtime-wide count. Failure class 16 already
  names it as a shared flag.

## Peers

React and Solid are not vendored in `references/`, so nothing about them is cited here. The peers below are those
present: Vue (classic and Vapor, which also runs once), Flutter, and Dioxus. Dioxus has an independent renderer
oracle, which is the referee pattern needed here. Leptos stands in for Solid's reactive family.

### Vue: component events and onTrack/onTrigger

- **Events.** `component:added`, `component:updated` and `component:removed` carry `(app, uid, parent uid,
  instance)` (`vuejs/packages/runtime-core/src/devtools.ts:13-22`, `:126-140`). The id is `uid`, a counter that
  is never reused (`component.ts:612`, `:629`). They are emitted at mount (`renderer.ts:1501`), after an update
  (`:1636`) and at unmount (`:2451`). Vapor emits the same events (`vue-minor/packages/runtime-vapor/src/component.ts:1775`,
  `:1930`).
- **No move event.** `move` (`renderer.ts:2097-2160`) relocates DOM and emits nothing. A keyed reorder looks to
  devtools like "nothing happened" plus a parent update. Rows of a Vapor `createFor` that are not components emit
  no lifecycle event at all.
- **KeepAlive reports deactivate and activate as "added".** Both `activate` and `deactivate` call
  `devtoolsComponentAdded` (`runtime-core/src/components/KeepAlive.ts:166`, `:199`; Vapor `KeepAlive.ts:715`,
  `:746`). There is no event for "frozen but kept" (our leave) or "the same instance back" (our revive), so the
  devtools must infer them.
- **Unbounded buffer, bug #4738.** Events emitted before a devtools hook connects go into a module-level array
  (`devtools.ts:40`, `:44-50`). Its fix is a 3-second timer that drops the buffer if no hook arrived
  (`:73-80`, "keeping the buffer will cause memory leaks (#4738)"). The timer then stalled test runners and had to
  be skipped outside browsers (#4815, `:58-71`). Memory is bounded by wall-clock time, not by size.
- **Mount then remove before connect.** `cleanupBuffer` drops an "added" that is still buffered when its component
  is removed (`devtools.ts:113-121`). Devtools never sees a component that lived only inside the buffer.
- **The reason is taken at notify time and is first-writer.** `Dep.notify` calls `onTrigger` for each subscriber
  that is not yet `NOTIFIED` (`reactivity/src/dep.ts:173-190`). A second write in the same batch that reaches an
  already-notified effect is not reported. Through a computed, the computed's own `dep.notify()` is called with no
  debug info (`dep.ts:193-199`), so the downstream render effect's event has no target or key.
- **Whether the effect then runs is decided later**, by comparing versions per dependency link (`isDirty`,
  `reactivity/src/effect.ts:353-364`; `runIfDirty`, `:219-221`). Version comparison is the correct test for
  "what changed". Vue uses it to decide whether to run but does not report it. The reason it does report can name
  a write that changed nothing (a computed that recomputed to the same value) while the write that mattered goes
  unreported.
- **Per-effect hooks are anonymous.** The render effect's `onTrigger` is the instance's `rtg` hooks
  (`runtime-core/src/renderer.ts:1660-1666`; Vapor `renderEffect.ts:64-71`). In Vapor, one component holds many
  render effects (one per dynamic binding), and the event does not say which binding or property it was. Effects
  made with `noLifecycle` get no hook at all.
- Tests: `apiLifecycle.spec.ts:340` (`onRenderTriggered`), `computed.spec.ts:266`, `:941` (`debug: onTrigger`).
  None covers a batch of two writes, a computed that did not change, or a keyed move.

### Flutter: rebuild stats and keyed retake

- **Counts per creation location, not per element.** `debugOnRebuildDirtyWidget` (`widgets/framework.dart:5544`)
  feeds `_ElementLocationStatsTracker.add` (`widget_inspector.dart:2579`, `:2695-2737`). The tracker keeps one
  `_LocationCount` per source location, in a list indexed by location id (`:2681-2690`). It resets only the active
  entries each frame and allocates nothing after warm-up (`:2739-2751`). Its comment explains why: stable memory
  over peak memory, "to avoid the false impression that the user's app is leaking memory each frame"
  (`:2664-2674`). Memory is bounded by the number of call sites in the code, never by the number of elements.
- **It posts once per frame.** `_onFrameEnd` posts `Flutter.RebuiltWidgets` (`widget_inspector.dart:2542-2553`),
  and `exportToJson` resets the counts as it exports (`:2754-2806`).
- **No reason.** The callback gets `(element, builtOnce)`. "Why" exists only as a stack-trace dump at
  `scheduleBuildFor` (`debugPrintScheduleBuildForStacks`, `debug.dart:103`), which is unbounded and not
  structured.
- **Move or unmount is decided at frame end.** A keyed child taken out of its parent goes to `_inactiveElements`
  (`framework.dart:4668-4677`). It can be retaken under a new parent in the same frame (`:4525-4535`, "Attempting
  to take $element from …"). Only `finalizeTree` unmounts what was not retaken (`:3374-3379`, `_unmountAll` at
  `:2145`). Until frame end, an event stream that reported "deactivated" would be wrong. Flutter logs these only
  for `GlobalKey`s (`debugPrintGlobalKeyedWidgetLifecycle`, `debug.dart:109`).

### Dioxus: the edit stream and its oracle

- **The edit stream is the structure log.** `Mutation` (`dioxus/packages/vdom/src/mutations.rs:333-`) has
  `CreateElement`, `AppendChildren`, `InsertAfter`, `InsertBefore`, `ReplaceWith` and others, but no move: a keyed
  move is an insert of an existing id (`PushId` + `InsertBefore`). Whether an insert is a mount or a move depends
  on whether the id was already present.
- **The oracle is the independent referee.** `RendererOracle` (`packages/oracle/src/renderer.rs`) applies the
  stream to its own model and counts `EditSummary { loads, create_texts, removes, replaces, inserts, … }`
  (`:299-322`). `vdom_snapshot.rs` compares the model with the vdom's own snapshot. Keyed tests assert
  `assert_move_only` = no loads, removes or replaces (`vdom/tests/diff_keyed_list.rs:636-640`, used by
  `keyed_diffing_out_of_order`, `:14-35`). This proves "nothing was mounted" but not which rows moved, nor that the
  number of moves is minimal.

### Leptos: source labels

- Signals record their creation site, `defined_at: &'static Location` from `#[track_caller]`
  (`leptos/reactive_graph/src/signal/arc_rw.rs:98`, `:154-158`). A reason without a label can still be named by
  where it was made. Leptos has no lifecycle event stream to compare.

## Where peers break

| Failure | Peer evidence | Our exposure |
|---|---|---|
| A keyed move is lost or looks like nothing | Vue `move` emits nothing (`renderer.ts:2097`); Dioxus has no move mutation (`mutations.rs:333`) | ADR-0026 promises "0 mounts, 0 unmounts" on a reorder. Devtools must show the moves |
| Freeze/revive shown as add | Vue KeepAlive calls `added` on both (`KeepAlive.ts:166`, `:199`) | Leave and revive (K4d) are their own states |
| Move vs unmount decided too early | Flutter retakes from `_inactiveElements` before `finalizeTree` (`framework.dart:4525`, `:3374`) | Within one frame, the flush loop and layout passes can unmount and remount (`LAYOUT_PASSES`). A row's `NodeId`s are known only after layout |
| Unbounded log | Vue #4738 buffer (`devtools.ts:40`, `:75`) | Millions of rows; a windowed list scrolling mounts and unmounts each frame |
| Reason names the wrong source | Vue `onTrigger` is first-writer at notify time (`dep.ts:181`), not the dependency whose version changed (`effect.ts:353`) | Same today: `woken_by` is the first writer (`runtime.rs:1550`). `propagate` does not notify an already PENDING/DIRTY node again (`:1472-1473`) |
| Reason with no target through a computed | `dep.notify()` with no debug info (`dep.ts:198`) | `woken_by` is the root writer. Neither tells which dependency the binding read changed |
| Events from a world that is not live | No peer has a check or fork | A cold check runs every binding and mounts rows for keys the live tree lacks (ADR-0026 "What a cold frame runs") |
| One buffer for several apps | Vue's `buffer` is module-wide (`devtools.ts:40`); events carry the `app` to filter | `RENDERED`, `BINDINGS`, the trace and the duplicate keys are per thread and drained by whichever pipeline draws next (`app.rs:1198-1214`) |

## Rules adopted

1. **The subject of an event is the identity that survives a move.** Prior art: Vue's never-reused `uid`,
   Flutter's element. A row or branch event names (a) its control node's call site and kind (`each`, `show`,
   `dynamic_view`; the `&'static Location` the duplicate-key report already uses), (b) its key as `Debug` prints
   it and its occurrence, (c) its mount scope (instance `Id`, slot + generation), and (d) the `NodeId`s of its root
   nodes, filled in at frame end once layout has minted them. A node-level event names a `NodeId`. Since the
   generation is part of the id, a stale id can never name a replacement (class 8). `@PATH` is derived when the
   event is printed, only for nodes still in the frame (ADR-0026: paths are not stored).
2. **Move vs unmount + mount: identity decides, at frame end.** If a row keeps its (key, occurrence) identity in
   its control node, it is the same instance and the same `NodeId`s. A position change is then a `move { from, to }`
   with indexes among present rows, the `index()` the row signal holds. The commit reports as moves exactly the
   rows it moves, off the LIS (`control.rs:930-940`). A different owning instance at the same key is unmount +
   mount (ADR-0026 K4e: "a change of owning instance at one place is a new node"). A row that leaves with an exit
   is `leave`. When its exit ends it is `unmount`. If its key comes back first, it is `revive`, not mount (unlike
   Vue's KeepAlive). Events are buffered during the frame and published when the frame commits, as Flutter's
   `finalizeTree` finalizes. A mount and unmount of the same scope inside one frame are both kept, in order
   (Vue's `cleanupBuffer` hides them; we keep them because a referee and a replay need every step). A view that
   panicked has no mount event, because its row never existed (`mount_row` tears it down, `control.rs:1336-1347`).
3. **Hide and show are not unmount and mount.** ADR-0026 K4e retains a hidden node offstage with its id, so the
   stream says `hide`/`show` (node-level) or nothing. It never reports an unmount for a hide. This is an open
   question on vocabulary (below).
4. **The reason is the dependency whose value changed, found when the binding runs.** This is Vue's `isDirty`
   rule (`effect.ts:353-364`), not its `onTrigger` (`dep.ts:181`). The reason is the first dependency in the
   binding's read order whose check reports a change. The check walk (`check_dirty`, `runtime.rs:2186`) already
   visits dependencies in that order. Through a computed, the chain goes down to the signal written: `p → c` (the
   signal `p` changed the computed `c` that the binding read). Each signal is printed by label, else by
   `signal#id` plus its creation site (Leptos's `defined_at`). Kinds besides a signal: `mount` (first run), `source`
   (an interaction flag `hover`/`press`/`focus` of a handle, `value/source.rs:1-30`), `group` (a `Group` hub),
   `closure` (the legacy path passed a different closure, `binding.rs:95-99`), `input` (the `E` input changed),
   `revealed` (first resolve after the node was shown again; ADR-0026: "shown again it lays out afresh"). Each
   binding event also names the node (`NodeId`), the phase, and the property as the setter's call site.
5. **Events belong to an owner.** They are kept per root, in the root's own state (`ROOTS`, `component.rs:1622`,
   `[Fork(log)]`), and drained by that root's pipeline. They are not kept per thread. This is what failure class 16
   requires, and it also covers the trace and duplicate-key drains, which are recorded as an issue and not fixed
   on the side.
6. **No world but the live one emits.** Events go to state that a fork or check rolls back or drops (`[Fresh]` or
   `[Fork(log)]`). A cold-domain `NodeId` in the live stream is a referee failure.

## Gaps for this project's goals

No peer has these, so we design them:

- **Deterministic replay.** Vue's stream carries live object references. Flutter posts timestamps. Ours carries
  no address, time or hash order. Order comes from the commit (parent first, list order) and from the teardown
  order (ADR-0026 "Sibling order": last placed first). The same seeded script run twice therefore gives the same
  stream byte for byte, so the stream can be part of what a replay asserts.
- **The cold check and forks.** A check runs every binding with empty cells and runs the bodies of rows the live
  tree lacks. None of that may appear as live events or reasons. A fork (ADR-0028, and ADR-0030's trial later)
  must leave the live stream and counters as they were: ADR-0028 "Counters" (`docs/adr/0028…md:1072`).
- **An independent referee for the stream.** Dioxus's oracle proves "no creates or removes" but not which rows
  moved. Ours replays the stream onto a model of the previous committed frame's retained identity tree and checks
  that the result is the next frame's. It also checks that the move count is minimal: kept rows minus the length
  of their longest increasing run, computed by the referee's own patience sort. A broken commit, a lost event or a
  wrong move set all fail.
- **Millions of rows.** Vue's buffer and Flutter's posted JSON grow with activity. Ours stays bounded per frame
  and per log (below), and keeps exact counts when detail is dropped.
- **A reason checked by an oracle.** Peers test `onTrigger` on one write. Ours is checked against a
  recompute-everything model over seeded batches (test plan, class 11).

## Bounded memory

- **Off costs one branch.** Event recording is on only while a devtools session or an attached window has the
  trace on (`app.rs:265`, as `start_trace` is today). Off, each site tests one flag and allocates nothing. The
  existing allocation test pattern (`a_commit_allocates_nothing_per_unchanged_row`, `control/tests.rs:516`) is
  repeated with events off.
- **A cap per frame per root.** Up to `EVENTS_PER_FRAME` events in detail (proposed 1,024, a number for the
  performance lead to set). Past the cap only counters grow, and the report says "… N more". Counters are exact
  per kind whatever the cap: mounts, unmounts, moves, leaves, revives, binding runs by phase and reason kind,
  child slots changed, parents updated, siblings visited. These are what `FrameReport` carries in place of
  `rendered` (ADR-0026).
- **Drained every frame** into the `FrameReport`. The buffer keeps its capacity and allocates nothing in steady
  state. The `FrameLog` keeps `LOG_FRAMES` = 120 reports (`devtools.rs:42`), so at most 120 × the cap events are
  held, and `held_bytes` (`devtools.rs:251`) counts them for `memory`.
- **"Why does this keep binding" is aggregated per call site, not per node.** As in Flutter's
  `_ElementLocationStatsTracker`, there is one counter per (setter call site, reason kind), indexed by a dense site
  id, with active entries reset per frame. It is bounded by the code, not by the rows, so a million-row list costs
  the same as ten rows.
- **No per-node history map.** "Why did node X mount" is answered by scanning the 120 logged frames for the id.
  This is O(log), done on demand, never per frame.
- **Key text is made once per event, under the gate.** `K: Debug` is user code (class 2). It runs only for events
  kept in detail, under `engine::attempt`. A panicking `Debug` prints `<key: Debug panicked>`, and the commit is
  not affected.

## Evidence that would change this

- If the frame-end join of a row to its `NodeId`s costs more than budget at 10M source rows (K4c's
  windowed-list counts), emit row events with the instance `Id` only and resolve `NodeId`s when the event is
  printed.
- If the run-time reason walk shows up in the bench with events on, record the reason only for detail events and
  count the kind alone past the cap.
- If K5's commit log (Inserted/Removed/Moved, plan wave 3) lands first, the live stream should be that log, and
  this design's events become a view of it.

## Open questions for the architect

1. **Event subject.** Should it be the mount scope (instance `Id`) with root `NodeId`s joined at frame end (this
   note), or `NodeId`s only? Until K8, rows are instances and nodes are minted later at layout. A row can have
   zero or several root nodes.
2. **Hide/show in the vocabulary.** ADR-0026 lists mount, unmount, move, leave, revive, duplicate key and binding
   run. Hidden nodes keep their ids, so a frame-diff referee needs hide/show (or must read offstage children) so
   that it does not call a hide an unmount. Add `hide`/`show` events?
3. **Where the buffer lives.** Per root in `RootState` (`[Fork(log)]`, rolled back) or per pipeline? Moving
   `RENDERED`, `BINDINGS`, the trace and the duplicate keys off the thread-wide drain is the same class-16 fix. Is
   it K4f's, or a separate issue for the owner of `app.rs`?
4. **The reason walk.** Recording "the first dependency whose check reported a change" needs a hook in
   `check_dirty` (`reactive/runtime.rs:2186`). This touches the reactive core (ADR-0012) on the hot path, behind
   the trace flag. Does that need an ADR-0012 amendment, or does an "As built" note in ADR-0026 suffice?
5. **structure_pending.** K4d kept it for K4f. A devtools fact "commit still pending at frame end (stranded)"
   must be per control node, not the runtime-wide count, to stay clear of class 16. Should K4f read the control
   node's own PENDING flag instead and leave the runtime count to the gate?
6. **The detail cap** (1,024 proposed) and whether events are recorded in release builds when attached. ADR-0010
   attaches in any build. This is a performance-lead budget question.
