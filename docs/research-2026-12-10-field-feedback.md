# Draw attribution at startup (D325)

SurfaceFlinger retains each surface frame's presentation state. When a fence
signals after one frame was dropped, the dropped frame keeps a zero present
time. The test checks that independently of its recorded drop time
(`references/android-frameworks-native/services/surfaceflinger/tests/unittests/FrameTimelineTest.cpp:290–315`).
Jank classification also recognizes the dropped frame
(`references/android-frameworks-native/services/surfaceflinger/FrameTimeline/FrameTimeline.cpp:435–436`).

Viva saves a painted frame's counters at handover and completes the waiting
line on presentation. A missing platform report flushes the line without a
presentation time, and a callback with no waiting frame does nothing
(`references/viva/internal/frametrace/frametrace.go:282–303,325–348`).

Our compositor can skip several UI commits in one draw. Its covering present
can finish their latency records, but only the exact drawn commit owns the GPU
counters. The referee must distinguish supersession, renewal and compositor-only
work even when adjacent frames have identical timestamps or counts. A startup
frame with zero UI work must stay silent while the first draw completes.
