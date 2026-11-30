# PORT-data round 1

All ten primitive modules and all twelve styled data modules are ported. At the round-1 handoff the family counter found six legacy calls in PORT-form’s date fixtures (issue 211). The Round 2 section records the review fixes and final count.

| Scope | Modules |
| --- | --- |
| `crates/primitives/src` | accordion, calendar, carousel, collapsible, pagination, range_calendar, scroll_area, splitter, stepper, tree |
| `crates/shadcn/src` | accordion, breadcrumb, calendar, carousel, collapsible, pagination, range_calendar, resizable, scroll_area, sidebar, stepper, table |

Calendar days have separate instances. Accordion and collapsible panels support retained presence. Typed layouts cover the accordion column, pagination controls, calendar rows and fixed-orientation step groups. The wrapping breadcrumb, percentage-basis carousel track and shared-track table grid use CSS layout. Eight trybuild fixtures verify wrong-parent failures.

## Verification

- `cargo check -q --locked -p shadcn` passed. The docs and stress examples compile. Clippy passed for the parked app example with warnings denied.
- Both pagination checks (`pagination_clamps_a_page_written_out_of_range_when_asked` and `pagination_a11y`) and `a_screen_reader_is_told_a_stepper_and_its_status` passed plain and with `GUI_COLD_CHECK=1`. Inactive items remove `aria_current`. The Stepper trigger accepts a live optional label.
- All seven `flow_data` tests passed plain and cold. They cover sorting and filtering 100,000 records and opening the selected one in a dialog, retained tab state, selection and expansion attributes, live navigation, NativeSelect entries, and static table row identity and paint. The large-table flow also passed in release with the key-read bound enabled.
- The 90 structure tests and 32 date tests passed plain and cold. The 42 callback and initially-open tests passed in both modes. The nine tree scenarios and the separate key-collision fixture passed in both modes. All three calendar-heading tests passed, including extending the mounted year selector and choosing its new entry with the keyboard.
- Issue 209’s `carousel_auto_height_restores_the_callers_live_viewport_height` ran as an ordinary test and passed plain and cold. D143 preserves the caller’s height as the viewport moves through 70 → 24 → 24 → 96 px. The fade scenario also verifies that the same slide preserves its translation on the perpendicular axis and recovers the caller’s latest opacity and horizontal translation.
- The Vega command below exited 0. All 33 demos were judged and met their individual baselines. The aggregate was 99/100. CalendarDateAndTimePicker recovered to 100.0 (issue 202). An earlier Chrome capture changed CarouselPlugin from 100.0 to 99.8 with a byte-identical Rust image. S9E owns that reference variation (issue 210). The current family run passed.

```sh
bash crates/shadcn/verdict/run.sh accordion breadcrumb calendar carousel collapsible pagination range-calendar resizable scroll-area sidebar stepper table
```

## Release measurements

`python3 tools/score.py --measure --flows` exited 0. It recorded 54 measure cases, zero regressions and zero failed harness commands. All 28 workspace flows passed in both modes. The final run counted 2,974 tests. Its aggregate Vega result comes from an older full-suite run. The 33-demo comparison above was run against the current checkout.

| Interaction | Setups | Unmounts | Bindings | Key reads |
| --- | ---: | ---: | ---: | ---: |
| Open accordion | 0 | 0 | 3 | 0 |
| Scroll one row in 100,000 | 0 | 0 | 3 | 38 |
| Type in one cell | 0 | 0 | 0 | 0 |
| Reverse 100,000 records | 0 | 39 | 228 | 1,066 |

D142’s accordion measure note is `run-once floor, legacy 1 hid a whole re-render, D142`. The first port ran six bindings. The trigger can use a fixed panel relation, and a panel that unmounts does not need separate hidden and inert bindings. The resulting click runs three bindings. The harness rejects any increase over three bindings or any setup or unmount.

D033’s deliberate debug duplicate-key scan read 100,564 keys on the initial reverse-order probe. The flow bounds mounted row views, setups and bindings by the window in both modes. Its fork-local counters exclude cold verification work. The key-read limit applies in release. Each harness line starts on a fresh line so Cargo’s quiet progress dots cannot hide the scroll case from the scoreboard.

## Folded issues

