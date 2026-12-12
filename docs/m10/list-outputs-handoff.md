# LIST-OUTPUTS — ADR-0054 §7 item 2

## Round 2

The [round 2 brief](list-outputs-r2-brief.md) covers the [Codex](review-list-outputs-r1-codex.md)
and [Claude](review-list-outputs-r1-claude.md) findings. On `e3f8bfea`, 30 filtered tests passed
plain and with `GUI_COLD_CHECK=1` on macOS. The scoped `tools/check.sh` gate passed for the
engine changes. The final gate includes the claimed shadcn flow fixture as well.

### Changes

- **I1, I2 and P1.** The list holds end space with its placement. A checked subtraction in
  `EndSpace::at` keeps zero distinct from overflow. A growing row keeps its hold at equality and
  hands off only after overflow. Free retains the room supporting the presented anchor. The reader
  moving up or data growing below consumes that room. Manual padding belongs to the scrollable
  end, so a reader returning to it re-arms follow.
- **I3.** The pass-limit diagnostic reports every distinct post-layout writer site across the
  passes, including the writer causing the cycle even when an unrelated watcher writes first.
  This preserves the scheduling rule in §2.1. The cost of a write with no subscribers is already
  filed as #1101 for HANDLE-WORKLIST.
- **M1 and N2.** Programmatic one-shots preserve permission to follow, including `UntilPlaced`.
  ADR-0054 §2.2 spells out how a standing policy sets permission. The `ScrollHandle::reset`
  documentation now mentions that it clears `follow_end`.
- **M2 and Codex MINOR.** The model checks that each requested active row is present even when the
  frame and publisher agree. The new short-window generator measures all rows with a 17 px initial
  estimate, varying their pitch and the reply's height. It independently prices the data from the
  fixture, checks the spacer in the tree, compares the outputs and presented anchor, and counts
  combined owner runs after each edit. It exercises a last-row release, growth after release,
  a wheel mid-hold, exact fit, shrink, strict overflow and a passive writer before a feedback cycle.

### Red before the fixes

All five new named tests compiled together and failed on the round 1 implementation (exit 101).
The filters were `list_outputs::` followed by the test names below.

| Test | Observed in round 1 | Required |
| --- | --- | --- |
| `class37_free_keeps_the_presented_anchor` | Release jumped to row 95 | Row 99 stays at 1980 with 80 px room |
| `class37_exact_fit_then_shrink_keeps_the_growing_hold` | End at equality, top 80 after shrink | Row 6, top 120 with 40 px room |
| `class2_feedback_names_the_cycle_after_a_passive_writer` | Only telemetry at line 399 | The cycle at line 400 is identified |
| `class37_one_shot_preserves_follow_permission` | Free, top 1900 after append | End, top 2000 |
| `class37_manual_end_space_rearms_follow_on_return` | Free, top 1940 after append | End, top 2040 |

Before production edits, `class2_11_37_seeded_tail_and_feedback` also failed separately with
`ITERATIONS=1` and each of `SEED=0` (row 7 at −4 instead of −78), `SEED=1` (End at exact fit)
and `SEED=2` (telemetry site alone). The seeds rotate the first case to make each failure reproducible.

**Broken engine path.** After a green run, a temporary test-build arm in `EndSpace::at` returned
`Natural` for `Some(0)`. With `SEED=1 ITERATIONS=1` the seeded test failed at growing step 2,
where the 28 px row and 72 px reply filled the viewport exactly. The engine published End and
the referee expected Row 8. Removing the mutation restored the green run.

### Wider contracts and gate

The same filters passed in both modes. Run each command a second time with `GUI_COLD_CHECK=1`.

