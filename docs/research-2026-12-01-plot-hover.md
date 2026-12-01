# A stationary pointer over a changing plot

Blink marks hover dirty after layout so the cursor and mouse boundary events
follow the new geometry. Its comment calls this a fake mouse move and records
the cost of doing it even outside the frame
(`references/chromium/third_party/blink/renderer/core/frame/local_frame_view.cc:2146–2150`).
An out-of-process iframe could retain its dirty bit after scrolling or layout.
Blink checks it in BeginMainFrame
(`references/chromium/third_party/blink/renderer/core/frame/web_frame_widget_impl.cc:3310–3315`).

Flutter schedules a post-frame device update in
`references/flutter/packages/flutter/lib/src/rendering/binding.dart:582`.
It hit-tests the last event position, replaces the old annotations, then
delivers a frame-driven update (`references/flutter/packages/flutter/lib/src/rendering/mouse_tracker.dart:358–381`).
GUI already distinguishes these updates from pointer motion. A plot needs
one further comparison because the node can remain the same while its mark
changes. Its callback can update a tooltip, so the pre-paint settling pass
must see changes to a hovered plot's mounted picture.

Zgui's scroll regression samples the composed colours of rows, including rows
whose hover colour eases. It detects stale painted hover surviving on multiple
rows (`references/zgui/crates/zgui-ui/tests/scrolled_damage.rs:277–317`).
The equivalent plot referee is the mark colour at a fixed pixel paired with
the result from hovering a freshly mounted plot at that pixel.

GUI input owns the pointer and mounted geometry. Plot owns the meaning of a
hit. Reuse the mounted drawing and its indexed hit query on a change of
picture, pointer or content box. Keep the existing public Plot::on_hover
callback so chart callers need neither a second geometry calculation nor a
subscription to every series. A steady pointer over the same picture and box
needs no further query. At millions of points, a series scan or one listener
per point would invalidate this choice.
