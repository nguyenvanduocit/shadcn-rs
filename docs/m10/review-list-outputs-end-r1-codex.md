# LIST-OUTPUTS-END round 1 · Codex review

## IMPORTANT · A watcher can receive end space that no pass applied

I mounted three lists A, B and C, each with eight 20 px rows in a 100 px viewport. One action scrolled A and C to row 1. A's view watcher requested 40 px of end space for B. C's view watcher cancelled the request. Both watchers ran during the same post-layout walk. B's end-space watcher received 40 between them and zero in the next pass, even though B's spacer was zero in every layout. The same failure occurred without the passive hooks used to mark the passes below.

`app.rs:2163` walks the handles of an already laid-out frame. A's watcher calls `set_end_space` at `virtual_list.rs:2420`, changing B's mutable state and invalidating its cached layout. When the walk reaches B, `laid_out` reads that state at `virtual_list.rs:3272` and publishes it at line 3331. C cancels the request before another layout can apply it. Equality and batching deliver the two distinct values faithfully, causing two spurious owner runs.

`publish_only_the_room_that_was_laid_out` failed plain and cold. Its trace starts as follows, with the passive layout hooks identifying the boundaries.

```text
[("request", 40.0), ("pass A", 0.0), ("published", 40.0), ("pass B", 0.0),
 ("cancel", 0.0), ("pass C", 0.0), ("pass A", 0.0), ("published", 0.0), ("pass B", 0.0)]
test publish_only_the_room_that_was_laid_out ... FAILED
```

## IMPORTANT · Large manual end space overstates the settled scroll range

At row 700,000 of a million 28 px rows, I requested 134,217,728 px of manual room and rendered one frame. The viewport stayed at the same data offset. The test compared the **change** in the frame viewport's reachable end before and after the request, so the coordinate origin cancels. A scrollbar using the published field counts 67,108,864 px more room than the frame gained.

`ListState::plan` at `virtual_list.rs:3428` passes the spacer through `extent_tree::units`, which saturates at `u32::MAX` units of 1/64 px. The planned tail carries this capped value through `outside_motion_units` into the frame's scroll endpoint at `layout/place.rs:800`. Publication at `virtual_list.rs:3272` widens the original manual height directly to `f64`. The 28,000,000 px case for #1107 falls below the conversion limit.

`published_manual_room_matches_the_change_to_the_settled_range` produced the same output plain and cold, with a 16 px tolerance for frame-coordinate rounding.

```text
published=134217728 range_delta=67108864 top=19600000
test published_manual_room_matches_the_change_to_the_settled_range ... FAILED
```

## Other checks

- **Publication and rest.** The field participates in derived `ListView::PartialEq` and the existing batched `Signal::set`. The steady cache returns before constructing the view. The recorded `69f2ffd6` resting counters were zero for setups, unmounts, bindings, hover lookups and row measurements. The #1107 thumb case, equal manual requests, Free release, Row holds, exact fit and handoff to End passed in the filtered fixtures.
- **Class 35.** The seeded referee computes room from fixture-owned manual space, top, viewport and row heights. The tail replay also measures the spacer in the frame. The handoff records that omitting end space from equality failed seed 0 step 32 in both modes, leaving the derived range at 23,888 px against the model's 24,128 px. I verified the comparison and reran the repaired tests. The mutation run is the engineer's recorded evidence. The two repros above exercise inter-list publication order and the conversion boundary outside the generator's existing cases.
- **Public API.** The snapshot adds `ListView::end_space: f64` under both export paths. The existing accessor retains its `f32` signature and reads the published view.
- **Follow-up #1109.** The open issue belongs to LIST-OUTPUTS-PORT. Its description matches the two reads around `place` in `message_scroller.rs:478–481`. The card requires the growing reply to hand off to end-following and stay there on subsequent growth, plain and cold.

On macOS the five handoff tests passed in each mode. Both reviewer repros failed in each mode. All commands used `SHADCN_RS_AGENT=LIST-OUTPUTS-END` and test-name filters. I removed the temporary repro file.

FAIL
