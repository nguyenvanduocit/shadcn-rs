# Clip tree, round 9: research before the fixes

The paths below are under `references/`. The checkout is sparse:
- Blink `core/input` (EventHandler, MouseEventManager) is absent.
- WebCore `page/` is absent.
- Ladybird `LibWeb/Page` is absent.
- rapier, parry and embree are absent.

Where a source is missing I say so and use what is present or the literature.

## 1. Hover after content changes under a resting pointer

### Flutter, `MouseTracker`
- **What it does.** After every frame it re-hit-tests every device at its last position.
  - `flutter/packages/flutter/lib/src/rendering/binding.dart:565-583`: `_handlePersistentFrameCallback` runs `drawFrame()`, then `_scheduleMouseTrackerUpdate()`, a post-frame callback that runs `updateAllDevices()`.
  - `rendering/mouse_tracker.dart:358-384`: `updateAllDevices` hit-tests each device's last event position. It diffs the last and next annotation sets (enter, exit, cursor).
- **Problem solved.** Content that moves under a resting mouse. The same diff serves events (`updateWithEvent`, `:301-340`) and frames, so hover and cursor have one source.
- **Non-positional events.** `_shouldMarkStateDirty` (`:212-228`) ignores `PointerSignalEvent` and position-equal events, so a non-positional event never moves hover. Our decision 3 has the same shape.
- **Bug it fixed.** `:406-408` cites flutter#41420, an annotation-order bug in enter and exit. It is unrelated to timing.
- **What still breaks, or does not apply to us.**
  - Flutter scrolls on the UI thread, so every visual change is a UI frame and the post-frame re-hit is free.
  - Its hover is against the frame just built, not the vblank it shows from (one or two frames early). Nobody notices.
  - It has no compositor-thread motion. A compositor scroll in our design makes frames the UI never builds, so "re-hit after every frame on the UI thread" would wake the UI once per compositor frame while the pointer is in the window. Round 8 measured that: 120 wakes against 12 over the row fixture.

### Chromium Blink
- **Content changes under the mouse.**
  - `third_party/blink/renderer/core/frame/local_frame_view.cc:2146-2150`: after every layout, `MarkHoverStateDirty()`. The comment there reads: "Fire a fake a mouse move event to update hover state and mouse cursor".
  - `core/frame/web_frame_widget_impl.cc:3310-3315`: every `BeginMainFrame` calls `RecomputeMouseHoverStateIfNeeded()`. The comment there says the dirty bit was not being cleared after scroll or layout in OOPIFs, which was the bug it fixed.
  - So Blink's rule is the same as Flutter's: hover is recomputed on the main thread at the next main frame after anything moved, against the current layout.
  - The fake move also updates the cursor. Decision 2 asks the same: hover and cursor come from one re-hit.
- **The compositor.**
  - cc hit-tests the active tree only for its own scroll decisions: `cc/input/input_handler.cc:1835-1843` (`HitTestScrollNode` on `ActiveTree()`) and `:975, :996, :1036`.
  - Hover after a compositor-only scroll waits until the scroll offset reaches the main thread in a commit. That lag is Chrome's open gap; it is not a model to copy.
- **What still breaks.**
  - Hover is against the layout, not the pixels: it can name a node the user does not see yet.
  - Hover lags compositor scrolls until a commit.
  - The TODO at `local_frame_view.cc:2147-2149` says it dirties hover even when the mouse is outside the frame.

### WebKit
- `Source/WebKit/WebProcess/WebPage/WebPage.cpp:4519-4528`: `dispatchFakeMouseMoveEventInFrame` sets the frame's last known mouse position and calls `dispatchFakeMouseMoveEventSoon()`, which requests a fake move at that position. That is all this file shows. Which scroll and layout paths call it is decided in WebCore (`page/EventHandler.cpp`, `page/LocalFrameView.cpp`), which is not in the checkout, so I make no claim about when WebKit re-hits. (Corrected in round 10: the round-9 text said "after scrolling and after layout" without evidence.)
- It is the same model as Blink: re-hit the current layout at the last position, coalesced by a timer.

