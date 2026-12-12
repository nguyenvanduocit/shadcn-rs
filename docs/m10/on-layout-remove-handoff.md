# ON-LAYOUT-REMOVE

## Round 1 on 290cfed4

The port stopped on two plain-scroller contracts on master after 290cfed4. Both issues are on the LIST-OUTPUTS card. The public hooks and their gate sites are still present.

| Issue | Existing caller | With the hook, plain and cold | With a tracked watcher |
| --- | --- | --- | --- |
| #1113 | The action and deck filmstrips reveal a child when its geometry becomes available. | Growing a 100 px viewport's content to 2020 px and requesting a reveal presents offset 120 in the first frame. | The first frame presents 0. The cold run reports an incremental paint mismatch in frame 2. |
| #1114 | Model Compare synchronizes the other answers when the reader wheels the leading answer. | With the leader at 200 and the other pane at 0, another wheel at the leader's end presents the other at 200. | The wheel count advances, but a watcher of the count and geometry leaves the other pane at 0, plain and cold. |

The first scenario reads the compositor's presented offset. The second drives a real scenario wheel and checks the peer's presented offset. Both passed with the original callback and failed after changing just the observation mechanism. The regression assertions are left in place for the engine owner.

`ScrollHandle::laid_out` publishes during placement, before the post-layout feedback scope opens in `Pipeline::lay_out_once`. For a wheel against an edge, `ScrollHandle::wheeled` increments a plain counter and geometry stays equal. A geometry-only subscriber therefore has no event to consume.

## Partial caller changes

- Follow Mode reads its anchor's keyed child directly from the published scroll layout, removing the copied map of child positions.
- Sticky Device Story derives the row nearest the viewport centre and updates the active step when that row changes.

## Verification

Run the following filtered command with and without `GUI_COLD_CHECK=1` to reproduce the two engine findings on macOS.

```sh
SHADCN_RS_AGENT=ON-LAYOUT-REMOVE cargo test -p gui --lib -- a_reveal_from_changed_scroll_geometry a_wheel_against_the_leading_answer
```

The two changed chatcn callers passed their filtered integration scenarios on macOS, 2/2 plain and 2/2 with `GUI_COLD_CHECK=1` using the same test binary. The scenarios were `follow_mode_releases_a_measured_anchor_when_the_viewer_scrolls` and `sticky_device_story_step_centers_its_screen`. Formatting passed on all three changed Rust files.

The workspace search still finds both public hooks and their callers. The final removal check, score measurement and scoped gate are pending the engine fixes and completion of the port.

## Merge paths

This checkpoint is blocked. The current port edits and reproduction paths are:

```text
crates/chatcn/src/collaboration/follow_mode.rs
crates/chatcn/src/marketing/sticky_device_story.rs
crates/gui/src/scroll.rs
docs/m10/on-layout-remove-handoff.md
```

contract-tests: a_reveal_from_changed_scroll_geometry_reaches_the_presented_frame, a_wheel_against_the_leading_answer_syncs_the_other_answer, follow_mode_releases_a_measured_anchor_when_the_viewer_scrolls, sticky_device_story_step_centers_its_screen

## Round 2 on 53184a1c

SCROLL-OUTPUTS closed #1113 and #1114. Both round 1 frame repros pass with the public hooks deleted. The workspace search for `on_layout(` has seven matches, all for the Splitter/Resizable pane-size API.

The port removes both public callbacks, their dispatch sites, the obsolete `ListLayout` payload and the cached copy of each list's rows held for that callback. Virtual lists still reconcile their own placements in the feedback step. The public API snapshot reflects the removals.

Tree Chat requests leading-edge alignment by message key. The action and deck filmstrips request nearest-edge alignment by step or slide key. The deck scenario checks the window bounds of the 251st slide against the filmstrip. The streaming panes use the handle's end policy, and the hero terminal uses the list's End policy. Model Compare synchronizes accepted reader steps. Response Compare synchronizes the leader's scroll ratio. Follow Mode reads keyed child geometry, and Sticky Device Story derives its active step from the placed rows.

GUI and gui-pbt scenarios now observe published geometry, anchors and wheel counts or assert on the presented frame. The unread-telemetry fixtures still count actual passes using the existing per-handle traversal counter. The short-row opening fixture distinguishes two alignment passes from the one distinct view its watcher receives.

