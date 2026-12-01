# PLOT-HOVER: one resting-pointer judgement (architect, D149)

Round 1 failed on five findings with one cause: `settle_drawing_hover` was a second resting-pointer path. It
re-hit a remembered plot by id, in laid coordinates, with its own state. This note gives the rule for round 2.

## Rule

The resting pointer has one judgement: `hover_at` → `locate` → `Shown::hit` over **the frame on screen**. One
hover state, written in one `commit_hover`, holds both the node chain and the hovered drawing's result.
This is ADR-0015's standing rule ("hover follows the frame on screen"; r11 "`Shown` is the only way input reads
geometry"; latency "one frame for everything") applied to drawings. It is not a new contract. Round 1 broke it
with `Shown::new(frame, None, ..)` and `laid_content_box`.

1. **Frame judged: the presented frame.** Not the frame about to be painted. A sibling bound to `on_hover`
   paints in the frame after the one that shows the change: exactly one frame later, never two. Node hover
   styles behave the same today. The brief's "in the frame that paints the changed plot" is withdrawn.
   Same-frame needs one of two things before paint. The first is a hit table for the new frame: `painted()`
   is a full fresh paint, and a layout-side hit index would be a second hit rule. The second is paint twice.
   Either way, the prediction is wrong while the compositor scrolls ahead of the UI (ADR-0015), and that
   brings back findings #3 and #4 as flicker between two judgements. Chrome (`local_frame_view.cc:2146-2150`
   marks hover dirty after layout, `web_frame_widget_impl.cc:3310-3315` recomputes it at the next
   BeginMainFrame) and Flutter (`mouse_tracker.dart:358-381`, post-frame) also accept one frame.
2. **Pipeline position.** These steps already run, and the change adds no new step:
   - **A pointer move.** `route` → `pointer_moved` → `hover_at`, in the frame it was routed in.
   - **A resting pointer.** `Pipeline::converge` runs once per `(pointer, presented frame)` key (`hover_key`,
     `checked`). It runs after commit for an inline compositor (`app.rs:1223`) and at idle and vblank for the
     render thread (`app.rs:2028`).

   Nothing hover-related runs in the layout loop. Each new presented frame is judged once. Enter, leave and
   each mark change are told once, because the state compares the old and new values before anything is told.
