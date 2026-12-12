# L2F-BASELINE r1 Claude review

**Verdict: FAIL.** One IMPORTANT finding: a live layout differs from a cold rebuild. One NIT.

The reviewer built with the engineer's build key, `SHADCN_RS_AGENT=L2F-BASELINE`. Its repro file was
`crates/gui/tests/repro_l2f_baseline_claude.rs`, and it has been deleted.

## IMPORTANT 1: an absolutely positioned box keeps its old position after a same-size sibling edit in the same frame

- **Classes:** 42 (a retry carries only part of the failed attempt's facts) and 57 (B's verification certifies a skip
  from answers that leave out the box's insets).
- **Scope:** this round's own claim that "an invalidated parent defers pending jobs on dirty paths". It breaks
  "every step equals a cold rebuild".

**Scenario.** The root is a CSS column with `position: relative`. Its child B is a CSS flex row that holds a text
"aaaa" and C, an absolute box with `left: 10`. In one frame, C's `left` changes to 30 and the text changes to "bbbb",
which has the same size. Afterwards the live tree has C at x = 10, and the cold rebuild has it at x = 30.

**Code path:**
1. `cache.rs:1227`: the text's three measures are ambiguous. `take_check` returns `None`, so the text settles as
   `Change::Outer`.
2. In B's `finish_settle`, B takes its check, sets `verify = true` and empties its cache. C's style edit sets
   `C.reposition` (`mod.rs:1874`) and queues C in B's `dirty_slots`.
3. `relayout(B)` at `mod.rs:2260-2261`: B is pending with an empty cache, so it calls `defer_to_parent(B)`. That pops
   every dirty slot, sets `child.reposition = false` (`mod.rs:2242`) and sets `B.pending = false` (`mod.rs:2246`).
4. Because of that, the loop over changed children never runs. That loop is what turns a repositioned, hoisted child
   into `place_slots.push(target)` (`mod.rs:2324`).
5. `verify(B)` re-runs B's answers. They are equal, because an `OofCandidate` carries no insets. So
   `outer = !verify(..) || node.reposition` is false (`mod.rs:2397`), and the root never places C again.

**Command:**
`SHADCN_RS_AGENT=L2F-BASELINE cargo test -p gui --features testing --test repro_l2f_baseline_claude -- --nocapture --test-threads=1`
Run plain and with `GUI_COLD_CHECK=1`; both give the same output:

```
Row none + C left 30:   live C [30.0, 2.0, 5.0, 5.0] cold C [30.0, 2.0, 5.0, 5.0]
Row text + C left 30:   live C [10.0, 2.0, 5.0, 5.0] cold C [30.0, 2.0, 5.0, 5.0]   <- FAIL
Row append + C left 30: live C [30.0, ...]  cold C [30.0, ...]
Column text + C left 30: live C [30.0, ...] cold C [30.0, ...]
```

**Controls that pass:** the style edit alone, an appended child, and a column B.

**Probably the same flaw, not reproduced:** `defer_to_parent` also leaves `anchor_moves`, `overflow_deltas` and
`place_slots` unvisited on the children it pops.

**Suggested fix:** keep the out-of-flow obligations when deferring. Then add a generator step: a same-size text edit
in a flex row beside a positioned sibling whose inset changes, in one frame.

## NIT 1: a leaf cannot declare a baseline that depends on its height

`mod.rs:~1509` hard-codes `baseline: false` for leaves, and `MeasureReads` has no way to declare it. No production
`Measure` does this. The same case is Codex IMPORTANT 3, which has a run repro, so the merge treats it as IMPORTANT.

## What held

- **Correctness against cold and Chrome:** the flex Both-measure baseline matches `calculate_flex_item` for columns,
  column-reverse, wrap-reverse and RTL. The typed `measured()` picks the same first baseline as `finish()`.
- **D430 flags:** these hold for typed row, column and stack children, and for reindexing after a parent style change.
- **Per-edit work is constant:** at 10, 100 and 1000 rows, each edit costs 12 calls, 7 misses and 1 placement.
- **Referees are independent:** their expected values are computed by hand. `DropBaseline` is judged against a fresh
  answer. The removed APIs have no callers left.
- **Release cost:** `layout_bench 5000 measure` gave layout_misses 170007 and leaf_measures 60000, sequential and
  parallel.

**FAIL**
