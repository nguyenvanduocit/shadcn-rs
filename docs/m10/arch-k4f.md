# K4f: architect rulings on the open questions

Inputs: `docs/research-2026-11-27-k4f.md`, `docs/m10/k4f-test-plan.md`, ADR-0026 "Devtools and inspect (K4f)",
ADR-0012, ADR-0028, ADR-0010, ADR-0036. Decisions D049-D053.

## 1. Event subject: the mount scope. No NodeIds stored on row events (D049)

A row, branch or component event (`Mount`, `Unmount`, `Move`, `Leave`, `Revive`, `DuplicateKey`) names its mount
scope (instance id, slot + generation), its control node's site and kind, its key text and its occurrence. It does
**not** carry root `NodeId`s, and the live path does not join scope to nodes at frame end. Node-level events (`Bind`,
`Hide`, `Show`) name a `NodeId`.

- **Why not NodeIds only.** A row has 0..n root nodes. With 0 roots its mount is invisible, and with n roots one
  mount becomes n events. Both break ADR-0026's acceptance counts (exactly 1 mount and 1 unmount). Leave and revive
  belong to the instance, and nodes are minted only at layout, after the commit that decides them.
- **Why no live join.** The join answers nothing that ADR-0026 asks devtools for. Its only consumers are the
  referee and printing, and both can derive it. The node already records the instance whose output's root it is
  (`layout/identity.rs:39-50`, `Evidence.instance`). The referee joins from that, read-only and independently, which
  makes it a better referee. `events` and `why` resolve a scope to `@PATH`/ids when they print, for nodes still in
  the current frame. A gone scope prints as "gone since frame N", and its generation keeps it from naming a
  replacement (class 8). This also removes the research note's first cost risk (the join at 10M source rows).
- **Precondition the engineer verifies first:** the id the event stores and `Evidence.instance` (`OwnerId`) must
  be the same identity. Every root node of a run-once row must carry its row's instance. If either fails, fix it
  in that identity rule, not with a side map.
- **Revisit** if a devtools command needs the node ids of a gone row (that would mean keeping them in the log), or
  if K5's commit log lands first (then the events become a view of that log).

## 2. Hide and show are events (D050)

`Hide { node }` and `Show { node }` are emitted at layout, when the node's offstage bit flips. Only the node whose
own `display` changed emits one. Its descendants emit nothing: they are neither unmounted nor hidden on their own.
`StructureCounts` gains `hides` and `shows`. A reveal's re-run bindings report `Why::Revealed`.

- **Why.** D043 keeps hidden nodes retained with their ids, and D046 stops their motion. Something did happen, and
  it is neither unmount nor mount (no scope disposed, bindings waiting). Without the event, the replay referee
  could not tell a hide from an unmount using the stream alone, and a user could not see why a node vanished or
  why its bindings re-ran. The cost is one event per flip, under the same cap and counters.
- Leave (per scope, at commit) and hide (per node, at layout) stay distinct: different owners, different moments.
- **Revisit** if K8 turns `display` into a structural `show` (then hide/show become mount/unmount or leave/revive),
  or if a trace shows flip storms filling the cap.

## 3. Buffer per root, `[Fresh]`. K4f moves the drains it replaces; the reactive trace is a separate fix (D051)

- **Where.** Events and counts are kept per root, in a `[Fresh]` engine-local indexed by root id, beside `ROOTS`
  and not inside the `[Fork(log)]` `RootState`. A fork or check gets empty buffers and its events are dropped at
  its end. That is the class-12 guarantee by construction, with no undo log per push. The pipeline that draws the
  root drains them. The recording site finds its root through the commit's control node (structure) or through
  the root the pipeline is laying out (bindings, hide/show), never through a thread-wide "current" value.
- **Why not per pipeline.** A pipeline is not engine-local fork state, so a check inside it would need its own drop
  rule. Structure also belongs to a root's tree, not to a window.
