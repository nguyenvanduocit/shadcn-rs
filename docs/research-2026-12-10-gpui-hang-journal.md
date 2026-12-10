# Research 2026-12-10: GPUI's foreground hang journal and bench metrics, against our field observability

Research only. Subject: the standalone GPUI repo (`references/gpui`, commit 4ad1a22, 2026-12-10), compared with
the Zed snapshot (`references/zed`, a68d67e, 2026-11-20), against ADR-0051 and the FIELD-* work. Peer raw notes:
[research-gpui-hang-peers](m10/research-gpui-hang-peers.md). Constraint that frames every recommendation: **D330**
(the owner, 2026-12-10): no new FIELD-* tasks; further field work is ranked from real field data. So the output
below is mostly "file as issue", "park with a revisit trigger" or "reject", and the only proposals that are tasks are
defect fixes inside existing contracts.

## Summary

1. **Non-frame UI work is invisible in our field data.** This is GPUI's founding bug (Delta: "a foreground task
   stalled for 76-130 ms with no window draw in progress", zed#63035). Ours is the same. Timer and mail deliveries
   open no span: `wire::timer` and `wire::mail` pass `op = None` (`crates/gui/src/profile/wire.rs:1051-1074`).
   `Op::MailAnswer` and `Op::TimerRun` are declared (`crates/gui/src/profile.rs:769-770`) and listed as timed in
   ADR-0051 §3.4 (`docs/adr/0051-field-data-explains-every-frame.md:162`), but no code opens them. `UiTime::TimersMail`
   (`crates/gui/src/profile/record.rs:50-52`) is never written: `end_frame` sets every UI time except it
   (`wire.rs:1200-1214`). A 300 ms timer or mail handler that writes nothing makes no frame. So no record, no RUM long
   task (`crates/gui-telemetry/src/window.rs:562-566`), no ADR-0040 hang (`crates/gui/src/field.rs:1065-1073`) and no
   incident. This is ADR drift plus a blind spot. Fix it as a defect: file an issue, which is allowed under D330.
