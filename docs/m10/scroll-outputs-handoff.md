# SCROLL-OUTPUTS r1

## What readers see

D428 and D429 give a scroll consumer the same opportunity to change the presented frame that a layout hook had. Placement records geometry and updates a private stamp. The feedback walk publishes changed layout, applied offset and accepted wheel steps together, after releasing the handle borrow. A synchronous effect write asks for another pass within the existing four-pass budget. The final pass still publishes. Internal changes to thumb and fit geometry that require a further layout wait when the budget is spent.

A keyed `ScrollHandle::reveal_child` waits for a direct child. `gui::scroll::Align` expresses nearest, start, centre or end alignment in the padded viewport. The request retires when the frame reaches the clamped offset. A later jump or reader gesture supersedes it. An accepted edge gesture requests a frame even when the geometry stays equal.

List readers now subscribe to the applied anchor, window, follow permission, end status, pinned rows, viewport or persistent height tree. The tree root distinguishes a measured row from an equal estimate in constant time. A reader in feedback sees the applied snapshot even after issuing another command. Imperative code between frames can still read pending jumps.

`take_wheeled` is gone and `reach` is crate-only. Model Compare and Document Viewer compare wheel counts. Both temporary layout hooks stay until ON-LAYOUT-REMOVE r2. The architect's §2.6 amendment and the two reproduction tests supplied by ON-LAYOUT-REMOVE travel with this checkpoint.

## Red before green

On macOS at `290cfed4` both supplied scenarios failed plain and with `GUI_COLD_CHECK=1` before implementation. Both now pass in both modes. #1113 presented 0 instead of 120 px and the cold frame diverged on paint. #1114 left the other pane at 0 instead of 200 px after a wheel against the leading pane's end.

| Classes | Failure before the change | Check after the change |
| --- | --- | --- |
| 2, 59 | A watcher saw (layout, offset) of (0, 120) during a jump. A list reader saw requested row 99. | The watcher sees (0, 0) then (120, 120) and the frame's clamped anchor is row 95. |
| 9, 59 | The pre-existing reveal path lost a missing key and stayed at 0 px. | When the key arrives, it clamps to 100 px and stays there as the range grows. |
| 9, 57 | Two row heights changed without changing total extent. Height and prefix owners each ran once including setup. | Both run twice. A newly measured distant row wakes its own reader. |
| 11, 13, 57 | Three accepted steps at the upper edge produced no notification. | One new owner run reports three steps and four idle frames add zero runs. |
| 2 | With the original pass loop the frame reached 80 px but the observer stopped at 60 px, plain and cold. | The fourth publication reaches 80 px. The bounded cycle still names both writers. |

### Seeded referee

`class2_9_11_13_57_59_seeded_scroll_outputs` extends the list-window tests with plain scrollers. It checks the frame tree and presented offsets against the test's own viewport, row heights and step counts. It counts owners separately for geometry, offset, both together, intent and measurement. The original engine failed all three starting edits. Temporary changes to the engine reproduced each failure again with `SEED=0`, `1` and `2`, `ITERATIONS=1`, plain and cold. Removed all three mutations.

| Seed | Broken engine path | Referee result |
| --- | --- | --- |
| 0 | Publish from placement | Presented 0 instead of 144 px at max 344. Cold also diverged on paint. |
| 1 | Count only wheels that move | 0 instead of 3 accepted steps. |
| 2 | Bypass the height publication in `is_measured` | 1 owner run instead of 2. |

Peer checks complement ADR-0054 §2.6. Makepad checks who consumes the wheel at a list edge in `references/makepad/widgets/families/rich_text/src/portal_list_tests.rs:201–223`, Zed checks follow re-engagement in `references/zed/crates/gpui/src/elements/list.rs:3362–3398` and Chromium checks overscroll without a snap fling in `references/chromium/cc/input/snap_fling_controller_unittest.cc:128–142`. This referee also checks which feedback pass reaches the screen and how often owners run.

## Verification

The two low-level input tests in `interact.rs` call placement directly. They both failed at 0 versus 1 when they checked the counter before feedback. They now prove the count stays pending through dispatch, then run the feedback step and check one accepted step. Production input routing is unchanged. A reset also reads as unplaced immediately to imperative code. An extra assertion caught stale 40 px geometry before this fix.

