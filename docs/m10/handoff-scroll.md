# Scroll handoff — round 13 (wave C, scroll/compositor fault recovery)

Brief: /tmp/m10/wavec-a-fix-r13.md (decisions 1–6). Items A–D from the coordinator came on top.
Rules: edit only with Edit/Write; no git state changes; no cargo clean; nothing deleted under target/;
CARGO_BUILD_JOBS=4; one cargo command at a time; re-read before editing (other agents are active).

## Build state at handoff (2026-11-26 ~10:40)
- `cargo test -p gui --lib --release --no-run` FAILS only in another agent's file:
  `crates/gui/src/engine/disposal_cost.rs:9  use super::frame::in_cold_frame;` (E0432, F1/engine work).
  No errors in my files. Earlier in the session (before that breakage) the release lib tests built clean, with
  no warnings in compositor/ or window.rs. Wait for F1, then rebuild.
- Probes removed. `grep -nE "PROBE_|HOPTRACE|SENDTRACE|self\.doing|trace_hops"` over thread.rs, replay.rs and
  window.rs is empty. (The ACQUIRE_PROBE, WAYLAND_PROBE and OCCLUDED_PROBE constants in thread.rs are
  production code and stay.) The hop-phase trace is not kept, not even behind a flag; re-add it under cfg(test)
  if needed (method below).
- Uncommitted. The last two edits (canaries and the Platform-raised sender, see "Harness") have NOT been
  compiled yet because of the breakage above.

## Tree state, file by file (my changes)
Paths are under crates/gui/src.
- compositor/motion.rs: the exact account. `PER_PX = 1<<20` :24, `Exact = (i64,i64)` :27, `Carry` :78
  (rounds each delta to the f32-representable unit grid and carries the remainder in f64).
- compositor/scroll.rs:
  - `Fling::lasts()` :276. The end time comes from its own speed. `at()` clamps t to `lasts`, and `moving()` is
    `t < lasts`, so the end position does not depend on the frames.
  - The fling integral is at :291.
  - `lift_velocity(at)` :334 only counts recent events with `t <= at`.
  - `pub struct GestureMotion { began, recent, lifted }` :378. Its `record()` :388 ignores deltas after the lift
    (platform momentum).
  - `Scrolls::uncommitted` :449, :481, :500, :942, :1073 holds a fling handed over until the first commit.
  - `into_accepted` :515 destructures exhaustively (`uncommitted: _` :531).
  - `gesture_moving` :793.
  - `stop_gesture` :801 brings the fling up to `at` first (saturating), never backwards.
  - `settle_gesture` :832 never ends a fling. It keeps a fingers-down gesture (predictor reset, applied (0,0),
    recent kept) while flings are on and the last recent event is within FLING_WINDOW.
  - `motion_of(began)` :870 returns the motion only when there is no fling.
  - `adopt(node, motion)` :887 skips when the same gesture already has a running fling, and otherwise builds a
    fling from the lift.
- compositor/mod.rs:
  - `pub struct Accepted` :183.
  - `HandedGesture(WheelGesture<HitTarget>, bool, Option<GestureMotion>)` :208, no longer Copy.
  - `Compositor::after` :1440, `into_accepted` :1458, `settle_gesture` :1506, `gesture_moving` :1518.
  - `hand_gesture` :1528 attaches `motion_of`.
  - `take_gesture` :1555 adopts the motion when the latch is `Latched::Scroll(instance)`.
  - Re-exports `GestureMotion`, `wheel_moves` and `wheel_takes`.
- compositor/latch.rs: `WheelPhase::stops_a_fling(precise)` :91. `holds()` :341 is no longer cfg(test).
- compositor/input_log.rs:
  - `Recorder::observe_at` :1600; `Route::took_wheel(precise, phase)` :1658; `Route::observe_at` :1700.
  - `Route::divert(at, hand_on)` :1725. Diverted and settled lines carry the settle time.
- compositor/thread.rs:
  - `injected_panic` :154 (thread.rs:160 is the injected panic message seen in matrix logs, which is expected).
  - `PanicStage` :166. `FromRender::Failed(String)` :185, `Returned` :239, `Restored` :244.
  - `Forwarding::divert(at, ..)` :344. `MAX_RECOVERIES = 3` :596.
  - `RenderThread::divert` :706 takes `now = clock::current_nanos()` first and passes `clock::instant_of(now)`.
    It answers Returned without a device (:826).
  - `restore` :850. `settle_undrawn` :861 logs with `observe_at`.
  - `run` :900: one catch around divert, recover and serve.
  - `fail` :933 diverts for good under its own catch, then sends Failed.
  - `recover` :950 is non-blocking: it calls `gpu.lose()`, then `ensure_device` remakes the device on a helper
    thread.
  - `ensure_device` :987 sets `called_back = true` after a remake (:1021).
  - Returned on the latch path :1196 (PanicStage::Returned at :1201).
  - The test `a_device_made_again_keeps_input_going_through_the_compositor` :2145 sets `called_back = false`
    before the loss and asserts it is true after.
