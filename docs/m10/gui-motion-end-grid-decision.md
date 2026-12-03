# GUI-MOTION-END r2: endpoints that rest on different grids (architect, 2026-12-03)

**Decision: option (b).** When a live transform track runs between two resting states whose recording
grids differ (snapped identity and unsnapped scale or turn, as in Sonner hover), paint records the subtree
**once per endpoint grid** at the commit that starts or retargets the track. The compositor plays the
**flight chunk** under the sampled transform for the whole run. On the frame whose sample reaches the
deadline, it shows the **destination chunk** under the destination transform. Every run stays compositor-only.
The UI does no per-frame paint, and a steady frame does not redraw.

**Invariant (owner: paint/compositor, ADR-0016).** The frame at t=0 equals the cold resting frame of the
source. The deadline frame equals the cold resting frame of the destination, pixel for pixel. Between them, the
subtree is the flight chunk under the sampled transform.
- Flight chunk = the chunk the previous frame showed. At the start of a run, that chunk is the source's resting recording.
  A retarget keeps the flight chunk, so the retarget frame does not move, and re-records only the destination chunk.
- If the two grids match, the run has one chunk and nothing changes from today. This covers ordinary slides
  and enter zooms. The second recording exists only while a run with mismatched grids is live, and retirement drops it.
- Idle nodes keep their historical static grid. The live-track predicate decides "moving", as round 1 required.

**Why.** The grid switch is inherent. Any design has to show unsnapped edges on one frame and snapped edges on
the next. The only question is which frame does it and who pays for it. Option (b) puts the switch on the deadline frame,
where both endpoints are exact, and costs one extra recording per run instead of one per frame. Chromium cc
does the same thing with a commit at the end. During a run it skips snapping for any node with
`to_screen_is_potentially_animated` (references/chromium/cc/trees/property_tree.cc:913-917). It also holds raster
scale at the maximum animation scale (references/chromium/cc/layers/picture_layer_impl.cc:1415,1433-1441). After
the run, the main thread re-commits snapped content at the ideal scale. That re-commit is where Chrome
shows its known end-of-animation pop. We remove the pop because the resting content is already recorded before the
deadline, so we never wait for a commit after it.

**Rejected.**
- (a) Unsnapped for the whole run, snapped at retirement. Its deadline frame is either unsnapped, which brings back the
  round-0 pop, or it is the snapped resting frame, which is (b) without the second recording ready in time.
  It also gets the scaled source wrong if the source rests snapped.
- (c) Snap in the compositor. A property-tree node can snap its own translation, as cc's `snap_amount` does. Our
  resting snap, however, rounds every descendant edge (`paint.rs` descendant snapping), and a transform cannot
  express that. This option would move recording into the compositor and grow the property tree for one transition shape.
- (d) A path sampled on the UI thread. It must still choose a grid on every frame, so it has the same switch frame as (b).
  It also pays for a main-thread paint per frame and puts a UI stall on the input-to-photon path of a hover.
  This loses performance the targets need and buys no guarantee. Withdraw it.

**Tests the engineer adds (red first, plain and `GUI_COLD_CHECK=1`).**
1. A gui fixture of a Sonner-hover shape. A group scales from 0.95 to 1 and contains a fractional child, for example 9.49×12.49 at
   (12.49, 14.51). Run both directions. The t=0 frame must equal a cold mount at the source. The deadline frame
   must equal a cold mount at the destination. Both checks are byte-exact readbacks.
2. The same fixture retargets at 50% back to the source. The retarget frame equals the previous sample's pose, and
   retirement equals a cold rest at the source.
3. Compositor-only: a `<NAME>-MEASURE` count of UI paints during flight is 0 after the start commit, listed in
   `tools/measures.txt`.
4. A broken variant that plays a single chunk, either source or destination, fails test 1. This shows the referee catches the bug.
5. Generator: the presence/motion generator draws endpoint grids independently, covering identity, fractional scale and turn,
   and random retargets.

**Revisit if.** (i) A workload holds many runs with mismatched grids at once, such as hover-scale on rows of a
long list, and the second chunks exceed the per-frame chunk or memory budget (performance-dx-lead).
(ii) MOTION-CHECK or field data shows the switch frame as a visible jump; then consider a crossfade of 1–2 frames.
(iii) Resting snapping moves into the compositor for another reason, such as per-frame glyph snapping, which would make (c) free.
