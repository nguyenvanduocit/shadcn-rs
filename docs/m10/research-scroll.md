# Scroll round 9 — research phase (scroll agent, 2026-11-25)

Question. Scroll has looped nine rounds. Is there a simpler model, in real implementations, that removes whole classes of the bugs we keep finding? The round-9 decisions are checked against it.

State of the tree when research began: it compiles. Round-9 items 3 (linear commit) and 5a/5b (reach buffer, `add` clamps first) are coded and pass their PoCs. Items 1 (replay by identity) and 2 (motion owned by a mount) have failing PoC tests and no fix yet. Item 4 (Through wait bound) is not started.

## 1. Chromium

### 1.1 One producer of main-thread input: the compositor thread

Chromium has one producer of main-thread input. Every input event reaches the compositor (input) thread first. `InputHandlerProxy` either handles it there or forwards it, in arrival order, to the single `MainThreadEventQueue`:

- `third_party/blink/renderer/platform/widget/input/widget_input_handler_manager.cc:785-795`: "The InputHandlerProxy will be the first to try handling the event on the compositor thread … either ACK the event as handled to the browser or forward it to the main thread."
- `:1132-1142`: an event the compositor did not consume goes to `input_event_queue_->HandleEvent(...)`.

**Problem it hit.** It did not hit ours. The main thread never receives input from two places, so a click can never overtake a wheel the compositor saw first. That is our RC2 / Codex r8 #2 class.

**What still breaks.** The main thread learns the compositor's scroll delta only at `BeginMainFrame` (`PullDeltaForMainThread`, `cc/trees/property_tree.cc:2108`). A click dispatched as a non-rAF task before the next BMF sees the stale offset. "Wheel, then Top" can therefore end below Top in Chrome; ADR-0032 option B names this gap.

**Why it costs Chrome nothing.** The compositor thread never blocks on the GPU (presentation happens in the GPU/viz process), so the hop adds microseconds.

### 1.2 Main-thread queue: coalescing and rAF alignment

`main_thread_event_queue.cc:150-193` coalesces only adjacent events of the same class. Rule: "StopIterating" when an event cannot coalesce, so no event is reordered across another. rAF-aligned events (moves) wait for the frame (`:646`, `:761`).

`:692-696` refuses to pass a non-rAF event: "Do not pass a non-rAF-aligned event to avoid delivering raw move events and down/up events out of order to js."

Lesson: coalescing never crosses a different event. Our `HeldMoves` keeps this rule (flush before any other input, `window.rs` ui_loop).

### 1.3 Deltas belong to an element identity that is never reused

- `PaintLayerScrollableArea::GetScrollElementId` (`third_party/blink/renderer/core/paint/paint_layer_scrollable_area.cc:3365-3368`) builds the id from `GetLayoutBox()->UniqueId()`.
- `NewUniqueObjectId` (`third_party/blink/renderer/platform/graphics/compositor_element_id.cc:11-14`) is a process counter, so a re-created box gets a new id.
- Applying a pulled delta finds the node by that id. If there is none, nothing is applied: `cc/trees/property_tree_layer_list_delegate.cc:52-82` (`if (auto* scroll_node = scroll_tree.FindNodeFromElementId(id))`).
- On commit, synced offsets for ids the main thread no longer has are erased, and their sent delta is cleared: `cc/trees/property_tree.cc:2204-2218`.

This confirms round-9 decision 2 (motion owned by a mount; a delta for a gone mount is dropped; the id is minted, not derived from the key). Blink mints the id per LayoutBox. Our equivalent is per scroll holder: a ScrollHandle (or a window-state entry, which is itself the persistent identity).

### 1.4 Storage is one synced value per element

The impl side keeps one `SyncedScrollOffset` per element: main base, pending, active, sent delta (`property_tree.h:62`, `:756`). `PushScrollUpdatesFromMainThread` (`property_tree.cc:2196-2260`) loops each map once, so a commit is O(elements).

There are no runs. Chromium needs none because the main thread pulls only at BMF (one snapshot point). Our runs exist only to give each UI input its own snapshot point. See §5.

### 1.5 Aborted commits

`client_layer_tree_host_impl.cc:78-90` (`BeginMainFrameAborted`, `main_frame_applied_deltas`), `property_tree.cc:2282`. Already cited in ADR-0032.

## 2. Android (frameworks-base, frameworks-native)

`Choreographer.CALLBACK_INPUT` (`core/java/android/view/Choreographer.java:280`, run at `:1097`): batched input is consumed on the UI thread, first in the frame. RenderThread never scrolls, so there is one producer and one consumer.

`ScrollView` / `OverScroller` and `InputDispatcher` are not in our `references/` checkout (`find` returns nothing), so no line citations. From the public source: `ScrollView.scrollTo` does not abort a running fling, while `smoothScrollBy` and `fling` call `abortAnimation`.

Lesson: Android avoids our whole problem by never scrolling off the UI thread. That is not an option under ADR-0015's latency goal.

## 3. Flutter

All pointer events reach the UI isolate in one queue: `packages/flutter/lib/src/gestures/binding.dart:300` (`_pendingPointerEvents`), flushed in order (`:297`, `:341-344`). `resampler.dart` resamples moves at the frame.