- window.rs:
  - `ToPlatform::RenderFailed(String)` :245 replaces Quit. The UI handles Failed at :705 and the platform at
    :1803; the UI stays alive and takes input directly.
  - The straight wheel path calls `route.took_wheel(wheel.precise, wheel.phase)` :876.
  - `Offscreen::send` :1904 delegates to `pub(crate) send_at(event, at)` :1911.
  - Hop latencies are recorded in the render thread's to_ui closure (~:983, `at.elapsed()` at forward).
- interact.rs:
  - field `scroll_motion: GestureMotion` :962;
  - `take_gesture` :2510 sets it from `gesture.2` (:2522);
  - `hand_gesture` :2540 hands it on (:2561) when it is this gesture's and the UI does not keep the gesture;
  - `scroll_from` records precise steps after `went` (:2693).
- mailbox.rs:
  - `retire(id)` :159 runs on dispose: `engine::contained(|| retire(id))` :201, and `on_release` :232.
  - `Sender::send` :85 returns false after its scope ends.
- edit.rs: `#[cfg_attr(not(test), expect(clippy::derivable_impls, ..))]` on `impl Default for FieldView`.
- outbox.rs test `push` and compositor/tests.rs `flung_by` use saturating adds.
- tests/shown_reads.rs: the stale `add` and `set_scroll` allowlist entries were replaced with a reasoned
  `scroll_by` entry (interact.rs reads `laid_scroll`). It passes plain and with GUI_COLD_CHECK=1.
- compositor/replay.rs (harness, see below).
- docs/adr/0033-*.md, updated:
  - Decision (:47–290): the closed Accepted record, recovery never blocks, terminal fallback, one owner at
    transitions, the exact motion account with the Chrome divergence (Chrome keeps float offsets), the round-13
    matrix, and "A gesture's motion goes with its latch".
  - Evidence rows (:299–470).

## Decisions 1–6: how each was implemented
1. Closed Accepted record:
   - mod.rs:183 `Accepted`, built by the exhaustive destructure in scroll.rs:515 and mod.rs:1458, and
     restored by `Compositor::after` mod.rs:1440;
   - the fling travels as data (Fling is a function of time with `lasts()` scroll.rs:276);
   - `uncommitted` keeps it through to the first commit;
   - settle never stops a fling (scroll.rs:832);
   - extension: the motion of a gesture lifted while diverted travels with the latch (`GestureMotion`, both
     directions, `adopt`).
2. Recovery never blocks: Returned is answered in divert (thread.rs:826) without a device; `recover`
   (thread.rs:950) only marks the device lost and `ensure_device` remakes it on a "gui device" thread; one
   catch covers divert, recover and serve (thread.rs:900–927).
3. Terminal failure keeps the fallback owner: `fail` (thread.rs:933) diverts for good and sends
   `FromRender::Failed`. The UI maps it to `ToPlatform::RenderFailed` (window.rs:705, :1803), not Quit.
   Input keeps routing to the UI.
4. One exact motion account: motion.rs (`Exact`, `Carry`). f32 only at the GPU boundary. Property test
   compositor/tests.rs:2427 `random_motion_under_random_frames_settles_on_the_same_unit`. Chrome divergence
   recorded in ADR-0033.
5. Mailbox reclaimed on dispose: mailbox.rs:159/201/232.
6. Matrix: replay.rs, see "Harness".

## Regression tests: failing number without the fix → passes with it
All in compositor/tests.rs unless noted:
- `a_fling_ends_at_the_same_place_whatever_its_frames` :5223: 294.71 vs 295.25 (`lasts()`).
- `a_gesture_settled_with_its_fingers_down_still_flings_as_they_lift` :5119: 40 vs 294.58 (`settle_gesture`
  keeps the gesture).
- `a_fling_no_frame_moved_stops_where_a_drawn_one_does` :5152: 30 vs 148.46 (bring-up in `stop_gesture`).
- `a_gesture_lifted_while_the_ui_routes_it_flings_as_one_lifted_here` :5183: 30 vs 216.88 (GestureMotion and
  adopt). With the momentum guard in `record`/`lift_velocity` reverted: 271.04 vs 216.88.
- thread.rs:2145 `a_device_made_again_keeps_input_going_through_the_compositor`: fails with `called_back`
  stuck (nothing draws again).
- The r13 repro tests from Codex and Opus (fling_recovery, terminal_fallback, fine_motion, deep_scroll,
  off_grid_jump, retired_mail, the Opus held-rebuild I2) were added earlier in the round as regression tests;
  grep compositor/tests.rs, thread.rs and mailbox tests for their names.

