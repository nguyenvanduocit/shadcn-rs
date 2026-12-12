# FOLLOW-WITHIN

The r2 section below records the current D436 contract. The initial D435 API in the r1 evidence was superseded after review.

## r1

## D435 and #1122

ANSI Output should stay exactly one pixel above the end after the reader wheels up one pixel. The next five lines should take it to the new end. The same rule controls whether MessageScroller offers a jump to the end and whether it follows a growing reply.

The engine compares the settled vertical gap on the motion grid with the declared tolerance. `EndHold::following` supplies the decision for release, re-arm and publication. An exact end tracks the edge. A reader just inside the tolerance keeps their position until the range grows. Placement compares the new end with the held end, so an idle layout or cold rebuild preserves the gap. A virtual list remembers the equivalent maximum in data coordinates across window changes.

- `ScrollHandle::follow_end_within(px)` declares the tolerance. `follow_end(true)` uses 0.5 px. The feedback batch publishes the tracked `at_end()` only on a change to its answer.
- `Stick::End { within }` and the tracked `ListState::is_at_end()` use that same comparison. The additional `ListState::set_end_tolerance` command lets a mounted component change the threshold without jumping, enabling follow or replacing a held row. A disabled scroller still needs the answer for its button.
- MessageScroller defaults to 8 px and reads the list's answer. Its end predicate and re-request logic are gone. Conversation already passes a configurable 64 px default to MessageScroller and inherits the fix. Its separate whole-viewport distance controls the far indicator.
- The shared streaming helper declares 2 px for ANSI Output, Reasoning, Agent Lanes, Artifact Panel, Research Progress and the DOM action log. Hero Terminal declares its former 16 px threshold on the list and only resets explicitly at the start of playback.

## Evidence

Peer checks after the refx list search included the drag-away, return and growth tests in `references/zed/crates/gpui/src/elements/list.rs:3495–3560` and the growth case in `references/gpui-ce/crates/gpui/src/elements/list.rs:3287–3305`. See also the contract in ADR-0054 §2.6 and the conversation threshold in `references/chatcn-docs/components/conversation.md:41,61`.

All red runs were filtered on macOS, both plain and with `GUI_COLD_CHECK=1`.

- Before the engine edits, `streaming_one_pixel_from_end` on the actual 100-line ANSI pane opened at 1604 and wheeled to 1603. After five lines the presented offset stayed at 1603 although the frame maximum was 1699.
- The old MessageScroller workaround already passed the growth-only check. Strengthening `poc_rearm_within_edge_threshold` to check the return frame caught the jump to 500 instead of 504 before growth. It now checks the reader position, the button and the resulting top of 400 at 8 px and 504 at 3 px.
- Against the pre-change commands and observable layout, classes 37, 57, 59 and 60 and the scroll generator all failed. The list dropped the hold 4 px from the end, the plain scroller missed the inclusive boundary, changing tolerance at 197 px left the answer false, and growth after a command landed at 196 instead of 240. The generator saw two observer runs where one was expected. The tests switched to the new public calls with the implementation.

## Referees and mutations

The scroll generator uses a 20 px row model and a 100 px viewport, with 0.5, 2, 3, 8, 16 and 64 px tolerances. It edits the wheel distance from zero to twice the tolerance, crosses the boundary in both directions, appends and rests. Each step checks the frame anchor or presented offset, the published answer, exact observer counts and a single command effect run. The MessageScroller generator varies the threshold at fixed geometry, checks the button and the frame, then grows the reply.

All three temporary mutations failed in both modes and were removed.

| Mutation | Seed | Observed failure |
| --- | --- | --- |
| Release with zero tolerance and re-arm with the declared tolerance | 1 | Presented 198 instead of 240 after growth |
| Read `at_end` without subscribing | 1 | One observer run instead of two |
| Replace MessageScroller's engine answer with a local 2 px test | 1122 | The button offered a jump at the declared boundary |

## Green runs on 8c4f5495 plus these changes

The 66 distinct checks passed both plain and cold. The filtered groups covered 31 gui unit tests, 14 MessageScroller tests, one growing-reply flow, six virtual-list end jumps, three overflow-range cases and 11 chatcn component tests. Seeds 1 and 1122 also passed as isolated replays. The real ANSI pane presented 1604 → 1603 → 1699. The 1,000 and 100,000 row rest probes each reported `owner_runs=0` in both modes. #1122 is resolved.