`ScrollPositionWithSingleContext.jumpTo` (`packages/flutter/lib/src/widgets/scroll_position_with_single_context.dart:197-207`) runs `goIdle()` (stops the ballistic, i.e. synthetic, activity), forces the pixels, then `goBallistic(0)`. This matches our I4: a jump clobbers synthetic motion only. Here too the UI thread scrolls, so there is one producer.

## 4. Deterministic replay

- **rr** (O'Callahan et al., USENIX ATC 2017, "Engineering Record and Replay for Deployability") records each nondeterministic input at its exact program point. That point is the retired-conditional-branch count plus registers, i.e. its identity in the one execution order. It is never a count of some derived stream.
- **ReVirt** (Dunlap et al., OSDI 2002) logs each asynchronous interrupt by its position in the guest's instruction stream (branch count plus PC).
- In both, the log is written by the party that defines the order, so replay feeds it sequentially.

Our Follow fails (Codex r9 I3, Opus r9 I1) because it pairs UI takes with raw platform events by count. The take stream is derived from the raw stream through coalescing, so the counts diverge. Decision 1 (key by platform sequence) fixes the pairing, as rr would. It still records order from two writers (the platform thread's events, the UI's and the render thread's observations) and reconstructs their interleaving.

## 5. Verdict: a simpler model exists, and it differs from the brief

Every source that orders input correctly has **one producer of UI-bound input that also owns scroll**: Chromium's compositor thread, or Android's and Flutter's UI thread. The latter scrolls itself. We have two producers (the platform sends input straight to the UI; the render thread hands wheels to the UI and moves scroll). Three of our recurring bug classes come from that:

- **RC2 (r8), reordering.** Fixed with InOrder plus `Through(w)`.
- **The residual race** (take before applied). Closed by the Through wait, but with a latency cost to bound (decision 4).
- **Replay** needing cross-thread observations and pairing (RC3 r8, decision 1 r9).

**Proposed model ("Chromium's input thread, with a per-input pull").** The platform sends every input to the render thread, in order. The render thread:

1. applies wheels as now;
2. for each UI-bound input (its own forwarded clicks and keys, and wheels it hands to UI handlers), pulls the deltas its applied wheels moved since the last pull. This is `PullDeltaForMainThread` done per input, not only per main frame;
3. sends the input to the UI with that delta attached;
4. at a grant, does the same into the `MainFrame` token.

The UI applies an input's attached delta just before handling it, which is our I2 with no outbox take.

What goes away:

- runs, cuts, `applied`, `through` and `open_due`;
- the grant cut;
- `Numbering`'s cut messages, `ToRender::Cut`, `FromRender::Through` and `InOrder`;
- the residual race, by construction: the render thread pulls after applying every earlier wheel.

The outbox shrinks to cc's `SyncedScrollOffset`: per element, what was sent and not yet in a committed base. One entry per element per commit in flight; commit is O(elements); abort keeps "sent".

Replay becomes rr-style. The render thread, which defines the order, writes every line: raw event, applied wheel, forwarded input with its pulled delta, grant, commit or abort. The UI's coalescing is deterministic given its queue order, which is the logged order. Follow and all `obs` pairing go away; Codex r9 I3 and Opus r9 I1 cannot occur.

Kept unchanged: I3 (owed and clamped), I4 (base plus untaken; clobber only synthetic; drop deltas of gone mounts, §1.3), I5, I6, I7.

**Cost, and the evidence that decides it.** Every UI-bound input, not only one after a wheel, waits for the render thread to take it. Ours blocks in the surface acquire until the vblank (`compositor/thread.rs:166-169`, `:906`, `wait_vsync`), and Chromium's compositor thread does not. While frames are drawn, a click could wait up to one frame interval plus draw time. Today's Through wait pays the same, but only after a wheel. Two remedies:

- (a) Make the acquire wait interruptible: wait on the render queue and the frame-pacing signal together, and acquire only when the vblank is due. That needs changes to the render thread (the clip agent's file); or
- (b) keep the platform-to-UI path for input and keep Through, i.e. today's design.

To choose, measure render-thread queue latency (p50/p99 from send to take) with frames drawing at 60/120 Hz, with and without (a).

### Round-9 decisions checked against the sources

- **Decision 2, motion owned by a mount.** Confirmed by §1.3. Unchanged under either model.
- **Decision 3, linear commit.** Confirmed by §1.4. Done. Under the proposed model it becomes trivially linear, since runs disappear.
- **Decision 1, replay keyed by platform sequence.** Correct in principle (§4), but it treats the symptom of two writers. Under the proposed model it is replaced, not needed.
- **Decision 4, Through bound.** The bound is up to one render-thread blocking acquire (≤ one frame interval plus draw). Under the proposed model the same bound applies to all input unless remedy (a) lands. The stale "residual race / future remedy" text is wrong under both models: the Through wait already closes the race.

**Recommendation.** Stop before items 1 and 4 and let the coordinator choose:

- (A) the proposed single-producer model, a larger change touching the render thread and window input plumbing, ideally with remedy (a) and a measurement first; or
- (B) finish the brief as written (two producers, Through, replay by sequence), documenting the bound.

Item 2 (mounts) is the same under both, and can proceed now.
