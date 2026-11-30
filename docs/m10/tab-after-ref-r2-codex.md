# TAB-AFTER-REF round 2 · codex

**PASS.** All three round-one repros passed plain and with `GUI_COLD_CHECK=1`.

1. **Reversed groups — FIXED.** Shift+Tab from tail entered the external panel. Claude’s fixture visited x2 → panel → x1 → owner → x2 and returned in reverse order. The permanent regression checked every transition in both directions for both layouts. In `crates/gui/src/focus.rs`, `tab_order_in` orders physical children and attaches each layer root once to its resolved Tab parent after cycle breaking. Both directions use that tree. The seeded carrier test now varies group reversal and constructs the expected order independently from the two carriers and the selected target.
2. **Quadratic validation — FIXED.** The deep shared-carrier fixture recorded 321, 641 and 1,281 live builder visits at 32, 64 and 128 layers in each mode. The count brackets the production Tab-order call. Declaration intervals make descendant checks constant time per request, and child links remove the placement scan.
3. **Coverage nits — FIXED.** The replacement test puts a focusable gap between carriers and checks the stop after the panel on each placement. The allocation test checks that the bound target adds zero steady-frame reads and costs the same as a fixed target. Both measured 256 bytes. Issue 189 tracks that shared cost for RELEASE.

Run output excerpts common to plain and cold runs:

```text
test shift_tab_enters_external_panel_in_a_reversed_group ... ok
test forward_tab_from_x2 ... ok
test external_panel_follows_invoker_in_both_directions_in_reversed_groups ... ok
test seeded_dispatch_follows_carriers_across_presence_edits ... ok
Tab builder visits at 32/64/128 layers: [321, 641, 1281]
test focus::tests::tab_builder_visits_scale_with_layers_sharing_a_deep_carrier ... ok
test late_carrier_and_replacement_while_the_previous_carrier_leaves ... ok
steady UI bytes for a fixed and bound target: 256, 256
test bound_tab_target_adds_no_steady_frame_allocations ... ok
```

Deleted the temporary check file `crates/gui/tests/qa_tabafter_codex.rs` after both runs.
