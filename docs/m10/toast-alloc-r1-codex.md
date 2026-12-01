# TOAST-ALLOC round 1 Codex review

**FAIL.** The allocation saving is measurable. The release assertion still accepts the old count.

## IMPORTANT — Burst 30 can lose all 30 saved allocations and pass

`crates/shadcn/examples/stress/scenes.rs:226` sets the action ceiling to 2,650. The failure branch at `crates/shadcn/examples/stress/main.rs:325` uses strict greater-than. I extracted the toast ceiling from the scene and evaluated that predicate for the two reported counts with cold checking off. Both `2641 > 2650` and `2611 > 2650` returned false. The earlier 2,150 assertion in the report fails for both counts. Neither assertion gives check 5 its required red and green outcomes.

The interim budget itself satisfies the headroom rule. It is below the former 2,678 and equals the floor of 2,611 × 1.015. Keep the interim budget decision and add a deterministic Burst 30 allocation check that passes at 2,611 and fails at 2,641. Show both outcomes on the same assertion.

## Allocation evidence

I summed allocation blocks in the retained before and after DHAT captures, counting each matching stack once per operation.

| Operation | Before | After |
| --- | ---: | ---: |
| Signal name formatting | 89 | 0 |
| Layout ID formatting | 49 | 1 |
| XML parsing | 45 | 45 |
| Grid computation, inclusive | 31 | 31 |
| Building the spoken label | 60 | 30 |
| Allocating the announcement chunk vector | 30 | 0 |
| All allocations across the click | 3,083 | 2,883 |
| All bytes across the click | 1,678,559 | 1,676,296 |

The reported UI-thread frame counts are 2,641 and 2,611. The DHAT interval also includes command bookkeeping, report formatting and other threads. I used the retained profiles because load was 17.21 on 10 CPUs during review.

## Behaviour and isolation

- `overlay_measure`, the Sonner in-flow overlap scenario and the toast action-focus update scenario passed plain and cold. The default overlay target skips its score-only measurement.
- The primitive toast suite passed 8 of 10 in each mode. The dismissal and limit scenarios stopped at their accessibility snapshots. The shared checkout now emits the two D160 window live regions, `Log live=Polite` and `Log live=Assertive`, from `crates/gui/src/access/announcement.rs:246`. I filed the snapshot mismatch against ANNOUNCE. The repeat-announcement test passed in both modes.
- All seven debug inspector tests passed, including the exact named and unnamed trace output. The formatter borrows the current report's signal slice. The layout ID buffer lives within one formatting call. Neither stores trace data across windows or replay.
- The icon disposal test passed. The existing per-icon `OnceLock` holds only the drawing parsed from static SVG source. A second owner reuses it after disposal, and the cache contains no window, scope or scenario state.
- The environment lookup, command comparison and action profiler are compiled behind `dhat-heap`. Ordinary stress builds incur zero action-profiling work. With DHAT enabled, the matching command owns the profiler for that script iteration.
