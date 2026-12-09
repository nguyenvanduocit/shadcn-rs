# RESIZE-SYNC round 1

The render thread holds a present until layout matches the configured physical size and scale.
After two refresh intervals, clamped to 8–34 ms, its fallback uses the existing 1:1 canvas blit.
It keeps applying commits in order. A superseded layout cannot replace the retained canvas.

## Entry points

- `crates/gui/src/compositor/thread.rs:786` accepts the resize and starts the episode. The frame loop
  at line 1809 configures the surface and chooses an exact present or a fallback.
- `crates/gui/src/compositor/resize.rs:131` takes the platform's bounded wait, including the
  Metal present under the slot lock. The render thread resolves the slot before dropping its GPU
  window. This keeps the OS window constructor outside the shared GPU edit scope.
- `crates/gui/src/window.rs:2072` sends native resize and scale changes in the ordered input stream.
  `crates/gui/src/gpu/mod.rs:482` presents or hands the texture to the slot.
  `crates/gui/src/gpu/mod.rs:616` installs a Metal replacement made on main.
- `crates/gui-display/src/macos.rs:854` pins the content and Metal layers.
  `crates/gui-display/src/x11.rs:151` sets X11 bit gravity. The Windows instance uses the DX12
  DirectComposition swapchain. X11 still has D286's compositor synchronization limit.
- `crates/gui/src/testing.rs:230` starts the scripted display and the real
  UI and render threads.
  `crates/gui/tests/resize_measure.rs:9` and `crates/gui/examples/live_resize_check.rs` share the
  million-row and million-point workload.

## Failure evidence

The baseline `resize_sync_holds_the_old_layout_until_a_matching_commit` failed before the hold
was implemented. With the UI answer withheld, it recorded two presents where the expected count
was one. The red was run on the baseline test executable after the initial Cargo invocation used
an exact filter without the module path.

| Class | Coverage |
| --- | --- |
| 1 and 3 | UI and render panic, device and surface recovery, occlusion, close and a superseded UI answer. |
| 11 and 36 | Actual virtual texture readback against a fresh Scenario. The referee rejects premature and scaled fallback, a missing transaction, and a render-thread present that misses the transaction. |
| 13 | One per-window transfer slot. The resize measure counts retained work beside a million-row list and a million-point chart. |
| 22 | Withheld UI answer plus the slot transition permutations. |
| 25 | The normal and cold headless cases gate sizes and pixels. Timing-sensitive fallback counts remain diagnostic. |
| 30 | Expose while the hold is active, followed by fallback and an exact present. |
| 33 | A queued set of exposes leaves due fallback work runnable before the queue is drained. |

Only the baseline hold bug was run red on the prior engine. The referee's other cases use explicit
test mutations. Fallback frequency depends on scheduling and is diagnostic.

| Other classes | Scope |
| --- | --- |
| 2 | App code stays on the UI thread outside the presentation lock. |
| 4 | Resize dispatch uses the existing ordered input channel. |
| 5 | Resize keys contain validated dimensions and the platform scale. |
| 6 | The resize path preserves application setter semantics. |
| 7–10 | The change operates below mounting, identity, and structure controls. |
| 12 | Cold test scenarios own a separate UI thread and clock. |
| 14 | The unsafe-site additions use the existing site and selector lints. |
| 15–19 | The resized surface uses existing owner, scope and binding rules. |
| 20–21 | Frame waits use the display interval, independently of incident storage and retention. |
| 23–24 | The existing input log continues to record platform sizes and timing. The slot identity belongs to live presentation. |
| 26–29 | Hit routing, setup, viewport identity and ownership continue to use their existing sources after presentation. |
| 31–32 | Compositor and text rasterization continue through the existing paint paths. |
| 34–35 | Resize uses physical window dimensions for admission. Scrolling and layout constraints retain their existing contracts. |

## Verification