```sh
SHADCN_RS_AGENT=LIST-OUTPUTS cargo test -p gui --lib -- list_outputs:: a_followed_tail_stays_in_view_as_rows_arrive
SHADCN_RS_AGENT=LIST-OUTPUTS cargo test -p gui --test cold_focus_within a_pinned_focused_row_stays_when_a_sibling_comes_before_its_list
SHADCN_RS_AGENT=LIST-OUTPUTS cargo test -p primitives --test structure scroll_area_virtualizer_builds_the_rows_in_view_and_keeps_the_focused_ones
SHADCN_RS_AGENT=LIST-OUTPUTS cargo test -p shadcn --lib message_scroller::tests::
SHADCN_RS_AGENT=LIST-OUTPUTS cargo test -p shadcn --test flow_content -- reader_keeps_position_while_reply_grows_then_returns_to_tail replacing_a_message_under_its_key_updates_the_retained_row late_commands_after_removing_a_chat_and_questionnaire_are_inert
```

The GUI run covered 16 output tests and the existing followed-tail test. The focused pin and
virtualizer tests passed, as did all eight message-scroller tests and the three content flows.
The only additional test path claimed was `crates/shadcn/tests/flow_content.rs`. Both modes first
failed at line 57, the known issue #879. Projecting text through `gui::testing::window_bounds`
puts it in the window coordinates used by the existing assertions. All three flows then passed in
both modes. Resolved #879 fixed. No caller or primitives source changed.

`SHADCN_RS_AGENT=LIST-OUTPUTS python3 tools/score.py --measure --only steady_list_hook_counts` exited 0.
The five counters appended at 17:21 were zero, with zero regressions and zero failed commands.
No new out-of-scope issue was found.

contract-tests: class11_13_57_referee_rejects_forced_publication_and_missed_wheel, class1_panicking_owner_leaves_a_complete_publication, class2_11_37_seeded_tail_and_feedback, class2_feedback_loop_names_the_effect_at_the_pass_limit, class2_feedback_names_the_cycle_after_a_passive_writer, class2_owner_can_replace_stick_in_the_same_frame, class37_exact_fit_then_shrink_keeps_the_growing_hold, class37_free_keeps_the_presented_anchor, class37_hold_growing_row_until_the_reply_outgrows_the_room, class37_manual_end_space_rearms_follow_on_return, class37_one_shot_preserves_follow_permission, class37_plain_scroll_follows_releases_and_rearms, class37_row_follows_its_key_and_releases_on_input, class3_dispose_a_queued_owner, class9_11_13_seeded_list_window_outputs_and_duplicate_focus, class9_57_metadata_changes_without_geometry, a_followed_tail_stays_in_view_as_rows_arrive, cold_focus_within::a_pinned_focused_row_stays_when_a_sibling_comes_before_its_list, structure::scroll_area_virtualizer_builds_the_rows_in_view_and_keeps_the_focused_ones, message_scroller::tests::a_viewport_replaced_in_one_update_keeps_the_anchor_lookup, message_scroller::tests::a_new_anchored_turn_settles_with_a_peek_of_the_one_before, message_scroller::tests::a_streaming_reply_is_followed_until_the_reader_scrolls_up, message_scroller::tests::history_prepended_keeps_the_reader_on_the_same_message, message_scroller::tests::a_mounted_thread_follows_the_preset_gap_unless_overridden, message_scroller::tests::opening_scrolls_to_the_available_end_and_keeps_the_offset_when_a_reply_grows, message_scroller::tests::a_hundred_thousand_messages_build_only_the_rows_in_view, message_scroller::tests::a_message_never_built_lands_exactly_at_its_edge, flow_content::late_commands_after_removing_a_chat_and_questionnaire_are_inert, flow_content::replacing_a_message_under_its_key_updates_the_retained_row, flow_content::reader_keeps_position_while_reply_grows_then_returns_to_tail

## Round 1 evidence

Implemented D411 and D412 on `e3f8bfea`. The original ten contract tests passed plain and cold on macOS.
Scoped `tools/check.sh` passed. The scoreboard reported 423 cases, zero regressions and zero
failed commands.

The [research note](../research-2026-12-12-steady-list-root.md) and
[ADR-0054](../adr/0054-a-list-publishes-what-it-laid-out-and-calls-no-owner.md) cover the peer
tests and the migration order. This step uses change-driven outputs and same-frame scroll correction.

