# FIELD-ACCEPT brief (port lane, cap 3)

Canonical sources:
- ADR-0051 §11 (acceptance) and §14 row 11.
- Decisions D290 (live check on the real OS path), D298, D300, D316–D323.
- Issues 843 and 886 in docs/issues.tsv. The id is the row number minus 1.
- Built and committed: FIELD-WIRE, ATTR, PRESENT, DETECT, PAGE, SEND-A/B, CLOSE, TOOL-B (HEAD 3ae166aa).

## Goal

Prove the whole chain works. A real app's field data, as sent to Datadog, lets an agent say from the data alone:
- why each frame ran;
- what changed against what was recomputed;
- where (site);
- when (frame, present, input-to-shown).

## Items

1. **Demo `crates/shadcn/examples/field_defects.rs`.** It has four switches (§11.1):
   - per-row reshape on scroll;
   - a redraw in a steady frame;
   - a remount on a key change;
   - wasted relayout on a progress tick.

   Each switch must fire its detector (scroll-row-work, steady-redraw, remount, waste), and the demo must stay silent with all switches off (class 20). It runs through `shadcn::run_with`, the same path a real app uses.
2. **Investigator test `crates/gui-telemetry/tests/investigator.rs`.**
   - A headless scenario of the demo sends its telemetry to a local intake stub that keeps the exact bytes Datadog would receive.
   - `tools/field.py explain` over those bytes must name each defect's site, cause and phase.
   - `tools/field.py flame` must give the defect's site at least 50% of its phase's self time.
   - The referee is the seed metadata, independent of the tools (class 11).
   - A deliberately broken variant must fail, for example the demo with a defect's site renamed, or the tool reading the wrong offset.
3. **Live check (D290), macOS.**
   - Run the real demo window once against Datadog as service `field-obs-check`, with each defect switched on in turn and some real input.
   - Wait at least 60 s.
   - Pull with `tools/field.py pull`. `tools/field_dd.py` reads the keys itself; never read `.env` or print a key.
   - Apply the same assertions as item 2 to the pulled data, and record the result in `docs/m10/field-accept.md`.
   - This is the one sanctioned live send. Keep it to this service and to the shared client token that is already built in.
4. **The §11.3 failure-class list.** Check which classes already have tests from FIELD-TYPES through FIELD-CLOSE: 1, 2, 3, 4, 11, 13, 20, 22, 24, 25, 26 and 40. Add only the missing ones, each shown failing first, and list the test name per class in the note.
5. **The §11.4 generators and §11.6 budget.** Confirm with filtered runs and cite them. Add the `measures.txt` line for the demo if it is missing.
6. **Issue 843.** Record Setups counts row mounts while `FrameReport::setups` does not. Make the two agree under one definition (class 26).
7. **Issue 886.** Apps started with `shadcn::run` cannot send app events.
   - Propose the smallest API, for example `shadcn::run_with` handing the app a cloneable `telemetry::Events` handle, or a free function.
   - Write the proposal at the end of this brief and stop on this item. It is a public API decision for the architect.
   - Do everything else first.

The diskcleaner note (§11.2, second half) is not yours. It needs the user to run diskcleaner's App Data page; the orchestrator does it after this task.

## Paths

- crates/shadcn/examples/field_defects.rs (new)
- crates/gui-telemetry/tests/investigator.rs (new) and crates/gui-telemetry/tests/support/
- tools/measures.txt
- docs/m10/field-accept.md (new)
- crates/gui/src/component.rs and crates/gui/src/profile/ (843 only)
- docs/failure-classes.md
- crates/shadcn/Cargo.toml, only if the example needs it

## Not yours

crates/gui/src/mailbox.rs, refx.toml, docs/m10/measures.tsv and docs/research-2026-12-09-scale-deliver.md hold another agent's diffs.

## Rules

- Port lane, but a fix in gui is engine work: it needs a red-first test and a targeted revert.
- Run filtered tests only. Set `SHADCN_RS_AGENT=FIELD-ACCEPT` for every cargo command.
- Edit with Edit/Write only. No /tmp; keep field folders under the target dir.
- Finish with `tools/check.sh <your paths>`.
- Append the report to this file, per item: what changed, the test or check, whether it fails on the broken variant, and the commands you ran.

