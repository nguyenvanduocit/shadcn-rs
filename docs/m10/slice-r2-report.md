# SLICE round 2

Round 2 is recorded in the guard. Issues 119 and 122 are resolved. The orchestrator owns verify review.

## F1. Expired model handles

The caller can own the displayed signal while the component owns the binding's write destination. The original child-unmount repro panicked at `reactive/runtime.rs:735` on its first late `set(2)`. The binding now checks both slots. Its tracked and untracked reads and borrowed read return `Option`. An expired update skips the caller's mutation closure. If the model callback disposes the binding during a write, the bind callback is skipped. Independently, `Callback::call` gates delivery on the callback owner's lifetime.

The GUI repro now passes. A generated test exercises 32 combinations of binding disposal, callback disposal, set and update, checking the source and callback delivery after every step. It includes the live binding with an expired callback that a sleeping list can retain. A shadcn scenario unmounts both widgets and attempts writes through their retained tabs and select primitives. Neither parent model changes.

## F2. Colours and changing inputs

Select used to save the palette while building its trigger, viewport and rows. The root now runs once. Theme-only colours bind to palette roles. Focus, hover, selection and highlight read their inputs in the relevant property bindings, and trigger padding reads the installed design. The label, separator, chevron and check follow the same rule. The root accepts fixed or bound disabled, required and invalid values. Form demos supply a closure for field validity. The flag test checks all eight combinations on the mounted accessibility node.

Command rows previously kept setup colours across a scheme switch even when their structural key stayed the same. Group text, highlighted rows and separators now bind their colours. The combobox demo checkbox follows its selected framework and scheme, and the create-item icons follow the scheme. The demo regression uses the actual checkbox builder inside a combobox row. Before the fix the switched checkbox background was approximately 0.091 grey and the fresh dark checkbox was 0.898. The highlighted option was 0.961 versus 0.149.

The remaining command inputs supplied by a legacy parent rebuilding the description (`max_h`, names, sections, replacement row builder and footer) fall under the K8 bridge rule. Their setup captures are separate from a scheme change on an already mounted row.

## F3. Fresh-mount referee

D118 governs SLICE. The orchestrator deferred D119/ADR-0041 to K8. The ordinary per-frame checker preserves the current instances and their local state. The additional scenario compares the real painted output of two independently mounted fixtures, each with its own theme, scopes and model state.

Before changing select, `scheme_switch_reaches_the_select_trigger` failed with **fresh-scenario cold mismatch on select-trigger**. Live retained border RGBA (0.898, 0.898, 0.898, 1) and no background. The fresh dark mount had a white border at alpha 0.15 and white background at alpha 0.045. Both scenarios had settled successfully with the ordinary cold check enabled. The same referee caught the original combobox row. These were comparisons against independently constructed reference output.

For a PORT family, import `crates/shadcn/tests/support/scheme.rs` and call `assert_scheme_switch(fixture, names)`. The fixture constructs its model handles on each invocation. Give each sampled node a distinct semantic name and include the painted text or icon when testing ink. The helper switches the live fixture from light to dark, mounts the reference directly in dark, settles both with cold checking enabled, and identifies the node and differing property. Select samples the trigger, content, option, text and check, with the tabs list as a control. This referee covers the fixture's chosen state and named output.

For a changing input under C1, use the same two-mount comparison with a family-specific fixture and observation. For example, mount a select with `required = false`, set its bound signal to true in a scenario action, and settle. Independently mount the same fixture with a new signal initialized to true. Enable cold checking in both scenarios, keep scheme, design and selection equal, and compare the combobox node's `is_required()` in the two accessibility trees. Report the node, property and both values on failure. The existing `assert_scheme_switch` helper specializes this pattern to theme changes and paint. The [F3 escalation and ruling](slice-r2-f3-escalation.md) records why the generic per-frame check retains state.

## F4. Registry and behavioural assertions

The two registry tests that failed on SLICE entries now pass. Five closures have a fork rationale, and the removed select context is off the shared-cell list. The remaining process-state failure is APP issue 120, the unregistered GPU mutex in `examples/app/tests.rs`.

The million-row scenario follows the search field's accessibility active descendant after each ArrowDown and checks its option position alongside the two-row work bound. Deliberately omitting the key produced `Some(1)` where step zero required `Some(2)`.

The stronger select re-entry test failed inside the value callback because the list was still open. A successful single pick now closes before publishing the value, for either a pointer or keyboard pick. Refused picks stay open and multiple selections keep their existing behaviour. The callback observes the closed list, reopens it, and the settled model is open with exactly one layer.

## Local verification

| Target | Plain | `GUI_COLD_CHECK=1` |
| --- | --- | --- |
| gui `component::once` and `component::slice_tests` | 5 + 3 passed | 5 + 3 passed |
| primitives `slice` and `structure` filtered to `tabs_` | 7 + 12 passed | 7 + 12 passed |
| shadcn `slice`, `initially_open`, `parts_need_roots` | 19 + 32 + 77 passed | 19 + 32 + 77 passed |
| docs example `combobox_demo_row_follows_the_scheme` | 1 passed | 1 passed |
| gui `process_state` | 14 passed, APP issue 120 failed | 14 passed, APP issue 120 failed |

The final `tools/check.sh` run built the locked workspace with all targets. Clippy, dependency bans and scoreboard ratchets passed. The script exited 1 on rustfmt differences in FIELD-REC's `gui/src/field.rs` and `gui/src/window.rs`, and S9B's `gui/src/styled.rs` and `gui/tests/decoration.rs`. The log is `docs/m10/slice-r2-final-check.log`. The round is uncommitted.