### Ladybird
Not in the checkout.

### Android
- `core/java/android/view/ViewRootImpl.java:8242-8245`: `refreshPointerIcon` re-resolves the icon from the last hover event (`mPointerIconEvent`, `:7083-7087`), but only when a view calls `setPointerIcon` (`View.java:30955-30961`).
- I found no hover re-dispatch after scroll or layout in ViewRootImpl. Hover enter and exit after content moves wait for the next real hover event. That is the known gap; it does not solve this problem.

### What this says about decision 1
- Every working reference uses the same model: a pure re-hit at the last pointer position whenever content may have changed, run where hover is owned, with nothing predicted ahead.
- Our bug class (Codex 1, Opus I1) comes from storing a prediction made at admission (`OnScreen::presented` fills `moves` with the pointer of that moment; `compositor/mod.rs:912-922`). `point()` only stores the position and never re-checks.
- The simpler model that removes the class: keep no prediction state.
  - Computed in one place: `next_change(pointer, frame on screen now, frames pending their vblank)`. It returns the first pending vblank at which `under(frame, pointer)` differs from the frame on screen.
  - Run by the UI in `sample()`. The UI owns hover, as in Flutter and Blink. It runs at every UI idle, and the UI idles after every input it handles. Every `point()` happens before its input is sent to the UI, so the UI re-evaluates with the moved pointer without the platform thread doing any hit work.
  - Read outside the timeline lock (decision 6): clone the `Arc`s under the lock, then hit-test after it.
  - The render thread's wake on entry stays only as a wake hint for frames the UI has not seen. It compares the new frame with the one before it at the pointer as stored now (decision 2's key).
    - If the pointer moves afterwards, the UI re-evaluates when it handles that move.
    - If `point()` lands first, the render thread reads the new position.
    - Either order is covered, so the hint cannot be stale for longer than the input queue.
- This is decision 1 with its evaluation placed on the UI at `sample()` rather than in `point()` on the platform thread. It is the brief's design, not a different one.
- Why not Flutter's literal "re-hit after every frame on the UI thread": compositor frames would wake the UI. Measured: 120 wakes against 12.

## 2. Which layout a delayed click hits

- **Chrome:** the current layout. `local_frame_view.cc:2402-2409`: `UpdateLifecyclePhasesForHitTest` brings the lifecycle to `kPrePaintClean` before a hit, so a click queued across a relayout hits the new layout, text included.
- **Flutter:** the current render tree at dispatch. `gestures/binding.dart:407-431` hit-tests in `_handlePointerEventImmediately`. Down keeps its result for move and up (`_hitTests[event.pointer]`), so a gesture stays on the target it began on. Text hits read the live `TextPainter`.
- **Android:** dispatch walks the current view tree (`ViewRootImpl.java:8118`).
- **Where we diverge.** ADR-0015's "route in the frame the user saw" is original: none of the three does it.
  - Their behaviour is the bug the rule exists to remove: a click lands on what moved under it after the user aimed.
  - Since we route boxes in the frame shown, text must follow. Mixing the two (box from frame F, span or caret from live layout) gives answers that are in neither frame. That is exactly what Codex 2's PoCs show: span 1 against 2, caret 3 against 7.
  - So the rule should cover text (decision 4). The honest cost: the frame must carry the shaped layouts it painted, shared by `Arc` across frames as decision 4 says. This is memory Chrome and Flutter never hold.
- **Gesture continuation.** Flutter's sticky down target (`binding.dart:419-421, 428-431`) is a second rule we already have: a drag keeps its target.

## 3. Moving-object spatial indexes

