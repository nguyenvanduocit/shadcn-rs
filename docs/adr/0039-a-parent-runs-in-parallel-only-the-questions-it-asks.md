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
