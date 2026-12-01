# SNAPSHOT-READ round 1

## Reproduction and mechanism

Before the runtime change, `cargo test --locked -p gui --lib stale_snapshot_in_a_root_body_names_its_read_site` failed at `expect_err` with “a later write must fault: ()”. The root had settled with cold checking enabled. With recording enabled the same test passed. It checks the component, labelled signal, file and line, and the value after the rejected write.

The debug runtime records tracked accesses in the innermost mounted body. Signal writes consult a node bit before looking up read sites. Scope unwind and disposal remove records, including reverse links for signals disposed first. The public opt-outs are `get_untracked`, `with_untracked`, and `untrack` (the existing `untracked` function). The seeded test compares writes with a separate list of generated mounts and read choices. Its broken variant routes tracked reads through the untracked accessor.

## Sweep observations

Commands use `cargo test --locked -p gui -p primitives -p shadcn --no-fail-fast` plain and with `GUI_COLD_CHECK=1`. Full local output is in `docs/m10/snapshot-read-{plain,cold}.log`.

| Observed capture | Classification and reproduction |
| --- | --- |
| `crates/gui/src/chunk/tests.rs:968` | K8 fixture bug. The root embeds the current tick in static text and then changes it before drawing again. Reproduced in `data_made_afresh_each_draw_passes_the_cold_check`. |
| `crates/gui/src/clip.rs:1592` | K8 fixture bug. The root captures the radius that the fixture changes before the next presentation. Reproduced in `input_before_a_frame_is_presented_lands_by_the_frame_shown`. |
| `crates/gui/src/text/tests.rs:5421` | K8 fixture bug. The root takes the text input key from a signal written at line 5438. The re-key test faults before it can exercise the new node's caret and scroll. |
| `crates/gui/src/field/replay.rs:1262` | K8 fixture bug. The click changes the row count, but the body ran the loop only at mount. |
| `crates/gui/tests/compose_alloc.rs:22,100` | Two K8 fixture bugs. The first freezes the right list's width. The second freezes the card's clip radius. Each fixture subsequently writes its signal to exercise the compositor. |
| `crates/primitives/src/listbox.rs:225,243` | **(a)** Date picker and date-range picker triggers take `open` at `primitives/src/date_picker.rs:79` for a fixed `aria-expanded` value. Line 80 similarly takes availability. Three date scenarios expose this in the common trigger path. K8's new trigger reproducer also exposed the signal-backed implementation at line 243. Routed to K8. |
| `crates/primitives/src/drawer.rs:924` | **(a)** The drawer fixture uses `presence != Gone` as its control, then reads presence again at `primitives/tests/overlays.rs:1392` while making the retained panel. Open and Kept select the same branch but require different visibility. Routed to K8. |
| `crates/primitives/src/pin_input.rs:225`, `crates/primitives/src/form.rs:87` | **(b)** The pin's laid-out slots and the time field's model were read through `FormValue::value` to initialise the field's reset baseline. The same signal accessor appeared in the styled form submission flow and app example. The reset baseline (`primitives/src/form.rs:273` before edits) and the unset control's initial blank (line 118) are explicit snapshots. The watches still track live values. |
| `crates/gui/src/focus.rs:890` | **(b)** Three combobox tests reach `TextField::set_text` at `gui/src/edit.rs:552` while installing the initial display text. Focus at edit time decides whether to request a caret reveal for that edit. Later focus changes cannot alter that decision. |
| `crates/primitives/src/splitter.rs:1741` | **(a)** `Splitter::panel` reads the registered node before its mount-time registration is published, so the panel's accessibility identity can be absent or stale. Some fixtures explicitly overwrite it with the node returned by registration. This also surfaced in the styled resizable panel. Routed to K8. |
| `crates/primitives/src/scroll_area.rs:714:47, 715:43, 716:44, 746:36, 746:66` and `crates/primitives/tests/structure.rs:2888:49` | **(a)** The bar view repeats the visibility decision at `scroll_area.rs:846`. The corner view repeats the presence decision at line 873. Those decisions read the policy closure, hover state, scroll state machine and both track thicknesses. A retained description can outlive the captured state. The fixture already has structural controls for both. Routed to K8. |