The filtered GUI library, gui-pbt and chatcn runs passed 38/38, 5/5 and 14/14 respectively in both modes. The closure inventory in `process_state.rs` initially reported 13 stale or missing entries. After auditing the entries on master, the plain and cold runs of `every_kept_closure_is_reviewed` each reported exactly one outstanding entry, `crates/gui/src/layout/engine/ratio.rs | LayoutRun`. RATIO owns that entry in its second round.

The ten filtered GUI integration scenarios passed plain and cold, including dispatch fault injection, fork cleanup, freezing and resize publication. That gives 67 passing tests per mode plus the separately reported inventory check. The scoped `tools/check.sh` passed on macOS.

The full `SHADCN_RS_AGENT=ON-LAYOUT-REMOVE python3 tools/score.py --measure` reported 423 cases, zero REGRESS and one failed command (exit 1). It also repeated the two +23% Select first-open allocation warnings recorded under #1117. The aggregate writes measurement rows only on a successful run, so `measures.tsv` has no port changes.

An isolated `--measure --only FIELD-DELTA` run reproduced telemetry issue #1118 exactly. Idle and Scrolling sent all 7,200 frames. AppData sent 6,533 and left 667 unsent with a 644-byte raw block.

### Round 2 merge paths

```text
crates/chatcn/src/agents/reasoning.rs
crates/chatcn/src/chat_layouts/tree_chat.rs
crates/chatcn/src/collaboration/follow_mode.rs
crates/chatcn/src/computer_use/action_filmstrip.rs
crates/chatcn/src/content/ansi_output.rs
crates/chatcn/src/evals/model_compare.rs
crates/chatcn/src/marketing/hero_terminal_agent.rs
crates/chatcn/src/marketing/sticky_device_story.rs
crates/chatcn/src/playground/response_compare.rs
crates/chatcn/src/research/research_progress.rs
crates/chatcn/src/runs/agent_lanes.rs
crates/chatcn/src/workspace/artifact_panel.rs
crates/chatcn/src/writing/deck_generator.rs
crates/chatcn/tests/it/writing/compose.rs
crates/gui-pbt/tests/virtual_list.rs
crates/gui/src/compositor/tests.rs
crates/gui/src/engine.rs
crates/gui/src/engine/turn.rs
crates/gui/src/list/mod.rs
crates/gui/src/list/virtual_list.rs
crates/gui/src/list/virtual_list/outputs.rs
crates/gui/src/list/virtual_list/windowed/tests.rs
crates/gui/src/list/virtual_list/windowed/tests/list_outputs/feedback.rs
crates/gui/src/scroll.rs
crates/gui/tests/dispatch_kinds.rs
crates/gui/tests/fork_r17.rs
crates/gui/tests/k4d_gate.rs
crates/gui/tests/k4d_r2.rs
crates/gui/tests/process_state.rs
docs/api/gui.txt
docs/m10/on-layout-remove-handoff.md
```

