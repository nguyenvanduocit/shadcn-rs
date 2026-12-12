# LIST-OUTPUTS-END r2

## D427 and the applied spacer

The plan owns the spacer that a frame lays out. Manual room goes through `extent_tree::units`
once, with 1/64 px resolution and saturation at `u32::MAX`. Placement holds start in extent
units and use the same bound. The plan uses this value for the virtual tail and the visible
end slot. `ListState::take` checks that the column took the plan for this layout. Publication
reads that plan's room in f64 pixels, so a sibling's request for a later layout cannot leak into
the current view. The original equality check and output batch still govern all five fields.

`ListState::end_space()` returns the f32 projection of the settled view. For #1109,
`message_scroller::Engine::place` now returns the room it just requested. `hold_settle` compares
that with the previous publication to decide when to follow a growing reply. The reproduction
is recorded under failure class 59. Issue #1109 is resolved here.

The other reader, `crates/primitives/src/scroll_area.rs`, needs no change. Line 574 reads after
publication in the layout hook. Line 588 measures the range for scrolling, including keyboard
and thumb input. Neither path writes end space. The primitives fixture stays unchanged.

## Reproductions and generator

All three tests failed before implementation on the r1 tree at `69f2ffd6` in plain and cold
runs. They passed in both modes after the fix on `09ba0124`.

- `publish_only_the_room_that_was_laid_out` requested and cancelled B's room from watchers
  on A and C in the same walk. The middle viewport had 60 px of travel throughout. Its owner
  saw [0, 40, 0] before the fix and only [0] after it.
- `published_manual_room_matches_the_change_to_the_settled_range` held row 700,000 fixed
  and subtracted the frame's two scroll maxima to cancel the coordinate origin. The view
  published 134,217,728 px while the frame gained 67,108,860 px. The fixed publication is
  exactly 67,108,863.984375 px. Only the f32 frame delta uses a 16 px rounding tolerance.
- `class59_a_growing_anchored_reply_hands_off_to_auto_scroll` observed m21 at 136 px
  when 700 px of text should put its top at −100 px. It now follows at −100 px and again
  at −300 px when the reply grows to 900 px.
- The seeded list referee varies sibling jumps and spacer requests on odd seeds. Seed 1
  caught [0, 192, 0]. Steps 35–39 exercise the last representable f32 below the limit,
  the boundary, a second saturated request, fractional rounding and removal. Seed 0 step
  36 caught a 1/64 px range error. Both seeds failed plain and cold on r1. The referee
  uses explicit expected values, frame travel and its own geometry equality to check
  all publications and exact owner counts, including no wake on equivalent requests.

For the peer checks see Zed's growth during a drag in
`references/zed/crates/gpui/src/elements/list.rs:3518–3562` and Chromium's large endpoint
in `references/chromium/third_party/blink/renderer/core/layout/scrollbars_test.cc:2256–2291`.

## Verification

The four filtered commands below passed with and without `GUI_COLD_CHECK=1`. Each mode ran
11 GUI tests, 9 message-scroller tests, 1 primitives scrollbar test and 3 content flows.

```sh
SHADCN_RS_AGENT=LIST-OUTPUTS-END cargo test -p gui --lib -- list_outputs::class9_34_57_derived_thumb list_outputs::class9_57_end_space list_outputs::class9_11_13_seeded list_outputs::class2_11_37_seeded list_outputs::class11_13_57_referee list_outputs::publish_only_the_room_that_was_laid_out list_outputs::published_manual_room_matches_the_change_to_the_settled_range list_outputs::class37_manual_end_space_rearms_follow_on_return list_outputs::class37_free_keeps_the_presented_anchor list_outputs::class37_exact_fit_then_shrink_keeps_the_growing_hold list_outputs::class37_hold_growing_row_until_the_reply_outgrows_the_room
SHADCN_RS_AGENT=LIST-OUTPUTS-END cargo test -p shadcn --lib message_scroller::tests::
SHADCN_RS_AGENT=LIST-OUTPUTS-END cargo test -p primitives --test structure scroll_area_virtualizer_builds_the_rows_in_view_and_keeps_the_focused_ones
SHADCN_RS_AGENT=LIST-OUTPUTS-END cargo test -p shadcn --test flow_content -- reader_keeps_position_while_reply_grows_then_returns_to_tail replacing_a_message_under_its_key_updates_the_retained_row late_commands_after_removing_a_chat_and_questionnaire_are_inert
```