Conversation's jump-to-latest check first found the correct text but failed to locate its turn. Its test helper used a frame slot to index paint order, then read the unscrolled box. Correct ancestry exposed raw tops of 1328 for the latest reply and 1248 for the new user turn. The helper now checks frame ancestry and measures both boxes with `window_bounds`. The unchanged assertions verify the latest reply is on screen and the user turn lands at 24 px. The analogous slot lookup in the unrelated shared `text_in` helper is filed as #1123 with CHATCN-HELPERS.

The consolidated contract test list in r2 includes these 66 checks.

## Measures and scoped gate

On macOS at load 6.23 on 10 logical CPUs, `SHADCN_RS_AGENT=FOLLOW-WITHIN python3 tools/score.py --measure` ran 37 harness commands under this task's build key. The result was **423 cases, 0 REGRESS, 1 failed command** (exit 1). The isolated `--only FIELD-DELTA` reproduced telemetry #1118 at `gui-telemetry/src/measure.rs:392`. AppData sent 6,533 of 7,200 frames, with 667 unsent, matching the existing dashboard fixture failure. The two +23% Select first-open allocation warnings match PERF-DX #1117. Neither issue is new.

The aggregate skips recording when a command fails. The separate `--only STEADY-LIST-HOOK` passed and wrote five zero counters at rest to `measures.tsv` for setups, unmounts, bindings, hover queries and list measurement.

The scoped gate uses `SHADCN_RS_AGENT=FOLLOW-WITHIN tools/check.sh` with the ordered paths below. Builds and linker temporaries use the task's build volume.

## Merge paths

```text
crates/chatcn/src/content/ansi_output.rs
crates/chatcn/src/conversation/conversation.rs
crates/chatcn/src/marketing/hero_terminal_agent.rs
crates/chatcn/src/research/research_progress.rs
crates/chatcn/tests/it/content.rs
crates/chatcn/tests/it/conversation.rs
crates/gui/src/layout/place.rs
crates/gui/src/list/virtual_list.rs
crates/gui/src/list/virtual_list/outputs.rs
crates/gui/src/list/virtual_list/windowed/tests/list_outputs.rs
crates/gui/src/list/virtual_list/windowed/tests/list_outputs/tolerance.rs
crates/gui/src/scroll.rs
crates/shadcn/src/message_scroller.rs
docs/api/gui.txt
docs/m10/follow-within-handoff.md
docs/m10/measures.tsv
```

## r2

### D436

Each scroller has one independent tolerance, set by `set_end_tolerance(px)` and defaulting to 0.5 logical pixels. Plain `Stick::End`, `follow_tail(true)` and `follow_end(true)` grant permission. Only an explicit `scroll_to_end()` requests the end. The r1 `follow_end_within` method and the field on `Stick::End` are removed.

Setters compare the last laid-out position and range end on the motion grid. Virtual lists retain the equivalent settled maximum in data coordinates so that a change of window can still detect growth. Changing permission preserves a pending jump and updates the handoff of a growing row. Both tracked answers remain available when following is off.

For peer comparison, Zed `references/zed/crates/gpui/src/elements/list.rs:3266–3303` and GPUI CE `references/gpui-ce/crates/gpui/src/elements/list.rs:3011,3107` exercise enabling in the middle and re-engaging on return. Their set operation snaps to the end. A live stream can repeatedly pause and restart, so D436 splits that operation into permission and an explicit jump.

The streaming helper sets 2 px once, explicitly opens an initially live pane at its end, and changes only permission on subsequent live transitions. MessageScroller declares the 8 px default or the caller's value, including Conversation's 64 px. Hero Terminal uses the inclusive 16 px boundary. Doc Chat Split requests its opening end explicitly.

### Review regressions

Both modes reproduced each failure on the unmodified r1 implementation before the engine edits. These are permanent filtered tests.

| Test | Red on r1 | Green on r2 |
| --- | --- | --- |
| `follow_within_keep_hold_and_append` | 196 after 5 → 4 px and two added rows | 240 on the first frame |
| `follow_within_widen_and_append` | 196 after 2 → 4 px and two added rows | 240 on the first frame |
| `follow_within_resume_stream_away` | 1604 on restart | 1504 |
| `restart_stream_with_reader_away` | 1604 on restart, 1699 after five lines | 1504 on both frames |
| `class61_follow_permission_never_moves_a_reader` and `class61_end_policy_does_not_jump_from_the_middle` | 200 on enable | 100 until an explicit jump or reader input |
| `class61_follow_preserves_tolerance_even_when_disabled` | 200 on re-enable | 196 and still inside the 8 px tolerance |

