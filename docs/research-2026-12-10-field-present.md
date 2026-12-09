# Research note: FIELD-PRESENT (ADR-0051 §4.3, §10, §14 row 5)

Task: the render thread keeps a `PresentRecord` per frame in every build, with shown-by, GPU time joined by
sequence, input-to-shown and one scroll gesture as one unit. ADR-0051's peer section covers attribution and the
pool; it has no peer section for presentation feedback, so this note is it.

## Peers read

**Chromium cc / viz: presentation feedback by frame token.**
`references/chromium/cc/trees/presentation_time_callback_buffer.cc:88-126` (`PopPendingCallbacks`): every
registration with a token at or below the presented token is resolved by that presentation, in order; a
registration whose own frame never showed is resolved by the later frame that did. A failed presentation keeps
the "successful" registrations for the next one (`should_keep_info`, lines 107-113).
`references/chromium/cc/trees/layer_tree_host_impl.cc:2360-2380` (`DidPresentCompositorFrame`) joins the
feedback by `frame_token`, never by arrival order. `references/chromium/components/viz/service/display/display.cc:232-259`
keeps the swap timings of a draw and joins the later `OnPresent` feedback to them.

- Rule adopted: **a present resolves every pending input span whose grant is at or below the grant its commit
  answers** (the token rule), and a draw whose present failed hands its spans to the next present. So every
  input gets exactly one shown-by, even when a commit is superseded before it is drawn or a present fails.
- Failure it avoids: inputs of a superseded or failed frame left unresolved forever, or counted twice.

**Zed / GPUI profiler: input latency at the presentation timestamp.**
`references/zed/crates/gpui/src/profiler.rs:2098-2120` (`records_input_latency_at_the_frame_presentation_timestamp`):
input latency is the present time minus the first input of the frame, and several inputs in one frame are one
sample; `:2123-2136` (`excludes_input_that_arrives_during_a_draw`) counts an input that arrives while a frame is
drawn as the next frame's, not this one's. `references/zed/crates/gpui/src/profiler.rs:963-968` (`PresentTiming`)
keeps the present's start and end.

- Rule adopted: input-to-shown is the shown-by time minus the **oldest** input of what the present shows first; an
  input handed on after a grant belongs to the next grant (the render thread's channel order is the UI's order,
  ADR-0033).
- Gap: Zed records present time as the time the present call returned (`present_end`), not when the display
  showed the frame, and only behind its `profiler` feature.

**Flutter: `FrameTimingsRecorder`.**
`references/flutter/engine/src/flutter/flow/frame_timings.h:25-152`: one recorder per frame, made at vsync, with
vsync, target, build, raster start and raster end, keyed by frame number, and carried in release builds
(`FrameTiming`). `references/flutter/engine/src/flutter/flow/frame_timings_recorder_unittests.cc:212-253` test
that each phase is recorded once, in order. Rule adopted: one fixed record per render-thread frame, keyed by a
sequence, with vblank, target, drawing and submitted times, in every build. Gap: Flutter's raster end is the CPU
submit, not GPU completion; GPU time per frame is not joined.

**Known failures.** `references/fuchsia/src/ui/scenic/lib/scheduling/frame_scheduler.h:30-39` (fxbug 42098890,
42149510): with several render passes, "render done" is the furthest pass, and with several displays there is
no single presentation time. Our GPU span is first stamp to last stamp of the frame's passes, and a present
record is per render thread, which is per window and its output. Vulkan's `VK_EXT_present_timing`
(`references/vulkan-docs/proposals/VK_EXT_present_timing.adoc:209-212`) reports past presents by id, after the
fact: exact OS times are FIELD-PRESENT-OS (parked).

## What we build (and where prior art misses the project's goals)

1. **Shown-by** is when the next acquire returns (it blocks until the previous present shows, so accurate to one
   vblank). A ticker's next tick plays that part headless. When the thread sleeps before another acquire, the
   record is resolved at the first vblank the fitted vsync predicts after its submit (flag `ESTIMATED`, 8):
   an idle wait gives no sample, and an extra acquire would hold a drawable while idle. A draw that presents
   nothing new shows from its target vblank, as the timeline already rules (ADR-0015).
2. **GPU time by sequence.** Each timestamp query set is tagged with the GPU frame number that wrote it; a time
   read back is matched to the present record of that frame. Each set resolves independently, including when the
   second frame finishes first. Missing samples stay zero at the bounded tail. When the thread goes idle with records waiting
   on GPU time, it submits the resolve itself and polls on its channel with a short timeout, for a bounded tail.
   No peer joins GPU time to the frame that paid it; Chromium's GPU timing is per-pass trace events.