contract-tests: class11_13_57_referee_rejects_forced_publication_and_missed_wheel, class2_11_37_seeded_tail_and_feedback, class37_exact_fit_then_shrink_keeps_the_growing_hold, class37_free_keeps_the_presented_anchor, class37_hold_growing_row_until_the_reply_outgrows_the_room, class37_manual_end_space_rearms_follow_on_return, class9_11_13_seeded_list_window_outputs_and_duplicate_focus, class9_34_57_derived_thumb_follows_end_space_alone, class9_57_end_space_reads_the_settled_publication, flow_content::late_commands_after_removing_a_chat_and_questionnaire_are_inert, flow_content::reader_keeps_position_while_reply_grows_then_returns_to_tail, flow_content::replacing_a_message_under_its_key_updates_the_retained_row, message_scroller::tests::a_hundred_thousand_messages_build_only_the_rows_in_view, message_scroller::tests::a_message_never_built_lands_exactly_at_its_edge, message_scroller::tests::a_mounted_thread_follows_the_preset_gap_unless_overridden, message_scroller::tests::a_new_anchored_turn_settles_with_a_peek_of_the_one_before, message_scroller::tests::a_streaming_reply_is_followed_until_the_reader_scrolls_up, message_scroller::tests::a_viewport_replaced_in_one_update_keeps_the_anchor_lookup, message_scroller::tests::class59_a_growing_anchored_reply_hands_off_to_auto_scroll, message_scroller::tests::history_prepended_keeps_the_reader_on_the_same_message, message_scroller::tests::opening_scrolls_to_the_available_end_and_keeps_the_offset_when_a_reply_grows, publish_only_the_room_that_was_laid_out, published_manual_room_matches_the_change_to_the_settled_range, structure::scroll_area_virtualizer_builds_the_rows_in_view_and_keeps_the_focused_ones

The scoped `SHADCN_RS_AGENT=LIST-OUTPUTS-END tools/check.sh` passed on the eight merge
paths below, including API snapshots, doctests, downstream checks, formatting and Clippy
for GUI and shadcn. The scoreboard still reports the repository-wide engine debt warning
(20 → 37) and no Vega verdict file. This round ran no visual verdict.

`SHADCN_RS_AGENT=LIST-OUTPUTS-END python3 tools/score.py --measure` with
`--only steady_list_hook_counts` and `--only content_measure` passed on `09ba0124`.
The seven cases recorded zero regressions and zero failed commands. The resting list
had zero setups, unmounts, bindings, hover lookups and row measurements. These runs
appended 33 rows to the r1 measurements.

## Round 1 evidence for #1107

The GUI reproduction mirrors `crates/primitives/tests/structure.rs:1089`. With a 140 px
viewport at row 700,000 of one million 28 px rows, adding 28,000,000 px left the derived
thumb at 85.400427 px before the fix. It now moves to 42.70011 px in one frame.
A temporary `ListView::eq` that ignored end space failed seed 0 step 32 in both modes
with 23,888 px of travel instead of 24,128 px. The mutation was removed. The API snapshot
adds only `ListView::end_space: f64` under both export paths. The full r1 measurement run
on `69f2ffd6` recorded 423 cases with zero regressions and zero failed commands.

## Merge paths

```text
crates/gui/src/list/virtual_list.rs
crates/gui/src/list/virtual_list/outputs.rs
crates/gui/src/list/virtual_list/windowed/tests/list_outputs.rs
crates/shadcn/src/message_scroller.rs
docs/api/gui.txt
docs/failure-classes.md
docs/m10/list-outputs-end-handoff.md
docs/m10/measures.tsv
```