## Harness changes (compositor/replay.rs)
- The replay sets `wheeled |= phase.stops_a_fling(precise)` (:1376).
- Diverted and Settled lines settle at `nanos(line_at)`.
- `one_owner_across` :1617: only the compositor's Scroll latch with `.1 == true` counts as owned. Exactly one
  owner, and zero fails. The `sides` sum is saturating.
- `enum Fault { Lose, Hold, Panic, At(PanicStage) }` :2531. PanicStage covers divert, Remake (helper),
  Returned (between Returned and Restored), and more.
- `fault_script` :2556: the outer gesture step is split, so a notched wheel gets its own step after the fling.
- `run_faulted` :2619:
  - each event is stamped 4 ms after the previous one (sleep to 1 ms before, then spin) and sent with `send_at`;
  - when a step lifted fingers with no frame since, it waits 1.6 s (`lifted_unseen`);
  - hops and takes are collected only in faulted steps.
- `diverted_input` :2766: the takes check fails only if input was diverted.
- `replay_faulted` :2784: frames before the first logged `drawn` are skipped, and a live frame missing in the
  replay FAILS.
- `a_fault_before_any_input_loses_and_moves_no_wheel_and_replays` :2844:
  - plans include more than MAX_RECOVERIES panics (terminal);
  - knobs `GUI_MATRIX_PLANS=N` and `GUI_MATRIX_WORKERS=W` (default all plans, 4 workers);
  - asserts: no findings; hop and take samples are non-empty (`expect`); hop p99 < 1 ms; take p99 < 16 ms.
- NEW, not yet compiled:
  - Two scheduling canaries run in the matrix scope, each sleeping 1 ms in a loop, one at default priority and
    one raised to `ThreadType::Platform`. Their oversleep p99 and max are printed next to the hop and take p99.
    Workers are joined, then `running` is set to false, and panics re-raise.
  - `run_faulted` now begins with `crate::priority::set_current(ThreadType::Platform)`: the sending thread
    plays the platform thread, which a real app raises (window.rs ~:1134). Hypothesis: the 178 slow
    stamp-to-send gaps are this unraised test thread being preempted. Nothing between the spin's end
    (replay.rs ~2720) and `send_at` is heavy: fault injection is one channel send (window.rs:1897).

## Hop latency: what is known
Bar: hop p99 < 1 ms while recovering. Hop = event stamp → the render thread hands it to the UI
(window.rs ~:983). The render thread runs at fixed priority 47 (priority.rs).

Trace method (removed):
- per-hop phase stamps at: stamp, send entry, forwarding lock acquired, channel send, render recv wake, start
  of handling, forward;
- the render thread also recorded what it was doing (`doing`: draw, end_frame, step, input) when the message
  arrived.

Buckets, release, load 17–59 on 10 cores:
- 386 hops entered the channel late. Stamp → send call took over 1 ms on the sending thread in 178 of 3,527
  sends; the lock wait was over 1 ms only once.
- 223 woke late: blocked in recv, the wake came over 1 ms after the send.
- About 100 queued behind handling another input.
- 19 queued behind `step`.
- 0 queued behind a draw or end_frame.

The send path was code-reviewed (`send_at` → `router.route`, `presented.seen_at` with a brief timeline lock,
`track_pointer`, then `Threads::input` under the forwarding lock). Nothing heavy was found.

Latest run (release, 1 worker, 60 plans, before the Platform raise; uptime load 31.6→18.1):
- 60 cases, 0 found;
- 72 hops, p99 10.05 ms;
- 79 UI takes, p99 12.65 ms;
- the default-priority canary overslept a 1 ms sleep by p99 4.55 ms, max 25.2 ms (252,224 samples);
- the test FAILED only on hop p99.

Thread CPU (`ps -M` at 20 s): every thread of the test process was at ≤ 3% CPU and mostly in state S (one at
42R). Meanwhile other processes used the cores: python training 225%, qemu 146%, rustc 87%, remit 62%,
WindowServer 32%. So the process is not CPU-bound: the delay is run-queue and wake latency (the canary shows
it), not work of ours. Outputs: /tmp/m10/w1.log, /tmp/m10/w1-ps-a.txt.

Previous full matrices (debug and release): 0 found; hop p99 3.6–8.8 ms (fails the bar). Stress threads
(release) passes, with render hop p99 0.04–0.41 ms.