3. **Input-to-shown.** The render thread is the single producer of input (ADR-0033): it numbers every input it
   takes and retains each input sequence and arrival timestamp until its first shown-by present. D316 gives each
   64-byte v2 present a nonzero `present_seq` at byte 56. The count at byte 2 is a summary. The exact pairs
   reach the worker as `gui::observe::PresentInput` through `Feed::presents`. The oldest arrival gives `input_to_shown_us` at byte 60.
   Chromium attaches every LatencyInfo to the frame (`references/chromium/cc/trees/latency_info_swap_promise.cc:24-27`).
   Android links input and frame identities (`references/android-frameworks-base/libs/hwui/renderthread/CanvasContext.cpp:660-669`).
4. **Scroll gestures.** The render thread groups wheels into a gesture by the platform's phases (Began or
   Touched opens one, MomentumEnded or Cancelled closes it), and an unphased run of wheels ends when the thread
   goes idle. At its end the UI tells the observer once: first sequence, inputs, frames, missed vblanks,
   distance and p95 input-to-shown. The 500 ms observer rate limit is gone.
5. **No allocation on the render thread per frame.** Pending records live in a ring of eight. A 4,096-entry arena and preallocated grant queue retain the
   boundaries of every representable input group. The single producer reserves room for the complete group,
   sends its members and publishes the header last. The worker drains through reusable scratch storage.
   There is space for 512 headers and 4,096 members. Insufficient space or an exhausted ID drops a whole
   present and increments `Feed::presents_dropped`. A fresh session/window is required before IDs can be reused.
   Gestures use a fixed 1 ms histogram.
6. **`Timings::vsync` is removed** (§10): it was 0 on every live window, since the UI never waits on its target.

## Failure classes this touches

| class | how it applies | test |
|---|---|---|
| 1 panic part-way | retire a delivered record before invoking the sink so a panic cannot repeat delivery | `present::tests::a_sink_unwinding_after_delivery_never_repeats_a_record` |
| 3 disposal | the consumer goes: the render thread's sends fail and stop, nothing blocks | `pool` test `presents_after_the_feed_is_gone_are_dropped_not_blocked` |
| 13 growth | pending records bounded (ring of 8), forced out oldest first, counted | `present::tests::pending_records_stay_bounded_when_shown_never_comes` |
| 16 per-window | each window's render thread writes only through the slot its own UI thread attached | `window` test `only_the_attached_windows_render_thread_writes_presents` |
| 24 by key, not position | GPU times join by frame tag, not by arrival; a skipped tag gets 0 | `present::tests::gpu_time_joins_by_tag_not_by_order` |
| 25 forgiven waits | the acquire's wait is not render time; render time is drawing to submitted | `present::tests::the_acquire_wait_is_not_render_time` |
| conservation | the independent referee checks present identity, exact (input sequence, arrival) pairs, count and oldest latency against the Feed | `present::tests::seeded_every_input_is_shown_by_exactly_one_present` |

