# PORT-form round 1

The family scoreboard fell from 158 legacy sites to zero. Input and textarea retain their editor when a parent changes the model, validation, placeholder or read-only state. Checkbox, switch and toggle allocate their interaction state in setup. Radio, number, toggle group, OTP, PIN, tags and combobox build their parts in the parent scope. The date and time editors retain their segments by key. A combobox and its list reuse the command/listbox navigation, search and virtual window.

The scoped components use typed row, column and stack slots for their controls, indicators and overlays. The field family retains CSS for responsive direction, caller-supplied flex children and sibling-dependent margins. Input groups retain CSS for arbitrary addons and editable flex sizing. Native select uses overlapping grid cells so the widest option sizes the control.

## Folded issues

| Issue | Change and evidence |
| --- | --- |
| 108 | Form label, control, message, field invalid state, orientation, description, legend, separator and error lists accept live values. Submitting the empty form shows its validation message. Editing the field clears it on the same editor. Rich description/link changes and the accessible label update while focus remains. Child-width fallthrough has its own engine repro, 208. |
| 109 | The library date picker composes a full-width button, popover and calendar, accepts a bound model and closes on selection. The submit flow presses the middle of the field and chooses day 12. |
| 110 | `ControlLabel` supplies the reciprocal naming and activation relations. The radio scenario checks one change, disabled activation, a nested button and a new control after remount. The terms label in the submit flow activates the checkbox. GUI-ATTR-LABEL supplies dispatch on the current carrier. |
| 111 | `shadcn::form` exposes required, minimum-length and email validators alongside submit. The APP and docs use the library rules. |
| 156 | The time-field fixture uses run-once models, keyed segments and live spin-button semantics. Its three scenarios cover partial reset, assistive stepping and read-only/disabled behavior. |
| 166 | The popup search field and opener were both carrying the opener reference. The button now owns it. The focus-return scenario and the field-first opener-relation regression pass plain and cold. |

## Cross-family work

- **190 and 198**. Input and textarea use GUI-TEXT-INPUT live settings. The read-only flow types `a`, rejects `b`, then accepts `c` on the same editor. Slider single-thumb and OTP naming use GUI-ATTR-LABEL optional attributes. The thumb-name removal regression runs with the other primitive controls.
- **200**. S9C's toggle gap and horizontal padding are 4 and 10. Joined/spaced toggle-group horizontal padding is 8/10. The select chevron retains its full muted-foreground color and the field tokens are preserved. The orchestrator owns the full Vega run and baseline ratchet when both ports are ready.
- **202**. File and time input used a fixed resting border after applying a bound one. The input border now follows the theme. CalendarDateAndTimePicker recovered from 87.5 to 100.0. InputFile recovered to 100.0.
- **207**, owner K8. A virtual row wrapping a dynamic component that returns a listbox option can introduce a second option. The command/combobox row declares its outer role directly. The original command accessibility snapshot passes.
- **208**, owner GUI-RESTYLE. The original parent style override on a fixed child did not track its own reads. Changing a mounted field to responsive yielded a 67.29 px child instead of its intrinsic width under 35 px. With the engine change, the original assertions pass plain and cold. The child returns to 70 px when the field switches back, and the editor retains focus. The test now runs by default.

## Verification

- All eight form flows pass plain and cold with zero ignored. The release measure gives identical work with one field and 50. Typing records 0 setups, 0 unmounts and 0 bindings. Checkbox activation records 0 setups, 0 unmounts and 4 bindings. The shadcn library, flow and measure targets also pass Clippy with warnings denied.
- Plain and cold primitive targets passed with 78 select/list scenarios, 44 form-control scenarios, 32 date scenarios and all three time-form scenarios. The million-row select/list/tree budgets and accessibility snapshots remain in the suite. A value-controlled select fixture now writes back on its owner's following turn.
- The form submission flow enters text, chooses a select and combobox value, activates a checkbox by label, chooses a date and submits. Additional scenarios exercise live read-only, label routing, a retained text field with live validation, moving an input-group addon deleting a reordered duplicate tag and repainting a focused editor across a scheme switch.
- The five compile-fail fixtures for a misplaced number step, toggle item, PIN slot, combobox items and tag parts pass. No existing menu fixture was edited.
- The command palette's three narrow library tests passed. Initial-value, callback and caret fixtures passed cold (32, 10 and 1).
- A 37-demo Vega comparison across calendar, input, OTP, form and field showed no baseline drops. NumberFieldFormDemo recovered to 98.3 after restoring its field-label line height and spacing. InputOTPFormDemo recovered to 99.8 after excluding empty error lists from the description's sibling spacing.

The final family verdict scored 98/100 across 108 demos. All 108 meet their Vega baseline, including all 11 input-group demos. `run.sh` exits 1 on its absolute threshold because FieldResponsiveDemo scores 36.7, equal to its existing 36.7 baseline. The separate per-demo baseline comparison exits 0, with no missing rows. Seven input-group demos initially fell when the addon padding check compared a resolved value with an unresolved default. Both sides now use resolved values, preserving user padding and the design default.

The final `python3 tools/score.py --measure --flows` exited 0 at 26431064 with 2,973 tests, form legacy 0, 27/27 flows plain and cold, and 52 measure cases with zero regressions or failed commands. The scoreboard's whole-toolkit Vega value (85, floor 96) comes from a day-old full run. The orchestrator will refresh that under issue 200. This round is ready for the port-lane Codex review.