## Decisions needed during round 1

- The public signal, timer, input and resize paths record a cause. The existing seeded steady-redraw test explicitly erases that cause through private engine state. The remount detector also requires the same logical key to return in the same frame. May the demo use a narrowly scoped defect-injection facility in gui for these conditions? Which API and paths should own it?
- D324 requires a nonblocking event call. The existing `FeedWaker::wake` takes a blocking waiter mutex. May FIELD-ACCEPT extend the feed in `crates/gui/src/profile/pool.rs` for a producer with a known, fixed consumer thread? That path is currently claimed only for issue 843.

Both questions above were answered. Use an ordinary app for scroll, waste and remount, a testing-only hook for the steady redraw, and a nonblocking feed wake with a race regression.

- New reproduced blocker: the remount detector fires, but `mounted` emits no attributed `Op::Remount` and `field.py explain` requires that entry. The added assertion in `field_detect_seeded_remount_counts_same_frame_only` failed (false vs true). Filed with FIELD-DETECT. May FIELD-ACCEPT add that counted attribution entry at the detector's existing key match? Also, should acceptance apply the fixture README's ops-share exception to untimed Remount, or require 50% Build self time at the site including its Setup ops?

Remount fix approved. Use Build self time including setup in the affected frame.

- Scroll attribution needs an engine fix outside the claim. Eight consecutive real wheel frames with 72 resident row text bindings reading `ScrollHandle::offset` each had 144 shapes, 72 layout misses, cause bits 10 (Signal and Scroll), and no scroll detector. `interact.rs::take_scroll` writes the offset before `app.rs` adds the Scroll bit. The producer must propagate the scroller's site and cause during its writes. May FIELD-ACCEPT own that change in `interact.rs` and the scroll layout publication path if needed?

Issue 890 was approved. After the two producer changes, all eight frames report Scroll alone and the third consecutive wheel fires bit 2.

- The remount entry now exists but the real sender attributes its setup and remount to `Mount(app)`, despite the input writing `details.key`. The local intake capture reports no decode problems. May FIELD-ACCEPT diagnose and correct the control commit's cause in `component/control.rs` if needed, or should FIELD-ATTR own this before acceptance proceeds?

Approved and reproduced red. Direct Root::resolve consumes its tracker mark outside the Render phase, where no Body span updates last_body. Reading that tracker's pending cause before reconciliation fixes the capture. All four local detector, explanation and flame assertions pass.

- macOS reports `CGPreflightPostEventAccess() == false`. The existing process-local AppKit driver can post clicks without system input privileges, but it exposes no wheel operation. May FIELD-ACCEPT add a testing-only wheel method on `gui_display::ResizeWindow` in `crates/gui-display/src/macos.rs` to drive this one window through AppKit? An alternative is a user-operated wheel during the single live session.

Approved. The driver reuses the existing window-addressed AppKit mouse-event constructor, modifies its copied Quartz event through safe bindings, verifies its window number, then posts it through existing site 19. A telemetry-off native run reported all four requested bits.

- The same native dry run consistently fires steady-redraw on frame 2 **before any input or switch**. Its cause bits, writes, bindings, layout misses and newly recorded chunks are all zero. The GPU report charges 173 encodes and a 52.1 KB upload. This is a separate all-off class-20 failure. Which task should own the cold-start/full-resend diagnosis in app.rs and the compositor? The headless settled baseline is silent. A sub-microsecond backward timestamp assertion on the render thread in one run is filed separately with REPLAY-TURN.

The owner approved diagnosis through the feedback boundary. The trace identifies the 173 encodes and 52.1 KB as the first present's work. Frame 2 reads that cached feedback before its own commit is drawn. Issue 892 remains with FIELD-ATTR for the compositor/UI association. The timeline and code path are in [the field report](field-accept.md).

## Round 1 report