### Changes

- The settled list writes `view`, `rows` (including pins in source order), `stick`, `wheels` and
  `focused_row` through separate signals. Structural equality guards each write. The batch flushes
  once outside the list borrow. `derive` is lazy and tracks the owner's other signal reads too.
- A synchronous effect write requests another pass in the same frame. The runtime remembers the
  writing effect's creation site while the pipeline runs post-layout hooks. The pass limit reports
  that site. The observation restores the prior state on re-entry or unwind.
- `ListState::set_stick` commands Free, End or a row. The list aligns measured rows, calculates
  end space, follows the held key across edits and distinguishes one-shot placement from a growing
  reply. Reader input releases the hold. An enabled follow resumes on return to the end.
  `ScrollHandle::follow_end(bool)` is public per §2.2. The GUI API snapshot includes both sections.
- Both `on_layout` hooks remain for the owners awaiting migration. D413 was already in
  `83c31cc1`. Caller ports, hook removal and the D414 worklist stay in the later ADR steps.

### Red before implementation

At `30dffad2` with the concurrent SCROLL changes, the test-only adapter used available snapshots
and jumps for the missing API. The filtered command compiled and all ten tests failed (exit 101)
before production changes. The adapter was removed.

| Class | Test | Observation before implementation |
| --- | --- | --- |
| 1 | `class1_panicking_owner_leaves_a_complete_publication` | The panicking owner never received the publication. |
| 2 | `class2_owner_can_replace_stick_in_the_same_frame` | Feedback left row 1 at the top instead of 95. |
| 2 | `class2_feedback_loop_names_the_effect_at_the_pass_limit` | No diagnostic identified the effect. |
| 3 | `class3_dispose_a_queued_owner` | The first owner never disposed the queued reader. |
| 9, 57 | `class9_57_metadata_changes_without_geometry` | Editing metadata alone failed to update the projection. |
| 9, 11, 13 | `class9_11_13_seeded_list_window_outputs_and_duplicate_focus` | Seed 0 step 2 missed both the focus and combined owner runs. |
| 11, 13, 57 | `class11_13_57_referee_rejects_forced_publication_and_missed_wheel` | An edge wheel left the owner at one run instead of two. |
| 37 | `class37_row_follows_its_key_and_releases_on_input` | The centred row landed at 1000 instead of 954. |
| 37 | `class37_hold_growing_row_until_the_reply_outgrows_the_room` | The growing turn landed at 60 instead of 114. |
| 37 | `class37_plain_scroll_follows_releases_and_rearms` | Plain follow stayed at 200 instead of 220. |

A later extension of the keyed test also caught an implicit source move at 1054 instead of 1074.
Resolving the held key independently of the visible anchor fixed it. Large explicit edits use the
splice and reorder maps.

#### Scope of the other classes

- 4–8 involve ordering, equality laws, setters, wrappers and keyed identity. Publication uses ordered
  rows, finite margins and the existing signal equality and occurrence rules. The duplicate test
  exercises the identity boundary.
- 10, 15, 30 and 49 concern input permissions and wake gates. The input router and frozen gates are unchanged.
- 12 and 23 concern fork isolation and thread-local replay. The cold referee observes the existing fork.
- 14, 20, 21, 28, 40, 41 and 45 concern lints, budgets, accounting and their enforcement. No gate changed.
- 16, 17, 22, 25, 29 and 33 concern shared owners, resources and queues. Publication stays synchronous
  on the UI thread and uses the existing effect queue.
- 18, 19 and 27 concern owner migration, retained callbacks and captured snapshots. Caller ports stay
  separate. Class 3 covers disposal while a reader is queued.
- 24, 26 and 35 concern target selection, duplicated rules and layout constraints. The test uses row labels,
  bounds and its own fixed pitch. It makes no change to constraint construction.