## Overlay and menu triage

The following classifications use read-time backtraces and the production paths exercised by the named tests. A signal's creation site can be several layers away from the capture.

| Flow | Capture and classification |
| --- | --- |
| `flow_overlay::a_mounted_alert_dialog_uses_the_current_dismiss_veto` | **(b)** `primitives/src/dialog.rs:331`, through `focus::focused` and `Owned::get`. At initial open the dialog records the focus target to restore on close. Subsequent focus movement must preserve that opener. |
| `flow_overlay::mounted_styled_dialog_tracks_modality` | **(b)** Same initial opener snapshot in `primitives/src/dialog.rs:331`. The modal policy remains bound. |
| `flow_overlay::mounted_sheet_tracks_modality` | **(b)** Same opener snapshot and site in the sheet's dialog primitive. |
| `flow_overlay::reopening_a_dialog_during_its_exit_keeps_the_mounted_form` | **(b)** Same opener snapshot and site when mounting an initially open dialog. |
| `flow_overlay::mounted_drawer_tracks_modality` | **(b)** `shadcn/src/drawer.rs:121` requests the fixed construction direction. Building the options also evaluates the modal policy at `drawer.rs:76`, through the signal conversion in `gui/src/value.rs:308`. Only the direction is retained by this read. The existing scrim and layer bindings read the live policy. |
| `flow_menu::dropdown_dialog_toast_returns_focus_to_the_menu_trigger` | `shadcn/src/dropdown_menu.rs:882` creates the model. The tracked source at line 424 chooses the open panel. Its **view** at line 428 calls `Menu::content`, which samples the model at `primitives/src/menu.rs:1195` to choose a static hidden or active menu. The read-time stack reached the view, so the detector correctly attributed it to the body. A continuously mounted primitive can retain the wrong layer, key handling and accessibility state **(a)**. |
| `navigation_menu::tests::the_shared_viewport_stays_mounted_and_tabs_after_the_new_trigger` | **(b)** `shadcn/src/navigation_menu.rs:398` samples `item.motion()` for the current panel's entrance animation. The next selected panel computes its own entrance. The read-time stack passed through `NavValue::is` at `primitives/src/navigation_menu.rs:130`. |
| `primitives/tests/menus.rs:2571` | **(b)** The viewport test sampled the item selected by its own dynamic-view source a second time, through `primitives/src/navigation_menu.rs:114`. The source now carries the item with its trigger identity. The view uses the selected item directly. |

The kept-menu regression test first failed on the opening step with zero layers where one was expected. It passed cold after binding dormancy to visibility. The original structural menu source chooses the open branch, and the control can revive an exiting row (`gui/src/component/control.rs:929`). The primitive now also handles an uninterrupted mount across close and reopen. With this binding, all ten `flow_overlay` and both `flow_menu` scenarios passed with cold checking. All 52 shadcn library tests passed in that run. None of the six reported flow faults occurred in an excluded execution context.

The reactive generator's full 1,000 seeds passed, and the referee rejected a variant that changes tracked reads to untracked reads. The nine tests selected by `snapshot_` passed plain and cold. `cargo check --locked --release -p gui` passed.

Binding dormancy on the styled dropdown's already controlled panel raised `menu_measure` from 22 to 23 bindings on open and submenu. `Menu::content` now owns visibility for continuously mounted panels and delegates construction to `Menu::open_content`. The dropdown calls the latter inside its existing `show` view. Separate cold Scenario tests exercise each owner through open, close and reopen. The final release measurement is 22 bindings on open, 4 on highlight and 22 on submenu, with zero setups and unmounts throughout. The 64 primitive menu scenarios passed plain and cold. The runtime reuses its classified `OwnerGuard` to clean up a failed capture. The engine drop audit passed on that implementation.