- **Ownership of the existing drains (issue 60).** K4f owns those its events replace. `RENDERED` is removed (the
  render counter goes). `BINDINGS` becomes the per-root binding counts, and `DUPLICATES` becomes the per-root
  `DuplicateKey` event. **The reactive trace (`reactive::take_trace`) is not K4f's.** Deciding which window a write
  belongs to is a reactive-core rule (signals can be shared across windows, so the attribution is by the writing
  turn's owner, ADR-0034/0036). It needs its own decision and should not grow K4f. Issue 60 is narrowed to the
  trace.
- **Revisit** if one root is ever drawn by two pipelines, or if a window has several roots whose reports must be
  merged in order.

## 4. The reason hook: an "As built" entry in ADR-0012, not ADR-0026 and not a new ADR (D052)

The hook observes. It changes no ADR-0012 invariant: flags, propagation, order, equality and the borrow rule all
stay as they are. So it is an As-built note in the ADR that owns `runtime.rs` (ADR-0012), cross-referenced from
ADR-0026's K4f section. A change in how propagation works would need a new ADR. This does not. Its contract:

- **Two observe-only sites.**
  - (a) `check_dirty` (`runtime.rs:2186`): when `dirty` first becomes true, it records the depth-0 link's dep (the
    binding's direct dependency) and the dep at the current depth (the source at the bottom of the descent).
  - (b) `shallow_propagate`: when it marks a sub DIRTY, it records the computed that changed. A later check of
    that sub stops at `Step::Dirty` (`:2214`) and has no walk to read.
- **Reason shape.** `Why::Signal { dep, source }` is two ids, not a chain: `source -> dep` prints as `p -> c`.
  There is no allocation and no per-node field beyond the existing `woken_by` word. The runtime keeps one slot for
  the check result, which the binding's mark reads right after the check.
- **Gated by a runtime flag** inside the `with` borrow the walk already holds, so there is no extra TLS access. It
  is compiled in release, because ADR-0010 attaches in any build. When off, it costs one predictable branch, and
  only on the path where a change was found.
- **Contract.** The reason is a dependency whose value changed in this batch: Vue's `isDirty` rule, not its
  `onTrigger`. On the check path it is the first such dependency in read order. On the shallow-propagate path it is
  the computed that dirtied the sub.
- **Legacy.** The legacy render `Why` and `woken_by` (first writer) are left as they are, and K8 deletes them.
- **Hot path: consult performance-dx-lead.** Before and after numbers for the `propagate` bench and
  `tests/reactive_alloc.rs` with the flag on and off. The seeded oracle (ADR-0012, 10 000 graphs) must pass
  unchanged.
- **Revisit** (new ADR) if recording needs to change propagation (re-notify PENDING nodes, per-link versions), or
  if the bench shows the branch above the instruction tolerance.

## 5. Stranded commit: per control node, from its own PENDING bit (D053)

Devtools names a stranded commit by its control node's site and scope, read from that scope's `PENDING` bit
(`runtime.rs:1197-1243`). The root's resolve finds them at frame end. `structure_pending` is used only as the O(1)
"is anything pending" guard before that walk, never for attribution. The runtime-wide count stays the gate's
(ADR-0036) fast path.

- **Why.** Reporting from the runtime count is class 16 again: root B's pending commit would mark root A's report.
  The bit is the owner's own state, and the walk runs only while something is pending and tracing is on.
- **Revisit** if a trace shows that walk at the flush cap, or if K8 makes the control node a layout node that can
  carry the bit itself.

## Q6 and D048 (performance-dx-lead's call)

None of the rulings depend on the cap values, and D048(b), recording in release builds, is what D052 assumes.
Because of D049 and D052, three of D048's DX and gate items change shape without loosening any budget:

- `EventRef::roots() -> &[NodeId]` is dropped for row events. The gate "NodeId join visits <= events recorded"
  becomes vacuous, because there is no live join.
- `Why::Signal(&[SignalId])`, chain <= 8, becomes `Why::Signal { dep, source }`: two ids, within the 48-byte
  `Event`.
- "check_dirty records only on the dirty exit" stands. The second site, `shallow_propagate`, records only when it
  marks a sub DIRTY and the flag is on. Performance-dx-lead should confirm that this site fits the same gate.

## Test plan changes (`docs/m10/k4f-test-plan.md`)

1. **Planned API.** Row events carry scope, site, kind, key and occurrence, with no `NodeId`s. Add `Hide`/`Show`.
   `Why::Signal(chain)` becomes `Why::Signal { dep, source }`.
2. **Class 8 `a_keyed_reorder_is_moves_only_with_kept_ids`.** Assert that the scopes are kept and that each moved
   row's root `NodeId`s are equal in N-1 and N, using the referee's own join through `Evidence.instance`.
3. **Referee.** It derives the scope-to-nodes join itself (read-only, from the frame). Replace the broken variant
   `LateJoin` with `MintOnMove`: layout mints new ids for a row the commit reports as `Move`. Replay must catch it.
   Hide/show events replace the guessing from offstage children; the read-only offstage walk stays to check that
   they are true.
4. **Class 7.** Under a hidden ancestor, descendants emit nothing (no `Unmount`, no `Hide`).
5. **Class 16 `two_windows_on_one_thread_get_their_own_events`.** Drop the assertion that B's write is absent from
   A's trace; it stays in issue 60. Keep events, binding counts and duplicate keys.
6. **Class 16 stranded.** Add the variant `StrandedFromCount` (attribution from `structure_pending`). It must fail
   the two-root test and pass when reverted.
7. **Class 11 oracle.**
   - Assert that the reason is a dependency whose value changed, with a valid pair: `source` is a signal written
     with a changed value, and `dep` is a direct dependency of the binding.
   - Require read-order-first only on the check path.
   - Add a generator shape where two bindings read one computed, so that `shallow_propagate` dirties the second.
   - The legacy-path behaviour-red sibling is documentation only; it is not turned green in K4f.
8. **Class 13 `events_off_allocate_nothing`.** Also run `tests/reactive_alloc.rs` with the reason flag on and off:
   0 allocations in both.
