# HANDLE-WORKLIST r1

## D414 and #922

The window owns a set of dirty scroll handles in its fork-logged work entry.
Placement, commands, accepted reader steps (even at an edge), reach changes,
list version changes and new plans mark the owning window. First placement
picks up work done before attachment. The frame indexes the first subscription
in paint order when subscriptions change, including a handle swap at one slot.

Both the plan pass and feedback look up just the queued handles. Only feedback
drains the set, before invoking any owner. A watcher can queue an earlier
sibling or dirty a later one again. An unwind returns unfinished work to the
window. D432 still defers final-pass publications. The list's SettledLayout
cache and the scroll placement stamp are gone.

Peer checks informed the drain order and the count assertions. Chromium
coalesces and clears queued adjustments before handling them
(`references/chromium/third_party/blink/renderer/core/layout/scroll_anchor.cc`
lines 623, 659 and 725–728). Its `scroll_anchor_test.cc` lines 193, 219 and
385 cover interfering changes and removal. GoGPU's
`references/gogpu-ui/widget/layout_cache_test.go` lines 221–242 count root
invalidation through revalidation and another edit.

## Red and green

On a3f9ba7b with the new assertions, eight GUI tests failed in both plain
and GUI_COLD_CHECK=1 runs. After the change the same tests passed in both.
The pass-limit tests count feedback passes directly because visits are no
longer a proxy for passes. Four wheels still take eight passes.

| Failure class and edit | Before | After |
| --- | ---: | ---: |
| 2, watcher queues an earlier sibling | 6 visits | 2 |
| 11, 13, 57, seeded idle probe | 1 | 0 |
| 13, 100 writes to one of 64 handles | 128 | 1 |
| 13, scroll one of 20,000 handles with one duplicate subscription | 40,002 | 1 |
| 37, rest after releasing a hold | 1 | 0 |
| 57, three edge steps with no displacement | 4 | 1 |
| 59, replace an offset before publication | 4 | 1 |
| 60, rest after a one-shot command and a reader scroll | 2 | 0 |

The list-window generator prices 20 px rows in a 100 px viewport. It checks
the presented anchor against its own displacement model, the published top
and wheel count, exact reactive runs and the following idle frame. It starts
with a clamped wheel. Both temporary engine mutations failed at seed 922,
step 0, in both modes. Removing the wheel mark gave zero accepted steps and
one owner run instead of one step and two runs. Leaving the feedback set
undrained gave one idle visit instead of zero. Both changes were undone
and the isolated seed passed again.

Three further checks passed in both modes. One window cannot drain
another's pending marks. Changing only reach or follow permission schedules
feedback without a position change. An injected panic in the first list
step returns the later subscription to the next batch. This check uses the
engine step because an ordinary watcher panic is contained until the end
of the turn.

## Measurements

The four-frame probes failed in both modes before the change. On both
1,000 and 100,000 messages the real MessageScroller had zero owner runs,
four visits and four list steps. The STEADY-LIST-HOOK fixture also had four
visits and four steps.

The same release probes passed plain and cold on macOS after the change.
Each number counts all four resting frames, after the fixture settled.

| Fixture | Owner runs | Handle visits | List steps | Plan visits |
| --- | ---: | ---: | ---: | ---: |
| MessageScroller, 1,000 | 0 | 0 | 0 | 0 |
| MessageScroller, 100,000 | 0 | 0 | 0 | 0 |
| STEADY-LIST-HOOK, 1,000 | — | 0 | 0 | 0 |

The GUI output referee also counted zero owner runs, visits and list steps
at both sizes. The pointer fixture kept setups, unmounts, bindings, hover
queries and row measurement at zero.

### STEADY-INSTR

The local machine has 10 logical CPUs. The one-minute loads were below ten
(4.94 and 4.84 before, 7.10 for the final list run). The release GUI harness
uses unmarked totals and charges individual phases on a second run. The
MessageScroller page uses the same phase probe via the filtered docs bench
with `--bench message-scroller --phases --frames=40`.

| Instructions per steady frame | Before, second run | After |
| --- | ---: | ---: |
| MessageScroller page, phase total | 188,045 | 151,062 |
| Page, built | 5,058 | 2,319 |
| Page, hook_scroll | 6,009 | 1,372 |
| Page, scroll_handle | 5,878 | 0 |
| Page, list_take | 23,544 | 0 |
| GUI list, 1,000 rows | 93,770 | 90,953 |
| GUI list, 100,000 rows | 92,798 | 90,218 |