The original sweep also reported `gui/src/component/once.rs:138` for the navigation entrance and the menu panel. The context-menu and dropdown app examples and the two prompt-input docs tests reach that same menu path. Debug caller forwarding covers `component/once.rs` (UseModel), `component.rs` (Model), `component/control.rs` (row accessors), `focus.rs` and `engine/turn.rs` (focus and its owned value), `primitives/src/menu.rs` (menu visibility) and `primitives/src/listbox.rs` (Held and Bound). The combobox run after forwarding reported the edit itself at `gui/src/edit.rs:552`. All 13 styled form flows passed plain and cold after the baseline corrections.

## ANNOUNCE accessibility expectations

During the sweep the shared checkout began emitting the two window-level Log nodes. The broad runs and initial focused runs exposed 50 affected snapshots. After K8's fixes, three further scenarios reached their accessibility assertions, bringing the total to 53. ANNOUNCE owns their expectations. Names below refer to the snapshots printed in the test output.

| Primitive test target | Affected snapshots |
| --- | --- |
| `blocks` | `blocks_a11y`, `unavailable_a11y` |
| `dates` | `calendar_a11y`, `date_field_a11y`, `date_picker_a11y`, `date_range_picker_a11y`, `range_calendar_a11y`, `time_and_invalid_field_a11y` |
| `form_controls` | `a11y_checkbox`, `a11y_number_field`, `a11y_pin_otp`, `a11y_progress`, `a11y_radio_group`, `a11y_slider`, `a11y_stepper`, `a11y_switch_toggle`, `a11y_toggle_group` |
| `form_time_field` | `time_a11y`, `time_disabled_a11y` |
| `menus` | `menus_context_a11y`, `menus_dropdown_a11y`, `menus_filter_a11y`, `menus_menubar_a11y`, `menus_navigation_a11y`, `menus_submenu_a11y`, `menus_toolbar_a11y`, `menus_toolbar_toggle_a11y` |
| `overlays` | `alert_dialog_a11y`, `dialog_a11y`, `drawer_a11y`, `hover_card_a11y`, `popover_a11y`, `toast_a11y`, `toast_limit_a11y`, `tooltip_a11y` |
| `select_lists` | `autocomplete_a11y`, `combobox_a11y_closed`, `command_a11y`, `listbox_a11y`, `select_a11y_closed`, `tags_input_a11y`, `tree_a11y` |
| `structure` | `accordion_a11y`, `aspect_ratio_a11y`, `avatar_a11y`, `carousel_a11y`, `carousel_indicators_a11y`, `carousel_lone_indicators_a11y`, `collapsible_a11y_open`, `pagination_a11y`, `scroll_area_a11y`, `splitter_a11y`, `tabs_a11y` |

The cold `process_state` audit also flagged `access/announcement.rs`'s shared `WINDOWS` cell. The plain trybuild run caught the transient ANNOUNCE call to the test-only `reactive::is_live`. ANNOUNCE subsequently switched to `reactive::owner()`.

## Sweep results

Both three-crate commands ran through doctests. The plain run had 2,980 passes, 69 failures and 33 ignored tests across 25 failing targets. The cold run had 2,950 passes, 106 failures and 33 ignored tests across 22 failing targets. The two runs built at different points in the shared checkout. The tables above identify the underlying reads for all 22 distinct file/line/column locations in the two logs, as well as the separately supplied overlay and menu repros.

Other failures for triage:

- GUI layout comparisons against Taffy in `block`, `flex_columns`, `flex_rows`, `flex_wrap` and `grid_rows`.
- `engine::verify::checks_at_generated_boundaries_change_no_live_step` and `list::view::tests::a_virtual_list_check_interrupted_after_its_first_write_leaves_the_engine_as_one_never_checked` expected the original panic text and received a component/site prefix.
- `cell_fields` found `Rows.next_row`. The `field_determinism` audit found randomized collections in `layout/referee/tests.rs` and `testing.rs` outside its inventory.
- Cold trybuild tests in `overlay_parts` and `typed_parts` saw compiler diagnostic differences. For example, `panel_in_trigger.rs` still emitted E0277, with new names in rustc's examples of `IntoElement` implementors.