### Box2D's `b2DynamicTree` (ported as box3d)
- **Membership.** It inserts and removes proxies one at a time (`makepad/libs/box3d/src/dynamic_tree.rs:554-616` `insert_leaf`, `:683-731` create, destroy and move).
- **Drift.** Fat AABBs (`constants.rs:72-79`, a margin of 0.125 of the extent) absorb small moves. A move outside the fat box marks its ancestors enlarged (`:735-770`). Each step rebuilds only the enlarged nodes (`:1623-1660` `dynamic_tree_rebuild(tree, false)`); `insert_leaf` rotates (`:284`).
- **The port's hybrid.** Under churn it refits and does a full rebuild every 8 steps (`broad_phase.rs:153-172`, "to keep the dynamic tree balanced under sustained churn"). The doc on `refit_and_clear_enlarged` (`:1713-1718`) says refit is correct but "does NOT rebalance, so a periodic full rebuild ... is needed to keep query cost low".
- **Quality metric.** `dynamic_tree_get_area_ratio` (`:808-829`) is the sum of internal node perimeters over the root's perimeter. It is a diagnostic only: nothing in box3d's maintenance reads it (`broad_phase.rs:153-172` decides by a churn flag and a fixed cadence). When to rebuild is decided by the enlarged flags (upstream) and, in the port's hybrid, by a cadence of 8 steps. Neither is a cost trigger we could borrow.
- **What still breaks.** The upstream TODO at `:1652-1653` says rebuild size and frequency should use a node-growth metric, not the enlarged flag. The cadence of 8 is tuned on one scene.

### Literature (not in references)
- Wald, Boulos and Shirley 2007 (deformable BVH refit): refit keeps queries correct, but quality degrades without bound under incoherent motion, so a rebuild is needed.
- Lauterbach et al. 2006 (RT-DEFORM): rebuild when a culling-efficiency or area measure degrades past a threshold relative to its last build.
- Kopta et al. 2012 (tree rotations): incremental rotations restore quality with no full rebuild.
- embree's `RTC_BUILD_QUALITY_REFIT` against a full commit: the application chooses.
- bevy has only a meshlet cull BVH on the GPU (`bevy_pbr/src/meshlet/cull_bvh.wesl`), not relevant.

### Bugs in our index
- **Membership (Codex 4).**
  - `Placed.shape` is packed once, from the spaces finite at the first frame (`crates/gui/src/clip.rs:788-794`).
  - A space finite later is in neither the tree nor `always`, so it is missed: warm `None`, cold `Some`. Box2D never has this bug because membership changes go through insert and remove.
  - Fix (decision 5a): repack when the set of finite spaces changes. That is `O(S log S)` only on a change; membership changes are rare (a space going to or from infinite bounds).
- **Drift (Codex 5, Opus P2).**
  - Refit with no quality check: a fresh frame whose spaces moved apart degraded the miss from 0.109 ms to 17.6 ms.
  - Fix (decision 5b, round 9): keep a cost at pack time, compare it after each refit, and repack past 2×. Round 9 weighed each node's entries by its area over the current root's area: SAH for points spread over the root.
  - **Round 10 (Codex 3, Opus I1).** That normalisation was wrong. One space far off (x = 1e8, or -1e6) makes the root huge, so the scattered nodes inside the region where points actually fall weigh almost nothing. The refit was kept, and a miss among the piles was 100–229× slower than a fresh pack.
    - **Trigger now (our own).** The SAH cost (MacDonald and Booth, 1990) makes the query distribution an explicit assumption. Our queries are pointer positions, which fall only in the window. So the cost is the expected entries tested by a point drawn evenly from the viewport (the window, in canvas coordinates): `1 + Σ_nodes count(node) · area(node ∩ viewport) / area(viewport)`.
      - It is computed under the same viewport for the packed tree and the refit; a changed viewport recomputes the packed cost.
      - We repack past 2×.
    - **What is borrowed and what is not.** The refit-or-rebuild structure is Lauterbach's (RT-DEFORM). The threshold of 2 is ours, a factor of the same order as theirs. It is checked by the counted tests (`clip::tests::one_distant_space_does_not_hide_spaces_that_scattered`, `a_shuffle_with_one_far_space_is_packed_again`), not borrowed: Box2D's ratio is a diagnostic and box3d's cadence of 8 is tuned on one scene.
    - **Why not a cadence.** It repacks rigid scrolls for nothing, and still leaves up to 7 bad frames.
    - **Why not the root at pack time.** The far space can already be there at pack.
  - Rotations (Kopta) would bound the cost per frame better, but they need a mutable pointer tree instead of the packed STR levels. They are not needed at a measured repack cost. I will record the 20k numbers to show it.
