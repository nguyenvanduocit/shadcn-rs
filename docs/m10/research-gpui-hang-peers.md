# Peer hang/jank metrics (input for docs/research-2026-12-10-gpui-hang-journal.md)

Raw findings of the peer sub-agent, 2026-12-10. Items marked **[unverified]** come from knowledge, not vendored source.

Not vendored (gaps in references/): Chromium `third_party/blink/renderer/core/timing/` (EventTiming/INP, Long Tasks
observer) and `cc/metrics/` (DroppedFrameCounter, FrameSequenceTracker); androidx JankStats (only `compose/` vendored);
Android input dispatcher (ANR).

## A. Chromium Long Animation Frames (`references/chromium/third_party/blink/renderer/core/frame/animation_frame_timing_monitor.{h,cc}`)

- Thresholds `.cc:40-64`: long frame 50 ms, long task 50 ms, long script 5 ms; worker congestion 200 ms / idle gap 5 ms.
- Frame boundary state machine Idle/ProcessingTask/PendingFrame/RenderingFrame `.h:209-222`; frame opens at the first
  task that requested a main frame `.cc:494-501`, rendering at BeginMainFrame `.cc:167-183`, closes at
  RecordRenderingUpdateEndTime, long iff Duration() >= 50 ms `.cc:240`. A no-frame task >= 50 ms is its own entry
  `.cc:527-546`.
- Blocking duration `.cc:247-264`, `.cc:293-308`: running sum of per-task excess over 50 ms, only the longest task kept
  (O(1) memory, comment `.cc:295-297`); render time added to the longest task, minus 50 ms once. While a frame is pending
  only frame-attributed tasks or UI events count `.cc:474-478`.
- Attribution = top-level script entry point (`entry_point_depth_ != 1` ignored, `.cc:840`); scriptCount counts all,
  only >= 5 ms get ScriptTimingInfo `.cc:909-919`; reset per frame `.cc:270-272`, no top-N cap in source.
  Style inside layout subtracted `.h:156-159`, `.cc:1230-1237`. Pauses (dialogs, sync XHR) flagged `did_pause`, not
  removed `.cc:1241-1267`. Input tasks attributed to focused frame `.cc:435-440`; first UI event timestamp kept
  `.cc:1161-1166`.
- Exclusions: hidden widgets `web_frame_widget_impl.cc:1949-1951`; main-world only `.cc:853-858`; worker congestion
  with zero JS dropped (crbug.com/534893134, `.h:188-190`, `.cc:398-402`). Every frame to trace, only long ones to UKM
  `.cc:705-712`.
- Failure tests: `animation_frame_timing_monitor_test.cc:153` CrossOriginLivePromiseSettlementNotExposed, `:227`
  (attribution privacy leak); `:132` DetachChildLocalRootDuringFrameRelatedTask; crbug/352077677 `.cc:487-492`;
  crbug.com/378698650 `.cc:1122`; `performance_monitor.cc:87-90` crbug.com/337200890.
- [unverified] INP: 8 ms rounding, interactionId only for pointerdown/up, click, key; ~p98 (skip one per 50).
  Smoothness counts only frames expected while there is an update (idle frames are not expected).

## B. Android

hwui `references/android-frameworks-base/libs/hwui/JankTracker.cpp`:
- Jank iff GpuCompleted >= FrameDeadline (vsync timeline) `:209-222`. Buffer-stuffing forgiveness (> 0.1 interval
  early → only kHighInputLatency) `:194-217`.
- Blame only on janked frames `:46-61`, `:234-241`: MissedVsync, SlowUI >= 0.5×, SlowSync >= 0.2×, SlowRT >= 0.75×.
- Exclusions: phases > 10 s dropped ("it's an ANR") `:63-65`, `:237`; lockHardwareCanvas exempt `:67-74`; negative
  durations dropped `:124-129`. Idle excluded by construction (no draw, no FrameInfo).
- Bounded: 120-frame ring `JankTracker.h:99-100`; fixed histograms `ProfileData.h:99-110`, `.cpp:30-41`, `:175-185`.
- Versioned definition: legacy count kept beside deadline count `:102-168`; test `JankTrackerTests.cpp:88-110`
  legacyJankButNoRealJank (old metric over-reported); `doubleStuffed` `:112`, `doubleStuffedThenPauseThenJank` `:149`,
  `doubleStuffedTwoIntervalBehind` `:199`. Davey frames >= 700 ms logged (b/70339576) `:243-254`.
Choreographer `core/java/android/view/Choreographer.java:1013-1050`: skippedFrames = jitter / interval, warn >= 30
`:151-154`.
SurfaceFlinger FrameTimeline `references/android-frameworks-native/services/surfaceflinger/FrameTimeline/`:
- ±2 ms thresholds `FrameTimeline.h:107-113`; late present + late finish → AppDeadlineMissed `.cpp:681-686`; late
  present + on-time finish → SF blame `:661-680`; stuffing moves deadline `:646-660`; Partial vs Full `:617-621`;
  expired prediction `:581-592`; no token unclassified `:594-597`; invalid fence Unknown `:571-578`.
- Bounded: 500 tokens `.h:380`, `.cpp:894-903`; 64 display frames `.h:556`.
- Tests: `FrameTimelineTest.cpp:2460` jankClassification_appDeadlineAdjustedForBufferStuffing (`:2542-2545`), `:290`
  droppedFramesNotUpdated, `:2594` presentFenceError.
- [unverified] JankStats: janky if duration > expected × jankHeuristicMultiplier (2.0), PerformanceMetricsState per
  frame; ANR input timeout 5 s.

## C. Flutter FrameTiming

- Phases `references/flutter/engine/src/flutter/lib/ui/platform_dispatcher.dart:2143-2174`; derived build, raster,
  vsyncOverhead, totalSpan `:2276-2299`.
- No jank verdict in engine; consumer compares to budget, totalSpan for latency `packages/flutter/lib/src/scheduler/binding.dart:286-296`.
- Bounded delivery `shell/common/shell.cc:1876-1942`: batch 100 frames or 1 s (release), first frame immediate,
  comment on 120/240/1000 fps `:1904-1915`; nothing recorded without a callback `:1886-1888`; tests
  `shell_unittests.cc:801`, `:1655`.
- Phase order state machine `flow/frame_timings.h:35-41`; out-of-order tests `flow/frame_timings_recorder_unittests.cc:131,140`.

## D. Apple MetricKit [unverified]

Hang = main runloop unresponsive >= 250 ms; hang rate = seconds of hang per hour of foreground use (background
excluded), ~24 h aggregates; MXHangDiagnostic adds a stack sample.

## Synthesis

Chromium: no denominator, entries aggregated (INP ~p98). Android hwui: denominator = drawn frames. SF: presented or
dropped frames with severity. Flutter: raw phases, no verdict. MetricKit: the only time-based denominator
(per foreground hour). Every peer keeps metric versions or forgiveness rules because naive "duration > budget"
over-reported.