1. **Demo.** Four controls drive the shared view through ordinary app code and one testing-only uncaused layout invalidation. The settled all-off headless frame measured zero setups, bindings, shapes and records. The native window exercised the same controls through AppKit clicks and precise wheels. Startup frame 2 is the exception above.
2. **Investigator.** The local worker sent compressed request bodies to the intake stub. Plain and cold runs passed the site, cause, phase, operation and self-time checks. Changing the seed's expected row site to ResultRowRenamed failed against the same bytes.
3. **Live capture.** One send as `field-obs-check`. The pull 65 s after the final spooled group passed the same referee. Frame 3 attributed 88.2% of Build self time to the remounted details subtree. The pull included eight click actions. Completing the native momentum sequence subsequently produced a scroll action at a loopback intake. The remote result and the startup exception are recorded separately in [the field report](field-accept.md).
4. **Failure classes.** The field report maps each of the twelve classes to its test. The new end-to-end referee fills class 11. For 889, removing the Remount entry while retaining the detector made the seeded returning-key test fail. For 891, reverting the pending control cause restored the wrong mount attribution. For 890, reverting scroll publication changed the sole Scroll cause (8) to Scroll + Signal (10) and suppressed the detector. Restoring each producer fixed its test. The existing structural generator and class-20 docs/gallery real-wheel workloads stayed green.
5. **Generators and measure.** The reactive single-write and structural generators passed. The 32-step layout generator checked each unchanged count against a fresh layout diff. Its deliberate zero-count variant missed the first equal layout. Added the steady demo measure to `tools/measures.txt`. D300 passed after the layout publication change. The largest measured overhead was 22,185 ns on App Data. The field fixtures passed 135/135.
6. **843.** A setup is recorded on entry for each non-root child or row instance that runs one. The independent structure and component stats and the frame's setup list agree with the field count. Removing the recording change reproduced the 3-versus-2 mismatch in class 26.
7. **886 / D324.** `Telemetry::events()` returns a cloneable, thread-safe handle. Off-mode calls do no work. An attributed event takes one producer allocation. Serialization is on the worker, and a bounded queue counts dropped events. The shutdown regression initially reported zero drops for a queued event discarded with the receiver. The event now counts that drop, as well as a rejected send, exactly once. A latch plus nonblocking waiter lookup wakes the worker. Off, worker-clone, queue overflow, receiver shutdown, allocation and park-race tests cover the contract. Both shadcn entry points pass Events to setup. In-repo examples and API snapshots use the new signature.

Diskcleaner needs exactly one line in `~/projects/diskcleaner/src/main.rs:50`: change `        || {` to `        |_events| {` immediately after `"Disk cleaner",`. FIELD-ACCEPT made no edits in that checkout.

The one authorized send ran with `GUI_DECORATIONS=server`, `FIELD_ACCEPT_DIR=/Volumes/Build/shadcn-rs/agents/FIELD-ACCEPT/native-live-20261210T010748Z`, and `cargo run -q --locked -p shadcn --example field_defects -- --resize-check`. The pull used `field.main(["pull", "--service", "field-obs-check", "--from", "2026-12-10T01:07:46Z", "--to", "now"])` with `field_dd.CACHE` set to that capture's `pull/` directory. The offline fixture check used `field.main(["selftest-obs"])` with `field.fp.CACHE` under the build volume.

### Verification commands

All Cargo invocations, including the scoped check and the measure, inherit `SHADCN_RS_AGENT=FIELD-ACCEPT`. The native live check used a fresh folder on the agent's build volume. The command block below lists local checks.