The cold cycle tests exposed a second consequence of publishing the final pass. A new request issued then cannot change the frame's applied offset or compositor generation. The engine retains that pair through the current frame and applies the jump on the next one. The same budget governs the list's own scrollbar and fitted height.

The fourth pass used to let a temporary hook insert row 204 into the list after the frame had placed 203. The existing last-plan test caught this in both modes. Legacy callbacks now keep their original three opportunities to make corrections. The final pass publishes settled outputs and preserves the placed plan if a new measurement would require another window. This also fixed a cold disagreement of 12 rows on the mixed-height Select opening.

Tracking the height tree initially cost item-aligned Select one extra binding on first open. The layer now subscribes through a computed five-row minimum for the selected option. A change to another row leaves the layer asleep. First-open bindings returned from 10 to 9 at rows 0 and 900 of 1,000 and rows 0 and 9,000 of 10,000. Four primitives Select cases, ten shadcn item-alignment tests and two Select cost tests pass plain and cold.

All 32 filtered gui checks passed plain and cold on macOS, including the two supplied reproductions, the input tests, three seeded referees, fork and disposal checks, and finite and cyclic feedback. The keyed case also checks all four alignments after the child arrives. Caller coverage passed both ways for 4 chatcn scenarios, 5 primitives structure scenarios, 12 message-scroller tests and the reader-position flow. Every invocation used `SHADCN_RS_AGENT=SCROLL-OUTPUTS`. Resolved #1113 and #1114.

Filed #1115 with FORGE. When the scoped gate and a measure harness shared this task's build locks they both stalled. Interrupting the gate let measurements resume. Run these two checks serially.

Filed #1116 with L2F-BASELINE. The overflow measurement failed the hoisted shrink budget in `overflow_measure.rs:289` with 6 calls and 4 misses against 4 and 2. Its fixture calls `compute_root` directly, outside the app and scroll code. No layout-engine file or budget changed in SCROLL-OUTPUTS.

