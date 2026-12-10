# HIT-TABLE-MEASURE handoff (D334 T2, engine lane, measure only, r2)

Spec: docs/research-2026-12-10-gpui-bounds-tree.md, section (h) T2 and the "Incremental hit table" row of (g).

## What changed

- `crates/gui/src/clip.rs`
  - `CANDIDATES` and `PLACED` are now counted under `cfg(any(test, feature = "testing"))` (they were `cfg(test)`).
    A new `[Fork]` engine-local counter `BUILDS` is bumped in `HitIndex::build`. Without the `testing` feature
    nothing is compiled in, so a hit or a steady frame does no extra work (class 13). Each count is one `Cell`
    add, with no allocation.
  - Issue 936 fix: `HitIndex::place` gives a space listed in `Placement::always` NaN bounds, so it is not in the
    space tree too. `spaces_at` now lists it once.
- `crates/gui/src/clip/index_gen.rs` (claimed in this task): `faults()` adds the invariant "a space mapped for
  every point is not in the space tree".
- `crates/gui/src/paint.rs`: a `[Fork]` engine-local `TABLE_WALKS` counter, bumped in `begin_tables` next to
  `stats.table_walks`. It is also gated on `any(test, feature = "testing")`.
- `crates/gui/src/inspect.rs`: `HitWork` and `hit_work()` are public but `#[doc(hidden)]` and
  `cfg(feature = "testing")`. The API snapshot is made without features, so `docs/api/gui.txt` is unchanged.
- `crates/shadcn/tests/hit_table_measure.rs`: the `HIT-MEASURE` harness (3 ignored tests).
- `tools/measures.txt`, added line:
  `SHADCN_RS_AGENT=HIT-TABLE-MEASURE cargo test -q --release --locked -p shadcn --test hit_table_measure -- --ignored --nocapture --test-threads=1`

## r2 (fix round for docs/m10/review-hit-table-measure-r1-findings.md)