```sh
export SHADCN_RS_AGENT=FIELD-ACCEPT
cargo test -q --locked -p gui-telemetry --test investigator field_defects_fire_at_their_frames -- --nocapture
GUI_COLD_CHECK=1 cargo test -q --locked -p gui-telemetry --test investigator field_defects_fire_at_their_frames -- --nocapture
cargo test -q --locked -p gui --features testing --lib class26_the_record_counts_what_the_report_counts
cargo test -q --locked -p gui --features testing --lib field_detect_
GUI_COLD_CHECK=1 cargo test -q --locked -p gui --features testing --lib field_detect_
cargo test -q --locked -p gui --features testing --lib field_attr_seeded_layout_and_paint_conserve_the_edit
cargo test -q --locked -p gui --features testing --lib structural_edits_preserve_causes_across_inputs_windows_and_scopes
GUI_COLD_CHECK=1 cargo test -q --locked -p gui --features testing --lib structural_edits_preserve_causes_across_inputs_windows_and_scopes
cargo test -q --locked -p gui --features testing --lib generated_reactive_steps_charge_each_effect_once_for_the_root_write
cargo test -q --locked -p gui --features testing --lib seeded_layout_unchanged_matches_fresh_layout_diffs
cargo test -q --locked -p gui --features testing --test field_obs_measure field_detect_class20_docs_workloads
cargo test -q --locked -p shadcn --example docs field_detect_class20_gallery_interactions
cargo test -q --release --locked -p gui --features testing --test field_obs_measure field_obs_measure -- --ignored --nocapture --test-threads=1
cargo test -q --locked -p gui --features testing --lib an_event_wake_racing_park_is_never_lost
cargo test -q --locked -p gui-telemetry --test send events_are_empty_when_disabled_by_environment
cargo test -q --locked -p gui-telemetry --test intake an_event_while_the_window_idles_goes_out_within_the_interval
cargo test -q --locked -p gui-telemetry --test cost app_events_copy_attributes_in_one_allocation
cargo test -q --locked -p gui-telemetry --lib events_count_full_and_disconnected_drops
cargo test -q --locked -p gui-display --features testing --test sites every_apple_call_of_the_macos_backend_has_its_version_and_its_check
```

The public field comment in `crates/gui/src/inspect.rs` still describes `FrameReport::setups` as component bodies that finished. The counters now include entered child and row setups, including an unwind. May FIELD-ACCEPT update this one comment outside its current claim?

Approved and updated. The public field now documents entry order and unwind semantics.

The final scoped check used:

```sh
export SHADCN_RS_AGENT=FIELD-ACCEPT
tools/check.sh crates/chatcn/examples/gallery/main.rs crates/gui-display/src/macos.rs \
  crates/gui-display/tests/sites.rs crates/gui-telemetry crates/gui/src/component.rs \
  crates/gui/src/component/control.rs crates/gui/src/interact.rs crates/gui/src/inspect.rs \
  crates/gui/src/layout/place.rs crates/gui/src/layout/engine/position_tests.rs \
  crates/gui/src/profile/pool.rs crates/gui/src/profile/wire/detectors.rs \
  crates/gui/src/profile/wire/tests.rs crates/gui/src/testing.rs \
  crates/shadcn-blocks/examples/blocks.rs crates/shadcn/examples/docs/docs/mod.rs \
  crates/shadcn/examples/live_close_check.rs crates/shadcn/examples/field_defects.rs \
  crates/shadcn/src/run.rs docs/api/shadcn.txt docs/m10/field-accept.md \
  docs/m10/handoff-field-accept.md tools/measures.txt
```

The final scoped check passed (exit 0), including the public snapshots, formatting, generic-edge scan and Clippy on all six touched crates. The structural generator, all 25 `field_detect_` tests, class 26 and the investigator passed both plain and cold. The scoreboard retained its workspace engine-debt warning. Guard issues 843, 886, 889, 890 and 891 are resolved. Changes are uncommitted.

## Round 2

The shipped ScrollArea keyboard and thumb handlers live in `crates/primitives/src/scroll_area.rs` and use public scroll APIs also callable by app code. May FIELD-ACCEPT extend the claim to that file and its ScrollArea tests, as well as the gui scroll holder and virtual-list implementation? Should an app's explicit `ScrollHandle::scroll_to` attribute its internal offset write to Scroll while preserving Signal for app-owned signals?

Approved. The offset and its dependent engine writes carry Scroll on every route. A settled no-op writes nothing. The primitive change is test-only.

One boundary case affects the existing public contract. At the current bottom, an app appends rows and calls `scroll_to((0., f32::MAX))` in the same turn. The documented next-layout clamp takes it to the new bottom. Clamping against the old range to discard unchanged requests would lose that jump. Should out-of-range requests retain next-layout semantics, with the no-op rule applying to an exact settled offset, or should they clamp immediately against the last published range?

The owner confirmed next-layout clamping. An unchanged edge can retain the raw request until the pass resolves its range. The published position determines whether that frame carries Scroll.

