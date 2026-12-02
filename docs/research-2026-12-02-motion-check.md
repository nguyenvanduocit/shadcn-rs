# Research: MOTION-CHECK (2026-12-02)

The verification owner is gui. A user closing an overlay should see its declared
exit through retirement, including when the compositor draws between UI commits.
One final screenshot cannot observe a single incorrect refresh in that interval.

Chromium's cc test draws backdrop blur over a pattern and compares output with
a reference image. It documents platform readback differences of one or two
levels (references/chromium/cc/trees/layer_tree_host_pixeltest_filters.cc:93–128,
157–199, crbug.com/259915). Chromium's WPT animate-bg-color-with-change-during-delay.html
(third_party/blink/web_tests/external/wpt/css/css-animations, lines 31–48)
seeks actual animations to the phase boundary and midpoint before taking a
screenshot against a separate reference. The cc animation test installs a
timed opacity transition (cc/animation/animation_unittest.cc:144–152).
Chromium explicitly enables pixels in normally non-rasterizing tests with
`--enable-pixel-output-in-tests` (ui/compositor/compositor_switches.cc:12–13).
Use a rendered image and explicit
deadlines here too. The local headless GPU supplies pixel output directly.

Flutter's WidgetTester.pump advances simulated time and renders a frame.
pumpAndSettle loops while frames are scheduled and has a timeout
(references/flutter/packages/flutter_test/lib/src/widget_tester.dart:655,695–726).
matchesGoldenFile captures the rendered repaint boundary
(packages/flutter_test/lib/src/matchers.dart:476–480,591). Its control test
asserts the number of pumps and exercises a repeating animation that cannot
settle (packages/flutter_test/test/widget_tester_test.dart:295–315).
Use individual display ticks throughout an interaction, including the first
refresh after retirement. Settling directly to the end loses those observations.

Our gap is the independently advancing compositor. Sample the previous commit
at the new frame time, and compare with the UI result when both have the same
input. Use an independent raster of the declared scene where the two paths
could share the same defect. A two-level absolute RGBA8 tolerance applies per
channel and per pixel. Revisit if a pinned incorrect frame falls within that
tolerance or a correct frame consistently exceeds it.
