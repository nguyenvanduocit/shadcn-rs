# LIST-OUTPUTS-PORT

## Round 2

The four regression tests compiled and failed before the fixes, both plain and with `GUI_COLD_CHECK=1`. They passed in both modes after the changes on `6a899f9c`.

| Review repro | Before | After |
| --- | --- | --- |
| `poc_append_after_return_to_tail` | An end command batched with two anchored appends left the last row at y=196. | The last row is at y=500 in both the batched and settled controls. |
| `poc_disabling_follow_before_handoff` | Growing the reply to 700 px moved the anchor to y=−172 after follow was disabled. | The anchored row stays at y=64 through reply heights of 700 and 900 px. |
| `poc_rearm_within_edge_threshold` | Returning to 4 px from the end and then growing the reply left its top at y=504. | The default 8 px threshold resumes follow and puts the reply at y=400. A 3 px threshold leaves it at y=504. |
| `poc_frozen_thumb` | A temporary frozen translation gave a committed thumb offset of 85.4 px when the expected position was 42.700108 px. | The restored thumb passes before and after adding end space. The expectation uses row count, pitch, viewport, track and end space. The observation uses window-space coordinates of the committed thumb and track. |

Message-scroller records its latest requested policy until the settled output watcher runs. A batched data edit can therefore honor a command it just issued. A bound auto-scroll change reissues a growing Row with the same placement and the new `then_end` setting. The component owns the threshold and requests End when the free reader returns within it. The engine still owns placement, release and handoff.

Round 2 reran the 12 message-scroller unit scenarios, three content flows, two message-scroller gallery tests, the virtualizer focus scenario and the frozen-thumb regression in both modes. The read-only reviewer can verify the four named repros individually.

The scoped check on the eight merge paths passed, including formatting, all-target Clippy and the generic-edge scan. The three Vega pages again scored 95/100 over 15 demos. Verdict exited 1 solely for the existing Previous Context floor miss (#464), 64.6 against 69.5.

`SHADCN_RS_AGENT=LIST-OUTPUTS-PORT python3 tools/score.py --measure` exited 0 with 423 cases, zero regressions and zero failed commands. The 19:59 run added 3,453 records for `6a899f9c`. Streaming one token took zero setups, zero unmounts and one binding. The 100,000-message scenario retained zero extra owner calls over four resting frames.

## Round 1

The three consumers now use the tracked outputs from ADR-0054. D427 in `d17b382f` closed #1107. The port uses the end space that the settled view published.

- Message-scroller issues keyed `Stick::Row` commands for new turns, with `WhileGrowing`, the previous-message peek, and `then_end` from the auto-scroll prop. Explicit message jumps use `UntilPlaced`. End and center margins account for the inter-message gap. The list takes over release on input, placement through measurement, and handoff to end following. The local mode, placement, end-space writes, settling loop, resize handler and follow synchronization are gone.
- Scrollability and visibility derive from list outputs. A viewport owns its sorted anchor index. The data source supplies whole vectors, so the metadata projection reads the flags on a data change. The index splices the changed interval and adjusts indices after it. Scrolls look up the preceding anchor by binary search and walk only the laid-out rows. A watcher uses published view, policy and wheel count for initial or pending positioning and the auto-scroll indicator.
- Select derives the scroll buttons, reads published rows for pointer release and checks pending keyboard reveal when geometry changes. Scroll-area watches the plain handle's layout, derives virtual scrollbar metrics from the settled view, and watches focused-row changes to reveal the new focus.

## Scenario evidence

Filtered macOS runs used `SHADCN_RS_AGENT=LIST-OUTPUTS-PORT`, both plain and with `GUI_COLD_CHECK=1`.

| Target | Result per mode |
| --- | --- |
| shadcn library, message_scroller::tests | 9 passed, including class 59 at the crossing and on the next growth |
| shadcn flow_content | 3 passed, covering reader position, replacement under the same key and late commands |
| primitives structure, scroll_area_ | 18 passed, including the million-row thumb regression and focus reveal |
| primitives select_lists, select interactions and accessibility | 36 passed |
| shadcn slice, select | 8 passed |
| shadcn slice_measure, select_ | 4 passed, ignored measurement harnesses run by the scoreboard |
| shadcn initially_open, select_open_from_the_start | 1 passed |
| docs example, message-scroller streaming and animation width | 2 passed |

The 100,000-message scenario counted **zero list-output owner callbacks over four resting frames**, after observing the callback during placement. It then changed anchor metadata under an existing key and checked the new visible turn. The virtualizer test doubled the scrollable range at row 700,000 and verified that the thumb offset halved. The pre-D427 attempt kept the thumb at 85.4 px in both modes.

The select first-open assertion originally expected 474/475 bindings. The pre-port scoreboard recorded 440/441 at both 1,000 and 10,000 items on `69f2ffd6`. The filtered test reproduced those lower counts and now pins them.

## Checks and visual comparison

Scoped `SHADCN_RS_AGENT=LIST-OUTPUTS-PORT tools/check.sh` with the eight merge paths below exited 0. Formatting, public API, doctests, strict Clippy, generic-edge checks and scoreboard ratchets passed.

`SHADCN_RS_AGENT=LIST-OUTPUTS-PORT python3 tools/score.py --measure` exited 0. All 423 cases completed with zero regressions and zero failed commands. The run added 3,453 measurement records at 19:21 for `d17b382f`. Streaming one token cost zero setups, zero unmounts and one binding. The repository-wide engine-debt warning reported 37 open issues against the prior checkpoint of 20.

The three Vega pages scored 95/100 over 15 demos. Select and scroll-area scored 100 throughout. Previous Context scored 64.6 against its 69.5 committed floor, producing exit 1. The pre-port control recorded the same 64.6. The existing issue is #464. [Pre-port verdict](scroll-overflow-range-handoff.md)

## Merge paths

```text
crates/primitives/src/scroll_area.rs
crates/primitives/src/select.rs
crates/primitives/tests/structure.rs
crates/shadcn/src/message_scroller.rs
crates/shadcn/tests/slice_measure.rs
docs/adr/0054-a-list-publishes-what-it-laid-out-and-calls-no-owner.md
docs/m10/list-outputs-port-handoff.md
docs/m10/measures.tsv
```

contract-tests: message_scroller::tests::poc_append_after_return_to_tail, message_scroller::tests::poc_disabling_follow_before_handoff, message_scroller::tests::poc_rearm_within_edge_threshold, structure::poc_frozen_thumb, shadcn::message_scroller::tests, flow_content::reader_keeps_position_while_reply_grows_then_returns_to_tail, flow_content::replacing_a_message_under_its_key_updates_the_retained_row, flow_content::late_commands_after_removing_a_chat_and_questionnaire_are_inert, primitives::structure::scroll_area_, primitives::structure::scroll_area_virtualizer_builds_the_rows_in_view_and_keeps_the_focused_ones, primitives::select_lists (select scenarios), shadcn::slice (select scenarios), slice_measure::select_window_measures_pinned_alignment_anchor, slice_measure::select_window_can_close_with_its_highlight_scrolled_out, slice_measure::select_first_open_keeps_its_binding_budget, slice_measure::select_open_reads_only_the_window, initially_open::select_open_from_the_start_with_a_value