- **D1 (Codex C1), one scope per row.** `crates/gui/src/app.rs` (claimed in r2): `Scenario::wheel` is now
  its render-thread half (`wheel_on_render_thread`: dispatch at the pointer and, when the compositor scrolled,
  `Headless::draw`, the GPU draw included) followed by the UI's convergence (`converge_on_screen`). Both
  halves are exposed as `#[doc(hidden)]`, `cfg(feature = "testing")` methods `Scenario::wheel_composited` and
  `Scenario::converge`. The API snapshot is unchanged (check.sh public API step: OK). The harness counts each
  wheel in two windows, so the old `list wheel compositor` row (422/20) becomes three:
  - `list wheel compositor route` (steps 1): the gesture's first event. The compositor routes it with a hit
    in the frame shown (`Compositor::latched` -> `route`, compositor/mod.rs:2415). That is 34 candidates,
    0 placed, 0 walks and 0 builds. Later events follow the latch (ADR-0032), so this one event is where all
    34 of Codex's "34 candidates" came from. Asserted: 0 walks, 0 builds.
  - `list wheel compositor` (10 latched events, dispatch to presentation): **0/0/0/0, asserted equal to
    `HitWork::default()`**.
  - `list wheel compositor hover` (the UI's hover converging on each of those 10 frames): 388 candidates,
    20 placed. That is the 388 + 34 = 422 the old row mixed.
  No other row has a UI convergence after a compositor-only frame. In a Scenario, only `wheel` (and the
  crate-private `compositor_wheel`) call `converge`; `settle` and `wait` do not.
- **D2.** Inside every counted step of each compositor-only row (`route`, `compositor`), the harness asserts
  `Dispatched::Scrolled`, that `presented().frame` went up, and that `presented().commit` did not change.
  `list wheel ui` asserts that its (uncounted) `s.wheel` scrolled. A transform-only frame from a signal
  (`zoom signal`) is a UI commit by definition, so in place of "commit unchanged" it asserts that a frame was
  presented, the commit moved on by exactly one, and the committed frame shows the grid at the new scale
  (`look.transform.scale`). An empty `act` also commits (measured 22 -> 23), so the scale check is what
  rules out a vacuous step. `zoom anim resting` asserts that a frame was presented each step.
- **D3.** `index_gen.rs` `judge` also lists `spaces_at` at every judged point (600,000) and reports a fault
  for any space listed twice. The live test asserts that more than 10% of points list a space (543,707 do).
  With the 936 fix reverted for one run (`bounds.push(b.unwrap_or(NAN))`), the test failed with 347,349
  faults, led by `spaces_at lists a space twice: [0, 1, 2, 3, 1, 2, 0]`. The structural check alone gave
  4,574 in r1. The fix was then restored. The clip tests pass plain and cold (41 tests).
- **NIT 2** is filed for performance-dx-lead (long-term), citing compositor/mod.rs:2420 and clip.rs:774.
- Red -> green: with the r1 step (`s.wheel`) and the new `HitWork::default()` assertion,
  `a_million_row_list_scrolled_by_the_compositor_and_the_ui` failed with
  `HitWork { table_walks: 0, index_builds: 0, candidates: 422, placed: 20 }`. After the split it passes.

## MEASURE lines (identical in release, in release with GUI_COLD_CHECK=1, and in debug with GUI_COLD_CHECK=1)

```
HIT-MEASURE list wheel compositor route: steps 1 table_walks 0 index_builds 0 candidates 34 placed 0
HIT-MEASURE list wheel compositor: steps 10 table_walks 0 index_builds 0 candidates 0 placed 0
HIT-MEASURE list wheel compositor hover: steps 10 table_walks 0 index_builds 0 candidates 388 placed 20
HIT-MEASURE list wheel ui: steps 10 table_walks 10 index_builds 10 candidates 340 placed 20
HIT-MEASURE list scroll ui: steps 10 table_walks 10 index_builds 10 candidates 388 placed 20
HIT-MEASURE list moves: steps 10 table_walks 0 index_builds 0 candidates 680 placed 20
HIT-MEASURE zoom signal: steps 10 table_walks 0 index_builds 0 candidates 260 placed 20
HIT-MEASURE zoom moves: steps 10 table_walks 0 index_builds 0 candidates 520 placed 20
HIT-MEASURE zoom anim resting: steps 10 table_walks 10 index_builds 0 candidates 260 placed 20
HIT-MEASURE layout-anim resting: steps 10 table_walks 10 index_builds 10 candidates 300 placed 10
HIT-MEASURE layout-anim moving: steps 10 table_walks 10 index_builds 10 candidates 696 placed 10
```

## Acceptance

- The compositor's own scroll frame on a latched gesture (`list wheel compositor`) does no hit work at all
  (0/0/0/0). Its routed first event (`route`) and a signal-driven transform-only frame (`zoom signal`) walk
  no table and build no index. The harness asserts all three, each step shown to present its frame (D2).
- Findings, filed as input to T3 (owner POST-RELEASE, beside issue 919):
  - Issue 956: each tick of a running composited motion (`zoom anim resting`) walks the whole table
    (10 walks in 10 frames). The tick moves one node, and `rewrite` sets `compositing` for any visited node
    with `moving` (paint.rs:2073). The table it makes is the one already kept, so no index is built; the
    harness asserts only that builds stay 0.
  - Issue 957: the UI frame that takes in a 4 px compositor scroll of the 1M-row virtual table (`list wheel ui`)
    walks the table and publishes changed hits every time, so 10 indexes are built in 10 frames, though the
    window is unchanged. A UI `scroll_to_row` of one row does the same. A plain scroller's UI frame walks 0
    (frame_slot `scroll_wheel_gate`).
- The layout animation walks once a frame and builds once a frame. That is expected: hit rects move.

## Issue 936 (spaces_at lists a space twice): red to green

- Before the fix, `clip::tests::a_space_mapped_for_every_point_is_listed_once` returned `[0, 0]`, and the
  generator `a_hit_index_of_generated_tables_finds_what_a_walk_of_the_table_finds` reported 4574 faults
  ("mapped for every point and in the space tree").
- After the fix, both pass, plain and with GUI_COLD_CHECK=1, and so do all 41 `clip::` unit tests. Resolved
  as fixed.

## Failure classes

| class | test |
|---|---|
| 13 growth / per-frame work | counters compiled only with `testing`; harness case `list moves` and `zoom moves`: 0 walks, 0 builds per move |
| 11 referee sharing the path | generator invariant reads the placement's own state independently of `spaces_at`; red on the unfixed tree (4574 faults) |
| 12 cold work touching live | counters are `[Fork]`; counts identical with GUI_COLD_CHECK=1 in debug and release |

Skipped: 1-3 (no user code runs in the counted paths), 4-10 (no ordering, value or identity change),
14-22 (no lint, gate, owner, resource, detector or shutdown change).

## Check

`tools/check.sh <claimed paths>`: PASS (log: docs/m10/hit-table-measure-check.log). Its edgescan LOWER notes
are in app.rs, holder.rs and window.rs, which this task did not touch.

## Claims for the reviewer

crates/gui/src/app.rs (r2), crates/gui/src/clip.rs, crates/gui/src/clip/index_gen.rs, crates/gui/src/paint.rs,
crates/gui/src/inspect.rs, crates/shadcn/tests/hit_table_measure.rs, tools/measures.txt
