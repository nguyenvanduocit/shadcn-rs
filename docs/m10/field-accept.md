# FIELD-ACCEPT on macOS, 2026-12-10

All four seeded defects were identifiable from the single Datadog session. One unarmed startup frame also fired steady-redraw. The capture distinguishes that frame from the deliberately induced redraw.

## What Datadog received

Service `field-obs-check`, session `edaf45fa-9b52-45a7-a9e5-a6d1208a26e3`, debug build, 1280 × 820 window. The run started at 01:07:51 UTC and the last group was spooled at 01:08:07. The pull at 01:09:12 returned 12 logs and 23 RUM records. The recovered window contains 288 UI frames and 437 presents. Two final groups (window/frames and a RUM view) remained in the local spool.

| Detector | Frame | Site | Cause | Phase and operation | Site / phase self time |
|---|---:|---|---|---|---:|
| scroll-row-work | 49 | `app>content>Results>ResultRow` | `Scroll(app>content>Results)` | Layout.Shape | 13,573,916 / 13,573,916 ns |
| steady-redraw | 5 | `app>content>SteadyIndicator` | Unknown | Paint.Record | 3,500 / 3,500 ns |
| remount | 3 | `app>each>each>Details` | `Signal(details.key)` | Build.Remount, including subtree Setup | 125,541 / 142,291 ns (88.2%) |
| waste | 9 | `app>content>ProgressLayout` | `Signal(progress)` | Layout.LayoutRun | 749,333 / 749,333 ns |

Each row uses the first flagged frame on that page. The referee reads the exported pprof samples with that frame number. ADR-0051 §8 defines the denominator as the phase under the specified cause. For remount the referee includes **all** Build causes in frame 3. The counted Remount locates the site and its timed subtree setups supply its cost.

The inputs explain what changed. Scrolling changed the offset and caused each resident row to reshape text. SteadyIndicator had an uncaused layout invalidation. Removing and returning the details key remounted 96 detail labels' parent. Changing progress invalidated 128 widths whose maximum left their geometry unchanged. The click that initiated the remount joined input 3 to frame 3, present 4, shown at 2,387,616,986 ns, 42.022 ms after input.

RUM returned eight click actions. The native input log contains finger began, changed and ended events. Finger lift leaves the routing latch open for momentum. After adding momentum begin, change and end to the driver, a separate native **loopback** intake received eight clicks and one scroll action at `app > content > Results` (348 presented frames, 672 px). The remote capture has no scroll action. The wheel driver uses the existing process-local AppKit posting site, checks both phases and the target window, and adds no unsafe site.

### What frame 2 actually charged

Before the first click, frame 2 had no cause, writes, bindings, layout calls, text shapes or recorded chunks. It nevertheless reported 173 encodes, 52.1 KB uploaded and 1,049,600 pixels of damage. Frame 1 had recorded 173 chunks and had zero renderer feedback at report time.

The native trace orders the events (milliseconds since session start):

| Time | Event |
|---:|---|
| 434.920292 | UI reports frame 1 |
| 443.096875 | Renderer reports draw of commit 1 |
| 443.557625 | UI sends commit 2 |
| 443.660250 | UI reports frame 2 |
| 450.192042 | Renderer reports draw of commit 2 |

`compositor/thread.rs` sends `FromRender::Drawn(Feedback { drawn, held })` when it draws an applied commit. `window.rs` retains the last feedback. Immediately after queueing its next commit, `app.rs::draw_frame` reads `target.drawn()`, and `end_profile` copies it into that UI frame. The 173 encodes belong to the first draw. The field record combines them with frame 2's UI work. Giving frame 2 a Resize or Mount cause would misattribute them. Correct association spans the compositor/UI feedback boundary. Open engine issue **892** has the native reproducer. A separate intermittent render-clock ordering assertion is filed as **893**.

To reproduce on macOS, this invocation prints the startup frame and completed gesture with telemetry off.