The macOS `score.py --measure` run started at load 7.92 on 10 logical CPUs. It reported 414 cases, zero REGRESS and one failed command (#1116), exit 1. The aggregate skips writing rows when a command fails. The filtered `--only STEADY-LIST-HOOK` run passed and recorded zero setups, unmounts, bindings, hover probes and list measurements across four resting frames in `docs/m10/measures.tsv`. The scroll effect test independently counts zero additional owner runs across four idle frames. The file also contains twelve layout-bench records already present when the claim transferred.

Filed #1117 with PERF-DX for the two first-option Select warnings. First-open frame allocations rose from 1,933 to 2,384 for 1,000 rows and from 1,931 to 2,381 for 10,000 rows (+23%). Deep selection and reopen did not warn. The measurements include the concurrent layout changes in the shared checkout. The scoreboard also reported a project-wide engine debt warning.

The first scoped gate caught one extra generic closure helper in the height readers. The getters now borrow the published tree directly. The scan returned zero violations with the existing allowance file. After this edit all 32 gui and 16 Select tests passed again plain and cold, the filtered release Select run reproduced all four 9-binding counts, and the steady-list measurement again recorded all zeros. Together with the 22 caller scenarios, the contract line covers 70 tests in both modes and two release measurements.

The scoped gate uses `SHADCN_RS_AGENT=SCROLL-OUTPUTS tools/check.sh` with the merge paths below. Builds and linker temporaries use this task's directory on the build volume.

## r2

D431 and D432 supersede the r1 timing and command descriptions above. This round was verified on macOS arm64 at `e727091c`.

### One source for each kind of read

The public getters subscribe to the last publication, including between frames. Scroll commands enter a shared untracked scope that preserves the allocation owner. In debug builds the scope checks the caller's dependency tail on exit and names the offending command in a fault. GUI supplies the live inputs to a component command after releasing the state borrow. Select delegates item steps and inset reveals. ScrollArea preserves a pending horizontal jump, and MessageScroller aligns against current extents and the requested position. The API snapshot includes the command entries and the two list operations. The temporary layout hooks and the two r1 chatcn counter updates remain in place.

Layout work, structure marks and scroll requests determine whether feedback needs a pass. The writer log is diagnostic only. The fourth pass measures and derives the applied anchor, retains the placed window until a requested rebuild can run, and queues its outputs for the next frame's first feedback. Bindings and the cold check use the same preceding publication. The thumb can lag one frame at this limit. A handle keeps its applied offset and one generation-stamped request apart from resettable layout geometry. Replacing an offset replaces its edge speculation too.

The design follows the peer split in ADR-0054 §2.6. References checked include AndroidX `LazyListState.kt` lines 357–383 and 469–499, Flutter `scroll_position.dart` lines 458–494, Zed `crates/gpui/src/elements/list.rs` lines 2742–2820 and Makepad `widgets/families/rich_text/src/portal_list_tests.rs` lines 516–543.

### Red before green

The reviewer reproductions failed against the r1 code in plain and `GUI_COLD_CHECK=1` runs. The GUI cases live in `list_outputs/feedback.rs`. The names below omit their failure-class prefix. Both modes now pass.

| Reproduction | Before | After |
| --- | --- | --- |
| `poc_reveal_after_overshoot` | An older overshoot won at 400 px. | The newer keyed reveal wins at 0. |
| `poc_reveal_command` | Row 0 was forced back to 0, with 3 runs. | The wheel holds 60 px with 1 run. |
| `effect_reveals_once_before_the_reader_scrolls_up` | Row 10 forced 120 px with 4 runs. | The wheel holds 60 px with 1 run. |
| `poc_append_then_reveal` | 101 rows, top 20. | Top 1,920 in the same frame, first visible row 96. |
| `poc_unread` | The extra unread write cost a third pass. | 2 passes with and without telemetry. |
| `poc_list_fourth` | The cap discarded the measurement. | The next publication reports the placed 40 px row, viewport top and anchor. |
| `poc_fourth_binding` | Pass four published 80 early and left the sibling at 260. Cold diverged. | The publication stays at 60 through presentation. The next feedback publishes 80 and the sibling reaches 280. |
| `poc_fourth_reset` | Reset lost the position and cold diverged. | 80 survives reset and the generation is unchanged. |
| ScrollArea `class60_scroll_top_keeps_a_horizontal_request_from_the_same_turn` | Horizontal position returned to 0. | It stays at 40. |
| MessageScroller `class60_nearest_uses_the_jump_just_requested` | The last message disappeared. | It lands at y = 500 in a 600 px viewport. |

For the growing-row case, the first measured box starts at −60 px in local coordinates. The committed 60 px scroll puts it at −120 px on screen. The initial check mixed those coordinate spaces. The final referee finds the row spanning the viewport edge using `window_bounds`, checks the live anchor before the next frame, then compares the first deferred publication with those same boxes. The old rollback failed the live-anchor check. A measurement-only fix also failed cold until the placed window was retained.

### Generator evidence

Temporarily changed four production paths, then removed the mutations. In `class60_seeded_commands_and_feedback` each seed selects a different first edit. Every broken run failed plain and cold with `ITERATIONS=1`. All eight reruns passed after removal.

| SEED | Broken path | Referee evidence |
| --- | --- | --- |
| 0 | A guarded reveal checked the public length after a splice. | Top 20 instead of 1,920 even inside the untracked scope. The original tracked command also replayed on wheel. |
| 1 | Publish the last permitted placement. | Published 84 instead of 63. Cold also caught the sibling mismatch. |
| 2 | Clear the generation in reset. | Generation 0 instead of 1. |
| 3 | Let the older edge request discard the newer reveal. | Presented 260 instead of 0. |

### Verification

The filtered GUI run passed 104 tests in each mode, including #1113 and #1114. The primitives and shadcn filters passed 37 per mode across ScrollArea, structure, Select, MessageScroller, flow_content and slice_measure. The list control for #1101 already passed before the fix and still takes eight hook iterations with and without passive writes over four 40 px wheels on 1,000 rows. Guard shows #1101, #1113 and #1114 fixed. The resting list probe counted 0 owner runs at both 1,000 and 100,000 rows in both modes. MessageScroller and plain scroll owners also stayed asleep at rest.

The four chatcn filters for Model Compare and Document Viewer passed plain and cold, bringing the total to 145 tests per mode. Clippy identified an unnecessary traversal in the sibling referee. It now searches from the back. The two fourth-pass handle tests and the seeded generator passed again in both modes.

The full `score.py --measure` run at load 6.41 on 10 logical CPUs reported **423 cases, 0 REGRESS and 1 failed command** (exit 1). The two +23% first-option Select allocation warnings stay with PERF-DX under #1117. The overflow failure from r1 (#1116) is gone. A diagnostic repeat printed each failing command. Only FIELD-DELTA failed. The isolated `--only FIELD-DELTA` run reproduced it at `crates/gui-telemetry/src/measure.rs:392`. Idle and Scrolling each sent 7,200 frames. AppData sent 6,533 with 667 unsent. Its raw record grew from 588 bytes at `6a899f9c` to 644. That fixture refreshes 38 plain dashboard rows without a scroll handle. Filed #1118 with telemetry. The cause of the record growth is unverified. The aggregate does not append rows on failure. The isolated `--only STEADY-LIST-HOOK` run passed and recorded zero setups, unmounts, bindings, hover queries and list measurements at rest.

The scoped gate is `SHADCN_RS_AGENT=SCROLL-OUTPUTS tools/check.sh` with the 18 ordered paths below. It runs separately from measurement. Temporary files and link inputs stay on the task's build volume.

contract-tests: a_check_calls_no_scroll_layout_hook, a_checks_first_write_to_a_handle_shares_its_layout_and_callbacks, a_clock_set_back_keeps_input_after_the_jump_before_it, a_compositor_delta_costs_its_container_not_the_frame, a_finger_move_after_a_rest_and_a_jump_moves_on_from_it, a_first_call_of_to_that_scrolls_refuses_either_reorder, a_fork_copies_a_list_with_many_rows_measured_since_a_loan_in_o_1, a_fork_leaves_the_live_generations_as_they_were, a_fork_rendering_the_other_alignment_leaves_the_live_select_as_it_was, a_handle_used_after_its_scope_ended_is_a_loud_bug, a_handler_write_made_after_a_jump_stands, a_jump_during_fast_wheels_lands_them_on_it_with_its_rows, a_list_fitted_to_its_rows_is_as_tall_as_they_are_up_to_its_limit, a_list_held_at_its_end_stays_there_as_rows_come, a_loan_voided_by_a_newer_one_is_not_taken_back, a_mapping_that_lends_anew_is_refused_and_the_newer_loan_stands, a_mapping_that_never_stops_measuring_is_refused, a_mapping_that_scrolls_refuses_either_reorder_and_the_scroll_stands, a_measured_row_adjusted_keeps_its_new_height_until_laid_out_again, a_newer_loans_notes_are_never_taken_by_an_older_one, a_notched_wheel_turning_through_a_jump_scrolls_from_it, a_pan_after_a_jump_moves_from_it_though_it_began_before, a_pan_handled_after_a_jump_moves_from_it, a_reorder_after_the_wheel_brings_back_no_earlier_request, a_reorder_keeps_the_alignment_of_a_pending_scroll, a_reorder_mapping_may_read_the_list_and_make_another, a_reset_handle_reads_as_never_laid_out, a_reveal_from_changed_scroll_geometry_reaches_the_presented_frame, a_row_the_mapping_measures_is_kept, a_scroll_a_fork_made_is_put_back, a_scroll_asked_after_the_render_wins_over_the_plans_anchor, a_scroll_asked_for_drops_the_reach_at_once, a_scroll_to_a_rows_bottom_is_one_jump, a_select_opens_where_its_live_alignment_puts_it_after_a_check_built_the_other, a_splice_inside_either_mapping_refuses_the_reorder, a_splice_inside_plain_reorders_mapping_is_not_lost, a_trackpad_against_an_edge_tells_the_ui_once_a_main_frame, a_turn_after_a_key_moves_from_its_jump, a_turn_against_an_end_before_a_jump_commits_adds_nothing_to_it, a_turn_before_a_key_is_taken_before_it_however_late, a_turn_made_before_a_jumps_commit_is_taken_once_on_top_of_it, a_turn_not_yet_taken_lands_on_a_jump_made_between_inputs, a_wheel_after_a_held_drag_move_goes_on_from_its_jump, a_wheel_against_a_held_end_keeps_it_held, a_wheel_against_the_end_counts_as_a_scroll, a_wheel_against_the_leading_answer_syncs_the_other_answer, an_item_aligned_list_lines_the_chosen_label_up_on_the_value_by_reading_direction, an_item_aligned_list_short_of_room_below_moves_up_to_keep_five_rows, class11_13_57_referee_rejects_forced_publication_and_missed_wheel, class11_13_57_scroll_outputs_count_every_accepted_step_and_sleep_at_rest, class1_panicking_owner_leaves_a_complete_publication, class2_11_37_seeded_tail_and_feedback, class2_59_scroll_outputs_publish_the_applied_list_anchor, class2_59_scroll_outputs_wait_for_feedback_and_keep_the_applied_offset, class2_9_11_13_57_59_seeded_scroll_outputs, class2_feedback_loop_names_the_effect_at_the_pass_limit, class2_feedback_names_the_cycle_after_a_passive_writer, class2_owner_can_replace_stick_in_the_same_frame, class2_poc_fourth_binding, class2_poc_fourth_reset, class2_poc_list_fourth, class2_poc_unread, class2_scroll_outputs_defer_the_final_permitted_pass, class2_unread_list_telemetry_does_not_cost_a_pass, class37_manual_end_space_rearms_follow_on_return, class37_one_shot_preserves_follow_permission, class37_plain_scroll_follows_releases_and_rearms, class3_dispose_a_queued_owner, class59_poc_reveal_after_overshoot, class59_reset_keeps_the_pending_offset_and_generation, class60_effect_reveals_once_before_the_reader_scrolls_up, class60_getters_keep_the_published_position_until_feedback, class60_poc_append_then_reveal, class60_poc_reveal_command, class60_seeded_commands_and_feedback, class9_11_13_seeded_list_window_outputs_and_duplicate_focus, class9_57_metadata_changes_without_geometry, class9_57_scroll_outputs_track_list_heights_when_the_extent_stays_equal, class9_59_scroll_outputs_reveal_a_late_key_once, evals::prompts::model_compare_measures_against_the_baseline_in_neutral_words_and_marks_the_best, evals::prompts::model_compare_picks_a_baseline_and_tells_the_app, evals::prompts::model_compare_waits_for_every_run_and_offers_retry_on_a_failure, field_accept_key_and_drag_assign_the_scroll_offset, flow_content::reader_keeps_position_while_reply_grows_then_returns_to_tail, glide_gives_way_to_wheel_and_touch_drag, glide_midflight_fork_reads_the_ui_commit_and_leaves_the_curve_running, glide_r2_panicking_scroll_handler_does_not_apply_the_pull_twice, glide_r2_wheel_starts_where_its_stamp_showed, glide_request_survives_an_aborted_commit, glide_seeded_frames_match_the_position_referee, glide_stops_when_the_scroller_unmounts, glide_wheel_callback_can_start_a_new_glide, heights_lent_before_a_splice_are_refused_and_rows_keep_theirs, heights_measured_follow_their_rows_through_a_sort, heights_reordered_off_the_ui_thread_go_in_place_with_what_was_measured_since, input_taken_after_a_jumps_commit_moves_from_it_whatever_its_os_time, list_anchor_pixel_requests_cannot_write_an_owned_offset, list_coords_a_panicking_view_cannot_be_the_mounted_pivot, list_coords_cold_plan_leaves_the_live_pivot_untouched, list_coords_plan_cannot_publish_a_pivot_after_a_request_or_disposal, message_scroller::tests::a_hundred_thousand_messages_build_only_the_rows_in_view, message_scroller::tests::a_message_never_built_lands_exactly_at_its_edge, message_scroller::tests::a_mounted_thread_follows_the_preset_gap_unless_overridden, message_scroller::tests::a_new_anchored_turn_settles_with_a_peek_of_the_one_before, message_scroller::tests::a_streaming_reply_is_followed_until_the_reader_scrolls_up, message_scroller::tests::a_viewport_replaced_in_one_update_keeps_the_anchor_lookup, message_scroller::tests::class59_a_growing_anchored_reply_hands_off_to_auto_scroll, message_scroller::tests::class60_nearest_uses_the_jump_just_requested, message_scroller::tests::history_prepended_keeps_the_reader_on_the_same_message, message_scroller::tests::opening_scrolls_to_the_available_end_and_keeps_the_offset_when_a_reply_grows, message_scroller::tests::poc_append_after_return_to_tail, message_scroller::tests::poc_disabling_follow_before_handoff, message_scroller::tests::poc_rearm_within_edge_threshold, momentum_on_the_uis_route_after_a_jump_moves_on_from_it, research::document_viewer_counter_follows_a_hand_scroll, resting_clamped_anchor, scroll_area::tests::class60_scroll_top_keeps_a_horizontal_request_from_the_same_turn, scroll_area::tests::field_accept_scroll_area_routes, scroll_into_view_moves_only_as_far_as_shows_the_row, select::tests::item_aligned_select_clears_the_resized_overlay_on_opening, select::tests::item_aligned_select_keeps_the_anchor_clear_of_the_bottom_scroll_overlay, select::tests::item_aligned_select_keeps_the_anchor_clear_of_the_top_scroll_overlay, select::tests::item_aligned_select_lines_up_first_and_last_at_frame_zero, select::tests::item_aligned_select_lines_up_row_nine_thousand, select::tests::item_aligned_select_measures_mixed_heights_at_frame_zero, select::tests::item_aligned_select_reopen_follows_the_new_value, select::tests::item_aligned_select_reopens_at_its_value_after_end, select::tests::item_aligned_select_scrolls_when_hovering_the_up_button, select::tests::select_typeahead_reveals_the_item_aligned_option, select_first_open_keeps_its_binding_budget, select_window_measures_pinned_alignment_anchor, slice_item_aligned_select_open_close, steady_list_hook_counts, steady_list_hook_seeded_geometry_and_owner_reads, structure::poc_frozen_thumb, structure::scroll_area_a_scroll_moves_the_thumb_with_no_render, structure::scroll_area_scrolls_by_chromes_keys_and_chains_at_the_edge, structure::scroll_area_thumb_sizes_drags_keeping_its_grab_and_the_track_jumps, structure::scroll_area_virtualizer_builds_the_rows_in_view_and_keeps_the_focused_ones, the_compositors_scroll_taken_after_a_jump_moves_from_it, the_compositors_wheel_takes_an_edge_by_the_uis_rule, the_last_layout_pass_takes_in_its_plan, the_thumb_shows_while_the_reader_scrolls_and_hides_at_rest, the_uis_wheel_against_an_edge_counts_as_a_scroll, the_uis_wheel_takes_an_edge_by_the_compositors_rule, what_is_added_is_what_moved_it_within_its_range, writes_one_handler_makes_end_at_the_last

### Merge paths

```text
crates/chatcn/src/evals/model_compare.rs
crates/chatcn/src/research/document_viewer.rs
crates/gui/src/app.rs
crates/gui/src/interact.rs
crates/gui/src/list/virtual_list.rs
crates/gui/src/list/virtual_list/outputs.rs
crates/gui/src/list/virtual_list/windowed/tests.rs
crates/gui/src/list/virtual_list/windowed/tests/list_outputs.rs
crates/gui/src/list/virtual_list/windowed/tests/list_outputs/feedback.rs
crates/gui/src/reactive/runtime.rs
crates/gui/src/scroll.rs
crates/primitives/src/scroll_area.rs
crates/primitives/src/select.rs
crates/shadcn/src/message_scroller.rs
docs/adr/0054-a-list-publishes-what-it-laid-out-and-calls-no-owner.md
docs/api/gui.txt
docs/m10/measures.tsv
docs/m10/scroll-outputs-handoff.md
```
