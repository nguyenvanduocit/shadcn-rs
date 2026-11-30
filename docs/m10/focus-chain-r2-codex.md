# FOCUS-CHAIN round 2 · Codex · PASS

| Item | Verdict | Verification |
|---|---|---|
| 1. Sibling close order | FIXED | The original round‑1 repro focuses B before closing both scopes. Both declaration orders returned focus to B’s trigger. |
| 2. Nested co-opening | FIXED | The permanent nested test returned focus to the outer button on inner close, then to the trigger on outer close, across all four modal combinations. |
| 3. Replacement-chain growth | FIXED | The 1,200-swap integration test passed its allocation bound and final trigger assertion in both modes. The engineer also reports one retained invoker at every iteration of the separate chain-length unit check. |
| 4. Region focus | FIXED | The original LAYER-POLICY repro kept the same focused handle after releasing the mounted region’s scope. |
| 5. Changed return target | FIXED | The original LAYER-POLICY repro kept focus inside during the A-to-B edit and restored to B on close. |
| 6. Generator coverage | FIXED | Seeds 1–8 call both fixtures at `crates/gui/tests/focus_chain.rs:367`. Each sibling can hold focus in either declaration order, and its distinct trigger is the expected result. The nested fixture requires the outer button on inner close before it checks the page trigger. Those assertions distinguish both round‑1 failures. |
| 7. Double publish | FIXED | Source verification. On the first publish the old path supplies the scope. On the second, `scope_of` preserves that scope for the same absent handle (`crates/gui/src/focus.rs:1012`). The unit test at line 1761 advances the change count twice and asserts the saved pair after each publish. The engineer reports it passed plain and cold. The review’s allowed commands covered integration tests only. |

## Local run output

Original repros, plain:

```text
test changed_restore_target_is_used_on_close ... ok
test removing_scope_preserves_region_focus ... ok
test closing_siblings_restores_the_focused_scopes_trigger ... ok

test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.81s
```

Original repros, `GUI_COLD_CHECK=1`:

```text
test removing_scope_preserves_region_focus ... ok
test changed_restore_target_is_used_on_close ... ok
test closing_siblings_restores_the_focused_scopes_trigger ... ok

test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.78s
```

Selected permanent test output, identical in both modes:

```text
test scopes_opening_together_capture_the_focus_taken_below ... ok
test replacement_history_stays_flat_over_1200_swaps ... ok
test seeded_scope_handoffs_and_batch_closes_match_history ... ok
test dropdown_dialog_toast_returns_focus_to_the_menu_trigger ... ok
```

Per mode, all 9 focus-chain tests, 9 layer-policy tests, 12 layer tests, and the dropdown/dialog/toast acceptance test passed. Deleted the temporary `crates/gui/tests/qa_focuschain_codex.rs` after both repro runs.