The `Bound::get` regression passed with the body line in the diagnostic through the dynamically dispatched `Held::get`. The two form reset scenarios passed cold. The nine combobox-filtered scenarios and the separate caller-refuses-close case passed plain and cold. All 16 app example tests passed in the focused plain run and the broad cold run. The cold docs example passed all 19 tests. Clippy passed for the three crates' libraries and tests with `-D warnings`.

## After the port fixes

**Zero remaining D158 faults observed in the affected-target reruns.** The four formerly faulting GUI library tests and all three `compose_alloc` tests passed plain and cold. All 25 styled data, menu and overlay flows passed in each mode.

The primitive `dates`, `overlays`, `select_lists` and `structure` reruns exercised 256 tests per mode. In each run 224 passed and the other 32 reached an ANNOUNCE snapshot difference. A supplemental diagnostic replay continued past the snapshot comparison in the two picker scenarios, drawer scenario and combobox accessibility scenario that had originally faulted. All four completed in both modes. Only that supplemental replay set `INSTA_FORCE_PASS=1`, with updates disabled. The 32 snapshot failures remain in the ordinary results. See `docs/m10/snapshot-read-port-*.log` and `docs/m10/snapshot-read-post-snapshot-steps.log` for these runs.

## Round 2

All eight new review repros failed at their intended assertions on the round 1 implementation. The computed source write, the reads under each of the three ownership helpers and the free trigger all escaped detection. The collection fault named `reactive/collection.rs:189` and an anonymous signal. Both caller dormancy setter orders incorrectly registered a layer. The pre-fix run is in `docs/m10/snapshot-read-r2-red.log`.

A computed body read now records its call site and indexes the tracked inputs of the cached result, including nested computeds. The debug index is independent of the graph that schedules effects. Disposing a capture removes its dependency edges up to the last shared reader. Write admission checks those edges before any mutation or delivery. An equal `Signal::set` returns before admission. A different source value that the getter might map to an equal result faults conservatively: deciding the result would require installing the proposed value and running arbitrary application getters before accepting the write. An in-place `update` or explicit trigger supplies no proposed value to compare. The computed-chain test exercises both equal and masked writes.

Changing the allocation owner during synchronous construction preserves the body reader. Explicit untracking, subscriber evaluation and the callback entry gate exclude their reads. A body guard releases its records if it exits before completion. The free trigger checks every collected dependency before delivering any notification, and frees its temporary reader on rejection. Collection reads use the label `collection` and forward the app site. Iteration is through `Collection::snapshot().iter()`; `snapshot()` is the reactive read.

The seeded stream covers direct and computed reads, nested scopes, owned and detached construction, collection length and iteration, single-signal trigger and multiple-input trigger. The independent oracle uses the chosen input indices, capture modes and still-mounted bodies. Nine deliberately broken variants omit one read or notification. Each variant produced a mismatch.

Applied K8's supplied `Rows.next_row` patch in `component/control.rs`. Each row table owns a plain serial counter that is copied with the fork. Added `reactive::owner_disposed` for ANNOUNCE and verified the normal GUI library build.

The caller's `Div::dormant` and the primitive's `Div::dormant_when` have separate attribute slots. Layout reads their logical OR once. Repeating the caller setter retains last-setter-wins. The two menu regressions cover both setter orders and all four combinations of menu visibility and caller dormancy, checking the live layer count. The styled dropdown continues to use its enclosing `show` as its visibility owner.

### New sweep observations