2. **ADR-0051 §12 rejects "a threshold journal (Zed, LoAF): blind to many small costs" (`:599`), and that
   description of GPUI is wrong in both directions.**
   - GPUI keeps the exact count and total of sub-floor polls (`references/gpui/crates/gpui/src/profiler/journal.rs:36-40`,
     `:186-200`). It is not blind to them.
   - GPUI **removed** its "many small costs add up to a hang" rule in measurement version 3. The reason given was
     "gaps between short work don't block frames" (zed#65351). It replaced the rule with a per-frame late test
     against each display's refresh interval.
   - The module doc still describes the old rule (`references/gpui/crates/gpui/src/profiler/hang.rs:5-9`, against
     `detect`, `:593-651`). That stale doc is a small example of how a metric's definition drifts from its text.
   - What GPUI really has that we lack is coverage of work *between* frames, not of small work.
3. **Clock and denominator hygiene is GPUI's hardest-won lesson, and we are exposed in a macOS-specific way.**
   - GPUI spent three PRs on sleep, visibility and suspend (zed#64269, #64891, #63588 unmerged) after telemetry
     showed "task polls lasting minutes to hours". It now versions its *rules* (`MEASUREMENT_VERSION = 3`,
     `hang.rs:25-26`) apart from its schema.
   - We anchor every epoch date once per session: `mono0_epoch_ms = wall - Instant` at start
     (`crates/gui-telemetry/src/lib.rs:472-476`, used at `rum.rs:106` and `window.rs:563-565`).
   - On macOS, `Instant` stops during system sleep. So every RUM date after a lid-close would be early by the total
     time slept. **Status: PLAUSIBLE.** The code path is cited, but no repro was run.
   - We also have no rule version, and no active-use denominator: RUM `time_spent` is wall time on the view,
     `rum.rs:487-488`.
4. **Bench.** GPUI reads per-thread retired instructions on Apple silicon without root through `thread_selfcounts`
   (`references/gpui/crates/bench_metrics/src/bench_metrics.rs:657-665`, `:724-740`). Our `gui::instructions` says
   this needs root (`crates/gui/src/instructions.rs:11-13`), so on macOS we count the whole process. That folds the
   render thread and the telemetry worker into "UI cost". Adopting it would be one new FFI site in `gui-display`
   (ADR-0029). It would not need Criterion.

## (a) What GPUI does

### Journal (`references/gpui/crates/gpui/src/profiler/journal.rs`)

- **One stream, two kinds of entry** (`:1-13`, `:294-318`).
  - Work events: task poll, action, input, draw, view phase, present (`:72-95`).
  - Explicit `IntervalBoundary`s: `Presented`, `FrameSkipped`, `Idle` and `PowerTransition` (`:231-251`).
  - Markers that are neither: `FrameState`, `PlatformSignal`, `ReentrantFrameSkipped` and `Discontinuity`.
  - Events are recorded in completion order, so a poll that encloses a draw lands after it (`:72-77`).
- **Fold below a floor, never lose a count.**
  - Polls under `TASK_POLL_FLOOR` = 100 µs fold into a `SmallPollFlush` that keeps count, total and span (`:36-40`,
    `:186-210`, `:611-621`).
  - The fold is flushed just before the next retained entry (`:629-639`).
  - Folded-only work is **discarded** at true idle. Otherwise timer and file-watcher wake-ups would add up toward a
    later frame's budget (`:505-534`).
  - Views are recorded only above `VIEW_TIMING_FLOOR` = 500 µs of self time (`profiler.rs:851-854`).
- **Boundaries are semantic, never time-based.**
  - The writer emits `Idle` only when three things hold at the outermost turn end: no runnable is queued, no
    unexpired pending frame exists, and something was retained since the last boundary (`:505-534`).
  - `FRAME_DEADLINE` = 1 s only *unblocks* idle for a window that never presents (hidden or occluded). It never seals
    by itself, "keeping a starving hang and the callback it starved in one interval" (`:42-48`, `:536-549`; test
    `hang.rs:775`).
- **Power and visibility.**
  - `detect_suspend` compares a suspend clock at every turn start and at the end of every measurement (`:563-582`,
    `:1012-1040`). The suspend clock is mach_continuous − mach_absolute on macOS, BOOTTIME − MONOTONIC on Linux, and
    interrupt − unbiased interrupt time on Windows (`:862-956`).
  - A growth of 50 ms or more (`MIN_DETECTED_SUSPEND`, `:50-54`) seals a `PowerTransition` interval, drops any
    measurement that started before it, and clears pending frames (`:584-608`).
  - A visibility change also clears the pending frame (`:624-636`). A frame dirtied while hidden is never recorded as
    pending (`:668-688`).
- **Lock-free bounded ring.**
  - The ring is 4 MiB of fixed slots (`:56-70`). Each slot has a reader/writer word and a sequence number
    (`:1091-1190`).
  - The publisher never waits. A slot under read goes to a 64-entry pending queue, and anything past that is dropped
    and counted (`:1228-1305`).
  - Each collector has its own cursor. Overwritten or unread positions come back as in-order `Discontinuity`
    entries (`:1354-1388`). This needs `unsafe` (`UnsafeCell<MaybeUninit<_>>`).
- **`IntervalSealer` is a pure state machine** (`:1396-1513`). It groups entries up to each boundary into a
  `FrameSnapshot` (`:319-340`) with events, folded polls, `dropped_events` and `journal_discontinuous`.
  - It has a per-interval cap of 16 Ki events (`:56-59`). At that cap, folded polls widen the last span instead of
    dropping time (`:1484-1499`).
  - `occupancy_within` merges overlapping spans so nested work is not counted twice. It spreads folded time evenly
    across each fold's span (`:361-424`).

### Hang detector (`references/gpui/crates/gpui/src/profiler/hang.rs`, `hang/monitor.rs`)

- **Three triggers, recorded explicitly.** Consumers do not re-derive them from durations, because that "stops
  working whenever the detector's thresholds change" (`:151-182`).
  - `Threshold`: one event reaches the hang threshold. Production uses 100 ms (zed#62779).
  - `LateFrame`: the interval presented a frame whose *work* exceeded its budget. Work runs from
    `max(signal_at, dirty_at)` to the start of submission. The budget is `max(refresh interval, 8.33 ms)`, or
    16.7 ms when the refresh rate is unknown (`profiler.rs:870-931`). The contributors are the events that overlap
    that work (`hang.rs:619-636`).
  - `BlockingWork`: there was no measurable frame, but one event reached the frame budget (`:637-643`).
  - A gap in the journal suppresses `LateFrame`, but a directly observed `Threshold` hang still stands (`:625-628`;
    test `:1190`).
  - A slow frame with little foreground work is *not* an incident (test `:1229`). A late platform signal without
    work seals nothing (test `:747`).
- **Active use** (`:48-131`).
  - The user counts as active for 60 s after deliberate input. `mouse_move`, `mouse_exited` and `mouse_pressure` are
    passive ("platforms deliver pointer movement to background windows the pointer merely passes over", `:52-54`).
  - A poll that sees a `PowerTransition` is discarded, and the active time per poll is capped at 2× the poll
    interval (`monitor.rs:96`). That gives "incidents per active hour" (test `:1263`).
  - Each incident carries `during_active_use` (`:211-237`).
- **Serialized incident** (`:245-310`, `:407-489`).
  - Timing fields: `measurement_version`, `phase` (startup until the first present), `trigger`, `start_ms`,
    `active_ms`, `stall_ms` (the longest single event, "the best estimate of the freeze a user perceived") and
    `dirty_to_present_ms`.
  - Coverage fields: `sealed_by`, `busy_fraction` (a low value with high dirty-to-present means throttling, not app
    work), small-poll count and total, `dropped_events` and `journal_discontinuous`.
  - Contributors keep the longest first, are capped, are listed in start order, and carry a nesting `depth`, because
    summing siblings across depths counts time twice (`:491-500`).
- **Monitor** (`monitor.rs:60-118`). A dedicated thread drains the journal every `interval` and on a quit `Flush`.
  It delivers empty polls too, so the time a report window covers can serve as a denominator (zed#64269).
  - Detection is **post-hoc**: "work that never yields back to the foreground is not observed until it does"
    (`hang.rs:34-38`).
  - An unwind between bare begin/end pairs would disable idle boundaries for the rest of the process. That is an
    open TODO (`journal.rs:992-1010`).

### bench_metrics (`references/gpui/crates/bench_metrics/src/bench_metrics.rs`)

- `BenchMeasurement` wraps one primary Criterion measurement and any number of secondary measurements taken over the
  same iterations. It can also report ratios such as IPC (`:1-28`, `:1325-1420`).
- Choice of primary: `BENCH_MEASUREMENT=instructions` or `foreground-instructions` makes retired instructions the
  primary, which is near-deterministic ("~0.01% interval", zed#64753). Wall time then becomes a secondary.
- Sources:
  - Hardware counters (`:146-201`): perf_event on Linux. On macOS, `proc_pid_rusage` gives the process and
    `thread_selfcounts` gives the calling thread, for instructions and cycles, unprivileged (`:657-665`). macOS VMs
    return `ENOTSUP`.
  - getrusage voluntary context switches and minor faults (`:867-900`).
  - `CountingAllocator`, with sharded atomics plus per-thread cells (`:1017-1060`).
- Counters that cannot open are skipped with one note, while the instruction modes fail fast (zed#64753).

### What changed between the Zed snapshot (2026-11-20) and standalone GPUI (2026-12-10)

- `hang.rs`, `journal.rs` and `monitor.rs` are identical apart from the crate rename `scheduler` → `gpui_scheduler`
  (diffed). The design was stable before 11-20.
- In `profiler.rs`:
  - `record_frame_throttled`: frames that GPUI's own frame pacing deferred are excluded from latency.
  - Presents that only advance GPU scene animations count as animation frames.
  - `FrameTimingCollector` is filtered by thread for benches.
  - 1 ms and 2 ms frame buckets were added.
- `bench_metrics` is new. The Zed snapshot names it in `Cargo.toml`, but the crate directory is not vendored.
- Open: gpui#288 moves all profiler time onto the scheduler clock, so tests run on the deterministic test clock. Its
  trigger was a flaky CI wall-clock assertion.

## (b) Why: the PR trail (zed-industries/zed unless noted)

| PR | date | what and why |
|---|---|---|
| [#62779](https://github.com/zed-industries/zed/pull/62779) | merged 2026-08-19 | Journal plus `HangDetector`. Hang telemetry "could say a hang happened, but not what the app was doing". Thresholds 100 ms (single) and 8 ms (interval budget). Top 10 incidents per 30 min plus a total count. Replaced the per-location "Hang Report" histograms. |
| [#63035](https://github.com/zed-industries/zed/pull/63035) | 2026-08-21 | Bench reports gain `foreground_work`. Delta's 76-130 ms stall "with no window draw in progress" was invisible to frame histograms. |
| [#64269](https://github.com/zed-industries/zed/pull/64269) | 2026-09-16 | Sleep and visibility awareness. Drops work that spans a power transition, and clears pending frames on hide or sleep. Reports are sent **even when empty**, with `report_window_seconds`, "so summing gives observed running time for incident rates". The author refused a watchdog, unfinished-hang detection and reader-side dedup. |
| [#64891](https://github.com/zed-industries/zed/pull/64891) | 2026-09-29 | Suspend clock. Telemetry "still reports foreground task polls lasting minutes to hours, mostly on Windows". Notifications arrive on the foreground thread *after* the poll that spanned the suspend, and Windows QPC counts sleep. A measurement that spans a suspend is dropped, not corrected ("process freeze and thaw ... add seconds that no clock excludes"). |
| [#64944](https://github.com/zed-industries/zed/pull/64944) | 2026-09-29 | Moves the hang monitor into GPUI. Zed and Delta had separate threads and schemas. |
| [#64958](https://github.com/zed-industries/zed/pull/64958), [#65057](https://github.com/zed-industries/zed/pull/65057) | 2026-10-01 | Frame skips become boundaries. Then a fix: each idle refresh on macOS, Windows and X11 "sealed an empty snapshot" and flushed folded polls, letting idle wake-ups add up toward a budget again. Skips now seal only when work was retained. |
| [#65351](https://github.com/zed-industries/zed/pull/65351) | 2026-10-09 | **Measurement version 3.** A fixed 24 ms budget was "too lax on 120-360 Hz, too strict at 30 Hz". Judges against each refresh interval with an 8.33 ms floor. Splits `late_frame` and `blocking_work`, and drops the interval-total rule. Adds active use and view-phase contributors. Overhead: +2.3% of main-thread time on a 1,500-view stress test, 0.3% when scrolling Zed. Verified with a synthetic delay at 240 Hz and a real regression at 360 Hz. |
| [#63588](https://github.com/zed-industries/zed/pull/63588) | closed, not merged | "Withheld" frames: a frame dirtied while hidden reported dirty-to-present spanning the whole hidden stretch. Superseded by #64269's clearing rule. |
| [#64957](https://github.com/zed-industries/zed/pull/64957) | closed as a stale draft, 2026-10-29 | Watchdog that samples the foreground thread's CPU time, faults and run delay to classify stalls (`cpu_bound`, `cpu_starved`, `paging`, `frozen`, `blocked`, `present_blocked`). **Never merged.** Infinite hangs stay undetected in GPUI. |
| [#64753](https://github.com/zed-industries/zed/pull/64753), [#64843](https://github.com/zed-industries/zed/pull/64843) | 2026-09-27/28 | bench_metrics: wall time on shared CI is too noisy, so retired instructions become the gate. Adds the counting allocator and seeded benches. |
| [gpui#288](https://github.com/zed-industries/gpui/pull/288) | open | Profiler time from the scheduler clock, after a flaky wall-clock test on Linux CI. |

Pattern: every change after the first was a fix to **what the metric meant**, not to recording cost. Sleep,
visibility, idle refreshes, display rate and passive input each made the metric lie in the field before they were
fixed.

## (c) Peers (details and citations in [the peers note](m10/research-gpui-hang-peers.md))

| peer | unit judged | "hang" or "jank" rule | exclusions | denominator | definition versioning |
|---|---|---|---|---|---|
| GPUI v3 | foreground event, presented frame | event ≥ 100 ms; frame work > max(refresh, 8.33 ms) | passive input, suspend, hidden, throttled, journal gaps | active hours (60 s after deliberate input) | `MEASUREMENT_VERSION` |
| Chromium LoAF | animation frame | ≥ 50 ms; scripts ≥ 5 ms attributed (`animation_frame_timing_monitor.cc:40-64`, `:909-919`) | hidden widgets; congestion without JS (crbug 534893134) | none (INP ≈ p98) | spec levels |
| Android hwui | drawn frame | GPU done ≥ deadline; blame only on janked frames; > 10 s dropped as "it's an ANR" (`JankTracker.cpp:63-65`, `:209-241`) | buffer stuffing forgiven | drawn frames | legacy count kept beside the new one (`JankTrackerTests.cpp:88-110`) |
| Flutter FrameTiming | frame | no verdict in the engine | delivered only to a callback | none | none |
| MetricKit (unverified) | main runloop | ≥ 250 ms unresponsive | background | seconds of hang per foreground hour | OS version |

Takeaway: **every peer that judges ships forgiveness rules and keeps or versions old definitions, because naive
"duration > budget" over-reported** (hwui legacy jank, GPUI's Windows-sleep hours, the LoAF congestion fix). Only
MetricKit and GPUI give a rate with a time denominator. A rate is what "is this release better?" needs.

## (d) Our current state

- **Unit.** One `FrameRecord` (384 B) and its attribution block per UI frame, plus one `PresentRecord` per render
  frame (ADR-0051 §4). Every op is charged to its site, phase and cause, with self time from spans. That is deeper
  than GPUI's contributors: they have depth, we have exact self time and why it ran (§3.4, `:152-176`).
- **t0.** The later of the grant and the first invalidation (`wire.rs:1200`). This is GPUI's `work_start`, with our
  grant (ADR-0015, `docs/adr/0015-gui-runs-on-three-threads-timed-by-presentation.md:212-226`) in the place of the
  frame signal.
- **Detectors** (`crates/gui/src/profile/detect.rs`).
  - `over-budget`: a missed vblank classed as app work, 3 times within 1 s, or one frame of 50 ms or more
    (`:466`, `:644-657`; ADR `:219`).
  - `input-latency`: click, key and text only. This matches GPUI's passive-input exclusion in spirit.
  - The rules carry no version.
- **Non-frame work.** Mail and timer deliveries mark the cause and `first_mark_ns` (`wire.rs:1051-1059`), but open
  no span (`:1062-1074`). Input handlers *are* timed (`:1027-1049`). See summary point 1.
- **Hang notions.** Three overlapping 50 ms rules, all per frame:
  - devtools `HANG` (`crates/gui/src/devtools.rs:125-126`), used by the ADR-0040 recorder (`field.rs:1065-1073`);
  - the RUM `LONG_TASK` on UI plus render time (`crates/gui-telemetry/src/volume.rs:38-39`, `window.rs:562-566`);
  - `LONG_FRAME_NS` (`detect.rs:466`).

  None sees a turn that makes no frame. None sees an in-flight freeze. An unexplained missing trailer is recovered
  as an `abort` on the next open (docs/field.md).
- **Sleep and visibility.**
  - Spans read Mach absolute time (`crates/gui/src/clock.rs:125-138` → `crates/gui-display/src/macos.rs:82-99`),
    and `Instant` is uptime-based on macOS. So durations exclude sleep on macOS and on Linux, but **not on Windows**,
    where QPC counts sleep (zed#64891 evidence).
  - Occlusion reaches the UI as `Said::Visible` (`crates/gui/src/window.rs:2726-2730`), and the GPU marks
    `Taken::Occluded` (`crates/gui/src/gpu/mod.rs:438-440`). Telemetry and detectors do not read either.
  - Frames that are never shown are finished by `Joiner::unshown` after 64 frames or 1 s (ADR `:226-233`).
- **Denominator.** Volume is budgeted per "active minute" (D310), and windows close when frames stop. No active-use
  time is sent. RUM `time_spent` is the session-monotonic span of the view (`rum.rs:487-488`).
- **Coverage flags.** Pool drops are counted (D300), and frame numbers are contiguous, so a gap is visible.
  Detectors do not mark "judged across a gap".
- **Bench.**
  - `score.py --measure` gates deterministic counts (`tools/measures.txt:1-3`).
  - `gui::heap::COUNTING` counts the process and each thread (`crates/gui/src/heap.rs:1-14`). That is
    `CountingAllocator` already.
  - `gui::instructions` counts the whole process on macOS (`instructions.rs:11-13`).
  - `bench.sh` compares by instructions when both runs have them.

## (e) Gap table

| idea (GPUI) | guarantee it buys | cost | us |
|---|---|---|---|
| Journal every foreground unit, including non-frame task polls | no stall on the UI thread goes unseen because it made no frame | GPUI: a ring with `unsafe`; us: spans on two existing hooks | **missing** (timer and mail untimed; no-frame turns unrecorded) |
| Fold below a floor, keeping exact count and total | bounded stream, nothing lost | ~0 | **have** (tally and fold levels, §3.4) |
| Discard folded-only work at idle | idle wake-ups do not add up into a false budget hit | ~0 | **have** by construction (records are per frame, and idle turns make no frame) |
| Boundaries are semantic, with no time heuristics | an interval equals a cause | n/a | **have** (frame, commit and present join by key, ADR inv. 3) |
| Explicit trigger kind per incident | trends survive threshold changes | ~0 | **have** (`incident.detector`) |
| Late frame judged against `max(refresh, 8.33 ms)` | comparable across 60-360 Hz; no flood on fast displays | a constant | **partial**: a missed vblank at 240 Hz (4.2 ms) counts toward over-budget |
| `Threshold` versus `BlockingWork` when no frame is measurable | a stall without a frame still qualifies | depends on row 1 | **missing** (depends on row 1) |
| Suspend clock: drop measurements that span a suspend | no hours-long "stalls"; no dates shifted by sleep | 1 FFI site (`mach_continuous_time`) | **partial**: durations are fine on macOS and Linux; **dates shift on macOS** (PLAUSIBLE); Windows durations wrong |
| Visibility clears pending latency | no latency counted across a hidden stretch | read one existing signal | **partial** (`unshown` bounds it; input-to-shown across occlusion not audited) |
| Exclude frames throttled by our own pacing | our own limiter is not counted as jank | flag | **unknown**: does RESIZE-SYNC's hold (ADR-0049) set jank = compositor? Check |
| Active use: 60 s after deliberate input, passive excluded | rate per active hour, a release-comparable KPI | worker-side only | **missing** |
| `MEASUREMENT_VERSION` of the rules | dashboards do not mix definitions | a const | **missing** |
| Empty reports carry the window span | the denominator exists even when nothing fired | already sent | **have** (window logs) |
| Discontinuity flag on judgments | do not infer budgets across lost data | a bit | **partial** (drops counted, not tied to verdicts) |
| startup versus steady phase | startup cost apart from steady cost | derivable | **partial** (derivable from first present) |
| Watchdog for in-flight hangs | freezes and deadlocks are seen | a thread with wakeups; GPUI never merged it | **missing** (abort recovered next run) |
| Per-thread instructions on macOS | UI-thread bench comparable with Linux; no render or worker noise | 1 FFI site | **missing** (process-wide) |
| Criterion primary plus secondaries, getrusage, IPC | richer bench diagnostics | dependency plus FFI | not needed |
| Profiler on the deterministic clock in tests (gpui#288) | no flaky timing tests | n/a | **have** (`gui::clock::ticks`; detector tests use synthetic ns, `detect.rs:280`) |

## (f) Mental-model analysis

Models chosen: inversion and Goodhart for "how would the metric lie", second-order effects for "what would adopting
it do", and opportunity cost with base rates under D330. The challenge model is map versus territory.

**Inversion: how do our numbers lie today?**

1. *A stall that makes no frame.* A long mail or timer handler, or a sync parse in a timer, is the most common real
   hang shape in apps that move I/O off thread but parse results on the UI thread. GPUI's founding bug (#63035) is
   exactly this. Our detectors report "clean". This is the largest lie, because the base rate is high: diskcleaner's
   scan delivers mail continuously.
2. *A sleep shifts time.* After sleep, `mono0_epoch_ms` (`lib.rs:472-476`) no longer maps monotonic time to the
   wall clock. Datadog then shows events in the past, and RUM views and actions misorder against session time. Low
   severity for detection, but high for "join to what the user reported at 14:05".
3. *Fast displays.* At 240 Hz, "3 missed vblanks within 1 s" is ordinary. GPUI measured that judging by one refresh
   "would count nearly every frame as late and hide regressions". Our class-20 silence was tested on docs demos at
   60 or 120 Hz.
4. *A definition changes under a dashboard.* We tuned floors in FIELD-DETECT r1-r3. A Datadog series of
   "over-budget per session" silently changes meaning at each release.
5. *A denominator that rewards idling.* Incidents per session minute fall when users leave the app open. That
   leads to Goodhart's law below.

**Goodhart.** If "detector fires per session" becomes the target, the easiest wins are raising floors or making
the session longer. GPUI's answers are an explicit trigger, a version, `during_active_use` with active seconds, and
`stall_ms` beside `active_ms`. Together they make it hard to improve the number without improving the experience.
Our attribution, which names the site and cause, makes floor-gaming visible. But without a version and an active
denominator, nobody can compare release N with release N+1. That comparison is the post-release loop AGENTS.md names
("field data ranks what improves next").

**Second-order effects.**

- *Timing timer and mail.* Spans per delivery add timed ops on busy mail. That is not a steady frame (D300's zero
  holds for steady idle frames) but it is App Data's case: about 290 records per 6.5 s with continuous mail. Cost is
  about 2 clock reads per delivery. D308's adjacent-span sharing applies. A burst of 1,000 deliveries in a turn could
  fill the 64-deep span stack? No: the spans are sequential, not nested. The attribution tally folds as designed.
  Net effect: positive. Also, a no-frame turn record (commit 0) flows through `Joiner::unshown`, which already exists
  (D318), so there is no new wire shape.
- *A watchdog thread.* It breaks D300's "0 telemetry wakeups per idle second" unless it parks when idle, as
  #64957's did. GPUI's own team let it go stale, and our abort recovery already covers the "never returned" end
  state. The second-order cost is a permanent thread and platform FFI per OS, against unproven value.
- *A suspend clock.* Dropping measurements that span a suspend could hide a real hang that started before sleep.
  GPUI accepted that. On macOS our durations are already sleep-free, so the fix matters only for dates.

**Opportunity cost and base rates under D330.** The owner stopped feature growth. The bar for any item is therefore:
does it correct a lie in data we already send, at near-zero cost, inside an existing contract? Items 1, 2, 3 and 4
from the inversion list pass that bar as defect fixes and cheap amendments. Active use and the watchdog are new
capabilities, so they wait for field data that shows they are needed.

**Challenge: map versus territory.** GPUI's map is shaped by Zed: one editor, a huge install base, Windows-heavy hang
reports. Ours is macOS-verified, with a few apps (diskcleaner). The suspend and Windows lessons may not reach our
territory for months, and an "active hour" KPI needs volume we do not have. The recommendation survives with one
change: the denominator work (active use) is parked rather than adopted. The dated-epoch fix stays because it
corrupts every macOS session that sleeps, which is our main platform. Confidence: high on point 1 (code path read
end to end), medium on point 2 (no repro run), medium on point 3 (rule read, no field data at 240 Hz yet).

## (g) Recommendations

| # | idea | verdict | reason | evidence that would change it |
|---|---|---|---|---|
| R1 | Time timer and mail deliveries as `TimerRun` and `MailAnswer` spans; fill `UiTime::TimersMail` | **adopt** (defect: the ADR promises it at `:162`) | closes the biggest blind spot with 2 hooks; ops already declared | span_cost over D300 on a mail-heavy case → sample, as D293's revisit allows |
| R2 | A UI turn of `LONG_FRAME_NS` or more that makes no frame ends a commit-0 record (GPUI `BlockingWork`) | **adapt** | GPUI's no-frame rule on our record shape; `unshown` already finishes commit-0 frames (D318); one clock read at outermost turn end, none while idle (D303 already reads at turn start) | field data showing no-frame turns of 50 ms or more never occur → drop |
| R3 | Re-anchor wall↔monotonic per window, or add `mach_continuous_time` to `gui-display` site 20 as a suspend clock | **adopt** (defect, after a repro) | macOS dates shift by time slept (PLAUSIBLE, `lib.rs:472-476`); one existing FFI site | a repro showing RUM dates stay correct after sleep → close |
| R4 | `rules` version constant in detect.rs, sent in window logs and incidents, bumped when any floor or rule changes | **adopt** | GPUI and hwui both learned this; a const and one field | none; it costs nothing |
| R5 | Over-budget miss counts only when work > max(interval, 8.33 ms) | **adapt, park until field data** | GPUI measured the flood at 240-360 Hz; macOS external displays reach 240 Hz | field windows with interval < 8.3 ms and an over-budget rate many times higher than at 120 Hz → do it |
| R6 | Active-use time (60 s after deliberate input, passive kinds excluded) in window logs; `during_active_use` on incidents | **park** (D330) | the only release-comparable rate; worker-side, zero UI cost | the first release-to-release comparison that cannot be made, or idle sessions dominating → take it |
| R7 | Suspend and visibility drop rules for durations | **park** | macOS and Linux durations are already sleep-free; Windows is assumed (D302) | a Windows report of hours-long frames, which GPUI predicts (#64891) → port GPUI's interrupt-time delta |
| R8 | Watchdog or in-flight hang sampling | **reject for now** | breaks D300's idle-wakeup budget; GPUI let it go stale; abort recovery covers the end state | aborts without incidents in field triage → design with an idle-parked thread |
| R9 | Lock-free journal ring with discontinuity entries | **reject** | our 64-block pool plus per-frame keys gives the same bound without `unsafe` outside gui-display; drops are already counted | n/a |
| R10 | Correct ADR-0051 §12 "threshold journal" row; mark verdicts judged across a pool drop | **adopt** (text) | the row misstates the peer; a gap flag is one bit | n/a |
| R11 | Per-thread instructions on Apple silicon (`thread_selfcounts`) in `gui::instructions`, through gui-display | **adapt** | UI-thread bench gate comparable to Linux; removes render and worker noise | `ENOTSUP` on the bench Mac, or noise already under 0.5% → skip |
| R12 | Criterion `BenchMeasurement`, getrusage, IPC ratios | **reject** | our gates are deterministic counts plus instructions; adds a dependency and FFI for diagnostics we do not gate on | a regression that instructions miss but faults or context switches show |

## (h) Proposed work (filed as issues, per D330; nothing here is a new FIELD-* task)

| item | lane | size | acceptance check |
|---|---|---|---|
| ISSUE R1+R2: time timer and mail; record long no-frame turns | engine (reactive/dispatch, ADR-0051 §3.4 conformance) | S (two hooks, one turn-end check, a test) | A failure-class test, red first, of a 60 ms timer that writes nothing yields one commit-0 record with `timers_mail ≥ 60 ms`, the `over-budget` bit and the timer's site in attribution. `FIELD-OBS-MEASURE` still prints `timed_ops = 0` and `idle_wakeups = 0` on the steady idle case (D300). |
| ISSUE R3: epoch after sleep | telemetry | S | Repro first: inject a session whose monotonic clock lags the wall clock by S (fake clock in testkit). Then RUM dates equal wall time ± 1 s. If the suspend clock is chosen, add a gui-display site (ADR-0029 review). |
| ISSUE R4+R10: rules version and ADR text | telemetry and docs | XS | `rules_version` in the window log and incident JSON; fixtures README and `field.py selftest-obs` updated; ADR-0051 §12 row corrected. |
| PARKED R5, R6, R7 | telemetry | S each | Triggers as in (g); revisit from the first month of diskcleaner field data. |
| ISSUE R11: per-thread instructions on macOS | perf-DX tooling | S | `gui::instructions` reports per-thread on Apple silicon. `bench.sh` notes the scope. A test shows a spinning helper thread does not change the calling thread's count (GPUI's `calling_thread_instructions_exclude_other_threads`, `bench_metrics.rs:2191`). |

These are proposals only. `docs/decisions.tsv` and `docs/issues.tsv` were not edited.