| Round 2 item | Reproducer and targeted revert | Fixed behavior |
|---|---|---|
| Engine scroll writes, issue 894 | Default UI wheel omitted Scroll. A 10k-row virtual list and a primitive ScrollArea reported bits 10 on ordinary wheels. The dismissal callback saw Unknown. Reverting the offset and publication scopes reproduced these failures, including the GUI key and drag fixture. | The holder supplies the scroller site. The actual clamped movement marks the frame. The list's window, thumb and dismissal inherit Scroll. Handler-owned signals retain their label. The generated list workload varies wheel distance across 32 steps. The primitive test drives its shipped wheel, keyboard and thumb-drag handlers. |
| Settled and out-of-range requests | Both MAX cases marked Scroll before layout. With the root fixes reverted, the append frame reported Signal alone, and requesting the existing bottom woke a reader. | Appending ten 20 px rows then requesting MAX reaches the new bottom in one frame with Signal and Scroll. At a settled bottom, MAX leaves the detector and layout/paint work counters at zero and expires before a later append. An exact settled request writes nothing. |
| Independent referee | On the saved native pull, the former referee accepted the CLI reporting frame 48. Reverting only the wire comparison and flame-frame selection made the broken CLI pass again. | The independent wire reader identifies frame 49. It rejects the change to frame 48 with both frame IDs in the diagnostic. The captured sites and flame shares for all four defects are unchanged. |
| Event wake ordering | Two event wakes before the next wait attempted two unparks with the Release store. Restoring that store reproduced the failure. | The AcqRel swap claims the outstanding wake. A second producer coalesces, and a wake after the consumer takes the latch signals again. The coalescing test distinguishes the old producer behavior. The park-race test exercises delivery. |
| Class 26 | The child panicked in setup. Its parent and the child produced two setup entries but only one component stats increment. Returning the increment to successful exit reproduced 1 versus 2. | Component stats count each entered component body. Row setups remain in the separate structure counter. The wire and frame report include both categories. |
| Investigator cleanup | Omitting directory removal left `accept-<pid>` behind after both CLI variants completed. The post-run assertion failed again on targeted revert. | Each run exclusively creates its capture directory and removes it on success or unwind. |

The scroll tests use the peer pattern of driving a window and inspecting its published handle. See `references/wgpui/crates/wgpui-base/src/scroll_bounce.rs:885` and the shared wheel/key offset setter at `references/dvui/src/ScrollInfo.zig:148`. The native demo uses the compositor wheel route over Results, which already reported only Scroll in round 1. Round 2 uses the saved remote pull and a loopback investigator.

The list jump test also moves from row 6,000 to 9,000. Both can occupy the same offset within their respective coordinate bands. Comparing only that local offset produced Signal alone on row 9,000. Comparing the published distance from the start of the list correctly charges the new window to Scroll. A second targeted revert reproduced this failure and showed that an append plus MAX must advance the compositor jump generation exactly once. An unchanged edge retains its generation.

All 19 filtered commands passed plain and with `GUI_COLD_CHECK=1`. Coverage includes all 11 `field_accept_` GUI tests, 25 `field_detect_` tests, structural seeds 1–16, reactive and layout generators, class-20 gallery and wheel workloads, both wake races and loopback investigator and telemetry tests. Guard issue 894 is resolved.

The filtered D300 release measurement passed with zero field allocations, idle wakes and dropped blocks on all five workloads. Its initial 28 ns span calibration at load 5.95 produced 25.85 µs on App Data. Five fresh release processes at load 5.07 on 10 CPUs each measured a 13 ns span. The initial calibration exceeded D317's 1.5× outlier threshold. In the five accepted runs, the 10k scroll cost 7.464 µs (0.37–0.40%) and App Data cost 11.227–11.240 µs (0.54–0.63%) for 920–921 timed ops. Steady idle timed zero ops and had zero tally touches.

The final scoped `tools/check.sh` passed, exit 0, on the round 1 paths plus the round 2 GUI and primitive files. This included public snapshots and Clippy on seven touched crates. The scoreboard reported zero open issues on the path and retained the workspace engine-debt warning (30). The changes are uncommitted. The only remote Datadog capture remains the round 1 session.
