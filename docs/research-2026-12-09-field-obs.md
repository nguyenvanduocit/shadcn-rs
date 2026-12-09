# Research: field observability to profiler depth (FIELD-OBS, D291)

Date 2026-12-09, architect, design step for ledger task FIELD-OBS. Decision: [ADR-0051](adr/0051-field-data-explains-every-frame.md).

## Question

From field data alone, can an agent tell why a frame ran, what it recomputed, where (which component), whether the
work was needed (did its output change), and how long each part took, to the depth of a flame graph? Today it cannot.
This note records what we send now, what peers send and where they stop, and the gap we can close because we own the
stack from input to pixel. Scope (D298, which cuts D291's means): telemetry tracks, logs and measures. Replay of field
data, trigger rings and bundles are out of scope.

## What we have (our code)

- `gui-telemetry` keeps 14 numbers per frame (`crates/gui-telemetry/src/worker.rs:26-43`) and sends them summed or as
  p50/p95/max per 5–8 s window (`worker.rs:237-286`). `FrameReport` (`crates/gui/src/inspect.rs:854-895`) has much
  more (causes, reactive trace, setups, `LayoutDiff`, layout `Stats` with asks/ran/placements
  (`crates/gui/src/layout/engine/mod.rs:428-470`), visits, `PaintStats`, painted regions, `Drawn` with damage, layers
  and uploads (`crates/gui/src/scene.rs:981-1020`), footprint). All of it is dropped.
- No attribution: `FrameReport` counts what happened in the frame, never where. Components are named only on setup
  (`report.setups`) and on frame nodes (`FrameNode::name`, `layout/frame.rs:643`); finding a node's component walks
  its ancestors (`interact.rs:799-804`), too slow for a counting site.
- Causes are formatted `String`s (`app.rs:935-939`, `:1274`, `:1289`): they allocate per frame and cannot be joined to
  the input log or to the work they caused.
- `vsync_us` is always 0 in an app: the UI's target is the render-thread link, whose `waited()` is the default 0
  (`compositor/mod.rs:2502-2504`), read at `app.rs:1439`. The real pacing data (`FrameStat`: vblank, target present,
  drawing, submitted, commit shown; `compositor/thread.rs:283-306`) is logged only when a test passes a log
  (`thread.rs:2070-2085`).
- `over_8333us`/`over_16667us` count UI CPU time only (`worker.rs:265-267`); GPU time is "a frame or two behind"
  (`scene.rs:1010-1013`), so it is attached to the wrong frame when it is attached at all.
- No input-to-present latency anywhere.
- RUM never shows a scroll: compositor-applied wheels never reach the UI's input observer. `Watch::read` reports
  `Input::Wheel` only for wheels handed to the UI (`observe.rs:226`), and `Watch::scrolled` is called only from
  `take_scroll` (`app.rs:2219-2225`), not when the pull rides on a main-frame grant (`app.rs:1286-1290`); the
  observer also drops all but one scroll per 500 ms (`observe.rs:163-172`). (Code path; T2's repro confirms it.)
- One RUM view per run (`rum.rs:58`, `:77`, `:96`): frames cannot be tied to a page.
- A run that ends before the first send loses its frames: `gui::run` exits the process on close, so `Telemetry` is
  never dropped (`crates/gui-telemetry/src/lib.rs:225-228`); the first send is 5 s after start (`worker.rs:18`).
- The README says 30 s, but with input recorded the interval is 5 s (`lib.rs:60-62`, `worker.rs:158-164`).
- The field log's frame digest hashes counts only (`crates/gui/src/field.rs:967-971`), so equal digests do not prove a
  frame did nothing. A clean session's log is deleted at the next start (`field.rs:796-798`), so a slow but clean
  session leaves nothing to replay.

## Peers: what they record, and where they stop

### Chromium: Long Animation Frames (LoAF), UKM, tracing

- Thresholds: a frame is "long" at 50 ms, and only a script entry point of 5 ms or more is attributed
  (`references/chromium/third_party/blink/renderer/core/frame/animation_frame_timing_monitor.cc:39-42`). Only depth-1
  entry points are kept (`:836-842`): nested work is folded into its entry point.
- What goes to the field (UKM) is one row per long frame, and only for long frames (`:707-711`). It holds total,
  blocking, render-phase style+layout as one number, forced style+layout, and script time by invoker type
  (`:720-787`). Render-phase layout is never attributed to the script whose DOM write dirtied it: only *forced* layout
  (a script reading layout) is charged to a script (`:741-742`).
- The first UI event's timestamp is kept per frame (`animation_frame_timing_monitor.h:224`), which joins a long
  frame to input. The full trace goes to Perfetto (`:569-700`), not to UKM.
- **Where it stops.** It cannot say which element was laid out, why it was dirty, or whether the layout changed
  anything. Work under 5 ms per entry point disappears. A frame under 50 ms is invisible in the field, even if all
  of its work was wasted. Tests cover thresholds and nesting (`animation_frame_timing_monitor_test.cc:92-316`), not
  attribution correctness.

### Android: FrameInfo, FrameMetrics, JankTracker, FrameTimeline

- A frame is a fixed array of int64 timestamps (`references/android-frameworks-base/libs/hwui/FrameInfo.h:35-68`):
  intended vsync, vsync, **InputEventId**, handle-input start, animation, traversal, draw, sync, issue, swap,
  dequeue/queue durations, GPU completed, **DisplayPresentTime**. No allocation, and one key that joins the frame to
  the input that caused it. `FrameMetrics` exposes it to apps (`core/java/android/view/FrameMetrics.java:48-190`),
  with `GPU_DURATION` and `DEADLINE`.
- Jank is judged against the deadline, not a fixed time. Time blocked dequeuing a buffer is forgiven
  (`libs/hwui/JankTracker.cpp:97-120`), and triple-buffer stuffing is not counted as jank (`:144-160`; tested by
  `tests/unit/JankTrackerTests.cpp:112`, `:149`, `:199`). SurfaceFlinger classifies a late present as app CPU, GPU,
  compositor scheduling or prediction error (`references/android-frameworks-native/services/surfaceflinger/
  FrameTimeline/FrameTimeline.cpp:1119-1188`).
- **Where it stops.** It says which phase was slow, never which view, and never whether the work was needed.
  Per-view detail lives only in Perfetto traces, which are taken on demand.

### Flutter: FrameTiming, timeline, DevTools counts

- In release, `FrameTiming` has phase timestamps (vsync, build start/finish, raster start/finish), cache counts and a
  frame number (`references/flutter/engine/src/flutter/lib/ui/platform_dispatcher.dart:2143-2206`), and no attribution.
- Per-widget build, layout and paint events exist only behind debug flags. The framework warns that they distort
  timing: "not representative of the actual cost of building, because the overhead of adding timeline events is
  significant" (`packages/flutter/lib/src/widgets/debug.dart:111-137`; layout and paint in
  `packages/flutter/lib/src/rendering/debug.dart:143`, `:172`). Rebuild counts per widget location
  (`trackRebuildDirtyWidgets`, `widgets/service_extensions.dart:166`) exist only in DevTools and debug builds.
- **Where it stops.** Detail and the field never meet. Per-instance timing costs more than the work it measures, so
  it cannot be left on.

### Zed (gpui profiler): view timings with a floor

- A view's self time per phase (request layout, prepaint, paint) is recorded only when it is at least 500 µs
  (`references/zed/crates/gpui/src/profiler.rs:849-871`), so that the journal stays bounded. A frame's work starts at
  the later of its frame signal and its first invalidation (`:886-898`). The budget is one refresh interval, floored at
  120 Hz (`:873-884`, `:910-917`). Frames that responded to input are counted on time and late separately
  (`:1062-1068`). The ring buffer is bounded at 16 MiB (`:407-411`, `:617`).
- **Where it stops.** The floor hides many small costs: 1,000 rows at 20 µs each (20 ms) never reach the journal.
  That is exactly the per-row defect we most need to see. There is no cause and no "was it needed".

### Rust tracers: kael, bevy

- kael's tracer allocates a `String` name and category for every event, takes a global `Mutex` and keeps a `VecDeque`
  ring (`references/kael/crates/kael/src/tracer.rs:17-21`, `:48-71`, `:89-110`). It exports Chrome trace JSON
  (`:238-245`; property test `platform/tests/trace_event_properties.rs:1-60`). Fine in a dev tool, too costly to
  leave on.
- bevy times GPU passes with timestamp query sets and reads them back frames later, keyed by the frame that wrote
  them (`references/bevy/crates/bevy_render/src/diagnostic/internal.rs:188-230`). This is the join we lack: GPU time
  belongs to the frame that submitted it, not to the frame being built when the readback lands.
- rune's research targets measured present time (`presentedTime`, `wp_presentation`) and present-to-present
  deltas rather than frame times (`references/rune/research/13-research-latency-startup.md:73-84`).

## The common failure, and where we can be first

Every peer records **cost**: how long a phase or callback took. None records **causation**: which write made this
node's layout necessary. None records **outcome**: did re-running it change anything. Their detail is either
thresholded (LoAF at 5/50 ms, Zed at 500 µs) or too costly to leave on (Flutter, kael). Their field data therefore
cannot answer "was this work needed", and they rely on a developer reproducing the problem under a profiler.

We own every invalidation (a read invalidates one phase of one node, AGENTS.md), and every op already compares its
result in order to stop propagation. So we can count, for every op, **(where, why, ran, changed)** at the cost of an
increment. We can do it without thresholds, because counts aggregate by component path, not by instance. Self time from
spans on the ops that cost more than a clock read turns those counts into a flame graph with real time per component
per phase. Peers have neither the causation nor the outcome.

## Rules adopted from prior art

- A fixed-size per-frame record with an input-event id and present time (Android `FrameInfo`).
- Jank judged by deadline and present, forgiving buffer waits and stuffing (Android `JankTracker`).
- GPU time joined by the frame that submitted it (bevy).
- Work starts at the later of the frame signal and the first invalidation (Zed).
- Self time excludes nested children (Zed `self_duration`, pprof's flat/cum).
- Not adopted, per D298: trace detail kept in a ring and uploaded on a trigger (Chromium/Perfetto background
  tracing). Detectors only log `perf` incidents that carry their attribution and the offending frames' records.
- Export to pprof, speedscope and Chrome trace JSON (kael's export test shows the minimal required fields).

## What we design new (the gap)

1. Causal attribution: each op carries the `Why` that dirtied it (signal write, input, scroll, resize, animation,
   mail, timer, mount).
2. Outcome: each op counts `ran` and `unchanged`, so waste is a measured quantity.
3. Profiles aggregated by component path, with no floor, so per-row costs add up to a visible box. Each box carries
   real self time and its worst single op, per page.
