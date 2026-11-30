# LAYFIX round 1 — PASS

No IMPORTANT findings. The new generator edit reproduces issue 143 against the pre-fix engine. The fixed engine passes the same generator and the grouped-select repro.

## Boundary lifetime and stale geometry

The old cache clear promoted every child to tight while retaining its last placement input. A pending descendant could then report a changed answer to a row whose cache was already empty. The no-answer branch in `relayout` read that new flag alongside the row's old, loose input. Flutter derives boundary status from the current layout call before the cache-hit return (`object.dart:2870`). Here a parent can retain several answers, so any non-fixed question disqualifies the child for the lifetime of those answers.

In `crates/gui/src/layout/engine/mod.rs:956` clearing the parent cache now makes each child unasked. At line 1683 the actual question records its use before the cache lookup, and final placement records its input. Grid recall, inline layout and stack reuse also record their dependencies. At line 1245 an unasked child with a changed descendant and no saved answers propagates the change upward. A previously scheduled job retains its input. These transitions cover the nested layer and the mid-edit invalidation in classes 7 and 9.

## Generator and referee

I linked the current typed-layout test against the cached pre-fix debug gui library (`cec42e8dfdff33dd`). Printing the edit immediately before root layout identified the failing generated operation. The pre-fix run exited 101.

```text
seed 3 step 11 (label at [6, 1, 0, 0, 0, 2] and parent invalidation)
panicked at crates/gui/src/layout/engine/mod.rs:926:9:
a typed relayout boundary whose size its parent did not fix
```

On the fixed engine, `typed_trees_match_a_cold_rebuild_and_the_model_after_every_edit` passed for 300 seeds, 24 steps and four schedules. The referee at `crates/gui/tests/typed_layout.rs:2770` reads the retained boxes and builds a separate tree from the edited description. Pure typed trees also face a separate geometry model. Mixed CSS trees use the cold rebuild. The one-pixel displacement test `the_generator_catches_a_broken_model` passed (class 11). The shadcn slice test `kept_select_option_and_group_follow_label_edits` printed **1 passed, 0 failed** both plain and with `GUI_COLD_CHECK=1`.

## Pruning and work

The clean-root return at `crates/gui/src/layout/engine/mod.rs:1096` precedes boundary processing. I printed layout counters from `layout_allocates_nothing_steady_and_a_constant_on_change` against the pre-fix and fixed engines. Both produced the following counts (class 13).

| Materialized hug rows | Operation | Layout calls | Cache misses | Container placements |
| ---: | --- | ---: | ---: | ---: |
| 100 | Steady | 0 | 0 | 0 |
| 1,000 | Steady | 0 | 0 | 0 |
| 100 | Edit one label | 108 | 5 | 2 |
| 1,000 | Edit one label | 1,008 | 5 | 2 |

Editing a label in this fully materialized column already visits siblings for cached answers. Both the number of visits and the actual placements were identical across builds. The steady allocation and constant-on-change allocation assertions passed. This fixture measures materialized children, so its row count cannot be extrapolated to a virtual list's backing data. The requested `python3 tools/score.py --measure` reported `8 cases, 0 regress, 0 failed commands`. The temporary review executable was removed.