| Original read | Classification and verification |
| --- | --- |
| `crates/shadcn/src/chart.rs:236`, also the mark-kind condition at old line 298 | **(b)** The active branch already owns its mark kind, series count and crosshair presence. The chart now passes that structural key to the plot builder. Size, bar spacing and colors stay bound. |
| `crates/shadcn/src/chart.rs:169,176` (initial `rows()` and `load`) | **(b)** New GPU series need their starting points immediately. The watch subscribes to mark and rows and updates those same series on every subsequent change. The initial fill is explicitly untracked. A chart unit test samples both bars, changes the first series value and sees the previously empty pixel fill. It passed plain and cold. |
| `crates/shadcn/src/chart.rs:314,325` in the intermediate chart build | **(a)** On append or resize, the dot and tooltip views sampled geometry again after their source had selected a hovered row. The old key included positions and tooltip values, so a retained row's changing content could remount the views. The approved port fix keys the views on row and structure, and binds dot position/color, tooltip anchor bounds and text. The stationary-pointer append and resize scenarios pass plain and cold. A chart regression keeps the same tooltip node through a resize and an updated value, checks the new displayed value and verifies zero setups or unmounts. |
| `crates/shadcn/src/message_scroller.rs:1004` | **(b)** A newly mounted virtual row records the item's fallback. Its row computed reads the current index and items and owns further updates. Only the fallback uses `with_untracked`. All six module tests passed plain and cold, including streaming into the last row and prepending history. |
| `crates/shadcn/src/tooltip.rs:199` (original report at `theme/handle.rs:225`) | **(b)** The arrow's row already contains the resolved side and all four foreground color channels. Its key includes those bits, so a change of color replaces the row. The builder now constructs the color from its row's RGBA bits with `f32::from_bits`. This is exact and meets `each`'s `Eq` requirement for the row item. Debug caller forwarding through `ThemeHandle::color`, `ink` and `oklch` identified the component line in a red run before the fix. |

The chart's two unit scenarios and the nine `content_measure` scenarios passed plain and cold. The release point and stream harnesses each measured zero setups, zero unmounts and one binding in both runs. The GUI steady-hover check counted one query when the pointer entered the plot and zero paint records or additional queries on the steady frame.

### Round 2 verification

| Run after the dormancy change | Plain | Cold |
| --- | --- | --- |
| GUI reactive library filter, including the seeded generator | 87 passed, 2 ignored | 87 passed, 2 ignored |
| GUI `snapshot_` filter | 16 passed | 16 passed |
| GUI setter inventory and closure checks | 2 passed | 2 passed |
| Primitive menu unit tests | 5 passed | 5 passed |
| Primitive menu integration scenarios | 64 passed | 64 passed |
| Release `menu_measure`, bindings on open / highlight / submenu | 22 / 4 / 22 | 22 / 4 / 22 |

All three menu interactions measured zero setups and zero unmounts. The three-crate library and test clippy run passed with warnings denied. An earlier parallel cold run tripped the elapsed-time ratio in `ten_thousand_labelled_signals_are_made_in_linear_time` (6.7 ms at 10k and 220 ms at 40k). The full reactive filter passed with one test thread in both verification runs.

The plain sweep reported an additional source-audit failure in `gui --test obligations`. Both computed borrow methods passed their callback to a private `read` function that counted the lend. The audit could not follow that call. Both methods now use a shared `with_borrow` that holds the cell and calls `engine::lend` around the callback. The audit recognises this delegation and all 14 obligation tests passed plain and cold.

Both post-handoff three-crate sweeps ran through doctests. Excluding the parked app example, each recorded 3,061 passes, 11 failures and 33 ignored tests across nine failing targets. Both had 1,532 GUI library tests pass. The tooltip theme reread was the only D158 fault in either log. The raw output is in `docs/m10/snapshot-read-r2-sweep-final-{plain,cold}.log`.

### Failures in the two sweeps

Ten test names appear in both runs. The eleventh was the lend audit in plain mode and the data-parts harness in cold mode. Neither sweep had an ANNOUNCE Log-node snapshot failure. Layout numbers below give the live result followed by Taffy's result.