| Issue | Disposition |
| --- | --- |
| 29 | Table uses `virtual_each`. Tree and scroll-area use windowed, keyed run-once lists. The stress table uses the ported table API. Command belongs to SLICE and message scroller to PORT-content. |
| 106 | The table accepts reactive length and key sources. Each visible record gets a retained row and live position. Row interactions are created on mount. Static table sections collect and mount `TableRow`. |
| 107 | Sidebar menu buttons accept live active state. Breadcrumb pages accept live labels. The docs shell and parked app follow a route change without remounting the sidebar. |
| 169 | The calendar-heading helper propagates missing-node and scenario errors. Its original two chevron scenarios pass plain and cold. |
| 191 / 193 | Deselected table rows omit `aria_selected`, leaves omit `aria_expanded`, and inactive pagination and Stepper items omit `aria_current`. AccessKit repros pass in both modes. |
| 201 | Retained S9C’s transparent 1 px accordion trigger border, 16 px second-paragraph margin, 20/16 px breadcrumb ellipsis and icon, 8 px end padding on pagination buttons, and Ghost/IconSm sidebar trigger. The family verdict checks those styling changes. The coordinator owns the full-suite baseline ratchet. |
| 209 | Carousel viewport and slide styles use D143. The height and fade regressions pass in both modes. |

## Shared-file hunks for staging

Paths in this section start at `crates/` unless indicated otherwise. Use the symbols and scopes below where a diff hunk contains changes from multiple owners.

| File | PORT-data hunk |
| --- | --- |
| `primitives/tests/select_lists.rs` | The four Tree windowed-list callers in `a_tree_of_a_million_rows_reads_its_rows_once`, `a_virtual_tree_scrolled_through_keeps_focus_for_the_rows_it_shows`, `a_tree_whose_virtual_list_left_keeps_its_keys_off_that_list` and `virtual_rows_whose_keys_hash_alike_each_render_their_component`. Includes the run-once setup, live labels and indices, keyed plain rows, conditional viewport (`*show_list`) and leaf assertion. PORT-form owns the fork-local counter, `wide_tree` counter-argument removal and its three counter-only caller adjustments. |
| `primitives/tests/form_controls.rs` | Stepper model/constructor and live availability in `stepper`, `a_screen_reader_is_told_a_stepper_and_its_status`, `steps_that_come_and_go_leave_nothing_behind` and `a_step_trigger_that_leaves_for_a_layout_is_named_by_its_labels_again`. The helper’s return type, the retained `Stepper` annotation and `own_labels` argument change with the primitive API. PORT-form owns the surrounding fixture-body conversion. |
| `primitives/tests/dates.rs` | Calendar and range changes in `Single`, `single`, `many_days_go_in_the_order_picked_and_none_left_is_empty`, `a_caller_value_is_shown_as_it_is`, the range press/blocked-day/preview/maximum-days cases, `calendar_look`, the calendar window/disabled-day fixtures, `Range`, the range-calendar AccessKit fixture and `a_new_locale_or_system_keeps_the_anchor`. PORT-form owns `Field`, `field_look`, the DatePicker probe annotation, `time_look` and `RangePicker`. |
| `shadcn/tests/initially_open.rs` | Data imports and the collapsible, sidebar, single/multiple accordion, Stepper and pagination fixture constructors. PORT-form owns the combobox, radio, tags and number fixtures and their imports. |
| `shadcn/tests/callbacks.rs` | Only `a_primitive_layering_a_click_on_the_callers_node_keeps_the_callers`, including its imports, the caller-supplied folded button and scoped trigger/content. PORT-form owns both tags-input handler diffs. |
| `shadcn/tests/parts_need_roots.rs` | Remove the orphan cases and imports for carousel (content, item, previous, next), collapsible (trigger, trigger-as, content), resizable (panel, handle) and sidebar (panel, trigger, rail, inset, content, group label/action, menu sub/action/badge). Update `different_orphans_and_different_places_are_each_reported` and `an_orphan_is_reported_once_however_often_it_is_set_up` to use command parts. PORT-form owns the combobox, tags and toggle-group removals. |
| `shadcn/src/native_select.rs` | Live-entries API and imports, equality of `Choice`, the `entries` field and its constructor, computed choices and enabled values, keyed option labels by (value, occurrence), and keyboard navigation against current choices. PORT-form owns its other model, form-control and styling changes. The live-entry fixtures are in `shadcn/tests/flow_data.rs` and `calendar_heading.rs`. |
| `shadcn/examples/docs/pages/form.rs` and `questionnaire.rs` | Only the `countries` array-to-vector initializer in `form::render` and the NativeSelect array-to-vector change in `questionnaire::shortcuts_demo`. |
| `shadcn/examples/docs/pages/form_stepper.rs` | Stepper imports, removal of the old round-trigger helper, and the scoped, live-validation header in `render`. PORT-form owns the text-input and drink-field validation edits. There is no Stepper staging hunk in `shadcn/src/form.rs`. |
| `shadcn/src/trace.rs`, `shadcn/examples/docs/pages/trace/chat.rs` | Disclosure imports, `TraceCollapsibleProps`, `TraceOpen`, their binders and `trace_collapsible` adapt the trace root to scoped collapsible. In `Chat::row`, stage the return type and live open-value capture. |
| `shadcn/examples/docs/pages/bubble.rs` and `file_tree.rs` | Disclosure imports and `bubble::collapsed`. In `file_tree::node`, migrate the folder trigger and panel, retain child rows, and bind the selected leaf state used inside that retained panel. |
| `shadcn/examples/docs/docs/mod.rs` | Scoped sidebar/breadcrumb imports, cloneable `Docs` and reload state, plus `Docs::{new,render,parts,side,header}`. The body follows route and explicit reload. `docs/{fidelity,prose,theming}.rs` required no table edits. |
| `shadcn/examples/stress/scenes.rs` | In `big_table`, construct the reactive windowed body and pass the shared column model. In `data_table`, pass live row selection. |
| `shadcn/examples/app/{shell,data}.rs` | Parked, untracked callers. Shell’s provider, scoped sidebar menu and breadcrumb use the live route. The data page uses `table_body_virtual` and returns `TableRow` from `data_row`. The unused `sidebar` and `Div` imports are removed. Keep these with the parked APP work. |
| `shadcn/src/{accordion,breadcrumb,calendar,pagination,sidebar}.rs` and `shadcn/examples/docs/pages/accordion.rs` | Carry S9C’s existing Vega values with the port. Issue 201 above identifies the style hunks to retain. |
| Repository-root `tools/measures.txt` | Stage only the release `--test data_measure` line. The adjacent `form_measure` and `restyle toggle_measure` registrations belong to their respective tasks. |