All 11 scripted integration cases passed with `cargo test --locked -p gui --test resize_sync
resize_sync`, both plain and with `GUI_COLD_CHECK=1`. The detached Metal sublayer test and the
unsafe-site count and Apple availability tests passed. The final standalone `python3 tools/score.py`
exited 0 at `8d8ebdea` with the engine-debt warning. Only the `aarch64-apple-darwin` Rust target is
installed. Windows, Wayland and X11 were unavailable for native and cross-target checks.

Strict Clippy passed for the changed libraries with the testing feature and the two new test
targets plus the live example. The first filtered GUI unit-test build failed with ENOSPC while
writing the incremental dependency graph on `/Volumes/Build`. After capacity recovered,
`cargo test --locked -p gui --lib resize_sync` passed all three cases. The same filtered binary
passed with `GUI_COLD_CHECK=1`, and its `a_drags_resizes_configure_the_surface_once` case passed.

The scoped `tools/check.sh` retry passed the three Clippy ban-scope tests, all eight motion walks,
both doctest groups, workspace type-checking, formatting, generic-edge scanning, and dependency bans.
Its public API stage found shared-tree changes to `UiState`, `Placed::to_painted_window` and
`ClickEvent::window_position` that differ from the current snapshot (guard issue 807). GUI
all-targets Clippy also reported arithmetic violations in `crates/gui/src/gpu/tests.rs:2360`
(guard issue 808). Those source and snapshot paths are claimed by other tasks.

The first native run used `SHADCN_RS_AGENT=RESIZE-SYNC cargo run --locked -p gui --features testing
--example live_resize_check -- --resize-check`. All 40 layer sizes matched the window and all
reported top-left pinning. Main presented 36 matching textures. Four sizes timed out or declined,
and one matching present exceeded the 33.3 ms bound. Three of the missed steps measured 157–178 ms
including transaction flag changes. The machine was busy with shared builds. Guard issue 801 tracks
the native timing failure. The diagnostic example now logs slot wait and total handler time
separately. Manual edge drags and a quiet-host rerun remain unverified.

## Open work

The chart-only upload assertion needs a measurement hook at the point where `gpu/frame.rs` folds
the data-store bytes into the general upload count. Filed in the guard ledger. The shared file
remains under BACKDROP-ISO's claim (guard issue 796).

The 64-step measurement target passed type-checking and strict Clippy. The host remained above
the quiet-machine threshold, with a load of 16.57 on 10 CPUs at the final check. The measurement
and quiet native rerun remain pending.

## Native mouse drag check during round 1 review

`crates/gui/examples/live_resize_check.rs` now posts right, bottom, left and top mouse drags.
`GUI_LIVE_RESIZE_SLOW_MS` delays painting at each new size. The example uses the existing
per-resize diagnostics and checks the recorded frame submission after clicking the panel
following mouse-up. The programmed resize driver supplies the initial window geometry and
its shutdown deadline. The test-only display helper replaces its set-size calls with mouse
events. The reviewed window and compositor files are untouched.

Raw process-targeted CGEvents produced no resize callbacks on this host. The driver now
converts the mouse events to window-local NSEvents and queues them in AppKit, as Rune does.
ADR-0029 site 19 records the worker-thread posting call.

The native AppKit run took **11.15 s** at load averages **16.16 / 15.13 / 17.16**. It exited 1.

| Check | Result |
| --- | --- |
| Right edge | 2 of 2 reported sizes matched |
| Bottom edge | 9 of 9 matched |
| Left edge | 9 of 9 matched |
| Top edge | 4 of 8 matched |
| Layer pinning and bounded wait | All 28 callbacks reported live resize and top-left pinning. Longest slot wait was 27.264 ms against 33.333 ms. |
| After mouse-up | The trace did not verify a new submission for the repaint. |

The four top-edge misses returned without a handed texture in under one microsecond of slot
wait. Guard issue 811 tracks the native result. The existing unsafe-site and Apple availability
audits passed, as did strict Clippy for the live example.

## Round 2

### D1. Check the committed viewport on every draw