| Test | Mode | Cause and ownership |
| --- | --- | --- |
| `block_flow_lays_out_as_taffy_after_every_change` | Both | Known LAY-ORACLE issue. Seed 13, step 15 reported a scrollable overflow bottom of 62.5 versus 42.5. |
| `flex_columns_lay_out_as_taffy_after_every_change` | Both | Known LAY-ORACLE issue. Seed 31, step 4 reported an overflow bottom of 91.5 versus 110.5. |
| `rows_with_absolute_items_lay_out_as_taffy_after_every_change` | Both | Known LAY-ORACLE issue. Seed 1, step 10 reported right/bottom overflow of 70/111 versus 59.45/51. |
| `rows_with_baseline_items_after_every_change` | Both | Known LAY-ORACLE issue. The baseline fixture reproduced the same right/bottom difference at seed 1, step 10. |
| `wrapping_flex_lays_out_as_taffy_after_every_change` | Both | Known LAY-ORACLE issue. At seed 9, step 13 the wrapped item was 20 pixels lower and 20 pixels shorter. |
| `grids_with_absolute_cells_lay_out_as_taffy_after_every_change` | Both | Known LAY-ORACLE issue. At seed 5, step 16 height was 80 versus 86 and the scrollable overflow also differed. |
| `grids_with_baseline_cells_after_every_change` | Both | Known LAY-ORACLE issue. The baseline grid reproduced the same height and overflow differences at seed 5, step 16. |
| `an_open_tooltip_tracks_the_scheme_in_place` | Both | SNAPSHOT-READ exposed a keyed row's second read of foreground color. The row-item fix and the red diagnostic are documented above. |
| `overlay_parts_need_their_root` | Both | Plain reproduced the known API stderr issue in `popover_panel_without_root.rs`. Cold compiled SNAPSHOT-READ's intermediate tooltip row and failed with E0277 on `Color: Eq`. The accepted bit-preserving row removes that build error. |
| `misplaced_parts` | Both | Plain reproduced the known API stderr issue in nine fixtures. Cold compiled the same intermediate tooltip row and failed with E0277. |
| `every_lend_to_user_code_is_counted` | Plain | SNAPSHOT-READ's computed callback delegation failed the source audit. Both modes passed the 14-test audit after the `with_borrow` correction. |
| `data_parts_require_their_own_parent` | Cold | SNAPSHOT-READ's intermediate tooltip row failed the trybuild library build with E0277. |

The issue ledger records the seven Taffy failures under K8 → LAY-ORACLE (D161) and the implementor-list stderr differences under ANNOUNCE → API. K8 verified that the November 30 pre-layout-change binaries passed the seven failing cases. [Issue ledger](../issues.tsv) and [K8 sweep triage](k8-r1-report.md).

After the exact RGBA round trip, all 10 `flow_overlay` tests passed plain and cold, including `an_open_tooltip_tracks_the_scheme_in_place`. Release tooltip open measured 0 setups, 0 unmounts and 4 bindings. Close measured 0 setups, 3 unmounts and 1 binding. These match the recorded counts in both modes. All three trybuild harnesses then passed plain and cold in the shared checkout, including the fixtures whose expected diagnostics API updated. The only sweep failures still outstanding after the targeted reruns are the seven LAY-ORACLE cases. No D158 fault remained in the affected targets.

### Final workspace check

`tools/check.sh` exited 1. All blockers in the last run were in API's in-progress D164 code-block changes. The file locations below refer to the source at the time each stage ran in the shared checkout. The complete output is in `docs/m10/snapshot-read-r2-check-verified.log`.

| Check | Owner | Blocker |
| --- | --- | --- |
| All-target build | API | `crates/shadcn/src/code_block.rs:12` re-exported private `HighlightedToken` and `TokenColors` (E0365) and imported missing `highlight_code` and `highlighted_lines` (E0432). |
| Formatting | API | Rustfmt reported differences in `crates/shadcn/src/code_block/highlighter.rs` and `crates/shadcn/src/code_block/highlighter/ansi.rs`. API had already corrected the earlier formatting findings in `gui/src/component/control/tests.rs` and `gui/src/devtools.rs`. |
| Shadcn clippy | API | `code_block.rs:436`, `:444` and `:446` referenced the undeclared `testing` feature. |
| Shadcn clippy | API | `code_block/highlighter.rs:104` triggered `large_enum_variant`. |
| Shadcn clippy | API | `code_block.rs:531` triggered `arithmetic_side_effects`. |

GUI and primitives clippy passed in the final run, as did the dependency bans. The scoreboard reported no new ratchet violation. All SNAPSHOT-READ regressions found by the sweep passed their fixed reruns. The patch is uncommitted for round 2 verification.
