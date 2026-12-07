# K4f test plan: failure classes first

Task K4f: devtools and inspect get mount/unmount/move/leave/revive events and the reason each binding ran
(ADR-0026 "Devtools and inspect (K4f)"). Research and rules: `docs/research-2026-11-27-k4f.md`. This plan lists,
for each class in `docs/failure-classes.md` that K4f touches, the test written before any code, and how it fails on
the tree as of 2026-11-27 (K4d and K4e still in flight).

"Red today" comes in two kinds:
- **behaviour**: the tree has the mechanism, the assertion fails on what it does;
- **absence**: the API does not exist yet, so the test is written against the planned API and fails to build. Each
  such test is paired, where possible, with a behaviour-red sibling on today's nearest mechanism (the render
  `Why`, the trace, `StructureStats`).

Test homes: `crates/gui/src/devtools/tests` (command snapshots), `crates/gui/src/component/control/tests.rs`
(events at commit), `crates/gui/tests/k4f_events.rs` (pipeline, two windows, check, seeded), and
`crates/gui/src/layout/events_referee/` (the referee and its seeded generator). Paths are proposals for the claim.

## Planned API the tests are written against

- `gui::devtools::Event`: `Mount`, `Unmount`, `Move { from, to }`, `Leave`, `Revive`, `DuplicateKey`,
  `Bind { node, phase, site, why }`, plus `Hide`/`Show` if the architect accepts them (research, open question 2).
  A row event carries its control node's site and kind, its key text, its occurrence, its scope (instance `Id`) and
  its root `NodeId`s.
- `Why` for a binding: `Mount | Signal(chain) | Source(flag) | Group | Closure | Input | Revealed`.
- `FrameReport::events`, `FrameReport::structure` (exact counts per kind), `FrameReport::bindings` by phase.
- Commands: `events [N] [SEL]`, `why SEL` (why it bound or mounted, from the 120 logged frames), `counters` with
  mounts/unmounts/moves/leaves/revives/bindings by phase in place of renders, and `components` listing mount
  scopes.

## Class to test table