Skipped: 2 (no user code runs on the render thread's ledger), 4 (no hashed iteration), 5-10 (no structure or
values), 11 is the referee itself (shown failing on a broken variant), 12 (no check or cold path), 14 (no lint),
17 (no new process-wide resource: timestamp leases are reused as they are), 18/19/27 (no run-once body), 20
(detectors are FIELD-DETECT's), 21 (no per-key cap), 22 (close never waits on the consumer: `try_send` only),
23 (no replayed state), 26 (shown-by has one owner, the ledger), 28-38 (not touched).

## Round 1 verification

“Red” means an executed test failed before the corresponding correction. The inherited ledger had an emission
stub. The GPU test also failed with the stub removed when completion of tag 6 discarded pending tag 5.

| Test | Red |
|---|---|
| `a_superseded_commit_leaves_its_inputs_to_the_one_drawn` | Yes |
| `a_failed_present_hands_its_inputs_to_the_next` | Yes |
| `gpu_time_joins_by_tag_not_by_order` | Yes |
| `pending_records_stay_bounded_when_shown_never_comes` | Yes |
| `the_acquire_wait_is_not_render_time` | Yes |
| `going_idle_predicts_shown_by_and_flags_it` | Yes |
| `touching_then_moving_is_one_gesture_across_idle` | Yes |
| `steady_present_bookkeeping_allocates_nothing` | Yes, record count assertion |
| `steady_render_frames_emit_one_record_without_an_added_allocation` | Yes, warmup and varying display cadence changed the retained timeline size |
| `seeded_every_input_is_shown_by_exactly_one_present` | Yes |
| `seeded_exact_input_membership_from_the_wire` | Yes, v1 failed seed 1, draw 2 |
| `partial_answers_after_a_burst_of_grants_keep_every_boundary` | Yes, the first of 16 grants returned no members |
| `interleaved_ui_and_compositor_inputs_keep_their_own_present` | No, the separate seeded case was red |
| `a_resize_fallback_only_shows_inputs_already_in_its_canvas` | Yes, the old canvas claimed the newly arrived wheel |
| `a_failed_draw_carries_exhausted_grants_without_poisoning_later_presents` | No |
| `membership_pressure_drops_whole_presents_and_recovers` | No |
| `exhausted_window_ids_never_reappear_in_the_feed` | No |
| `mixed_route_bursts_allocate_nothing_on_the_render_thread` | No |
| `the_referee_catches_inputs_left_by_a_superseded_commit` | No; it expects the broken variant to fail |
| `a_scroll_gesture_is_one_unit` | No |
| `an_unphased_gesture_ends_when_the_thread_idles` | No |
| `presents_after_the_feed_is_gone_are_dropped_not_blocked` | No |
| `only_the_attached_windows_render_thread_writes_presents` | No |
| `a_sink_unwinding_after_delivery_never_repeats_a_record` | No |
| `display_inventory_tracks_refresh_and_unplug` | No |
| `present_record_round_trips` | No |
| `scrolls_and_drags_are_timed_by_the_engine_clock` | No |
| `live_frames_reach_an_attached_pool`, `live_frames_reach_a_pool_attached_late`, `field_obs_measure` | No |
| `a_dispatch_that_unwinds_leaves_the_frame_on_screen`, `a_move_that_unwinds_leaves_hover_and_its_key_together`, `a_hover_handler_that_panics_leaves_hover_state_whole`, `a_converge_whose_hover_handler_panics_hovers_on_the_next` | No |

Seeds 0–255 compare independently assigned IDs and arrival times to the actual Feed. All 256 passed with
explicit members, including resize fallbacks. Replacing members with first/count failed on 203 seeds, including seed 1, draw 2 (range
1 through 4 versus inputs 1, 2, 3, 6). The equality-only grant mutation failed on 178 seeds. The directed
issue 867 case retained wheel 2 on present 1 and UI inputs 1 and 3 on present 2. Its renewal had no members.
A burst of 4,096 interleaved inputs across 256 presents allocated zero times and dropped zero presents.
FIELD-SEND-B owns worker assembly (#871) and FIELD-TOOL owns decoding and the session/window join (#872).

The UI measure recorded zero added allocations, idle wakes and dropped blocks in all five workloads. Timed
ops/tally touches were 0/0 for idle, 7/14 for one-row scroll, 3/6 for keystroke, 568/1187 for the 10k list jump,
and 920/1840 for App Data. Presentation bookkeeping and bounded-channel delivery allocated zero times for 512
frames. The real render loop uses 16 warmed draws at a fixed 4 ms target cadence. This fixes the workload of its
250 ms retained input timeline while measuring attachment overhead. Both runs allocated zero times (288 each with the cold referee). Cold runs verify output with the allocating referee enabled. The native
resize check presented 27/27 AppKit sizes across the four edges and presented after mouse-up.

On macOS, 27 filtered unit tests passed plain and cold, both live Feed integration cases passed in both modes,
and the release library compiled. The final scoped `tools/check.sh` exited 1 at the public API snapshot
difference below. Workspace check, formatting, generic-edge scan, Clippy, motion walks, and doctests passed.

## Public API at commit time

The shared snapshot already includes this task's earlier display inventory, scroll gesture, input observer and
present drop-count declarations and the removal of `Timings::vsync`. The remaining D316 lines below are from
the pinned public API renderer. Issue #873 tracks regenerating the snapshot at the owner's commit.

```diff
-pub fn gui::profile::Feed::presents(&mut self, impl core::ops::function::FnMut(&[u8])) -> usize
+#[non_exhaustive] pub struct gui::observe::PresentInput
+impl core::clone::Clone for gui::observe::PresentInput
+impl core::clone::TrivialClone for gui::observe::PresentInput
+impl core::cmp::Eq for gui::observe::PresentInput
+impl core::cmp::PartialEq for gui::observe::PresentInput
+impl core::fmt::Debug for gui::observe::PresentInput
+impl core::marker::Copy for gui::observe::PresentInput
+impl core::marker::Freeze for gui::observe::PresentInput
+impl core::marker::Send for gui::observe::PresentInput
+impl core::marker::StructuralPartialEq for gui::observe::PresentInput
+impl core::marker::Sync for gui::observe::PresentInput
+impl core::marker::Unpin for gui::observe::PresentInput
+impl core::marker::UnsafeUnpin for gui::observe::PresentInput
+impl core::panic::unwind_safe::RefUnwindSafe for gui::observe::PresentInput
+impl core::panic::unwind_safe::UnwindSafe for gui::observe::PresentInput
+pub fn gui::observe::PresentInput::assert_fields_are_eq(&self)
+pub fn gui::observe::PresentInput::clone(&self) -> gui::observe::PresentInput
+pub fn gui::observe::PresentInput::eq(&self, &gui::observe::PresentInput) -> bool
+pub fn gui::observe::PresentInput::fmt(&self, &mut core::fmt::Formatter<'_>) -> core::fmt::Result
+pub fn gui::profile::Feed::presents(&mut self, impl core::ops::function::FnMut(&[u8], &[gui::observe::PresentInput])) -> usize
+pub gui::observe::PresentInput::arrival_ns: u64
+pub gui::observe::PresentInput::input_seq: u32
+shape struct gui::observe::PresentInput non_exhaustive
```

## Round 2

Recovery shares the window's input sequence with the diversion route while the render thread is unavailable.
The UI acknowledges each diverted input after its latch wait. An accepted commit advances just the
acknowledged group. A failed draw carries it to the next present. The seeded referee varies how many inputs
are held across two commits and compares the decoded Feed membership with the UI turns that handled them.

The compositor's wheel latch supplies the gesture identity and open state even for a stationary target.
Lifted fingers can resume with momentum after idle. An unphased latch expires 500 ms after its last tick
(the boundary itself is inclusive). Its deadline wakes a sleeping render thread once. Seeded phased gestures
vary the number of moves, momentum events, and idle turns before the terminal phase.

PresentRecord v2 byte 1 carries the GPU timing state. Bit 4 means a set resolved (a measured zero is valid).
Bit 5 means a set was outstanding when the record had to leave the ledger. Both bits clear means no set was
sealed for this draw. The Feed counts GPU timing losses separately from whole-present drops. The additional
public API line for the generated snapshot is `pub fn gui::profile::Feed::gpu_times_lost(&self) -> u64`.

Every submitting path supplies its enclosing GPU frame when sealing its own timestamps. A capture or
resolve-only submit supplies none. A frame with multiple sets gets one interval from its earliest to latest
stamp. The fallback regression drains the first frame's queries, blits the last canvas and waits for the
GPU to return the fallback's frame number.

The detached ledger reserves 856 bytes in the debug allocator test, down from 426,008. Pool attachment
reserves the full bounded member and grant storage once.

The round-2 reversion run changed only the affected implementation lines. Both review reproducers reproduced
their original observations: recovery gave `[1, 2]` with zero drops, and phased scrolling gave `[2, 2]`.
Unphased scrolling gave `[1, 1, 1]`. Reverting GPU loss marking made the Feed count zero of twelve losses.
Keeping the old idle deadline failed the busy-wake test. Reusing the preceding timing tag failed the real
fallback blit's frame check. Restoring eager allocation reproduced 426,008 bytes. Both generated regressions
stopped on seed 0. The restored implementations pass seeds 0–255. The existing first/count mutation fails
203/256 seeds and the equality-only grant mutation fails 178/256.

On macOS the 45 filtered library tests and seven shown-frame integration tests passed plain and cold.
The explicit no-submit burst and inclusive 500 ms boundary also passed separately in both modes.
The field observation harness, including its ignored measure, passed in both modes. In every workload
it added zero allocations, idle wakeups and dropped blocks. Across 16 steady render draws the measured
detached/attached allocations were 0/0 plain and 288/288 cold. The native resize check presented 27/27
AppKit sizes and a frame after mouse-up. The release library check passed.

The scoped `tools/check.sh` exited 1. Workspace checking, formatting, Clippy, motion walks and doctests
passed. The generated public API differs from the snapshot (#873), and the generic-edge scan reported
16 findings in FIELD-PAGE's sidebar (#877). Guard issues #874 and #875 are resolved.