`crates/gui/src/compositor/thread.rs:765` compares the committed physical size and scale to the
configured viewport before drawing the scene. A superseded commit still goes through the compositor
in order. The render loop can reuse the last exact canvas through the 1:1 fallback while it waits
for a matching commit.

`reversed_drag_keeps_exact_pixels` (`crates/gui/tests/resize_sync.rs:73`) holds the intermediate
128 px layout until the window has presented at 64 px again. **Fails without the fix.**
Both the baseline and the targeted revert showed a white pixel where the 64 px layout was black.

### D2. Keep late handoffs outside the handler

`crates/gui/src/compositor/resize.rs:149` checks the deadline even when the slot holds a ready drawable.
Main leaves an expired drawable in the slot and drains it on a separate event-loop wake. The slot
protects the surface until the drawable is presented or superseded. The handler at
`crates/gui/src/window.rs:2081` reserves 4 ms for Metal presentation and flag cleanup within B,
and the wake at line 2503 drains a late drawable.

`crates/gui-display/src/macos.rs:853` resolves and pins the layers when the surface is made. The
window caches those handles and refreshes them at surface replacement. Live diagnostics measure
the slot wait, Metal present, flag toggles and total handler time separately.

`expired_ready_drawable_is_declined` publishes at scripted time zero and reaches the ready slot
at 34 ms with a 33 ms deadline. **Fails without the fix.** Both the baseline and the
targeted revert returned `Some((96, 80))` inside the wait.
The fixed test also checks that the next wake can present the held drawable.

### D3. Require the transaction handoff

`resize_sync_seeded_matches_fresh_scenario` (`crates/gui/tests/resize_sync.rs:142`) requires
a joined transaction for each seed. **Fails without the handoff.** The targeted
`RenderPresents` mutation failed at seed zero with no joined transaction.
The live example posts native mouse events at `crates/gui/examples/live_resize_check.rs:102`.
It requires a matching present for each AppKit size and a separate submission for a
mailbox-triggered repaint after mouse-up.

### D4. Restore Wayland pacing after fallback

`crates/gui/src/compositor/thread.rs:772` uses the same frame callback gate when deciding to sleep
and when deciding to draw. The resize bypass ends after fallback. Surface configuration can
still proceed while a callback is outstanding.
`resize_sync_wayland_waits_for_callback_after_fallback` sends an expose after fallback
and requires the next present to wait for a callback. **Fails without the fix.** The
targeted revert increased the present count from two to three before the callback arrived.

### D5. Settle redundant resize requests

`begin_resize` (`crates/gui/src/compositor/thread.rs:793`) accepts the slot generation and
declines an unchanged normalized viewport.
The existing episode can finish without attempting to publish to a superseded request.
`resize_sync_declines_an_unchanged_normalized_viewport` checks the waiter and verifies that the
generation remains usable. **Fails without the fix.** The targeted revert left the slot
waiting and accepted a drawable for the redundant request.

### macOS live check

`SHADCN_RS_AGENT=RESIZE-SYNC cargo build --locked -p gui --features testing --example live_resize_check`
built the native check. I ran the resulting `debug/examples/live_resize_check --resize-check`
once from the agent's Forge target directory. The program exited 1 in **15.58 s**. Host load
was **8.71 / 13.26 / 15.52** at startup and **8.25 / 12.94 / 15.37** at exit on 10 CPUs.

| Check | Result |
| --- | --- |
| Right edge | PASS, 2 of 2 exact in the AppKit transaction |
| Bottom edge | PASS, 9 of 9 exact |
| Left edge | PASS, 9 of 9 exact |
| Top edge | FAIL, 0 of 6 exact. Main returned without a drawable after 0.375–0.750 µs waiting. |
| Pinning and handler budget | PASS, all 26 reported exact layer dimensions and top-left gravity, with handler time below B. |
| After mouse-up | FAIL, the input trace did not verify a submission for the mailbox-triggered repaint. |