| # | Class | Test (written first) | Asserts | Red today |
|---|---|---|---|---|
| 1 | Panic part-way | `a_view_that_panics_leaves_no_mount_event` | An `each` row whose view panics in `mount_row` (`control.rs:1311-1347`) emits no `Mount`. The next frame's stream passes the referee. Siblings' events are unchanged | absence |
| 1 | | `a_binding_that_panics_is_reported_once_and_not_again_for_unrelated_updates` | The run that panicked is `Bind { why: Signal(s), outcome: panicked }`. An unrelated write to the node's other binding emits no event for the held one (K4b's bug, seen through the stream) | absence. The behaviour half is covered by K4b's test |
| 1 | | `a_key_whose_debug_panics_prints_a_placeholder_and_commits` | `K: Debug` panics while an event's key text is made. The commit completes, the event's key reads `<key: Debug panicked>`, and the cold check passes | absence |
| 2 | Re-entry | `a_key_debug_that_writes_a_signal_or_opens_a_check_changes_nothing` | `Debug::fmt` writes a signal and calls `testing::in_check`. It runs under the gate, outside the commit's borrows: no `BorrowMutError`, and the write is refused or deferred as for any user code in a commit | absence. Today the duplicate-key `format!("{key:?}")` already runs inside the commit: a variant on a duplicate key is **behaviour**-red if the gate does not hold it |
| 2 | | `draining_events_inside_a_binding_sees_the_frame_unfinished` | A binding that calls the devtools drain (a test hook) gets nothing from the frame being built. Events are published only at commit | absence |
| 3 | Disposal mid-flight | `a_row_mounted_and_removed_within_one_frame_is_both_events_in_order` | A source written twice in one frame's flush loop (mount, then removed under `LAYOUT_PASSES`) gives `Mount` then `Unmount`, the same scope in both. The referee's replay passes | absence |
| 3 | | `an_event_id_after_its_node_went_never_names_the_replacement` | After unmount and slot reuse, `node @<old id>` and `why @<old id>` answer "gone since frame N", never the new node in the slot | absence. The `NodeId` generation exists (`geometry.rs:146`) |
| 4 | Unordered iteration | `the_event_stream_is_the_same_on_every_run` | The same seeded script (inserts, removes, moves, leaves, revives, nested ranges) run 20 times in fresh threads gives byte-equal `events` output. The order of removes is the teardown order (last placed first), not `HashMap` order (`control.rs:866-905` builds `next` and `torn_now` as hash maps) | absence |
| 5 | Laws the bound does not promise | `events_do_not_depend_on_parallel_layout` | The same scene with layout jobs forced to 0 and to the default gives equal streams. Bindings run on the UI thread; a pool job records nothing | absence |
| 6 | Repeated and mixed setters | `a_setter_given_twice_names_the_setter_that_holds` | `background(A).background(\|\| B)`: a write to B's signal reports `site` = the second call's location, and no event for A's | absence |
| 7 | Nesting and wrappers | `closing_show_each_reports_every_scope_in_teardown_order` | `show { each 0..16 }` closed gives 17 `Unmount`s: rows 15 down to 0, then the branch (ADR-0026 "Sibling order"). The same under a component root that is `show`, inside `deferred` (a layer), and below a hidden ancestor (`Hide` or nothing, never `Unmount`) | absence. The order itself is behaviour-tested by K4a |
| 8 | Identity across change | `a_keyed_reorder_is_moves_only_with_kept_ids` | Reversing 4 keyed rows gives 0 `Mount`, 0 `Unmount`, 3 `Move`. Each `Move` names the row's `NodeId` from before. An unkeyed sibling after an opening branch gets no event | absence. The counts already pass in `control/tests.rs:81-104`. The stream half is new |
| 8 | | `another_instance_at_the_same_key_is_unmount_then_mount` | `dynamic_view` replaced by another component at one key gives `Unmount` and `Mount` with new ids, never `Move`. Changing the window root's key unmounts and mounts everything | absence |
| 8 | | `a_returning_key_during_its_exit_is_revive_not_mount` | A row removed with an exit, then returned before the exit ends: `Leave` then `Revive`, the same scope and `NodeId`s, and no `Mount`. Vue reports both as "added" (`KeepAlive.ts:166`, `:199`) | absence. Counts are in `PresenceStats` (`control.rs:1700`) |
| 9 | Introduced later | `a_duplicate_key_made_by_a_later_edit_is_an_event` | A duplicate created by an in-place key edit at a fixed count emits `DuplicateKey` once, and again only after it was resolved and came back | absence. Routing; K4a holds the detection |
| 9 | | `a_reason_first_seen_after_mount_is_named` | A binding whose first run read only `a` and whose later run reads `b` (a branch inside the closure): a write to `b` after that run is reported as `b` | absence |
| 10 | State that switches off its own way back | `a_node_hidden_by_its_own_binding_reports_hide_and_its_return` | A node whose bound `display` hides it on `s == 1`: `s = 1` gives `Hide`. `s = 0` gives `Show` and a `Bind { why: Revealed }` for each binding that runs again on reveal | absence |
| 11 | Referee that shares the path | `the_event_referee_catches_each_break_and_passes_reverted` (below) | Six broken variants each fail the referee, and each passes with the break reverted | absence |
| 11 | | `the_reason_names_the_dependency_that_changed_not_the_first_writer` | `x = computed(p > 0)`, binding reads `x` then `y`. `batch { p.set(2) /* x unchanged */; y.set(1) }` must report `y`, not `p` | **behaviour**: on the legacy render path the same scene gives `Why::Signal(p)` today. `woken_by` is the first writer (`runtime.rs:1550`) and `propagate` does not notify a PENDING node again (`:1472-1473`) |
| 12 | Check or cold work touching live work | `a_cold_check_and_a_fork_emit_no_live_event` | Under `GUI_COLD_CHECK=1`, and inside `testing::in_check` with a branch the live tree lacks mounted by the check: the live stream, the structure counts and the per-site binding counters are as before. No event carries a cold-domain `NodeId` | absence. The counters half passes today: `StructureStats` is `[Fork]` (`control.rs:1784`) |
| 13 | Growth per frame and quadratic scans | `events_are_bounded_per_frame_and_counts_stay_exact` | Mount 100,000 unkeyed rows in one frame: at most the cap in detail, "… N more", exact `structure.mounts`. 10,000 frames of a windowed list scrolling: the root's buffer capacity and `FrameLog::held_bytes` reach a plateau. The per-site table does not grow with rows | absence |
| 13 | | `the_referee_is_linear_in_rows` | Referee time at 10k and 1M rows of one `each` with one move scales by ≤ 120× (n log n headroom), not quadratically | absence |
| 13 | | `events_off_allocate_nothing` | With the trace off, a commit of unchanged rows allocates 0 (`control/tests.rs:516`'s pattern), and a binding run allocates what it does today | **behaviour** once sites exist. Today: green, as the baseline |
| 15 | State gated per mechanism | `a_leaving_row_reports_no_binding_run_of_any_kind` | A leaving (frozen) row with one binding of each kind (style, text, attr, draw, a11y, interaction-flag source, signal source, group) gets a write to each dependency: 0 `Bind` events for its nodes. The stream probes every binding mechanism's gate | **behaviour** for any kind without the gate check. `Holding::held` is checked separately in `Tracked` (`binding.rs:83`) and `StyleBinding` (`:483`). Sources (`value/source.rs`) are not yet shown to check it. The K4d frozen-binding test is ignored pending K4e (`k4d-progress.txt`) |
| 16 | Shared flag across owners | `two_windows_on_one_thread_get_their_own_events` | Two `Session`s on one thread. `set` a signal of B outside a frame, then draw A: A's report has no B event, no B write in its trace and no B duplicate key. B's next frame has them | **behaviour**: the trace is drained thread-wide by whichever pipeline draws next (`app.rs:1198`), so A's `report` shows B's write today. `RENDERED`, `BINDINGS` and `DUPLICATES` are drained the same way (`app.rs:1199-1214`) |
| 16 | | `a_stranded_commit_is_reported_for_its_own_control_node` | At the cap, the pending commit is named by its control node's site. Another root's pending commit does not mark this root's report | absence. `structure_pending` is runtime-wide (`runtime.rs:528`) |

### Acceptance (command snapshots)

Snapshots run through the existing `snapshot()` normalizer (`devtools.rs:2680`):

- `counters` on the swatch and on a keyed list: the `render (bind)` column becomes
  `mount/unmount/move bind(layout/paint/a11y)`.
- `events` after a reorder, a removal with an exit, a revive, and a duplicate key.
- `why @<node>` for a node bound to a computed over a signal (`p → c`), to hover, and to a group.
- `components` listing mount scopes with what each owns.
- `report` with the structure counts line in place of `renders`.
- ADR-0026's four acceptance scenarios: tab `keep_mounted` (0 mounts), tab default (1 mount, 1 unmount), reorder
  by key (0/0, focus kept), and overlay revived while exiting (1 revive, 1 layer).

## Skipped classes

- **14 Lint holes**: K4f adds no lint and no banned call.
- **5 (in part)**: NaN items and cheap `Clone` belong to `each`'s item write (K4a decided `Eq`). Only the thread
  law applies to events (test above).

## The referee

### What it computes

`events_referee` runs once per committed frame under `GUI_COLD_CHECK=1` in debug builds, as K4e's identity
referee does from `Pipeline::lay_out`. Events are forced on while it runs. Its inputs:

1. The committed frame N−1 and N, read as the real output: each node's `NodeId`, parent `NodeId`, place among its
   siblings and layer. Offstage children come from a read-only walk of the tree's homes, written in the referee.
2. Per control node, the source listing that K4a's structural referee derives from the sources alone: (key, occ)
   in order, and the leaving ledger's (key, occ).
3. The live stream for frame N.

It asserts:

- **Replay.** Applying frame N's events in order to a model of frame N−1 (insert at place, remove, relocate,
  mark or unmark leaving, hide or show) gives exactly the model of frame N: the same ids, parents, child orders,
  and offstage and leaving sets. This is Dioxus's oracle pattern (`oracle/src/renderer.rs`, `vdom_snapshot.rs`),
  carried to identity.