- **Bounded cost per frame.** Refit is `O(S)`. A repack is `O(S log S)` and only happens when quality halves or membership changes. Rigid scrolls never trigger it.

## 3b. With one input producer (the scroll decision: platform, then render, then UI)

- Under this flow the render thread sees every pointer move in order and owns the timeline, so stamping and `point()` move there. That matches Chromium, where the compositor thread receives input first and forwards it to main (`cc/input/input_handler.cc`). It does not change what hover is:
  - Chromium and Flutter both re-hit on the thread that owns hover, the main or UI thread (`web_frame_widget_impl.cc:3310-3315`, `binding.dart:565-583`).
  - The compositor thread only decides its own scroll targets (`input_handler.cc:1835`).
- **Option A.** The render thread re-evaluates `next_change` on each move and each frame entry, and publishes a deadline the UI reads.
  - It is correct only if every change of either input recomputes the stored deadline. That is the stored-prediction shape whose missed-recompute is this round's bug.
  - It also puts a hit test on the render thread for every pointer move, competing with frame pacing.
- **Option B (chosen).** No stored deadline. `sample()` on the UI computes `next_change` from the pointer and the frames pending, at read time.
  - It only needs `point()` to be called before the input reaches the UI. That holds under today's flow (the platform calls `point()` before it sends) and under the new one (the render thread calls `point()` before it forwards).
  - So B is independent of the scroll restructure, and keeps hover's one evaluation on the thread that owns hover.
- The render thread keeps one hit per frame entered, for the wake hint: the new frame against the one before it, at the pointer stored now.
- Both options are decision 1 as briefed (one function, re-evaluated when either input changes, read by `sample()`). Option B places the evaluation at the read. I proceed with B.

## 3b. With one input producer (the scroll decision: platform, then render, then UI)

- Under this flow the render thread sees every pointer move in order and owns the timeline, so stamping and `point()` move there. That matches Chromium, where the compositor thread receives input first and forwards it to main (`cc/input/input_handler.cc`). It does not change what hover is:
  - Chromium and Flutter both re-hit on the thread that owns hover, the main or UI thread (`web_frame_widget_impl.cc:3310-3315`, `binding.dart:565-583`).
  - The compositor thread only decides its own scroll targets (`input_handler.cc:1835`).
- **Option A.** The render thread re-evaluates `next_change` on each move and each frame entry, and publishes a deadline the UI reads.
  - It is correct only if every change of either input recomputes the stored deadline. That is the stored-prediction shape whose missed-recompute is this round's bug.
  - It also puts a hit test on the render thread for every pointer move, competing with frame pacing.
- **Option B (chosen).** No stored deadline. `sample()` on the UI computes `next_change` from the pointer and the frames pending, at read time.
  - It only needs `point()` to be called before the input reaches the UI. That holds under today's flow (the platform calls `point()` before it sends) and under the new one (the render thread calls `point()` before it forwards).
  - So B is independent of the scroll restructure, and keeps hover's one evaluation on the thread that owns hover.
- The render thread keeps one hit per frame entered, for the wake hint: the new frame against the one before it, at the pointer stored now.
- Both options are decision 1 as briefed (one function, re-evaluated when either input changes, read by `sample()`). Option B places the evaluation at the read. I proceed with B.

## 4. Verdict on the round-9 brief

The research supports decisions 1 to 7. One refinement to decision 1, which stays within its own text ("re-evaluated whenever either input changes ... the UI's sample() reads its result"):
- The evaluation runs on the UI inside `sample()`, with no stored `moves` list and no hit work on the platform thread in `point()`.
- That is the Flutter and Blink model of a stateless re-hit at the last position, applied only at the points where something can have changed: an input the UI handles, or a frame that enters and wakes it. The UI is never woken per compositor frame.
- I proceed with the brief.
