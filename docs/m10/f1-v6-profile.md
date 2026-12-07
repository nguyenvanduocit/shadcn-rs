# F1 V6: where a page check's time goes, and the fix (2026-11-26)

Workload: `engine::verify::v6_gates` page (a 1,000,000-row virtual list, 300x400 viewport,
~17 rows built), 100 checks, release build with debug assertions (the check is debug-only, F2).
Apple M4 (10 cores). The machine was shared with 3+ agents compiling: load average 32 to 77
during every run, so wall-clock tails are scheduling noise; the gate is therefore read in thread
CPU time (`cpu_time::ThreadTime`), which contention does not stretch. Wall numbers are kept for
honesty.

## Profile (wall, per phase, 100 checks; temporary probes in `Pipeline::check_frame`, removed)

| phase | p50 us | p90 us | max us |
|---|---|---|---|
| fork entry (`enter`) | 7 | 27 | 164 |
| resolve (renders) | 49 | 161 | 1978 |
| layout (fresh text caches) | 486 | 2301 | 79082 |
| cold paint | 138 | 542 | 79777 |
| diff | 6 | 42 | 2097 |
| text caches back | 13 | 57 | 4937 |
| teardown (drain, switch) | 21 | 91 | 1945 |

- Layout dominates: the cold layout shapes every row's text from fresh caches (by design: the
  cold path stays independent of the incremental caches).
- Disposal and the switch are small (teardown p50 21 us): the check makes ~3,000 allocations,
  dropped in about 20 us of drain. Reusing arenas or slicing disposal would buy little.
- The tails hit even trivial phases (diff 2 ms, text swap 5 ms): contention, not the check.
- Whole check in thread CPU time: p50 768 to 898 us, p99 2,660 to 2,888 us.

## Root cause of the failed gate

The gate in ADR-0028 is first-input latency after idle: input arriving during a check must wait
at most 2 ms more at p99. Before this fix a check could not be abandoned inside a phase, so
input waited the whole check: thread CPU p99 2.66 to 2.89 ms, over the gate even on an idle
machine. ADR-0028 already asked for abandonment "at a step boundary ... inside each of layout,
paint and accessibility". It was not built, and `Cancelled` was never produced.

## Fix

- `engine::cancel_point()`: in a check that was cancelled (on its thread by `cancel_check`, or
  from any thread by the check owner's `CancelFlag`, an `Arc<AtomicBool>`), it unwinds with the
  check's own marker (`resume_unwind`, no panic hook) to the check's catch. The teardown sees
  the marker and reports `Ended::Cancelled`, which becomes `CheckReport::Cancelled`. The
  points are inert once the teardown starts.
- Points: between the phases of `check_frame`, in every instance render (`component::render`)
  and in every piece of text shaped (`TextSystem::shape`). That gives 54 to 55 points per page check.
- Teardown stays inline: it is cheap (above), so parking values for a later idle fork is not
  needed at this scale.

## Result (thread CPU time, same runs)

| page | whole check p99 (no points: the old wait) | longest slice p99 | cancel to live back p99 | input waits p99 |
|---|---|---|---|---|
| million-row list | 2,888 us | 513 us | 564 us | 1,077 us |
| plus worker and waiting claimant | 2,660 us | 384 us | 544 us | 928 us |

Gate (+2,000 us) passes. Wall time on the loaded machine: input waited p50 159 to 499 us, p99
1.5 to 85 ms (noise; load 60 to 77).

Other V6 cases:
- million-key map plus million-entry slab: at most 2 records touched;
- one key written 1,000 times: 1 record;
- million-key `Keyed` memo, one new key and one kept per check: at most 1 record, p50 2 us;
- worker page: records touched at most 34, 100/100 stood, graph unchanged.

## Round 4 (paint points, final release runs)

Paint now has a cancellation point every 64 nodes of a whole record (`paint::CANCEL_EVERY`), so
no slice holds a whole paint: 57 to 58 points a page check (was 54 to 55). Release build with
debug assertions (`CARGO_PROFILE_RELEASE_DEBUG_ASSERTIONS=true`), binary run alone with
`--test-threads=1`, two runs; load average recorded around each: 54.8 / 54.8 / 57.7 before and
after run 1, 55.0 / 54.8 / 57.7 after run 2. Raw: /tmp/m10/v6-release-r4.txt.

| page | run | whole check p99 (old wait) | longest slice p50 / p99 | cancel to live p99 | input waits p99 (gate 2,000) | wall wait p50 / p99 |
|---|---|---|---|---|---|---|
| million-row list | 1 | 2,834 | 292 / 534 | 514 | 1,048 | 381 / 8,743 |
| million-row list | 2 | 2,497 | 117 / 397 | 883 | 1,280 | 157 / 1,828 |
| plus worker and claimant | 1 | 2,773 | 116 / 406 | 560 | 966 | 182 / 830 |
| plus worker and claimant | 2 | 2,500 | 148 / 382 | 516 | 898 | 84 / 869 |

(us; thread CPU except the wall column.) The slice p99 is about the same as before (384 to 513):
the cold page paints a few hundred nodes, so paint was not the longest slice at this size; the
points bound it for pages whose paint is long. Wall p99 swings 0.65 to 8.7 ms between runs at the
same load: load-dominated. An idle-machine run is pending the coordinator's word.

Memo case (release): p50 2 us, p99 54 to 1,887 us across runs (wall, load-dominated), records
touched max 1 of 1,000,000.

## Revisit when

- A phase grows a long stretch with no point (paint has none inside; its p50 is 138 us). Add
  points between paint chunks if the slice p99 nears 1 ms.
- F2 lands release sampling: the input thread sets the `CancelFlag`; disposal moves to a parked
  idle fork if teardown ever measures over ~1 ms.
