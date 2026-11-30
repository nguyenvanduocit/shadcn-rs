# PORT-menu round 2 — PASS

1. **FIXED · Prompt Input trigger labels (class 18).** In the actual demo, selecting “Claude Sonnet 4.5” and then “High” closed each menu and left the chosen value visible on its trigger. The two permanent single-composer scenarios also confirmed that the old labels disappeared. The trigger text now reads the radio groups’ model and effort signals in bindings at `crates/shadcn/examples/docs/pages/prompt_input.rs:59` and line 94.
2. **FIXED · wrong-parent navigation link (class 7, K6).** The permanent fixture `crates/shadcn/tests/ui/parts/navigation_link_in_another_panel.rs:17` contains the original nested placement. Both runs matched its expected E0277 at `.child(misplaced)`. The fixture also rejected insertion into another panel’s group on line 8 because the panel lifetimes differ. The permanent `typed_parts` test includes this fixture through its glob.

Both invocations exited 0. Selected output from `cargo test --locked -p shadcn --test qa_portmenu`:

```text
test composer::tests::picked_model_becomes_the_closed_trigger_label ... ok
test composer::tests::picked_effort_becomes_the_closed_trigger_label ... ok
test closed_triggers_show_both_picks ... ok
test tests/ui/parts/navigation_link_in_another_panel.rs ... ok
test wrong_parent_must_fail ... ok
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.67s
```

With `GUI_COLD_CHECK=1`:

```text
test composer::tests::picked_effort_becomes_the_closed_trigger_label ... ok
test composer::tests::picked_model_becomes_the_closed_trigger_label ... ok
test closed_triggers_show_both_picks ... ok
test tests/ui/parts/navigation_link_in_another_panel.rs ... ok
test wrong_parent_must_fail ... ok
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.68s
```

Deleted the temporary check file after both runs.
