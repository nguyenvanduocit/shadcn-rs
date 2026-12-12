# LIST-HEAP-GROWTH handoff (issue 34, engine lane, cap 3; D347 put it ahead of the layout count tasks)

## Finding (2026-11-27, K4c)
A debug `Scenario` with a 10M-row list at 300×400 grows its live heap (`gui::heap::now().live`) by about 2.3 MB per
round. A round is 50 wheel steps plus one jump back, and every round shows the same rows again.

The growth is the same for `virtual_list` (render path) and `virtual_each`: 2.30 / 2.37 / 2.23 / 2.57 / 2.25 MB per
round vs 2.39 / 2.45 / 2.34 / 2.58 / 2.33.

The question is which store grows, and whether it is bounded. Candidates:
- a `Scenario` frame or trace history (test-only, so acceptable if bounded or documented);
- an engine cache that keys by row and is never evicted: text shaping, layout cache, hit index, glyph atlas,
  bindings, presence ghosts;
- a leak (class 13, growth).

## Goal and invariant
- Repeating the same interaction must leave the engine's live heap flat after warm-up. A 10M-row list must be able
  to scroll for hours (ADR-0014, list window).
- Per AGENTS.md there is no per-row work in a long list. Heap that grows with rows visited is that bug in memory form.
- Owner: the list window (`crates/gui/src/list/`). If the store that grows is elsewhere, the owner is that store.

