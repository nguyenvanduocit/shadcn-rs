# LIST-HEAP-GROWTH r1: Claude review

**Verdict: PASS.** There are no IMPORTANT findings in scope. Below: one out-of-scope issue (filed as #1076), two
PLAUSIBLE notes and two NITs.

## Runs (release, load 4.4–5.4 on 10 CPUs)
- `list_heap` issue shape and referee: 2 of 2 passed.
  - From round 64 on, the heap grows 0 B.
  - Before that, one-off steps land by round 9 (1,808, 43,328, 384, 20,736 and 8,448 B).
  - The broken variant is caught.
- `gui --lib class13_steps_at_one_instant` passes plain and cold.
- My repro, `crates/gui/tests/repro_lhg_claude.rs`, ran in release and was deleted afterwards.

## Checks
1. **Is the issue closed?**
   - `Scenario::reports` (app.rs:2869, pushed at 3121 and 3254) holds frame reports only until `take_reports` is
     called.
   - The devtools `Session` drains after every draw (devtools.rs:2099, :2151) into `FrameLog`, which is capped at
     `LOG_FRAMES`.
   - `trace` grows only when frames are written to a directory (app.rs:3306).
   - Other stores are capped or pruned:
     - `PointerResampler` is capped at 16 samples and `ScrollPredictor` at 8.
     - `moves` and `touched` are pruned when their scroll container leaves the commit (scroll.rs:1567-1574).
   - I found no other unbounded per-frame store on the app path. I could not run the real window loop; it uses the
     same `Pipeline` as `Scenario`, without the report store.
2. **Is the count bound correct?**
   - `keep_newest` runs after the time `retain` and the push.
     - It drops the oldest first and keeps order; there is no off-by-one, and the length ends at 64 or less.
     - It allocates nothing once warm: `drain` keeps capacity.
   - `speed()` gives the same answer under a uniform rate.
   - `lift_velocity` changes by about 1%, and only above about 427 precise events/s. That is sub-visible.
   - Replay is still a pure function of the steps, and the compositor and UI histories share the bound.
3. **Is the referee independent?** It reads the allocator's live count, so class 11 holds. The broken variant
   exists under test/testing only and is not in docs/api/gui.txt.
4. **Did anything get worse?** No allocation and no growth in work on the hot path. The "wheel 100 x30" timing
   change fits the old O(n) `retain` on a clock that stands still, but I did not measure it.
5. **Other failures in the module:**
   - `a_device_made_again_never_holds_input_up` (compositor/tests.rs:1164) and
     `wayland_callbacks_a_present_answers_at_once_set_the_refresh` (compositor/thread.rs:4003) do not touch the
     scroll histories.

## Out of scope (filed as #1076, re-homed to performance-dx-lead): the heap grows with each new row visited
**Repro:**
- Each round scrolls to a fresh place in the list, `scroll_to_fraction(0.0001 + r·0.000713)`.
- It then makes 50 wheel steps of 100 px, jumps back to 0, and drains the reports.
- With issue 34's rows the heap grows about 2.2 KB a round with no plateau:

  | Round | Live heap (B) |
  |---|---|
  | 1 | 11,261,698 |
  | 128 | 11,675,406 |
  | 256 | 12,041,401 |
  | 512 | 12,611,765 |

- The same far rows every round grow 0 B.

**The store:** the list's measured-height runs (list/extent_tree.rs, `merge_around` :281). Growth per round by row
kind:

| Rows | Growth per round |
|---|---|
| One height | about 100 B |
| One distinct text per row, fixed height | about 430 B |
| Mixed heights | about 2.2 KB (about 15 B per row visited) |

**Why it matters:** this is ADR-0014's design and is bounded by the row count. Still, a 10M-row list of mixed
heights scrolled end to end would hold about 100 MB.

## PLAUSIBLE
- **minor: the referee misses slow leaks.** `SLACK` is 8 KB over rounds 64 to 128, so a leak below about 128 B a
  round passes, for example one small map entry per remount. More judged rounds would catch it.

## NIT
- These doc comments still say "events of the last FLING_WINDOW/SPEED_WINDOW", but the stores now keep only the
  newest 64: `Gesture::recent` (scroll.rs:449), `lift_velocity` (:460), `GestureMotion` (:501), `Scrolls::moves`
  (:571) and `speed` (:877).
- The `RECENT_STEPS` doc says "below 420 events a second"; the exact edge is about 426/s.

## Round 2 verify (Claude, same agent)

**Verdict: PASS.** The repro file is deleted.

| Round 1 finding | Status | Evidence |
|---|---|---|
| PLAUSIBLE: the referee missed slow leaks | **FIXED** | The 32 B/round leak grows 6,144 B against 1,024 allowed, in 3 of 3 runs. |
| Out of scope: new rows each round (#1076) | **COVERED** | The test bounds this growth; it does not fix it. |
| NIT: doc comments | **FIXED** | The comments now name `RECENT_STEPS`. |
| NIT: the rate edge | **FIXED** | 426/s for the 150 ms lift window, 640/s for the 100 ms speed window. |

**Fresh rows of mixed heights:**
- Judged over rounds 64 to 160 with SLACK plus 80 B for each run added, they grow 174,237 B of 321,504 allowed.
- Runs go from 2,681 to 6,687, about 43 B per run, so the extent tree is all of the growth.
- The engineer's test grows 12,000 B of 16,384 allowed (runs 130 → 322) in all three runs.
- The 32 B per row leak grows 274,144 B and is caught.

**Is 160 rounds enough?**
- Yes, for a vector: its capacity is below 2× its length, and by round 160 the length is 2.5× what it was at round 64.
- Yes, for hashbrown: after it grows, buckets per item are at most 16/7 ≈ 2.29.

**Flakiness:**
- Three full release runs passed 8 of 8, with identical byte counts (load 5.4–5.7).
- In debug, the issue's shape and the speed referee grow 0 B (50.6 s).

**NITs:**
- A store that grows in fixed 8 KB pages could hide a leak of 32 B a round. This was worked out but not run, and no such store is known on this path.
- One line of the `GestureMotion` doc comment is over the wrap width.
