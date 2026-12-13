# IMA-EDGE r2: Claude verify-only

**Verdict: PASS.** F1 is fixed, the D454 design is implemented as written, all five broken variants go red, and P2 is
still covered by the pinned list.

## 1. F1 (row-wrap stretch read): FIXED

The r1 repro was rebuilt and run on the r2 tree: row-wrap → typed row (hug) → column-wrap, Both/ContentSize at width
200, available heights 40 and 80, both orders, in one `question_pass`, each compared against `cold_answer`.

| Tree | Order | Cold | Live | r1 live |
|---|---|---|---|---|
| row-wrap > typed row > column-wrap | 40, 80 | 20×80, 10×80 | 20×80, 10×80 | merged |
| row-wrap > typed row > column-wrap | 80, 40 | 10×80, 20×80 | 10×80, 20×80 | merged |
| controls (row-wrap > column-wrap; single-line row) | both | equal | equal | correct |

The repro passes plain and cold. `forwarding::edge_typed_wrap` asserts the same numbers on four schedules, cold and
warm.

## 2. D454 as implemented: FIXED

**`Fwd` can only be read through `value()`.**
- `Fwd` (`reads.rs:286-338`) derives only `Clone` and `Copy`, and its fields are private.
- Its methods are `local`, `minus`, `clamp_by`, `or_keyword` and `value`.
- There is no `Deref`, `PartialEq`, `From<Fwd>` or `Into`.
- `value()` (`reads.rs:328`) records the parent's LIMIT only when the space was forwarded.
- `forward_height()` (`reads.rs:105`) records nothing.

**Propagation happens in one place, and only from the answer actually used.**
- `View::child_layout` (`reads.rs:420-436`) ORs `selected & LIMIT` only when `q.forward` is set.
- `answer_child` (`mod.rs:2845`) sets `selected` from the answer it actually used: `hit.reads` on a hit (3006), the
  run's mask (3034), `width_with_reads` (2958), or the replay mask (2940). It never reads `last_reads`.
- Every forwarding caller (`flex.rs:939`, `2003`; `row.rs:296`, `1005`) passes `block = None`. Only the hidden layout
  reaches `compute_against`.

**Removed APIs are gone.** No `forwarded_height`, `consume_limit` or `last_reads.has` remains in
`crates/gui/src/layout`.

**Stretch and known-height substitution go through `value()`.**
- Stretch: `flex.rs:1034`, `1677`; `row.rs:659`, `782`.
- Other `value()` uses: `flex.rs:914`, `928`, `941` and `117`.
- The keyword substitution at `flex.rs:1881` uses `Fwd::local`. It resolves against `node_inner_size`, which is
  correct.

**All five broken variants go red.**
- `broken_forwards` requires exactly one merge on four schedules for each of `SkipPropagation`, `SkipForwardValue`,
  `LastRunOnHit` (warm, on the hit path) and `DropKeywordForward`.
- `ForwardIsRead` gives 2 entries and 1 split on the unused-forward shape, against 1 entry in `unused_forward`.

**Tests.** 11/11 pass plain and 11/11 pass cold, in release with `RUST_MIN_STACK=33554432`:
- `forwarding::`: `edge_typed_wrap`, `edge_stretch`, `edge_stretch_layout`, `edge_content`, `edge_keyword`,
  `edge_grid_area`, `unused_forward`, `broken_forwards`.
- `depth::`: `forwarding_height_edits`, `forwarding_height_requires_a_reader`, `domain_pins_are_unique_and_reachable`.

## 3. P2 (referee independence): still covered

`domain_pins_are_unique_and_reachable` (`depth.rs:277`) checks against `OUTSIDE`, read from `ima-edge-d449.tsv`
(229 lines). It passes plain and cold.

Classes probed: 62 and 50. No findings; this round was verify-only. The repro file was deleted.