- 31, 32, 34, 36 and 44 concern rendering, text, coordinate bands and sampling. Those mechanisms are unchanged.
- 38, 39, 42, 43 and 46–48 involve time, retry and persistent identity. The new state is local to the list
  or synchronous flush and introduces no clock, retry or persistent ID.

### Green after implementation

```sh
SHADCN_RS_AGENT=LIST-OUTPUTS cargo test -p gui --lib list_outputs::
GUI_COLD_CHECK=1 SHADCN_RS_AGENT=LIST-OUTPUTS cargo test -p gui --lib list_outputs::
```

Both passed 10/10 with 2,324 filtered out. The seeded window test runs seeds 0–3 and 35 twice,
31 steps per replay. The referee reads frame bounds, scroll offset, rendered row labels, keys and
focus IDs. Its own 24 px model predicts view, rows, policy and wheel count. At each step it counts
runs for each output, their combined snapshot and a derived visibility tuple. A test-only observer
checks the actual cold frame's row identities, focus IDs and anchor before it is dropped.
The duplicate gets a debug report. Seed 35 pins only the later occurrence after focusing it.
The traces agree on every replay, as required by D415. Input cases include wheel, thumb drag and Home.

The broken variants retire the requested anchor before placement, force an equal publication,
read metadata untracked, leave wheel intent out of the reader's dependencies and clear follow on
a programmatic end jump. The last error becomes visible on the next append. At rest, the new owners
ran zero times over four frames at both 1,000 and 100,000 rows.

`SHADCN_RS_AGENT=LIST-OUTPUTS tools/check.sh` with the merge paths below passed, including the
API comparison, formatting, generic-edge scan and strict GUI Clippy. The public API change triggered
the script's compile check including chatcn. `SHADCN_RS_AGENT=LIST-OUTPUTS python3 tools/score.py --measure`
exited 0 and appended 3,453 records to `docs/m10/measures.tsv` for `e3f8bfea`. The resting list hook had
zero setups, unmounts, bindings, hover lookups and row measurements. The separate repository-wide
engine-debt warning was 20 to 36 open issues. The run did not collect a new visual verdict or bench.


### Class 57 and issues

57. **A skip certified by inputs the engine cannot observe.** Can a callback read a captured cell, an
    untracked value or another object's state outside the inputs a cache compares? If so, the engine
    cannot safely skip it. Publish observable values on change and let readers track their own inputs.
    *STEADY-LIST-HOOK r1 saw a captured cell change under identical geometry and certified a stale anchor
    before reconciliation. LIST-OUTPUTS exercises the missed metadata edit in
    `class9_57_metadata_changes_without_geometry` and unnecessary wakeups in
    `class11_13_57_referee_rejects_forced_publication_and_missed_wheel`.*

Class 57 is in `docs/failure-classes.md` for #1095. Its acceptance condition includes landing.
Closed #35 with the D415 seed evidence. Resolved #1100 fixed after strict all-target GUI Clippy.
Issue #922 stays open for the legacy owner at `crates/shadcn/src/message_scroller.rs:832` until
LIST-OUTPUTS-PORT migrates it. The new owner count covers the engine fixtures. Handle visits and list
steps belong to HANDLE-WORKLIST. No new out-of-scope finding required a `guard.py issue` entry.

## Merge paths for rounds 1 and 2

```text
crates/gui/src/app.rs
crates/gui/src/list/mod.rs
crates/gui/src/list/virtual_list.rs
crates/gui/src/list/virtual_list/outputs.rs
crates/gui/src/list/virtual_list/windowed.rs
crates/gui/src/list/virtual_list/windowed/tests.rs
crates/gui/src/list/virtual_list/windowed/tests/list_outputs.rs
crates/gui/src/reactive/mod.rs
crates/gui/src/reactive/runtime.rs
crates/gui/src/scroll.rs
crates/shadcn/tests/flow_content.rs
docs/adr/0054-a-list-publishes-what-it-laid-out-and-calls-no-owner.md
docs/api/gui.txt
docs/failure-classes.md
docs/m10/list-outputs-handoff.md
docs/m10/measures.tsv
```