The remaining PORT-data files are the family modules above, their changed data-family docs pages, `primitives/tests/structure.rs`, `shadcn/tests/{calendar_heading,data_measure,data_parts,flow_data}.rs`, the eight `.rs`/`.stderr` pairs under `shadcn/tests/ui/data/`, and this report. The structure suite includes the splitter min/max and AccessKit checks, retained carousel and scroll-area scenarios, and fork-local setup counters.

## Legacy sites at round-1 handoff

All six are in `crates/primitives/tests/dates.rs` and belong to PORT-form under issue 211. Line numbers refer to the audited checkout.

| Line(s) | Fixture |
| --- | --- |
| 858 | `a_date_field_in_a_window_and_what_a_screen_reader_is_told` |
| 906 | `a_picker_joins_the_field_and_the_calendar_over_one_value` |
| 1143, 1158 | `a_time_field_and_a_read_only_invalid_date_field_as_a_screen_reader_hears_them`, one component for each field |
| 1214, 1234 | `range_picker`, the picker and its nested calendar |

## Round 2

**Both IMPORTANT findings reproduced plain and cold, then passed in both modes after the fixes.** The final family counter is **0**. PORT-form resolved issue 211. **Commit GUI-RESTYLE (D143) before PORT-data.** The table uses its tracked root-style override to compose hover, selection and the last-row border over the caller’s latest style.