The first baseline gave 188,218 on the page and 93,706 / 92,743 on the two
lists. The 100,000-row fixture was cheaper in both baselines, but the
absolute difference exceeded the 1% limit. Afterward it was 0.81% and the
unchanged test passed. The two list sizes each charged 2,322 to built and
1,385 to hook_scroll, with no handle or list phase. The page dropped from
nine steady allocations and 604 bytes per frame to six and 104 bytes.

The page saved 36,983 instructions here. The original roughly 200K in #922
included row measurement and owner work removed before this round. The
[earlier measurement](steady-list-hook-handoff.md) recorded 335,720 then
270,342, including 86,701 still spent in list_user. From that 335,720
sample to this result the cumulative reduction is 184,658. This comparison
spans other engine changes. The page's separate scripted budget failed on
both sides (#1096, #723). Script p95 went from 37.65 and 45.74 ms to 36.59 ms
against 18 ms. Peak commit allocations stayed at 656 against 24.

## Verification

The guard records #922 as fixed.

On the shared tree (a3f9ba7b and the in-review IMA-INTRINSIC edits), the
38-command `score.py --measure` run at load 6.16 returned 1. Across 425
cases it reported one REGRESS and one failed command. All Cargo calls
used the HANDLE-WORKLIST build key.

- **#1128**, filed with IMA-INTRINSIC. GUI-SPAN span_layers hover had
  four layout misses against three. A filtered repeat reproduced it.
  A temporary probe asserted an empty subscription list, empty reverse
  index and empty queue on every pass and bypassed worklist dispatch.
  Both modes still measured four calls, four misses, two measures and
  one placement on the hover frame in `crates/gui/tests/span_measure.rs`.
  The probe was removed. The exact cause in layout remains unverified.
- **#1118**. The isolated FIELD-DELTA command reproduced the existing
  AppData failure, 6,533 of 7,200 frames sent. The two +23% first-open
  Select warnings are tracked under #1117.
- The aggregate writes no rows on failure. Both `--only HANDLE-WORKLIST`
  and `--only STEADY-LIST-HOOK` passed with zero regressions and recorded
  the sixteen zero counts in `docs/m10/measures.tsv`. No baseline or
  threshold was changed.

The filtered contract runs passed in both modes. They cover 76 GUI list
and scroll tests, seven window and frame tests, 14 MessageScroller unit
tests and three release measurements. The GUI scenario checks run in
debug for the cold rebuild comparison. The release probes ran separately
plain and with GUI_COLD_CHECK=1. The second list measurement gave 90,551
and 90,218 instructions and passed the same spread limit.

contract-tests: a_binding_read_in_the_repeat_layout_is_tracked, a_checks_first_write_to_a_handle_shares_its_layout_and_callbacks, a_cold_check_forks_what_it_writes_beside_any_other_window, a_frame_of_twenty_thousand_tracked_lists_runs_each_hook_once_in_linear_time, a_hundred_thousand_messages_build_only_the_rows_in_view, a_live_window_a_fork_drops_leaves_no_entry_and_no_signal, a_message_never_built_lands_exactly_at_its_edge, a_mounted_thread_follows_the_preset_gap_unless_overridden, a_new_anchored_turn_settles_with_a_peek_of_the_one_before, a_pin_input_written_untold_is_caught_at_layout, a_reset_handle_reads_as_never_laid_out, a_reveal_from_changed_scroll_geometry_reaches_the_presented_frame, a_scroll_a_fork_made_is_put_back, a_scroll_asked_for_drops_the_reach_at_once, a_streaming_reply_is_followed_until_the_reader_scrolls_up, a_viewport_replaced_in_one_update_keeps_the_anchor_lookup, a_wheel_against_the_leading_answer_syncs_the_other_answer, a_window_dropped_while_its_focus_is_read_leaves_no_entry, changing_active_alone, class11_13_57_referee_rejects_forced_publication_and_missed_wheel, class11_13_57_scroll_outputs_count_every_accepted_step_and_sleep_at_rest, class11_13_57_seeded_worklist, class13_one_scroll_does_constant_work_then_drains, class1_panicking_owner_leaves_a_complete_publication, class1_unwinding_a_list_step_keeps_later_subscriptions_pending, class2_11_37_seeded_tail_and_feedback, class2_59_scroll_outputs_publish_the_applied_list_anchor, class2_59_scroll_outputs_wait_for_feedback_and_keep_the_applied_offset, class2_9_11_13_57_59_seeded_scroll_outputs, class2_a_publication_can_queue_an_earlier_sibling, class2_another_window_cannot_drain_the_owners_work, class2_feedback_loop_names_the_effect_at_the_pass_limit, class2_feedback_names_the_cycle_after_a_passive_writer, class2_owner_can_replace_stick_in_the_same_frame, class2_poc_fourth_binding, class2_poc_fourth_reset, class2_poc_list_fourth, class2_poc_unread, class2_scroll_outputs_defer_the_final_permitted_pass, class2_unread_list_telemetry_does_not_cost_a_pass, class37_57_seeded_reader_and_button_share_the_follow_tolerance, class37_exact_fit_then_shrink_keeps_the_growing_hold, class37_follow_within_keeps_the_reader_offset_until_growth, class37_free_keeps_the_presented_anchor, class37_hold_growing_row_until_the_reply_outgrows_the_room, class37_manual_end_space_rearms_follow_on_return, class37_one_shot_preserves_follow_permission, class37_plain_scroll_follows_releases_and_rearms, class37_released_stick_leaves_no_work_behind, class37_row_follows_its_key_and_releases_on_input, class3_dispose_a_queued_owner, class57_edge_intent_alone_dispatches_its_handle, class57_follow_within_tracks_the_boundary_alone, class57_reach_without_input_and_a_policy_without_movement, class59_a_growing_anchored_reply_hands_off_to_auto_scroll, class59_coalescing_keeps_the_last_applied_answer_until_feedback, class59_follow_within_uses_the_last_settled_position, class59_poc_reveal_after_overshoot, class59_reset_keeps_the_pending_offset_and_generation, class60_effect_reveals_once_before_the_reader_scrolls_up, class60_follow_within_command_stays_out_of_its_callers_reads, class60_getters_keep_the_published_position_until_feedback, class60_nearest_uses_the_jump_just_requested, class60_poc_append_then_reveal, class60_poc_reveal_command, class60_scheduling_a_command_does_not_subscribe, class60_seeded_commands_and_feedback, class61_end_policy_does_not_jump_from_the_middle, class61_follow_permission_never_moves_a_reader, class61_follow_preserves_tolerance_even_when_disabled, class61_seeded_permission_and_growth, class9_11_13_seeded_list_window_outputs_and_duplicate_focus, class9_34_57_derived_thumb_follows_end_space_alone, class9_57_end_space_reads_the_settled_publication, class9_57_metadata_changes_without_geometry, class9_57_scroll_outputs_track_list_heights_when_the_extent_stays_equal, class9_59_scroll_outputs_reveal_a_late_key_once, follow_within_keep_hold_and_append, follow_within_widen_and_append, frame_slot_disposed_hit_address_never_names_the_replacement, frame_slot_reorder_changes_paint_and_hit_order_without_placing_the_boxes, glide_seeded_frames_match_the_position_referee, history_prepended_keeps_the_reader_on_the_same_message, list_anchor_seeded_splice_and_wake, opening_scrolls_to_the_available_end_and_keeps_the_offset_when_a_reply_grows, pin_measure_seeded_against_cold_layout, poc_append_after_return_to_tail, poc_disabling_follow_before_handoff, poc_rearm_within_edge_threshold, publish_only_the_room_that_was_laid_out, published_manual_room_matches_the_change_to_the_settled_range, scroll_space_round_two_thumb_visibility_updates_during_scroll, scroll_space_visible_list_wheel_places_only_its_scroller, sibling_layout_changes_active_from_signal, sibling_layout_updates_pin, steady_instr_measure, steady_list_hook_counts, steady_list_hook_seeded_geometry_and_owner_reads, steady_message_scroller_worklist, the_last_layout_pass_takes_in_its_plan

The scoped gate uses `SHADCN_RS_AGENT=HANDLE-WORKLIST tools/check.sh`
with the ordered paths below.

## Merge paths

```
crates/gui/src/app.rs
crates/gui/src/focus.rs
crates/gui/src/layout/frame.rs
crates/gui/src/layout/place.rs
crates/gui/src/list/virtual_list.rs
crates/gui/src/list/virtual_list/pins.rs
crates/gui/src/list/virtual_list/windowed.rs
crates/gui/src/list/virtual_list/windowed/tests/list_outputs.rs
crates/gui/src/list/virtual_list/windowed/tests/list_outputs/feedback.rs
crates/gui/src/list/virtual_list/windowed/tests/list_outputs/worklist.rs
crates/gui/src/scroll.rs
crates/gui/tests/steady_instr_measure.rs
crates/shadcn/src/message_scroller.rs
docs/m10/handle-worklist-handoff.md
docs/m10/measures.tsv
tools/measures.txt
```

## r2

### Feedback and subscription lifetime

- Inserting a new work item asks the frame settling that window for another
  pass. The feedback step records its window at entry because the watcher
  can run in a different ambient window. The pending set is cleared before
  dispatch and keeps its allocation. At the pass cap an outstanding request
  wakes the next frame even if there is no deferred publication.
- A clamped offset issued during feedback uses the range just laid out.
  Before placement, a same-turn append can still extend the range used to
  evaluate a raw target. The request slot and generation remain shared.
- The frame's first subscription registers the handle's route to feedback.
  The last removal retires it. Neither a duplicate's disappearance nor a
  change to visible overflow removes the remaining subscription. Detached
  layout does not change the route. Physical attachment still guards late
  commands and glides.
- List writes compare the stick before and after the write, including
  absorption of reader input. A policy transition alone queues the handle.
  A stationary thumb press now publishes Free on that frame.

### Red and green

All rows below were red before their fixes and green afterward, both plain
and with GUI_COLD_CHECK=1. Both sibling orders run in the fit and edge tests.
The growth checks insert no idle frame between the reaction and growth.

| Permanent check | Red | Green |
| --- | --- | --- |
| hw_fit_sibling | viewport box and publication 100 px | both 60 px on the reaction frame |
| hw_edge_request | 400 px on later growth | 200 px |
| hw_edge_request_same_turn | 400 px on growth in the watcher | 200 px |
| hw_duplicate | first edge wheel reported 0 | first step 1, next step 2 and offset 20 |
| hw_reset_after_overflow | old layout survived reset | empty layout |
| hw_thumb_start | Row 6 after MouseDown | Free before movement or release |
| class2_hw_last_pass_reveal_wakes_the_next_frame_without_a_publication | idle returned no redraw | immediate wake, reveal at 200 px, then zero visits |

The worklist generator now exercises every repro input. The broader list
generators check an idle frame after splice, follow, end-space, row resize
and pin edits. Seed 922 rejected three temporary engine variants in both
modes. Without a busy mark both height readings stayed at 100 instead of
51. Requiring a single mounted placement lost the first accepted wheel.
Suppressing the stick mark published Row 5 instead of Free. The isolated
seed passed again after removing the mutations.

The score fixture initially reported only setups, unmounts and bindings.
With the four new exact keys it also detects each zero-to-one increase in
owner_runs, handle_visits, list_steps and plan_visits, for both aggregate
and filtered measurements. `python3 tools/score.py --test-measure-parser`
passed. The pre-existing kanban changes in `tools/score.py`'s `process()`
are outside this task and were left intact.

### r2 verification

All 92 filtered GUI tests and 14 MessageScroller tests passed in debug,
plain and cold. The isolated seed 922 also passed in both modes. The
three filtered release probes passed twice, plain and with GUI_COLD_CHECK=1.
At the start of the probes the one-minute load was 6.75 on 10 CPUs.

- Over four resting frames at both 1,000 and 100,000 messages, the real
  MessageScroller measured zero owner runs, handle visits, list steps and
  plan visits. STEADY-LIST-HOOK also recorded zero visits and zero steps.
- STEADY-INSTR measured 91,549 and 90,774 instructions per steady list
  frame at the two sizes. The repeat measured 91,536 and 91,116. Both
  pairs passed the unchanged 1% spread limit.

At load 6.30, `score.py --measure` reported **425 cases, zero REGRESS**
and one failed command. The aggregate exited 1. The isolated FIELD-DELTA
run reproduced telemetry issue #1118 at `gui-telemetry/src/measure.rs:392`.
AppData sent 6,533 of 7,200 frames. The two Select first-open allocation
warnings (+24%) are tracked by #1117. The filtered GUI-SPAN run now
measured three hover layout misses, so #1128 did not reproduce in r2.
Filtered GUI-SPAN, HANDLE-WORKLIST and STEADY-LIST-HOOK all passed and
recorded their rows in `docs/m10/measures.tsv`.

contract-tests: a_binding_read_in_the_repeat_layout_is_tracked, a_checks_first_write_to_a_handle_shares_its_layout_and_callbacks, a_cold_check_forks_what_it_writes_beside_any_other_window, a_frame_of_twenty_thousand_tracked_lists_runs_each_hook_once_in_linear_time, a_hundred_thousand_messages_build_only_the_rows_in_view, a_live_window_a_fork_drops_leaves_no_entry_and_no_signal, a_message_never_built_lands_exactly_at_its_edge, a_mounted_thread_follows_the_preset_gap_unless_overridden, a_new_anchored_turn_settles_with_a_peek_of_the_one_before, a_pin_input_written_untold_is_caught_at_layout, a_reset_handle_reads_as_never_laid_out, a_reveal_from_changed_scroll_geometry_reaches_the_presented_frame, a_scroll_a_fork_made_is_put_back, a_scroll_asked_for_drops_the_reach_at_once, a_streaming_reply_is_followed_until_the_reader_scrolls_up, a_viewport_replaced_in_one_update_keeps_the_anchor_lookup, a_wheel_against_the_leading_answer_syncs_the_other_answer, a_window_dropped_while_its_focus_is_read_leaves_no_entry, changing_active_alone, class11_13_57_referee_rejects_forced_publication_and_missed_wheel, class11_13_57_scroll_outputs_count_every_accepted_step_and_sleep_at_rest, class11_13_57_seeded_worklist, class13_one_scroll_does_constant_work_then_drains, class1_panicking_owner_leaves_a_complete_publication, class1_unwinding_a_list_step_keeps_later_subscriptions_pending, class2_11_37_seeded_tail_and_feedback, class2_59_scroll_outputs_publish_the_applied_list_anchor, class2_59_scroll_outputs_wait_for_feedback_and_keep_the_applied_offset, class2_9_11_13_57_59_seeded_scroll_outputs, class2_a_publication_can_queue_an_earlier_sibling, class2_another_window_cannot_drain_the_owners_work, class2_feedback_loop_names_the_effect_at_the_pass_limit, class2_feedback_names_the_cycle_after_a_passive_writer, class2_hw_last_pass_reveal_wakes_the_next_frame_without_a_publication, class2_owner_can_replace_stick_in_the_same_frame, class2_poc_fourth_binding, class2_poc_fourth_reset, class2_poc_list_fourth, class2_poc_unread, class2_scroll_outputs_defer_the_final_permitted_pass, class2_unread_list_telemetry_does_not_cost_a_pass, class37_57_seeded_reader_and_button_share_the_follow_tolerance, class37_exact_fit_then_shrink_keeps_the_growing_hold, class37_follow_within_keeps_the_reader_offset_until_growth, class37_free_keeps_the_presented_anchor, class37_hold_growing_row_until_the_reply_outgrows_the_room, class37_manual_end_space_rearms_follow_on_return, class37_one_shot_preserves_follow_permission, class37_plain_scroll_follows_releases_and_rearms, class37_released_stick_leaves_no_work_behind, class37_row_follows_its_key_and_releases_on_input, class3_dispose_a_queued_owner, class57_edge_intent_alone_dispatches_its_handle, class57_follow_within_tracks_the_boundary_alone, class57_reach_without_input_and_a_policy_without_movement, class59_a_growing_anchored_reply_hands_off_to_auto_scroll, class59_coalescing_keeps_the_last_applied_answer_until_feedback, class59_follow_within_uses_the_last_settled_position, class59_poc_reveal_after_overshoot, class59_reset_keeps_the_pending_offset_and_generation, class60_effect_reveals_once_before_the_reader_scrolls_up, class60_follow_within_command_stays_out_of_its_callers_reads, class60_getters_keep_the_published_position_until_feedback, class60_nearest_uses_the_jump_just_requested, class60_poc_append_then_reveal, class60_poc_reveal_command, class60_scheduling_a_command_does_not_subscribe, class60_seeded_commands_and_feedback, class61_end_policy_does_not_jump_from_the_middle, class61_follow_permission_never_moves_a_reader, class61_follow_preserves_tolerance_even_when_disabled, class61_seeded_permission_and_growth, class9_11_13_seeded_list_window_outputs_and_duplicate_focus, class9_34_57_derived_thumb_follows_end_space_alone, class9_57_end_space_reads_the_settled_publication, class9_57_metadata_changes_without_geometry, class9_57_scroll_outputs_track_list_heights_when_the_extent_stays_equal, class9_59_scroll_outputs_reveal_a_late_key_once, follow_within_keep_hold_and_append, follow_within_widen_and_append, frame_slot_disposed_hit_address_never_names_the_replacement, frame_slot_reorder_changes_paint_and_hit_order_without_placing_the_boxes, glide_late_writes_after_window_close_are_inert, glide_seeded_frames_match_the_position_referee, glide_stops_when_the_scroller_unmounts, history_prepended_keeps_the_reader_on_the_same_message, hw_duplicate, hw_edge_request, hw_edge_request_same_turn, hw_fit_sibling, hw_reset_after_overflow, hw_thumb_start, list_anchor_seeded_splice_and_wake, opening_scrolls_to_the_available_end_and_keeps_the_offset_when_a_reply_grows, pin_measure_seeded_against_cold_layout, poc_append_after_return_to_tail, poc_disabling_follow_before_handoff, poc_rearm_within_edge_threshold, publish_only_the_room_that_was_laid_out, published_manual_room_matches_the_change_to_the_settled_range, scroll_space_round_two_thumb_visibility_updates_during_scroll, scroll_space_visible_list_wheel_places_only_its_scroller, sibling_layout_changes_active_from_signal, sibling_layout_updates_pin, steady_instr_measure, steady_list_hook_counts, steady_list_hook_seeded_geometry_and_owner_reads, steady_message_scroller_worklist, test_measure_ratchet, the_last_layout_pass_takes_in_its_plan

### r2 scoped gate

`SHADCN_RS_AGENT=HANDLE-WORKLIST tools/check.sh` with the ordered paths
below exited 1, **blocked only by #1129**. GUI all-target Clippy denied
IMA-INTRINSIC's uncommitted diagnostic `panic!("diagnose {diff:?}")` in
`crates/gui/tests/block.rs:738`. That file remains with IMA-INTRINSIC.
The owner will remove the diagnostic before the pre-merge rerun.

Every other gate step that ran passed.

| Passing step | Evidence |
| --- | --- |
| D280 Clippy ban scope | 3 checks |
| Motion referee | 8 overlay, toast and hover checks |
| Public API | Pinned rustdoc, release snapshots and fixtures |
| shadcn doctests | 10 typed_part_errors cases |
| primitives doctests | 8 cases |
| Workspace check | Libraries and binaries except chatcn, without linking |
| Formatting | Changed Rust files |
| D426 aspect-ratio ownership | No violations |
| Generic-edge scan | 358 files, 0 violations, 0 stale entries |
| shadcn Clippy | All targets with warnings denied |
| Scoreboard ratchets | Passed with the existing engine-debt warning |

The gate skipped chatcn under D378 and dependency bans because their
triggers did not apply. A separate GUI Clippy run with warnings denied
passed for the library and `steady_instr_measure` with feature `testing`.
The aggregate measure run above is separate from this scoped gate.

### r2 merge paths

```
crates/gui/src/app.rs
crates/gui/src/focus.rs
crates/gui/src/layout/frame.rs
crates/gui/src/layout/place.rs
crates/gui/src/layout/write.rs
crates/gui/src/list/virtual_list.rs
crates/gui/src/list/virtual_list/pins.rs
crates/gui/src/list/virtual_list/windowed.rs
crates/gui/src/list/virtual_list/windowed/tests.rs
crates/gui/src/list/virtual_list/windowed/tests/list_outputs.rs
crates/gui/src/list/virtual_list/windowed/tests/list_outputs/feedback.rs
crates/gui/src/list/virtual_list/windowed/tests/list_outputs/tolerance.rs
crates/gui/src/list/virtual_list/windowed/tests/list_outputs/worklist.rs
crates/gui/src/reactive/runtime.rs
crates/gui/src/scroll.rs
crates/gui/tests/steady_instr_measure.rs
crates/shadcn/src/message_scroller.rs
docs/m10/handle-worklist-handoff.md
docs/m10/measures.tsv
tools/measures.txt
tools/score.py
```