The class-61 generator also failed on r1 at 1,999,940 instead of 1,999,936. Its 18 seeds shuffle groups of wheel edits, permission changes, threshold changes, growth and idle frames on plain scrollers and virtual lists. The cases include 100,000 rows, DPR 0.75, 1.5 and 2, changes to end space, and setters batched with appends. Its own model computes the pre-edit gap, compares frame anchors or presented offsets, checks the published state and counts observer runs at each step.

### Deliberately broken variants

Each mutation failed the same `class61_seeded_permission_and_growth` replay with `SEED=0 ITERATIONS=1` both plain and cold. All three mutations were removed.

| Variant | Referee result |
| --- | --- |
| Enabling issues an end jump | 280 instead of 180 at a 100 px gap |
| Forget the settled placement and let the grown range decide | 2,000,176 instead of 2,000,220 on the combined 4 px setter and append |
| Enabling resets the tolerance to 0.5 px | `at_end` false instead of true at a 4 px gap |

### Filtered verification

On macOS, 75 distinct tests passed plain and with `GUI_COLD_CHECK=1`. The filters covered 37 gui checks, 14 MessageScroller tests, the growing-reply flow, six end-jump cases, three overflow-range cases and 14 chatcn scenarios. The final class-61 run also checked permission before the first layout and both orders of setter and append. The 1,000 and 100,000 row probes each recorded zero owner runs at rest in both modes.

Removing the implicit initial jump first exposed a MessageScroller opening at 480.60938 instead of 480. The configured end opening now explicitly requests that edge for the first window. The existing streaming-reply assertion passes unchanged.

The parked B39 Team Chat Frame and Text Thread modules are absent from the compiled crate and test binary. Their filters contributed no tests. D410 leaves these unwired files unchanged. Filed #1124 with CHATCN-B39 to request the opening jump when the modules are wired. The shared test-helper issue #1123 remains with CHATCN-HELPERS.

