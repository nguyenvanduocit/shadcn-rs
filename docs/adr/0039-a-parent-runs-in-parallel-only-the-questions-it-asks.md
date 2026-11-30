# 0039. A parent runs in parallel only the questions it asks

Status: accepted 2026-11-30 (architect, L2 r4, D091). Supersedes ADR-0014's "Parallel layout is speculative, by
subtree" bullet; extends ADR-0027's typed-parent rule (`View::batch`) to every container. Being built in L2 r4.

## Context

ADR-0014 made layout parallel by guessing: when child `i` misses its cache, `View::speculate` puts the same input to
its siblings of the same display and position, as pool jobs, so that the parent's next questions are cache hits.
The guess is right only when siblings are asked the same question. L2 round 1 found it quadratic under a typed
parent, and round 2 turned it off there: a typed parent batches exactly the questions it is about to ask
(`View::batch`). L2 round 3 found the same class one level up. A CSS flex row of 16 typed rows, each holding 8 fixed
leaves of widths 1..16, measured its first child 2 times sequentially and 17 times in parallel (33 with 32 children).
Each sibling's miss sends that sibling's question to all the others.

The shape does not depend on typed nodes. A CSS flex row asks each item its height at that item's own hypothetical
main size, and a grid asks each cell at its own column width. Those questions differ per sibling, so each sibling
is asked up to `n` questions that its parent never puts. Each guessed answer also takes one of the 16 probe slots
(ADR-0014, "Cache") from a real answer.

## Measurements (2026-11-30, 10 cores, load 6-14 from a workspace test run beside it)

`GUI_LAYOUT_THREADS=1` (schedule not parallel) against the default pool of 7 threads. The release stress binary
was built 2026-11-29; it has the CSS `speculate` path as it is today.

| Workload | 1 thread | pool | Note |
| --- | --- | --- | --- |
| `layout_bench` cold, 5 000-row table, 60 003 nodes (current tree) | median 28.9 ms, CPU 28.9 ms, 515.9M instr | median 11.8 ms, CPU 65.1 ms, 536.4M instr | the same 170 007 misses: every row is asked the same question, so the guess is exact |
| stress `random` (3 000 nodes, 20 edited per step), drawing-frame CPU p50 | 23.8-26.3 ms, user 0.15-0.17 s | 188.6-190.0 ms, user 0.94-0.96 s | siblings are asked different questions: 7.7x slower, 6x the CPU |
| stress `table`, drawing-frame CPU p50 | 64.3-68.4 ms | 66.1-71.0 ms | no gain |
| stress `dashboard`, drawing-frame CPU p50 | 0.65-0.99 ms | 0.80-0.87 ms | no gain |

So the guess pays only where it is not a guess (the 2.5x on the table, which ADR-0014's 15 ms target for 60k nodes
needs). Where siblings differ it loses 7.7x. On the L2 repro it breaks ADR-0027's per-node bound.

## Decision

1. **The only parallel mechanism is a parent batch of the exact questions its algorithm is about to ask**
   (`View::batch`): each child gets its own input, at most once, and only when the parent would ask it next. The
   threshold is the existing one (at least two children and 128 nodes, `BATCH_NODES`). `View::speculate` is deleted.
2. **Batch points are added where the inputs are known before the loop.** This follows Servo, which parallelises
   only loops whose inputs are known: `references/servo/components/layout/flexbox/layout.rs:1245-1259` (item
   layouts after the main sizes are resolved), `table/layout.rs:1142-1160` (cells after the columns are sized), and
   `flow/mod.rs:887-899` (block children, only where no float crosses them).
   For us the points are:
   - `row.rs` and `stack.rs` (single-line flex): the flex-base-size probes and the final item layouts;
   - `grid.rs`: the cell probes at the column widths and the final cell layouts;
   - `flex.rs`: the same two loops.
   `block.rs` and `inline.rs` stay sequential until a measured workload needs them (floats and margin collapsing
   make their later inputs depend on earlier answers).
3. **Invariant, owned by `engine/mod.rs` (`View::batch`): work does not depend on the schedule.** For every node,
   the questions that ran (`Passes`: keys, run counts, layouts, probes) and `Stats::misses` are identical under the
   four schedules `{parallel, reverse} x {false, true}`. Boxes were already bit-identical across schedules
   (ADR-0014); this makes the work bit-identical too, so ADR-0027's per-node gate holds on every schedule by
   construction.
4. **Performance does not regress.** On the same build, on a machine whose 1-minute load is below the core count:
   - `layout_bench` cold on the pool is no slower than 11.8 ms beyond noise, with misses unchanged;
   - no stress scene is slower on the pool than on one thread (`random` is 189 ms against 24 ms today);
   - `bench.sh --prev` shows 0 SLOWER.
   performance-dx-lead owns the exact margins (D080 family).

## Amended (L2 r4, D098): parallel planning

Measured on `layout_bench` cold, 5 000 rows (`docs/m10/runs/L2/r4-g1-breakdown.log`). Before the batch, the stack
column resolves each item's style and works out its probes on the main thread. That takes 0.9-1.0 ms serial and
raised the main thread's serial share from 16% to 26%, which blocks G1(c) (D096, D097). Rule 1 now reads: **layout
runs in parallel only through `View::batch`. Beside it, a container may plan in parallel: a pure step that
computes, per child, the item data and the exact questions the container will put next.** Nothing is guessed, so
the rule's reason (no speculative questions) holds. The constraints:

1. **Pure, per child.** `NodeStyle::plan_jobs`, crate-private, sits beside `run_jobs`. By default it runs in
   sequence (a style that may not leave its thread: `taffy::Style` holds `calc()` pointers). `BoxStyle` overrides it
   with the layout pool. A job reads only its child's `S` (through `view()`, `reads_parent()`, `baseline()`, Taffy
   style accessors and `S::calc`) and its `NodeCache::generation()`, plus the container's shared read-only constants
   and available space. It writes only its own item slot and plan slot. It runs no layout or measure, takes no
   measuring context, mutates no node, and touches no thread-local. Writes that happen today in the same loop, such
   as `child.tight = false` for a reused probed item, move to the sequential pass after the batch.
2. **What crosses threads.** A job gets disjoint `&mut` chunks of `children` (which needs `Node: Send`, the bound
   `parallel` already relies on), `entry.items` and the plan scratch. It does not get a shared `&Node`, because
   `L: Measure` is `Send`, not `Sync`. A shared `&S` is allowed only under an `S: Sync` bound on the override.
3. **Same outcome on every schedule.** The result (taken or not, the plan, the item fields) does not depend on
   chunking or order. A child the container does not take makes the call return `false` on every schedule, as the
   sequential loop does. No field that a later fill or the gate reads as valid is written in planning:
   `item.generation` is written only after asking, in turn, as today. A panic in a job propagates to the caller as
   it would in sequence.
4. **Where it runs.** It runs in parallel only where `View::parallel()` holds, under the same "here" rule as
   `parallel` (inline on a pool thread and in a cold frame), and only above an item-count threshold, in chunks.
   performance-dx-lead sets the threshold and chunk size. Stack fill comes first. Row, flex and grid base planning
   get it only where a measurement shows it pays. Sequential schedules are unchanged. The plan scratch is reused
   and allocates nothing per frame. Nothing reaches `primitives`, `shadcn` or author APIs.
5. **Signal reads.** None are made, on any thread. The reactive runtime is thread-local
   (`reactive/runtime.rs:566`). Style bindings resolve on the main thread, under each node's own trackers, before
   layout runs (`layout/binding.rs:103`, `:337-344`, `:538-542`). They replay their values into a plain `BoxStyle`
   that holds no signal, `Rc` or cell. So reading a style during layout is a plain field read, and it records
   nothing on the main thread either. A read on a pool thread would land in that thread's own runtime and be lost,
   so planning, like the layout jobs already on the pool (ADR-0014), must keep reading only resolved values. This
   is enforced by: a compile-time `Send + Sync` assertion on `BoxStyle`; the plan job's signature, which has no
   context, closure or leaf; and the G4 four-schedule invariance with `GUI_COLD_CHECK=1`, which shows any missed
   read as a stale box. If a style ever carries a reactive value read during layout, this amendment is void for
   that style and its `plan_jobs` must stay sequential.
6. **Invariant and owner.** It is still rule 3: per-node `Passes` and `Stats::misses` are identical under the four
   schedules, owned by `engine/mod.rs`. Planning adds no question, so the G4 test covers it unchanged. A test also
   checks that the planned item and plan slots equal the sequential ones on the 5 000-row fixture.

Revisit: if planning still misses G1(c) at x1.10, route B (D097) goes to the architect. Also revisit if lock
traffic from `S::calc` (the global `calc` table, `engine/calc.rs:26`) shows up in a pool profile.

As built (L2 r4): `NodeStyle::plan_jobs` with a `PlanChunk` (`engine/mod.rs`), sequential by default, `BoxStyle`
on the pool through `plan_parallel` (`layout/boxstyle.rs`, with a compile-time `Send + Sync` assertion). The stack
column (`engine/stack.rs`, `fill` and `plan`) plans every item into its probe scratch, in one chunk, or on the pool
where a batch runs, the entry is blank (new or resized) and it holds at least `PLAN_ITEMS` (256) items, in chunks of
at least `PLAN_CHUNK` (64), about four per pool thread. `child.tight = false` for a reused probed item moved to the
pass after the batch. The test `a_blank_column_plans_on_the_pool_what_it_plans_in_sequence` (`engine/stack/tests.rs`)
checks the planned items, probes and misses against the sequential and reversed schedules. It fails on a variant
whose pool skips its last chunk. The G4 generator runs `taffy::Style`, which plans in sequence, so this test is what
covers the pool path.

## Alternatives

- **`speculate()` skips typed nodes** (or any subtree holding one). Rejected. It leaves the quadratic CSS shape and
  the 7.7x loss on `random`. A CSS sibling that is guessed at still passes the guessed question down to its typed
  children, so the subtree version is also needed. It also gives up parallelism for typed rows under a CSS column,
  which is the shadcn table after the M12 port.
- **Speculation only to siblings whose `asked()` input would be equal.** Rejected: the child cannot know which
  question its parent will put to a sibling. That is still a guess, and it holds only for uniform siblings.
- **Keep speculation and widen the gate.** Rejected by ADR-0027 ("A wider cap is not the fix").

## Revisit when

- A workload shows a loop whose inputs depend on earlier answers (block with floats, inline) and that loop is above
  budget on one thread. That loop may then get a structured batch of its own, never a guess.
- The pool's per-job cost (text system per thread, ADR-0014) makes exact batches lose to one thread on a scene. In
  that case the threshold changes, not the mechanism.