3. **Composition with the window hit test.** The drawing is queried only when `Shown::hit` returns that
   drawing node. The window rule (`clip::hit_in`) has already decided occlusion, ancestor clips, the modal
   floor, inert and hidden nodes, and the compositor's scroll and motion. The query never re-decides them.
   - **Node space.** The query runs in the node's own space through the same `Shown`: the point from
     `Shown::local`, against the content box *as shown*.
   - **Anchor.** The resulting anchor is mapped back to window coordinates through the same `Shown` (the
     `rect_on_screen` path, `plot.rs:673`'s promise).
   - **Picture.** The query uses the picture that the presented frame painted, not the laid one. Round 2 adds
     a side table on `Presented`, shared as `ShownTexts` is: `(NodeKey, Drawing, content box)` for drawn nodes
     whose picture is interactive (`hover_radius` is set). It is shared by `Arc` while unchanged. The handler
     still comes from the laid frame by identity, as with spans (ADR-0015 r11). This matters for the render
     thread: the laid frame can be a commit ahead.
4. **One state, one stream.** The drawing handler sees the distinct values of `Option<Hover>`, starting from
   `None`. The rules:
   - It is told `Plot(v)` only when `v` differs from the last value told, so leaving from `None` tells
     nothing.
   - When the drawing node leaves the chain, its value is `None`.
   - `with_plot_hover` ignores `Boundary` events. The drawing's value is written inside `commit_hover`, and
     its call is queued in the same `told` list (written first, then told; ADR-0015 r12 and r13).
   - Removing the node clears the value without a call. The owner gate is unchanged.
5. **Bounded.** There is at most one judgement per presented frame and one per routed move. A handler's write
   only dirties the next frame. A handler that changes its own plot gives one judgement per frame, never a
   loop inside a frame. It is wrong app code, and the frames it keeps coming are its own.
6. **Cost.**
   - **Steady frames.** Nothing is presented, so nothing is judged.
   - **Pointer not over an interactive drawing.** One content-kind check on the node already hit.
   - **Over a drawing.** The query is skipped when the key `(picture Arc ptr, node-local point, shown
     content box, scale)` is unchanged. Otherwise the plot's indexed search runs, at O(log n), never per point.
   - **The side table.** One entry per interactive drawing. Nothing is added per ordinary node, and the
     16-byte hover slot is kept.

## Deleted from round 1

- `settle_drawing_hover` and its call in `InputState::settle` (`interact.rs:3640`).
- `HoveredDrawing.seen` (the epoch, end and scale key). The key in point 6 replaces it.
- In drawing hover: `laid_content_box`, `Shown::new(frame, None, ..)` and the laid `event.area`.
- The `Boundary(false) => update(&None)` arm in `with_plot_hover` (`element.rs:632`).
- Writing `drawing_hover` outside `commit_hover`.
- The "first frame" swatch assertions in `plot_marks.rs`. They become "by the frame after the one that
  presented the change, and at settle".
- Kept: `PlotPicture::hit` and the geometry it shares with paint (c2449457), `hover_radius` in the picture,
  `HoverEvent::Plot` in the existing slot, the owner gate, recording before the call, clearing on removal, and
  the `content_measure` integration tests (settled comparison).

## Failure classes (red before code)

| Class | Test |
|---|---|
| 1 | A drawing handler panics in `tell_hover`. Hover stays whole, and the next change tells it again. |
| 2 | A handler appends to or narrows its own plot. There is one judgement per frame, and the log has no repeats. |
| 3, 19 | The plot is removed while hovered, then a former source is written. No call follows. |
| 8 | Another instance replaces the plot at the same path. The new instance is not told the old result. |
| 11 | The referee is a fresh mount hovered by a real move. Broken variants below. |
| 13 | The side table is shared while unchanged and bounded by the number of interactive drawings. |
| **26 (new)** | **A second path to one judgement.** A feature re-derives a result that a shared path owns (hit, hover, focus, the shown frame) by remembered identity, and skips that path's rules (occlusion, clip, modal, coordinate frame) and its state. *PLOT-HOVER r1: a re-hit by id ignored an overlay, an ancestor clip and the compositor scroll, and told a leave twice.* The engineer adds the class to `docs/failure-classes.md` in round 2. |

## Generator steps (`plot_marks.rs` seeded resting-pointer generator)

Each step is a seeded op. The probe must also move outside the plot. The ops:

- **Resize across the pointer.** The plot grows into the pointer and shrinks away from it.
- **Data.** A point is appended, or a bar is narrowed.
- **Overlay.** A sibling moves over the probe, then off it.
- **Clip.** An `overflow(Hidden)` ancestor shrinks and grows across the probe.
- **Scroll.** A wheel step in a scroller holding two plots.
- **Modal.** A modal layer opens and closes.
- **Inert or hidden.** The plot or an ancestor is toggled.
- **Leave.** The pointer leaves the window and comes back.
- **Replace.** The plot is removed and added again, with the same key and with a new key.
- **Feedback.** A handler-side write to the plot.

At least one seed runs with presentation lagging the commit (render-thread timeline), so the laid picture is
ahead of the shown picture.

The referee checks every step after settle:

- A fresh identical scene, hovered by a real move at the same pixel, gives the expected `Option<Hover>`. This
  includes its anchor in window coordinates.
- The stationary log equals the sequence of distinct referee values, with no equal neighbours. Its last value
  is the referee's.
- The swatch pixel matches by the frame after the one that presented the change.
- Steady frames run zero queries and zero paints.

Each of these broken variants must fail the referee:

- re-hit by id (overlay, clip and modal steps)
- laid box or anchor (scroll step)
- a leave from both boundary and drawing (no-repeat check)
- no re-judge on a presented picture change (append step)

## Revisit

Revisit this if field data or a measured streaming-chart workload shows the one-frame offset is visible. One
example would be highlight lag beyond one mark width at the target stream rate. The design to try then: judge
the commit's own hit table after paint, using the compositor's last known scroll, with the same state. Paint
already builds that table, so there is no second hit rule.