contract-tests: compositor_state::tests::a_scroll_to_a_row_flushed_in_a_layout_hook_stops_a_fling, engine::tests::a_check_calls_no_scroll_output_watcher, list::virtual_list::tests::a_list_re_sorted_as_it_is_wheeled_scrolls_on, list::virtual_list::tests::a_splice_before_the_lists_hook_keeps_the_wheel_taken_on_its_jump, list::virtual_list::tests::the_last_layout_pass_takes_in_its_plan, list::virtual_list::windowed::tests::list_align_edge_bottom_request_commits_the_measured_anchor, list::virtual_list::windowed::tests::list_align_edge_open_retains_the_dormant_window, list::virtual_list::windowed::tests::list_align_edge_programmatic_scroll_supersedes_alignment, list::virtual_list::windowed::tests::list_anchor_alignment_below_the_local_extent_boundary, list::virtual_list::windowed::tests::list_anchor_alignment_between_device_scroll_offsets, list::virtual_list::windowed::tests::list_anchor_alignment_measures_wrapping_rows_at_the_final_width, list::virtual_list::windowed::tests::list_anchor_alignment_round_cap_recovers_from_a_broken_owner, list::virtual_list::windowed::tests::list_anchor_checks_short_rows_before_clamping, list::virtual_list::windowed::tests::list_anchor_enough_room_after_a_very_tall_row_preserves_the_trigger_centre, list::virtual_list::windowed::tests::list_anchor_forty_short_rows_then_tall_rows_align_on_frame_zero, list::virtual_list::windowed::tests::list_anchor_layout_hook_opens_a_second_list_with_its_own_budget, list::virtual_list::windowed::tests::list_anchor_lower_edge_reads_measured_room_for_the_minimum_height, list::virtual_list::windowed::tests::list_anchor_over_aligns_a_deep_row_with_measured_heights, list::virtual_list::windowed::tests::list_anchor_over_places_first_and_last_rows_in_a_short_viewport, list::virtual_list::windowed::tests::list_anchor_pixel_requests_cannot_write_an_owned_offset, list::virtual_list::windowed::tests::list_anchor_real_short_prefix_uses_the_measured_start, list::virtual_list::windowed::tests::list_anchor_second_extension_spends_only_remaining_counted_pixels, list::virtual_list::windowed::tests::list_anchor_seeded_batch_opens_from_an_action_and_from_layout, list::virtual_list::windowed::tests::list_anchor_seeded_opens_with_mixed_heights, list::virtual_list::windowed::tests::list_anchor_short_run_before_deep_row_aligns_on_open_frame_zero, list::virtual_list::windowed::tests::list_anchor_tall_row_beyond_the_short_run_aligns_on_frame_zero, list::virtual_list::windowed::tests::list_anchor_zero_height_runs_align_on_frame_zero, list::virtual_list::windowed::tests::list_coords_item_alignment_uses_the_same_screen_position_after_a_fresh_rebase, list::virtual_list::windowed::tests::list_outputs::feedback::class2_poc_unread, list::virtual_list::windowed::tests::list_outputs::feedback::class2_unread_list_telemetry_does_not_cost_a_pass, list::virtual_list::windowed::tests::pin_measure_is_available_in_the_same_layout_hook, list::virtual_list::windowed::tests::pin_measure_replaced_during_layout, list::virtual_list::windowed::tests::pin_measure_seeded_against_cold_layout, list::virtual_list::windowed::tests::sibling_layout_changes_active_from_signal, list::virtual_list::windowed::tests::sibling_layout_updates_pin, list::virtual_list::windowed::tests::steady_list_hook_seeded_geometry_and_owner_reads, scroll::tests::a_reveal_from_changed_scroll_geometry_reaches_the_presented_frame, scroll::tests::a_wheel_against_the_leading_answer_syncs_the_other_answer, end_jump_is_cancelled_by_a_wheel_before_commit, end_jump_then_wheel_away_and_back, end_jump_with_resize_before_layout, end_jump_with_resize_during_layout, end_jump_with_resize_during_layout_while_following, agents::reasoning_thinks_with_a_summary_then_says_how_long_and_stays_as_the_user_left_it, chat_layouts::tree_chat_map_arrows_preview_and_activate_a_sibling, collaboration::follow_mode_releases_a_measured_anchor_when_the_viewer_scrolls, computer_use::action_filmstrip_renders_screens_only_for_frames_near_the_view, computer_use::action_filmstrip_steps_by_arrow_home_end_and_page_keys, content::ansi_output_streams_a_line_at_a_time_and_marks_a_failure, evals::prompts::model_compare_measures_against_the_baseline_in_neutral_words_and_marks_the_best, marketing::hero_terminal_agent_skip_finishes_once, marketing::sticky_device_story_step_centers_its_screen, playground::response_compare_follows_a_fourth_response_its_props_closure_adds, research::research_progress_opens_its_activity_log_by_key, runs::agent_lanes_are_articles_with_status_tally_and_their_actions, workspace::artifact_panel_code_grows_line_by_line_while_written, writing::compose::deck_generator_builds_the_picked_slide_far_along_the_strip, a_panic_in_any_user_code_by_any_path_leaves_dispatch_as_without_it, every_kind_the_engine_stores_is_a_case, sites_are_all_in_the_harness, a_broken_gate_fails_every_arm, a_pending_commit_answers_and_defers, every_site_is_a_case, every_site_is_held_by_its_rule, list_view_watcher_in_a_leaving_row, scroll_layout_watcher_in_a_leaving_row, a_check_drains_each_list_source_on_its_own, every_kept_closure_is_reviewed
