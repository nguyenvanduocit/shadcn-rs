# ANNOUNCE round 1

D160 is implemented in `gui::access`. Each pipeline owns its speech queue. The access module resolves the entered window through a weak index and appends two visually absent AccessKit logs to the window. Each reader retains its own last-sent child IDs and revisions. A same-text repeat gets a fresh ID. A surviving child keeps its ID when another child leaves.

The handle withdraws through `engine::Ends`. A scope registers one cleanup per window in which it announces. A seven-second `gui::clock` timer withdraws the message even if its owner freezes. An early withdrawal removes the message immediately and retires its timer on idle, outside any clock borrow held by user teardown. See [the research note](../research-2026-12-01-announce.md) for the timeout choice and adapter behavior.

| Failure class or workload | Executed evidence |
|---|---|
| 1, 2, 3, 19 — panic, re-entry, disposal, late write | `announcement_text_conversion_can_dispose_or_unwind_before_publication` disposes the running owner from text conversion and then injects a conversion panic. The next valid call reaches the tree. `announcement_lifetime_and_window_isolation` relabels a withdrawn handle. |
| 4, 8, 9, 11 — ordering, identity, later edits, independent referee | `announcement_generator_replays_order_drop_and_timeout` applies each delta to an AccessKit consumer tree and compares both regions' children against a separately maintained ordered list. |
| 12, 13 — forks, steady-frame cost | `announcement_during_handler_and_fork_costs_no_view_nodes` announces inside a click handler, then inside a fork. Only the handler message is visible. Reactive arena slots, live nodes, layout nodes and retained paint chunks stay level. |
| 16, 23 — window ownership and replay | Two simultaneously open windows independently issue the same first ID. `announcement_replay_preserves_ids_deltas_and_exact_deadlines` runs a fresh scenario twice, checks duplicate text has fresh IDs, and checks adjacent nanosecond expiry boundaries. |
| Burst 30 and idle | `announcement_burst_requests_one_frame_and_withdrawal_leaves_idle` checks one redraw request for 30 calls, followed by idle. Dropping the handles causes one withdrawal redraw and clears the timer deadline. |

The initial inert API produced no speech and no regions. The first fork fixture also hit the engine's prohibition on opening a check inside user code. Its corrected version opens the fork before entering the window. Reversing just the published region child list made the seeded referee fail at seed 0, step 2. AccessKit held `[item 2, item 0]` where the model expected `[item 0, item 2]`. Restoring insertion order passed.

The remaining catalogue classes cover user-defined comparison laws (5), other setter mechanisms (6), nesting or visibility of view nodes (7, 10), lint coverage (14), user callback admission (15), process-wide resources (17), component migration and captured reads (18, 27), incident detection (20), per-key caps (21), thread joins (22), tooling target selection (24), contention budgets (25) and competing judgement paths (26). This change uses the existing clock, owner and world-routing contracts.

Local verification passed all 60 access unit tests, all six announcement tests both plain and with `GUI_COLD_CHECK=1`, and `tools/check.sh` (workspace build, format, Clippy, bans and scoreboard). Tests observe the AccessKit consumer output. Actual speech on a physical screen reader and the toaster allocation benchmark are outside this round's measurements.

**Round 1 failed Codex review.** Its separate public-API repro found two IMPORTANT gaps. A callback that disposes its scope before calling `announce` can still publish an ownerless message. Eight polite additions in one update reached the adapter callback in order 4, 2, 6, 7, 0, 1, 5, 3. Both fixes need regression coverage at these boundaries. [Codex review](announce-r1-codex.md)

## Round 2

The library tests reproduced both IMPORTANT findings before the fixes. The dispose-then-announce test found `late` in the tree. The callback recorder received an eight-message burst in order 1, 2, 0, 4, 5, 6, 3, 7. A separate test observed an extra update after a published handle was relabelled. The process-state audit rejected the shared `WINDOWS` index.

The reactive runtime now distinguishes a callback under a dead owner from genuinely ownerless code. A late label leaves published speech intact and emits a debug diagnostic. The pipeline owns the queue, and its existing per-world window record provides the weak link used during callbacks. The D147 table classifies the pipeline field and both weak references.

The adapter installs both empty Log regions on connection. Each subsequent delta admits at most one speech child globally. The UI thread drains pending deltas between frames, keeping the adapter's current focus. The burst test checks that none of these extra deltas visits a frame node. Full tree inspection still reports all currently live messages. Each connection has its own delivery cursor, so reconnecting can replay a message still within its seven-second lifetime.

The seeded access referee uses the retained-row page fixture and exercises insertion bursts, drops, expiry, a label, a disposed owner, an independent window and changes to the view tree. It checks the ordered labels observed in AccessKit's `node_added` callback, then inspects the resulting tree for each politeness. Each seed runs 40 steps. The round 1 reversed-child mutation failed at seed 0, step 2. The round 2 unordered-delta implementation failed the public-API callback test even though it exposed a correctly ordered tree.

The shared source audit had classified `cfg(all(test, debug_assertions))` as production. Its new predicate test failed first on that exact shape. The audit now requires at least one test-only arm for `all` and every arm for `any`, leaving negation and unknown predicates in the production scan. `cell_fields` is the only audit importing this helper.

Trybuild's `data_parts` passed plain and cold. `overlay_parts` and `typed_parts` still reject the invalid programs but compare against older compiler diagnostics. For example, rustc now lists `Bubble`, `CalendarRoot` and `CodeBlock` among the example `IntoElement` implementors. Those are component port types. ANNOUNCE adds no implementation of that trait. The coordinator owns this separate drift.

All 67 access tests, including the nine announcement tests, passed plain and cold. The generator defaults to five seeds and also passed seeds 0–31 in each mode, exercising 1,280 steps per mode. The process-state audit (15 tests), cell-field audit (three) and source-allocation audit (three) passed in each mode. The K8 setter inventory test also passed plain and cold after adding `node_ref` to its list and its closure coverage.

I regenerated and compared 60 accessibility snapshots, including three primitives snapshots reached only after an earlier assertion succeeds. All 56 primitives snapshots and all four affected GUI snapshots gained exactly the two Log regions. The two GUI dumps also count the new nodes. The 84 tests across the five shadcn accessibility and flow targets passed with their existing expectations.

With snapshot updates disabled, all 55 tests covering the 60 baselines passed plain and cold across ten targets. No pending snapshot files remain. The first workspace check picked up a temporary K8 reviewer test during formatting and lost it during Clippy. After its removal, `tools/check.sh` passed the workspace build, changed-file formatting, Clippy for all three touched crates, dependency bans and scoreboard ratchets.