## What remains
1. Once F1's build is green, compile the canary and Platform-raise edits. Rerun
   `GUI_MATRIX_WORKERS=1 GUI_MATRIX_PLANS=60` and then the full 4-worker matrix in release, with `uptime`
   before and after and `ps -M -p <pid>` during.
   - Run it with the exact path
     `compositor::replay::a_fault_before_any_input_loses_and_moves_no_wheel_and_replays --exact --nocapture`.
     A short name with --exact matches 0 tests.
   - Binary: `cargo test -p gui --lib --release --no-run` prints it (under /Volumes/Build/kiot-builds/...).
   - Compare hop p99 to the Platform canary's oversleep p99. If hops still exceed 1 ms while the raised canary
     also oversleeps more than 1 ms, that is machine starvation (prove it with uptime and canary numbers at a
     quiet moment). If hops are slow while the raised canary is fine, something of ours remains: re-add the
     phase trace under cfg(test) and bucket it.
   - Thread CPU time per send cannot be read with std (it needs unsafe libc); use `ps -M` or Instruments.
2. The 178 slow sends: confirm that the Platform raise removes them, using the stamp → send gap from the
   trace. If it does not, the gap is preemption, since nothing in the code runs there (spin end → `send_at`).
3. Revert-proof decisions 1–5 against the release matrix, one at a time: revert with Edit, run, restore with
   Edit. Not yet done.
   - D1: `settle_gesture` stops the fling (`stop_gesture` instead of keeping it).
   - D2: `recover` makes the device blocking (`remake().make()` inline), or the catch around divert/recover is
     removed.
   - D3: Failed → Quit on the UI side (window.rs:705).
   - D4: `Carry` drops its remainder (motion.rs:86).
   - D5: no `retire` on dispose (mailbox.rs:201/232).
   - Report which matrix cases and which unit tests fail for each.
4. Final checks:
   - fmt (apply diffs with Edit);
   - clippy `-p gui -p gui-display --all-targets -D warnings`;
   - gui lib plain and with GUI_COLD_CHECK=1;
   - layers, interaction, presented_routing, shown_frames, compose_alloc, shown_reads;
   - gui-display; primitives scroll_area; shadcn message_scroller;
   - stress threads in release; the 20k measurement.

   All of these passed before the last edits except the hop bar and the gui lib failures below.

## gui lib failures that are NOT this area (plain and cold, 6)
- Unrelated reactive and observer failures:
  - `component::tests::an_observer_that_panics_at_a_registration_leaves_the_surviving_registry_empty`
  - `reactive::collection::tests::a_million_rows_are_one_node_and_an_edit_wakes_its_reader_once`
  - `reactive::tests::disposing_a_computed_with_readers_unlinks_both_ways`
  - `reactive::tests::seeded_graphs_match_a_full_recompute_after_every_step`
- `text::two_fields_bound_to_one_model_each_reveal_their_own_caret`: not scroll's. The field holds "!", but
  the test's `watch(field.text → model)` never fires (reactive).
- `replay::mail_from_another_thread_replays_in_its_place_among_the_input`: not scroll's. Every `send` returns
  true and the render thread logs `obs mail`. The mailbox is retired only at window close (another agent's
  `close_window`), and the handler runs via `here.call(Site::Mail, ..)` (the clip agent's `engine::turn`
  rework).

## Traps hit across rounds
- The owner check counted a compositor latch routed to the UI as owned. Count only `.1 == true`.
- A fling end that depended on the frame schedule (the fling was integrated per frame) → `lasts()`.
- Settling without frames dropped a fingers-down gesture, so its lift could not fling.
- `called_back` stuck after a device remake meant nothing drew again.
- A fling stopped without frames lost its motion up to the stop. Bring it up to `at` first, and never
  backwards (saturating).
- `adopt` replaced a running fling. Guard it by gesture `began`.
- Platform momentum events after the lift inflated the lift velocity.
- Settle and divert lines logged with "now" instead of the settle time caused replay mismatches
  (1131.37 vs 1127.72) → `observe_at`.
- Harness timing:
  - per-step stamps;
  - wait 1.6 s after an unseen lift;
  - skip frames from before the log began;
  - split the outer gesture step.
- Grant pacing on the render thread was tried for hop latency. It did not help and was reverted.
- `timeout`/`gtimeout` do not exist on this Mac, so `timeout 900 cargo ...` silently runs nothing. Use the
  tool's timeout.
- Clippy here denies `arithmetic_side_effects`: use saturating or checked ops, in tests too.
- The disk filled once (ENOSPC). Keep big logs small and in /tmp/m10.
- Other agents break the build in engine/: wait and retry, and don't fix their files.

## Behaviour changes to report
- `Sender::send` returns false after its scope ends.
- `FromRender::Failed` → `ToPlatform::RenderFailed` replaces Quit.
- `HandedGesture` is no longer Copy.
- `WheelGesture::holds` is no longer test-only.
- Matrix env knobs `GUI_MATRIX_PLANS` and `GUI_MATRIX_WORKERS`.
- No workspace-wide changes (no Cargo.toml, CI or lint edits).