The longest handler took **31.045 ms** against **33.333 ms**. Its wait took **18.038 ms**, Metal
present took **12.884 ms**, and the flag toggles took **62.249 µs**. Three Metal presents took
more than 4 ms. This run used the default paint cost. Set `GUI_LIVE_RESIZE_SLOW_MS` to
delay painting at each size. Guard issue 811 remains open for AppKit transaction misses.

### Follow-up issues

- 812 records DX12-only initialization and the Vulkan fallback question.
- 813 records the Capture `poll(wait_indefinitely)` snatch-lock stall.
- 814 records steady-frame overhead. On the live host, 10,000 samples averaged **20 ns** per
  uncontended slot check and **9.987 µs** per empty explicit CATransaction on a worker thread.
  The transaction sample excludes Metal submission.

### Round 2 verification

All Cargo commands used `SHADCN_RS_AGENT=RESIZE-SYNC`.

- `cargo test -p gui --locked --features testing --test resize_sync -- --exact` with
  `reversed_drag_keeps_exact_pixels` and `resize_sync_seeded_matches_fresh_scenario` passed
  both cases plain and with `GUI_COLD_CHECK=1`.
- `cargo test -p gui --locked --lib -- --exact` with the six named resize units passed plain
  and with `GUI_COLD_CHECK=1`. The four compositor-state tests cover the expired drawable,
  slot transitions, Wayland gating and normalized viewport. The other two cover holding
  the canvas and a due fallback amid queued exposes.
- `cargo test -p gui-display --locked --features testing --lib resize_sync_a_detached_metal_sublayer_is_pinned`
  passed.
- `cargo test -p gui-display --locked --features testing --test sites -- --exact` with the
  eight named site tests passed. No unsafe sites were added in round 2.
- `cargo clippy -p gui --locked --features testing --example live_resize_check --test resize_sync -- -D warnings`
  passed.
- The targeted revert used the same exact filters for D1, D2, D4 and D5. The D3 run
  injected `RenderPresents` into the existing seed test. Each red was observed before
  restoring the final code.
- `rustup target list --installed` returned only `aarch64-apple-darwin`. The macOS build and
  desktop run were available. Windows and Linux targets were unavailable for cross-checking,
  and Wayland and X11 were unavailable for a native run.
- `tools/check.sh` ran on the RESIZE-SYNC claims plus the D288 shared GPU file. Workspace
  type-checking, formatting, the generic-edge scan, Clippy, dependency bans, the motion
  walks and both doctest groups passed. The command exited 1 because public API validation
  found SCALE-HIT changes missing from `docs/api/gui.txt` under issue 807. The diff names
  `Placed::to_painted_window`, `ClickEvent::window_position` and `Node::pointer_focus_scope`.
- `python3 tools/score.py` exited 0. It reported the existing engine-debt warning.

## Round 3

### Issue 811

The instrumented native worker recorded the failing run in `docs/m10/resize-sync-r3-baseline.log`.
The last successful top-edge callback committed at **8404.535 ms** and submitted at
**8413.975 ms**. The check's programmed-resize watchdog sent `Quit` at **8432.694 ms**
while AppKit was still tracking the top edge. Three of the seven top-edge sizes joined
before shutdown. Four failed after it began, and the log contained no repaint mailbox
arrival. Both failures originated in the live check.