```sh
export SHADCN_RS_AGENT=FIELD-ACCEPT
GUI_TELEMETRY=off GUI_DECORATIONS=server FIELD_ACCEPT_DIR="$(tools/bin/target-dir)/field-preflight" \
  cargo run -q --locked -p shadcn --example field_defects -- --resize-check
```

## Local referee and budget

`field_defects_fire_at_their_frames` mounts the same demo, posts to a loopback intake and runs the tool on the received logs. Seeds supply the expected page, detector, site, cause, phase and op. A separate reader in `field_referee.py` reads the window, page, frame and detector word from each captured wire record. It compares every flagged frame on each seeded page with the CLI output and selects the first wire flag for the flame check. Shifting the first scroll flag inside the CLI from frame 49 to 48 makes the saved native capture fail. The loopback investigator removes its own capture directory after verification. In the settled all-off frame, setups, bindings, shapes and recorded chunks were all zero.

The reactive single-write attribution generator and the structural generator (seeds 1–16) passed. The layout generator `seeded_layout_unchanged_matches_fresh_layout_diffs` compares the charged unchanged count with equality of independent, freshly laid out leaves before and after each of 32 edits, alternating size changes and equal-output invalidations. Forcing the reported count to zero failed on the first unchanged layout. The field-tool fixtures passed 135 checks.

The public scroll repro attributes the engine's offset write to the scroller. In `field_detect_app_wheel_handler_preserves_its_signal_cause`, a wheel handler writes the app's `wheel zoom` signal. Its binding retains that signal as its cause and the scroll-row-work detector stays silent.

The filtered release `field_obs_measure` run found zero field allocations, idle wakeups and dropped blocks. Measured on-minus-off UI costs were 0 ns idle, 213 ns for a one-row scroll, 132 ns per keystroke, 13,995 ns for the 10k-row scroll, and 22,185 ns for App Data. The two larger cases measured 0.70% and 1.17%, respectively. The D300 limits held.

## Failure-class coverage

| Class | Test or referee |
|---:|---|
| 1 | `class1_panic_in_timed_op_keeps_stack_and_tally` |
| 2 | `class2_an_effect_that_writes_what_it_reads_settles_with_one_cause` |
| 3 | `class3_an_effect_that_disposes_its_own_scope_closes_its_op`, `class3_site_ids_stable_and_never_reused` |
| 4 | `class4_top_entries_ties_ordered_by_site_then_op` |
| 11 | `field_defects_fire_at_their_frames`, including the rejected neighbouring-frame CLI variant |
| 13 | `class13_interner_bounded_at_20k_paths`, `class13_tally_folds_conserve_every_op`, `block_folds_least_self_time_and_conserves_counts`, `profile_folds_to_its_share_deterministically` |
| 20 | `field_detect_class20_docs_workloads`, `field_detect_class20_gallery_interactions`, `field_attr_seeded_layout_and_paint_conserve_the_edit`. Native startup exception tracked in 892. |
| 22 | `close_does_not_wait_for_a_network_ack` |
| 24 | `field_detect_r2_sparse_inputs_use_exact_ids`, `class24_repeats_by_frame_and_time_not_position` |
| 25 | `class25_forgiven_wait_not_charged_as_work` |
| 26 | `class26_the_record_counts_what_the_report_counts` and `field_accept_class26_unwinding_child_counts_on_entry` cover keyed-row setup and a child that panics on entry |
| 40 | `work_charged_at_the_effects_instance_for_the_handlers_write`, `field_detect_class40_scroll_uses_the_cause_and_frame_number` |

## Reinspect the saved session

The capture, remote pull and exported flame profiles are under the FIELD-ACCEPT build volume. These commands use the existing evidence.

```sh
capture=/Volumes/Build/shadcn-rs/agents/FIELD-ACCEPT/native-live-20261210T010748Z
session=edaf45fa-9b52-45a7-a9e5-a6d1208a26e3
python3 tools/field.py explain "$session" --data "$capture/pull"
python3 tools/field.py interaction "$session" --data "$capture/pull"
python3 crates/gui-telemetry/tests/support/field_referee.py "$capture/pull" "$session" "$capture"
```