contract-tests: a_followed_tail_stays_in_view_as_rows_arrive, a_hundred_thousand_messages_build_only_the_rows_in_view, a_list_held_at_its_end_stays_there_as_rows_come, a_message_never_built_lands_exactly_at_its_edge, a_mounted_thread_follows_the_preset_gap_unless_overridden, a_new_anchored_turn_settles_with_a_peek_of_the_one_before, a_one_shot_end_jump_releases_before_growth, a_reset_handle_reads_as_never_laid_out, a_streaming_reply_is_followed_until_the_reader_scrolls_up, a_viewport_replaced_in_one_update_keeps_the_anchor_lookup, a_wheel_against_a_held_end_keeps_it_held, a_wheel_against_the_end_counts_as_a_scroll, a_wheel_against_the_leading_answer_syncs_the_other_answer, agent_lanes_are_articles_with_status_tally_and_their_actions, ansi_output_streams_a_line_at_a_time_and_marks_a_failure, artifact_panel_code_grows_line_by_line_while_written, class11_13_57_referee_rejects_forced_publication_and_missed_wheel, class11_13_57_scroll_outputs_count_every_accepted_step_and_sleep_at_rest, class2_11_37_seeded_tail_and_feedback, class2_59_scroll_outputs_publish_the_applied_list_anchor, class2_59_scroll_outputs_wait_for_feedback_and_keep_the_applied_offset, class2_9_11_13_57_59_seeded_scroll_outputs, class2_owner_can_replace_stick_in_the_same_frame, class37_57_seeded_reader_and_button_share_the_follow_tolerance, class37_a_clean_check_forgets_its_mark, class37_a_threshold_that_stays_shut_forgets_its_mark, class37_an_effect_a_cycle_stops_forgets_its_mark, class37_exact_fit_then_shrink_keeps_the_growing_hold, class37_follow_within_keeps_the_reader_offset_until_growth, class37_free_keeps_the_presented_anchor, class37_hold_growing_row_until_the_reply_outgrows_the_room, class37_manual_end_space_rearms_follow_on_return, class37_one_shot_preserves_follow_permission, class37_plain_scroll_follows_releases_and_rearms, class37_row_follows_its_key_and_releases_on_input, class57_follow_within_tracks_the_boundary_alone, class59_a_growing_anchored_reply_hands_off_to_auto_scroll, class59_follow_within_uses_the_last_settled_position, class60_follow_within_command_stays_out_of_its_callers_reads, class60_nearest_uses_the_jump_just_requested, class61_end_policy_does_not_jump_from_the_middle, class61_follow_permission_never_moves_a_reader, class61_follow_preserves_tolerance_even_when_disabled, class61_seeded_permission_and_growth, class9_11_13_seeded_list_window_outputs_and_duplicate_focus, conversation_brings_a_new_user_turn_to_its_anchor_offset, conversation_counts_turns_landing_below_a_reader_scrolled_away_and_the_pill_brings_them_back, conversation_is_a_named_log_that_opens_at_the_bottom_with_the_pill_hidden, doc_chat_split_mounts_only_the_blocks_and_messages_in_view, dom_action_log_waits_for_the_first_action_then_streams_in, end_jump_is_cancelled_by_a_wheel_before_commit, end_jump_then_wheel_away_and_back, end_jump_with_resize_before_layout, end_jump_with_resize_during_layout, end_jump_with_resize_during_layout_while_following, follow_within_keep_hold_and_append, follow_within_resume_stream_away, follow_within_widen_and_append, glide_gives_way_to_wheel_and_touch_drag, glide_seeded_frames_match_the_position_referee, hero_terminal_agent_skip_finishes_once, hidden_axis_and_reverse_axis_reach_their_programmatic_ends, history_prepended_keeps_the_reader_on_the_same_message, opening_scrolls_to_the_available_end_and_keeps_the_offset_when_a_reply_grows, poc_append_after_return_to_tail, poc_disabling_follow_before_handoff, poc_rearm_within_edge_threshold, reader_keeps_position_while_reply_grows_then_returns_to_tail, reasoning_thinks_with_a_summary_then_says_how_long_and_stays_as_the_user_left_it, research_progress_opens_its_activity_log_by_key, restart_stream_with_reader_away, scroll_permission_table_controls_ui_wheels_and_handle_jumps, sideways_wheel_skips_a_hidden_axis_with_programmatic_range, streaming_one_pixel_from_end, the_thumb_shows_while_the_reader_scrolls_and_hides_at_rest

### r2 measurements and gate

At load 6.50 on 10 logical CPUs, `score.py --measure` reported **414 cases, 0 REGRESS and 2 failed commands** (exit 1). All commands used the FOLLOW-WITHIN build key. Filtered repeats isolated both failures.

- The pure `compute_root` fixture in `crates/gui/tests/overflow_measure.rs:337` measured seven versus five allocations on 100 rows when it reversed the serial schedule. Both had three calls, two misses and two overflow visits. This fixture uses neither a list state nor a scroll handle. Filed #1125 with IMA-INTRINSIC for the shared layout tree. Its paused files were left alone. The cause of the allocation difference is unverified.
- FIELD-DELTA again sent 6,533 of 7,200 AppData frames (#1118). The +23% first-open Select allocation warnings remain tracked by #1117 (2,385 and 2,382 allocations).
- `--only STEADY-LIST-HOOK` passed and recorded zeros for setups, unmounts, bindings, hover queries and list measurements. The aggregate records no rows on command failure.

The gate uses `SHADCN_RS_AGENT=FOLLOW-WITHIN tools/check.sh` with the 17 paths below. The architect's D436 and class 61 text are outside these engineering paths.

### r2 merge paths

```text
crates/chatcn/src/content/ansi_output.rs
crates/chatcn/src/conversation/conversation.rs
crates/chatcn/src/marketing/hero_terminal_agent.rs
crates/chatcn/src/research/research_progress.rs
crates/chatcn/src/writing/doc_chat_split.rs
crates/chatcn/tests/it/content.rs
crates/chatcn/tests/it/conversation.rs
crates/gui/src/layout/place.rs
crates/gui/src/list/virtual_list.rs
crates/gui/src/list/virtual_list/outputs.rs
crates/gui/src/list/virtual_list/windowed/tests/list_outputs.rs
crates/gui/src/list/virtual_list/windowed/tests/list_outputs/tolerance.rs
crates/gui/src/scroll.rs
crates/shadcn/src/message_scroller.rs
docs/api/gui.txt
docs/m10/follow-within-handoff.md
docs/m10/measures.tsv
```
