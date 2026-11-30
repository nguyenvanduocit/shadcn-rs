# Mounted bar geometry

GPUI Component derives the band scale from the current bounds and uses the
same bar frame for tooltip paint as for the bar. Its regression cases halve
the width by doubling the band count and check both positive and negative
bar frames. See references/gpui-component/crates/component/src/chart/bar_chart.rs:1158,
:1388 and :1471. A series coordinate alone cannot identify a grouped bar.

Chromium derives input geometry from the composited layer's visible rect,
clip and device scale, then emits that result into the input region.
See references/chromium/cc/trees/hit_test_data_builder.cc:67 and :152.
The rounded-clip case tracked in crbug.com/40572334 documents where a
bounding rectangle loses precision (hit_test_data_builder_unittest.cc:1113).

For issue 214, resolve the band's width and left edge with the drawing.
Hover should consume the resulting frame's view, series snapshot and mark
parameters. A pointer event must never evaluate application geometry again.
Retain the plot's nearest-point hover contract and locate grouped bars at
their painted centers. Check against fresh fixed-width plots and pixels.