| Regression scenario in `shadcn/tests/flow_data.rs` | Before the fix | Verified behavior |
| --- | --- | --- |
| `style_defaults_resizable_fills_both_axes_and_respects_caller_size` | The vertical group measured 200 × 1 px in a 200 × 200 parent. | Horizontal and vertical groups fill both axes. With a 1 px handle, both 50% panels are within 1 px of 99.5 px. The caller can set a fixed width and change a bound height after mount. |
| `style_defaults_row_background_returns_to_the_caller_after_selection_and_hover` | The resting row painted transparent over the caller’s white background. | A fixed or bound white row paints white → muted → white through selection. Hover paints half-opacity muted. A caller write made while hovered appears on pointer leave. |
| `style_defaults_sidebar_fills_its_parent_and_keeps_the_callers_background` | A 220 × 130 parent produced a 220 × 0 wrapper without the caller’s white background. | The sidebar wrapper fills 220 × 130 and preserves white. |
| `style_defaults_stepper_items_align_and_space_their_children` | The shorter child appeared above the taller one. | The default item lays its children out in a row with an 8 px gap. A 10 px child is centered 5 px below the top of a 20 px child. |
| `style_defaults_carousel_accepts_absolute_position_on_its_region` | The carousel reset the caller’s absolute positioning to relative, placing its top at 40 px. | A caller-positioned region starts at 0 px. Relative remains the default. |
| `style_defaults_table_only_removes_the_last_bottom_border` | A static last row lost its 3 px left border. The keyed body also wrote a 1 px bottom border on every non-final row. | Static rows retain their side borders. A keyed row retains its caller’s 4 px bottom border until it becomes last, then recovers it when reordered. The windowed body uses the same conditional style operation. |

**Class check.** Compared the constructors and retained mount paths of all twelve styled modules with their pre-port implementations and followed the ten corresponding primitive paths. Four extra instances were fixed in the sidebar, Stepper, carousel and table border scenarios above. The resizable group, sidebar wrapper, Stepper item and carousel region now supply a styled default root to a caller configuration closure. This preserves explicit fixed and live values without inferring whether the caller meant a default value.

- Accordion and collapsible attach presence, focus and accessibility behavior to their nodes. The accordion’s final-item border removal applies to its own private section box. Breadcrumb builds the wrapping list and inline items with their original spacing.
- Calendar and range calendar retain the styled root, append their header and grids, and share the weekday builder that supplies the rounded 8 px cell. Pagination retains its centered full-width root and S9C’s Ghost/Default buttons and 8 px end padding.
- Scroll-area retains its caller-styled root, a separate full-size viewport, and the same fixed-shape inheritance as before the port. Its primitive sets overflow and scrollbar geometry. Tree’s virtual viewport and splitter’s panel shares are primitive-owned layout behavior. The carousel’s auto-height, fade and wrap overrides already release the caller’s style when inactive.
- Sidebar panel and inset defaults precede their caller builders. The menu button’s full-width tooltip wrapper is a separate node. Stepper’s supplied trigger is the caller’s control, equivalent to the old as-child trigger. Its accessible status is a separate visually hidden node.

**Staging.** Round 2 changes `shadcn/src/{resizable,table,sidebar,stepper,carousel}.rs`, the six scenarios and lookup helper in `shadcn/tests/flow_data.rs`, and the carousel-region/sidebar-wrapper compile-fail pairs under `tests/ui/data/`. The root configuration call sites are in docs pages `{resizable,sidebar,stepper,carousel}.rs`, `examples/docs/docs/mod.rs` (`Docs::render`), and the parked `examples/app/shell.rs` sidebar layout. In shared `shadcn/tests/initially_open.rs`, stage only the sidebar and Stepper root arguments for this round. The parked APP file stays with APP. This round changed no GUI source or Vega baseline.

**Verification.** All 90 `structure` tests, all 13 `flow_data` tests, all eight `data_parts` compile-fail fixtures and both release `data_measure` tests passed plain and cold. The locked library, app example, docs example and shared caller test target compiled. `tools/score.py --measure` exited 0 with 55 cases, zero regressions and zero failed commands. Sorting 100,000 rows fell from 228 to 152 bindings with 1,066 key reads. One-row scroll remained at three bindings and 38 key reads. Typing remained at zero. Accordion opening remained at D142’s three bindings, zero setups and zero unmounts.

`bash crates/shadcn/verdict/run.sh resizable table sidebar stepper carousel` exited 0. All 13 demos met their individual Vega baselines, including ResizableDemo (99.3), DataTableDemo (99.5), TableDemo (100.0) and SidebarDemo (100.0).

No commit was made. The changes are ready for round-2 verification.