## Steps
1. **Reproduce on HEAD.**
   - Build the shape from the issue as a red test. Run ≥ 5 rounds of 50 wheel steps plus a jump back over the same
     rows, and assert live heap growth after round 2 is ≤ a small constant (a budget; ask main for the
     performance-dx-lead's number if you need one).
   - Run it in release as well as debug. Debug-only stores, such as cold-check snapshots or traces, are a different
     answer from a production leak.
2. **Attribute.**
   - Find which allocation sites grow. `gui::heap` has counters; dhat is a shadcn dev-dependency. Do not add
     dependencies.
   - Bisect by turning stores off one at a time where testing switches exist.
3. **Peer research.** How peers bound per-item caches in virtual lists: Flutter's `SliverList` keep-alive, GPUI's
   `ListState` / uniform_list, Zed's text layout cache, Chromium's LayoutNG cache eviction. Use
   `refx peers "cache eviction" -a list` and similar. Record the rule you adopt with file:line in
   `docs/research-2026-12-12-list-heap.md`.
4. **Fix at the owner.**
   - Bound or evict the store: by generation, LRU on window exit, or rows that leave the window drop their entries.
   - Keep the scroll cost: no rise in `score.py --measure` counts for the list harnesses (setups, unmounts,
     bindings), and no per-row work.
5. **Failure class 13 (growth).** The red test is that class. Also cover the boundary: a list that shrinks, a jump far
   away and back, and a remount, each with the heap flat. Add a seeded case to the list-window generator (heap bounded
   across random scroll and jump sequences), with a broken variant (eviction off) caught.
6. **Tests.** Run filtered tests only, plain and with `GUI_COLD_CHECK=1`. Note that cold check may hold its own
   snapshots, so measure the heap with it off unless the store is the cold check itself. Finish with
   `tools/check.sh <paths>`.

## Rules
- Engine lane, cap 3: red first; Codex + Claude review.
- Edit/Write only. No git writes, no /tmp.
- Prefix cargo with `SHADCN_RS_AGENT=LIST-HEAP-GROWTH`.
- One writer: BASELINE-STALE may be in review. Do not touch `crates/gui/src/layout/engine/`; if the store is there,
  stop and ask main.

## Results
(engineer appends here)

### r1 (2026-12-12, engineer)

Research: `docs/research-2026-12-12-list-heap.md` (dhat attribution, peers with file:line, the rule adopted).

Where the 2.3 MB a round went (HEAD 7c36def9, issue shape, debug and release alike):
- **`Scenario::reports`**: 182,610 B a round (every `FrameReport`, about 3.5 KB a frame). This is a test-only store,
  documented on `Scenario`, and `take_reports` drains it. It is not an engine leak, so it was not changed. It
  accounts for all but about 1.2 KB a round of the growth.
- **Compositor step histories** (`Scrolls::moves`, `Gesture::recent`, `GestureMotion::recent`): 24 B a wheel step
  without end. Their time windows drop old steps only while time passes, and a scripted or replayed clock stands
  still. The O(n) `retain` per wheel and per frame made this quadratic as well. **Fixed**: `keep_newest`
  keeps the newest `RECENT_STEPS = 64` beside the windows. This follows Flutter's, FerroUI's and Slint's count bound
  and our own `ScrollPredictor`'s. Below 420 events a second, live speed and fling are unchanged.
- The layout tree's `by_path` and `by_id` hash tables step once each, as late as round 53. They are bounded and
  flat from round 64 to 128 and from 100 to 200 in every case. `Painter::blank` steps once. Neither was touched.

Class → test:
| Class | Test | Red on HEAD |
|---|---|---|
| 13 growth (the issue's shape) | `list_heap::class13_a_list_scrolled_over_the_same_rows_holds_a_flat_heap` (debug + release) | yes: +24,576 B from round 20 to 40 |
| 13 boundaries: a shrink, a far jump, a remount | `list_heap::class13_a_shrink_a_far_jump_and_a_remount_hold_a_flat_heap` (release judged) | yes: shrink +45,312 B |
| 13 seeded list-window heap case (4 seeds of wheels, jumps, count changes, remounts) | `list_heap::class13_seeded_list_rounds_hold_a_flat_heap` (release judged) | yes: seed 1 failed |
| 13 per history, on a standing clock (wheel, gesture, the UI's motion) | `compositor_state::tests::class13_steps_at_one_instant_keep_a_bounded_history` | its broken arm is the HEAD behaviour, and allocations > 0 for each |
| Referee proof | `list_heap::class13_the_heap_referee_catches_a_speed_history_kept_without_end` (`gui::compositor::set_unbounded_steps(true)`) | caught |

Skipped classes: the order and interruption classes do not apply, because a count bound on a history reorders and
interrupts nothing. The replay determinism class is unchanged: the bound is a pure function of the steps, so
replay sees the same steps. Speed differs from HEAD only for more than 64 steps inside 100 or 150 ms.

The referee reads the process's live heap after each round, or the allocator's count in the unit test. It never
reads the compositor's records. The judged half (rounds 64 to 128) may add 8 KB. A linear store adds at least its
size at round 64 (24 B × 50 × 64 = 77 KB here). Under `GUI_COLD_CHECK=1` each case runs two rounds, checked cold,
and the heap is not judged. In debug only the issue's shape and the referee proof are judged, because a debug
round costs about four times as much.

Runs: `list_heap` 4/4 debug (45 s), cold (13 s) and release (57 s). The compositor unit test passes plain and cold.
`compositor_state::` 268/270 plain and cold. The 2 failures are wall-clock timing tests under load and have nothing
to do with scroll steps: `wayland_callbacks_a_present_answers_at_once_set_the_refresh` is open issue #1009, and
`a_device_made_again_never_holds_input_up` passes alone. `windowed_list` passes plain, cold and release, with
allocations a frame, mounts and unmounts identical to before the fix ("wheel 100 x30" 84.7 → 37.2 ms, recorded and
not gated, load about 5.5). `hit_table_measure` and `data_measure` counts are identical before and after.
`tools/check.sh <paths>` passes.

### Round 2 (engineer)

1. **Referee sensitivity (Claude, PLAUSIBLE).**
   - The judged span is now rounds 64 to 160, and `SLACK` is 1 KB, down from 8 KB.
   - Why 160 is enough: after a store grows, its capacity is under 2.3 times its length (a vector doubles; a hash
     table grows past 7/8 full). By round 160 its length is 2.5 times what it was at round 64, so it must grow
     again, by at least what it held at 64.
   - At 32 B a round that is 2 KB, which is more than the 1 KB slack.
   - New test `class13_the_heap_referee_catches_32_bytes_a_round`: a test-only leak of 32 B a round, into a vector
     that doubles, which is the slowest way a linear store shows itself. It is caught: +6,144 B against 1,024 allowed.
   - All earlier cases still grow 0 B from round 64 to 160.
2. **Rows never visited before (Codex).**
   - New test `class13_jumps_to_rows_never_visited_grow_the_heap_by_the_extent_tree_alone`. Each round jumps to row
     `(round + 1) × 60,013`, wheels 10 steps there and comes back. Rows are of one height.
   - What the test allows: the extent tree's growth is excluded explicitly, at `TREE_RUN_BYTES = 80` for each run the
     list's tree adds over the span (`ListState::runs`), plus `SLACK`.
   - The bound is checked against a tree alone: `the_extent_tree_holds_at_most_its_bound_a_run` measures 13,184 B
     for 192 runs (69 B a run).
   - Result: the list grew 12,000 B for +192 runs, against 16,384 allowed. All of it is the tree, and no other store
     grows for each row visited.
   - Proof: `class13_the_heap_referee_catches_32_bytes_a_row` adds a test-only leak of 32 B for each row built. It is
     caught: +274,144 B against 16,384 allowed.
   - Disposition: the extent tree's growth for each stretch of rows visited is ADR-0014's design and is bounded by
     the row count. It is #1076, owned by performance-dx-lead. The test bounds it and does not fix it.
   - The repeated far jump (`Jump(731)`) stays in the boundaries test.
3. **NITs.**
   - The doc comments on `Gesture::recent`, `lift_velocity`, `GestureMotion`, `Scrolls::moves` and `speed` now say
     they hold the newest `RECENT_STEPS`.
   - The rate edge is now exact, for evenly spaced events: up to 426 events a second for the lift window (64 steps
     span 150 ms at 426⅔ a second), and up to 640 for the speed window.

Runs:
| What | Result |
|---|---|
| `list_heap` | 8/8 in release (82 s), debug (56 s) and cold (15 s) |
| compositor unit test `class13_steps_at_one_instant_keep_a_bounded_history` | passes plain and cold |
| `tools/check.sh <paths>` | passes |

Out of scope and filed by the coordinator: Codex's field-replay `Shown` map, and #1076.

### Round 3 (engineer)

**1. The allowance for new rows is now exact (Codex).**
- The allowance is the bytes the list's extent tree added over the span, plus `SLACK` (1 KB).
- How the bytes are read:
  - `SumTree::heap_bytes` (testing-only) sums each node's `Arc` allocation, laid out as `ArcInner` (two counts,
    then the node), and its vector's capacity.
  - `ExtentTree::heap_bytes` and `ListState::extent_heap_bytes` (testing-only, `#[doc(hidden)]`) pass it on.
  - `the_extent_trees_heap_bytes_are_what_the_allocator_counts` pins it to the allocator's count to the byte,
    after every `set`, for one height (52,400 B for 802 runs) and for two heights (352,464 B for 5,271 runs).
- What the exact allowance showed: in that shape the text system's `pinned` table (`TextSystem::pin_drawn`) grows
  once more at round 128 (+2,176 B).
  - It is a hash table sized by pieces pinned now, not a store per row.
  - dhat on distinct rows: flat from round 160 to 640; only the extent tree grows there.
  - So that case now judges rounds 160 to 400, in the same 2.5× ratio. `STRIDE` is 15,013, so 400 rounds stay
    within the list.
- Results:
  - The list grew 25,304 B against 26,136 allowed. The tree added 25,112 B; the other 192 B are within the slack.
  - New broken variant `class13_the_heap_referee_catches_2_bits_a_new_row`: a bitset grown by 2 bits for each new
    row built, one byte every fourth row. It is caught: +29,400 B against 26,136 allowed.
  - The 32 B a row variant is caught: +1,598,168 B.
  - The 32 B a round variant is caught: +6,144 B.

**2. Cases share one `#[test]`.**
- Problem: run as separate tests in parallel, the exact pin case failed. libtest allocates in the process heap as
  each test of a binary finishes (it keeps every result and its output). Another test's end falls inside a span,
  and the looser cases were only passing by timing.
- Fix: all cases are now plain functions run in turn by one `#[test] fn class13_list_heap`, and the mutex is gone.

**3. NIT.** The `GestureMotion` doc is re-wrapped.

Runs:
| What | Result |
|---|---|
| `list_heap` release | twice, 1/1 each (92 s), identical numbers both times |
| `list_heap` debug | 56 s, passes |
| `list_heap` cold | 16 s, passes |
| compositor unit test | passes plain and cold |
| `sum_tree::` | 3/3 |
| `list::extent_tree::` | 7/7 |
| `tools/check.sh <paths>` | passes |