## Shared hunks

- `crates/primitives/tests/dates.rs` changed the DateField alias, `field_look`, the DatePicker probe annotation, `time_look` and the DateRangePicker alias.
- `crates/primitives/tests/select_lists.rs` migrated the listbox/select/combobox/autocomplete/command and plain tree fixtures, including open refusal/deferred acceptance, focus return and a popup-field-first opener regression. Wide tree's reader count now uses a fork-local cell and counts every read. The million-row and virtual tree counter call sites use it. PORT-data owns the four virtual-tree constructor changes.
- `crates/primitives/src/select.rs` registers each live option-height signal and reads the anchor's measurement when positioning the popup. This fixes the cold disagreement between the trigger's 47 px minimum and the popup's 150 px minimum. `listbox.rs` and `command.rs` retain per-option references for active-descendant resolution. `direction.rs` exposes a tracked direction read for slider geometry. The keyboard path keeps its untracked read.
- `crates/shadcn/src/command.rs` shares list setup and row rendering with the combobox. Highlight changes update the mounted option. `crates/shadcn/src/select.rs` changes only the form-control implementation in addition to S9C's existing chevron hunk.
- `crates/shadcn/tests/initially_open.rs` changed only form imports and the combobox, radio, tag and number constructors. `callbacks.rs` changed the owned and replaced tag key handler fixtures. `parts_need_roots.rs` removed form orphan cases superseded by compile-time fixtures. The data-family changes in those files belong to PORT-data.
- The parked APP's `form.rs` uses the library validators, date picker, live field parts and associated labels. The orchestrator registered `cargo test -q --release --locked -p shadcn --test form_measure -- --ignored --nocapture --test-threads=1` in PORT-data's `tools/measures.txt`.

## Round 2

The review reproduced a lost change request in four caller-controlled components. The new public-API tests all failed plain and cold before the fix. A Space press on a checked checkbox, switch or toggle produced no callback. ArrowUp on a native select showing `"paid"` also produced no callback when the previous option was `""`.

The controls had each stored a fixed value in the bind while rendering a separate live prop. The fixed value suppressed the next request when the user chose it. The four controls now share `control_model`. In caller-controlled mode it compares the requested value with the current prop, then uses the GUI's `Bind::emit` to tell the owner. The model and default-value modes continue to use `once::use_model`. A search of the styled and primitive form controls found these four production sites. The time-field unit test uses a fixed value to exercise an owner that declines updates. Command's unbound default represents an action with no selected item, and its public model setter replaces that default.

The three boolean flows each receive exactly `[false, true]` after two Space presses. The native select receives exactly `["", "paid"]` after ArrowUp and ArrowDown. All 13 form flows, 44 primitive form-control scenarios and 32 date scenarios passed plain and cold. The slider direction flow also checks placement, keyboard and drag after a provider flip, and retains the same focused thumb without setup or unmount.

**Shared date fixture hunks (issue 211).** In `primitives/tests/dates.rs`, the stand-alone date-field model helper, date-field accessibility fixture, single-picker fixture, paired time and read-only date fixtures, range picker and its nested calendar now use run-once models. The two field renderers share keyed segments with bound text. The picker fixtures mount their popup on open, and the range calendar uses keyed weeks. The original six legacy component sites were at lines 858, 906, 1143, 1158, 1214 and 1234. The obsolete fixture props and imports were removed. The accessibility snapshots passed unchanged and both form and data report zero legacy sites. Issue 211 is fixed.

**Combobox verification.** Moving the highlight and choosing the next item takes 0 setups, 0 unmounts and 5 bindings at 50 and 1,000 options. Sharing each row's computed highlight predicate lowered the measured count from 77. The release harness also verifies that Enter selects Option 1. The command accessibility snapshot, all three command library tests and eight select slice scenarios passed plain and cold. The five combobox demos meet their Vega baselines. The additional CommandDemo comparison is 87.7 against 87.8 and is included in the orchestrator's full Vega check under issue 200.

The intermediate run passed 32 of 38 flows in both modes. All 13 form flows passed. The six failures belonged to PORT-data's round-2 work in `crates/shadcn/tests/flow_data.rs`.

- `style_defaults_resizable_fills_both_axes_and_respects_caller_size`
- `style_defaults_row_background_returns_to_the_caller_after_selection_and_hover`
- `style_defaults_sidebar_fills_its_parent_and_keeps_the_callers_background`
- `style_defaults_stepper_items_align_and_space_their_children`
- `style_defaults_carousel_accepts_absolute_position_on_its_region`
- `style_defaults_table_only_removes_the_last_bottom_border`

**Scoreboard.** The 21:02 round-2 verification row at `26431064` records 2,997 tests, zero form and data legacy sites, all 38 flows passing plain and cold, and 55 measurement cases with zero regressions or failed commands. The measure log at 21:07 records zero setups and unmounts across typing, checkbox activation and moving the combobox highlight, with 0, 4 and 5 bindings respectively. The final command `python3 tools/score.py --measure --flows --write --note 'PORT-form round 2 verification'` exited 0. The whole-toolkit Vega value in this row is from the earlier full run. Issue 200 remains with the orchestrator for a fresh comparison. Round 2 is ready for verification of the original review finding.
