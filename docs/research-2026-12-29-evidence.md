# T-451 · What made this pixel change?

The workload is an agent inspecting a changed control in a layered app. Let
it find a current reader, its last repaint and the precise RGBA effect of a
draw. Keep scene reconstruction and app execution separate. Revisions in
[peers.lock](../tools/peers.lock) pin these local paths.

## Prior art

* references/skia/tools/debugger/DebugCanvas.cpp:120-135 describes commands
  disappearing from debugging when the recorder culls. Lines 159–201 and
  645–647 control command playback and visibility. Keep every recorded item
  eligible, including off-point reads that influence a blur. Test omissions
  against the final image. A prefix alone misses a later opaque cover.
* references/flutter/engine/src/flutter/display_list/display_list.cc:182-218
  dispatches recorded operations in order with an optional spatial filter.
  references/flutter/engine/src/flutter/display_list/display_list_unittests.cc:1138-1165
  varies paint state around one draw. Preserve the full property tree,
  reindex sliding content and change only the selected display in the clone.
* references/blink/core/paint/object_paint_invalidator.cc:48-82 classifies
  reasons for invalidation. references/blink/core/paint/object_paint_invalidator_test.cc:55-66
  checks reason and rectangle separately. Our repaint report also keeps the
  exact chunk key. A surrounding bounds hit could select a sibling or an overlay.
* The gap is the join with a Rust reactive graph. Read the last mounted
  dependencies including computed edges and match a published node's roles
  using the painter's existing key function. Keep logged writes separate from
  current subscriptions. Only an omission experiment certifies its own
  counterfactual. Revisit historical ownership if controllers need to query
  disposed readers after a remount.

## Failure classes and review

* 1–3, 60. Traversal uses live slot generations and reads links directly,
  never invoking a getter or installing a subscription. The inspector skips
  a stale identity. Application data readback requests block GPU replay.
* 4, 8, 40. Enumerate frame and display order. Match paths to live IDs and
  repaint IDs to chunk roles. A profile entry carries its first recorded
  cause. A write in the same frame alone cannot establish that cause.
* 11–13, 17. A separate GPU renderer and independent glyph caches isolate the
  experiment. The live canvas supplies actual bytes. The swatch's known
  area gives an independent expectation. Bound the omitted draws per command
  and keep a single replaceable checkpoint. No persistent per-frame image log.
* 38, 62. Scene replay consumes a fixed projection without advancing the
  scenario clock. Isolated generations change for each omission. The
  original display and its generation are restored before examining another
  chunk. A full replay must agree again after the experiment.
* Review expanded whole-frame computed reads, attribute and placement
  trackers and made the scope of GPU verification explicit. See the
  [workflow and limitations](frame-evidence.md).