AppKit's `windowWillResize` proposes the size during tracking. Winit 0.30.13 emits `Resized`
from the content view's `frameDidChange` and derives `Moved` from `windowDidResize` when an
edge changes the origin. `windowDidMove` is for moves without a size change. The trace
showed matching presents followed by `Moved` on the left and the first three top callbacks.
Rune uses the same point two points outside the top edge, adjusted for the current frame
origin, and waits to drive its final update after the drag.
[AppKit resize delegate](https://developer.apple.com/documentation/appkit/nswindowdelegate/windowwillresize(_:to:)),
[AppKit move notification](https://developer.apple.com/documentation/appkit/nswindow/didmovenotification).

The native driver now controls completion through
`crates/gui-display/src/macos.rs:1067` and `crates/gui/src/window.rs:2367`.
After mouse-up the worker sends the repaint mailbox, verifies that its commit was
followed by a submission in the input log, and then signals the main loop to close
(`crates/gui/examples/live_resize_check.rs:95`). The parent retains its 24 s watchdog
and verifies the same trace for its verdict. Issue 811 was resolved after both live runs passed.

### D6. Admit Ready only when the present fits the remaining budget

`crates/gui/src/compositor/resize.rs:169` compares the full remaining time against
the window's estimate before presenting. Main initializes the estimate to 4 ms and
keeps the maximum of its last 16 measured presents using `gui::clock`
(`crates/gui/src/window.rs:1444`). A drawable that will overrun moves to the deferred
slot state. That state keeps the surface protected until main's next wake presents
the drawable or a newer resize supersedes it.

`ready_drawable_that_cannot_fit_is_deferred` publishes at 25 ms with a 33 ms deadline
and a 13 ms present estimate. The pre-fix exact-filtered run failed with
`Some((96, 80))` where it expected no in-handler present. The fixed test asserts the
budget-decline outcome, then verifies the drawable can be presented on the next wake.

### Live verification

Built with `SHADCN_RS_AGENT=RESIZE-SYNC cargo build --locked -p gui --features testing --example live_resize_check`.
Ran the resulting `live_resize_check --resize-check` twice from the Forge target directory.
The runs used a 10-CPU macOS host and the default paint cost.

| Run | Start load | Right | Bottom | Left | Top | After mouse-up | D6 declines | Elapsed |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 1 | 4.76 / 5.12 / 4.98 | 2/2 | 9/9 | 9/9 | 7/7 | PASS | 0 | 16.18 s |
| 2 | 4.81 / 5.11 / 4.98 | 2/2 | 9/9 | 9/9 | 7/7 | PASS | 0 | 11.05 s |

| Run | Longest handler | Wait | Metal present in that handler | Flags | Longest Metal present overall |
| --- | --- | --- | --- | --- | --- |
| 1 | 8.677 ms | 3.689 ms | 4.881 ms | 34.083 µs | 4.881 ms |
| 2 | 9.359 ms | 4.816 ms | 4.464 ms | 32.125 µs | 4.624 ms |

Both exited 0. Every observed size was pinned and submitted in the AppKit transaction.
The handler bound was 33.333 ms in both runs. The scripted regression exercised D6's
decline path.

### Round 3 verification

- `cargo test -p gui --locked --lib -- --exact` ran
  `compositor_state::resize::tests::ready_drawable_that_cannot_fit_is_deferred`,
  `expired_ready_drawable_is_declined` and `resize_sync_slot_transition_permutations` under
  the same module. All three passed plain and with `GUI_COLD_CHECK=1`.
- The filtered `gui-display` layer test and all eight named site audits passed with the
  testing feature. No new unsafe sites were added.
- `cargo clippy --locked -p gui --features testing --example live_resize_check -- -D warnings`
  passed. All builds and tests used `SHADCN_RS_AGENT=RESIZE-SYNC`.
- Only `aarch64-apple-darwin` was installed. The two live checks exercised macOS.
  Windows, Wayland and X11 had no native or cross-target verification in this round.
- `tools/check.sh` on the RESIZE-SYNC claims and the D288 GPU file passed workspace
  type-checking, formatting, Clippy, the generic-edge scan, dependency bans, the
  public API snapshot, motion walks and doctests. Issue 807 was SCALE-HIT's snapshot
  drift and the snapshot passed in this round.
- Scoped `tools/check.sh` and standalone `python3 tools/score.py` each exited 1 on the
  legacy-site ratchet. `python3 tools/score.py --family gui-internal` traced the
  false positive to `Why::UNKNOWN` at `crates/gui/src/profile/tally.rs:167`, inside
  FIELD-TYPES's claim. Filed as guard issue 820.

## RESIZE-SYNC-FOLLOW

The window owns the main-thread cleanup reserve and the slot owns drawable availability. The
existing million-row list and million-point chart exercise the same resize workload in the
count harness and the native probe. Rune's
`references/rune/crates/rune/examples/live_resize_check.rs:1` and Viva's
`references/viva/internal/platform/darwin/live_resize_darwin_test.go:13` check native transaction
behavior. The follow-up uses small slot tests and the existing AppKit edge-drag check. wgpu's
`references/wgpu/tests/tests/wgpu-gpu/buffer.rs:514` exercises an outstanding map with polling
at line 536.

| Item | Change and regression check |
| --- | --- |
| 1. Linux build | Compile the deferred variant only where a late present can consume it. `cargo clippy -p gui -p gui-display --target x86_64-unknown-linux-gnu -- -D warnings` passed with the initial cfg fix before D302 arrived. The original dead-field diagnostic was supplied by the owner. D302 superseded the requested cross-target revert and the remaining cross-target checks. |
| 2. Cleanup (822) | Main measures flag reset and wakes using the GUI clock and reserves the maximum of 16 samples. The startup estimate is 100 µs, above the previously observed 30–62 µs. The slot's deadline reserves C and ready admission reserves E. `timeout_leaves_room_for_handler_cleanup` puts a drawable at B − C and expects it to miss the handler. |
| 3. Steady frames (814) | Render checks the slot generation and drawable bit atomically. Metal acquisition samples the handler marker before and after taking the texture. Crossing an arm conservatively selects an explicit transaction on fallback. The unit checks cover an idle step with the slot mutex held and an acquisition crossing a whole handler. The existing D3 assertion exercises the handoff. |
| 4. Chart uploads (796) | Record data-store bytes before folding them into aggregate uploads. `resize_sync_measure` requires a warm upload and zero chart bytes throughout the 64 resizes. |
| 5. Windows fallback (812) | Deferred under D302. DX12 DirectComposition remains the Windows path. Issue 812 stays open pending a Windows report. |
| 6. Capture (813) | Render captures start GPU copies at request handling and complete with `Poll` and channel try-receives on later steps. Readback polling waits for the handler and held drawable to clear. `capture_readback_finishes_after_resize_handoff` checks that an actual GPU readback stays pending through both phases and returns the same pixels as a synchronous capture. |

### Targeted reverts

All direct Cargo commands used `SHADCN_RS_AGENT=RESIZE-SYNC-FOLLOW`.

- `cargo test -q --locked -p gui --lib -- timeout_leaves_room_for_handler_cleanup steady_surface_check_does_not_lock transaction_acquire_covers_an_entire_crossing_handler capture_readback_finishes_after_resize_handoff`
  failed all four checks with the corresponding reverted lines. A zero C admitted the 31 ms
  publication. The slot mutex blocked the steady step. Checking only the pre-acquire handler
  bit missed a handler that both began and ended inside the acquire. Synchronous Capture
  sent its reply while the slot was armed.
- `cargo test -q --locked -p gui --features testing --test resize_measure resize_sync_measure -- --ignored --nocapture --test-threads=1`
  failed when the probe read generic upload bytes. Step 1 reported 816 bytes instead of zero.

### macOS verification

- The four unit regressions above, `resize_sync_slot_transition_permutations`,
  `ready_drawable_that_cannot_fit_is_deferred` and `an_isolated_backdrop_blurs_across_capture_bands`
  passed with `cargo test -q --locked -p gui --lib -- <filters>`, plain and with
  `GUI_COLD_CHECK=1`. D3 passed both ways with
  `cargo test -q --locked -p gui --test resize_sync resize_sync_seeded_matches_fresh_scenario -- --exact`.
- macOS strict Clippy passed with `cargo clippy -q --locked -p gui -p gui-display --features gui/testing
  --lib --example live_resize_check --test resize_measure --test resize_sync -- -D warnings`.
- `cargo build -q --locked -p gui --features testing --example live_resize_check` built the
  probe. One run of the resulting `live_resize_check --resize-check` exited 0 in 14.329 s.
  Load was 5.93 / 6.13 / 5.88 on 10 CPUs at start and 5.96 / 6.12 / 5.89 at exit.

| Native check | Result |
| --- | --- |
| Right, bottom, left, top | 2/2, 9/9, 9/9, 7/7 exact in the AppKit transaction. All 27 layer sizes were pinned. |
| After mouse-up | PASS, repaint submitted. |
| Longest handler | 5.418 ms of 33.333 ms. Wait 3.142 ms, Metal present 2.200 ms, flag enable 10.583 µs, cleanup 22.959 µs. Zero budget declines. |
| Steady slot check | 44.4 → 14.0 ns per step, mutex vs atomic. |
| Steady present wrapper | 7.765 → 0.007 µs per present, explicit vs direct. The same-run wrapper probe excludes GPU submission. |

### RESIZE-MEASURE

The same focused Cargo command used for the chart revert ran all 64 steps in the final
plain and cold runs. Warm-up uploaded 12,383,056 data-store bytes in each run.
Both runs had 64 exact presents and zero setups, unmounts and bindings. The existing placement
cap and new chart assertion failed.

| Run | Chart upload bytes | Max placed nodes | Joined within the slot wait |
| --- | --- | --- | --- |
| Plain | 141,160 total, 2,056–2,360 per step | 127, cap 64 | 64/64 |
| Cold | 157,544 total, 2,312–2,616 per step | 127, cap 64 | 0/64 |

Cold checks publish the matching frame later and still satisfy the present count. The plot's
M4 update writes width-dependent column boundaries, page runs and parameters despite resident
series samples (`crates/gui/src/chunk/kinds/m4.rs:410`). Issue 825 owns this chart work.
Issue 826 owns the mismatch between the ADR's laid-out row budget and the harness's
count of all placed nodes. Both assertions remain enforced. Issues 796, 813, 814 and 822
are resolved in the guard ledger. Issue 812 remains open under D302.

### Scoped checks

`tools/check.sh <claimed paths>` passed the workspace check, formatting, generic-edge scan,
strict Clippy, public API snapshots, motion walks, doctests and scoreboard checks.
Standalone `python3 tools/score.py` exited 0 at `5ab11413` with zero legacy sites. The
FIELD-TYPES legacy-site ratchet was absent. The scoreboard reported its engine-debt warning.

`python3 tools/score.py --measure` ran at initial load 6.63 / 6.32 / 6.01 on 10 CPUs
and exited 1. It reported 176 cases, two binding regressions for slice command filtering
(118 → 132 at 1,000 items and 115 → 129 at 10,000), a 50% UI allocation-bytes warning at
10,000 items and five failed commands. The full summary reports the failure count in
aggregate. The slice results and remaining harness triage are filed as issue 827.

## RESIZE-SYNC-FOLLOW r2

- **F1 Capture.** The render channel wait polls pending maps on wakes and uses an internal
  1 ms deadline while a readback is pending. This also covers the ticker's message loop
  without advancing its frame deadline. A Capture reply can complete while main holds a
  resize request and drawable. Device polling uses `foreign`. The banded-glyph check runs
  in GPU renderer construction, including device remake, ahead of frame or Capture work.
- **F2 D305.** The chart store separately accounts for resident pages and the five M4
  buffer write sites. The resize fixture gets the list row count from the list's layout
  callback, independent of total placement visits. It runs the same width changes with
  1,000 and 1,000,000 rows and with 1,000,000 and 10,000,000 chart samples. Both chart
  populations display the same interior x-range. The 600 px height matches the list's
  bootstrap viewport, which it otherwise retains as prefetched rows even after warming
  at the old 240 px test height.
- **F3 cleanup reserve.** Timeout outcomes carry their cause to the cleanup measurement.
  A timeout samples from the shortened wait deadline through flag reset and wakes.
  Other outcomes sample from the wake so their budget estimate tracks cleanup work.

All direct Cargo commands used `SHADCN_RS_AGENT=RESIZE-SYNC-FOLLOW` on macOS.

| Targeted revert | Result |
| --- | --- |
| Restore the frame-only capture wake, the armed-slot gate and lazy glyph check | The three filtered units `capture_finishes_without_waiting_for_next_frame_tick`, `capture_finishes_while_resize_slot_is_armed` and `armed_capture_skips_blocking_self_test` failed. The 750 ms Offscreen request timed out, the slot test got an empty reply channel, and the startup test found the adapter unchecked. |
| Restore aggregate uploads as the resident counter | In `cargo test -q --locked -p gui --test resize_measure resize_sync_measure -- --ignored --nocapture --test-threads=1`, step 1 reported 2,056 resident bytes where the limit is zero. |
| Restore placement visits as the row measure | The same harness reported 127 rows on step 1 against a row budget of 61. |
| Start timeout cleanup measurement after wake | `cleanup_reserve_learns_a_late_timeout_wake` got a next cutoff of 67 ms against 64 ms. The scripted wake was 4 ms late and flag reset plus wakes took 1 ms. |

### Focused verification

- `cargo test -q --locked -p gui --lib -- <the four r2 unit names> resize_sync_slot_transition_permutations`
  passed all five tests plain and with `GUI_COLD_CHECK=1`.
  `cargo test -q --locked -p gui --test resize_sync resize_sync_seeded_matches_fresh_scenario -- --exact`
  passed D3 in both modes.
- `cargo test -q --locked -p gui --test resize_measure resize_sync_measure -- --ignored --nocapture --test-threads=1`
  passed plain and cold. Each workload had 64 exact presents, 0 resident upload bytes,
  118,632 M4 bytes, a peak of 61 list rows (the row budget), and a peak of 127 placed nodes.
  The per-step totals matched across the respective size comparisons. The warmed chart
  uploaded 12,381,000 resident bytes at 1M and 123,809,616 at 10M. Cold checking took
  46.80 s for the three workloads on the final rerun.
- The same focused command with `--release` passed in 0.78 s on the final rerun with identical counts.
  Issues 825 and 826 are resolved. Issue 832 records the separately observed retained
  bootstrap window at 240 px height.

### macOS live check

`cargo build -q --locked -p gui --features testing --example live_resize_check` built the
probe. A single run of the resulting `live_resize_check --resize-check` exited 0 in
14.996 s. Load on 10 CPUs was 7.49 / 7.84 / 7.43 at start and 6.93 / 7.70 / 7.39 at exit.

| Check | Result |
| --- | --- |
| AppKit edges | Right 2/2, bottom 9/9, left 9/9, top 7/7. All 27 exact presents were pinned and joined the transaction. |
| After mouse-up | PASS, repaint submitted. |
| Longest handler | 16.304 ms of 33.333 ms. Wait 14.863 ms, present 1.362 ms, flag enable 11 µs, cleanup 27.583 µs. Zero budget declines. |
| Longest Metal present | 3.430 ms. |
| Steady overhead | 21.0 → 10.9 ns per step and 10.560 → 0.006 µs per present wrapper, excluding GPU submission. |

### Scoped check

`tools/check.sh <r2 claimed paths>` exited 0. Workspace type-checking, formatting,
strict Clippy, API snapshots, motion walks, doctests, the generic-edge scan and scoreboard
ratchets passed. The scope also covers the four chart and list files claimed for D305.
The harness propagates fixture errors with `Result`, and the formatting and Clippy
finding in issue 831 is resolved.

`python3 tools/score.py --measure` started at load 6.87 / 7.62 / 7.37 and exited 1 at
`ddf485d2` with 374 cases, two slice regressions and three failed commands. RESIZE-MEASURE
passed its focused release run. The full summary reports failed commands in aggregate.
Slice command-filter bindings again rose from 118 to 132 at 1,000 items and from 115 to
129 at 10,000, with a 50% UI allocation-bytes warning at 10,000. PERF-DX owns issue 827.