- **Domains.** Every id in the stream is live-domain. No `Mount` names an id present in N−1, and no `Unmount`
  names an id present in N.
- **Rows.** Per control node, source keys N minus N−1, less revived keys, equals the `Mount` keys. Keys gone from
  the source equal `Unmount` ∪ `Leave`. Applying the `Move`s to the kept keys' old order gives their new order.
- **Minimal moves.** The number of `Move`s equals kept rows minus the length of their longest increasing run. The
  referee computes that length with a patience sort of its own.

It must not call `inspect::diff`, `inspect::increasing_run`, `control::longest_increasing`, any event-recording
function, or read `Rows::rows`, `Rows::merged` or the root's event buffer before it is published. A source-text
test (`include_str!` of the referee module) fails on any of those names. It cannot see aliases, so review checks
those.

### Broken variants it must catch

Each is a `Suppress` arm, as `control::suppress` already offers (`control.rs:1913-1970`), and the referee test
shows each fails and passes reverted:

| Variant | Break | Caught by |
|---|---|---|
| `DropMoveEvent` | the commit moves a row and records no `Move` | replay |
| `ReviveAsMount` | a revive is recorded as `Mount` | domains (a `Mount` of an id in N−1) |
| `HideAsUnmount` | a hide is recorded as `Unmount` | domains and replay |
| `CheckLeak` | a cold check's events are appended to the live stream | domains (cold-domain id) and rows (a key the live source lacks) |
| `IndexMoves` | every row whose index shifted is reported moved (Floem's and Leptos's rule) | minimal moves |
| `LateJoin` | a row's root `NodeId`s are joined from the previous frame | replay |

### The reason referee

This one is model-based, the recompute-everything oracle AGENTS.md asks for. A seeded generator builds a graph
in two forms: a plain Rust model (signals as values, computeds as functions) and the same graph in `gui`, with one
bound node per leaf. It writes random batches of signals. For each binding that ran, the oracle evaluates the
model's dependencies before and after the batch, in the binding's read order, and expects the first whose value
changed, expanded through computeds to the signal written. It also expects no `Bind` for a binding whose
dependencies all kept their values.

Broken variant: `FirstWriterReason` (the reason taken from `woken_by`, today's rule). The generator always
includes the `batch { p; y }` shape, a write that leaves a computed unchanged followed by one that matters, so the
variant must fail on at least one seed and pass reverted. The seed counts are recorded when it runs; none has
been run yet.

## Order of work, when the engine is free

1. Write the tests above. Record each red run in `docs/m10/k4f-r0-red.log`.
2. Build the referee and its broken variants. Prove each red.
3. Build the events and reasons. Then turn green in the table's order: 16, 12, 11, 8, 1-3, 13.
4. Bench before and after with `crates/shadcn/bench.sh` and the CI stress commands, events off and on.
