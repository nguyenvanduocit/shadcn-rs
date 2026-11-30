# PORT-rest round 1

The starting scoreboard at 7e9ed9bf counted 5 docs-app, 4 stress, 147 test and 21 gui-internal sites, with 2,773 tests workspace-wide.

| Area | Work and remaining coverage |
| --- | --- |
| GUI tests | Typed layout fixtures now build nested run-once components. Source and focus scenarios use structural controls and retain their assertions. Window lifetime and dispatch fixtures use run-once setup for effects and cleanup. Interaction and fork tests query the engine's fork state. |
| Internal GUI tests | Ported the wrapped scroller and component replacement fixtures in compositor tests and the active-row fixture in the windowed list tests. |
| shadcn tests | Swatches and providers build once. The theme and design overrides read the parent signal. The cold-only toaster uses the engine's fork state. |
| Docs and stress | Stress list scenes use virtual_each with retained row descriptions and bound theme colours. The grid's total is bound text. Remaining stress sites are the button variant, churn card and dashboard KPIs. Docs migration is pending. The two message-scroller demo hits belong to PORT-content under the explicit demo-page ownership rule. |
| K8 | Keep the tests of pure render, render-phase writes, render counts, render faults and prop comparison until K8 removes those mechanics. Keep the render diagnostics in app, devtools, inspect and engine until their producer is removed. The Component arms in layout identity, Lay and the referee share the current expander. |

The scoreboard includes several unrelated names. The cell-field audit's local Why enum classifies engine storage. The OKLCH oracle's component function parses colour arithmetic. The docs Part is a page section. The component-lint PartProps strings are Rust fixtures. These checks and types must survive K8.

## Engine dependency

The first move in `content_moved_onto_a_layer_and_back_keeps_its_instances` reset the counter to `n 0` after the scenario had incremented it to `n 1`. Replace the parent component expression in that existing test with the expression below, leaving the assertions and the scoped counter untouched, to reproduce. The original fixture remains in the checkout.

```rust
gui::component::once::component(move || {
    let content = div().key(7).child(counter(gui::Bind::default(), bump));
    gui::component::dynamic_view(move || floating.get(), move |up| {
        if *up {
            gui::deferred(gui::Positioning::Fill, content.clone()).into_element()
        } else {
            content.clone().into_element()
        }
    })
})
```

A changed dynamic-view key disposes its former branch. The binding on deferred_at can choose among layer positions, all of which place the child outside normal flow. The acceptance test requires one live instance as the user moves it in and out of flow. Filed against PORT-rest for the architect. The port lane stops at this contract.

Guard issue 154 tracks the relocation contract. Issue 155 tracks scoreboard classification. The original layer fixture passed both plain and cold using the same GUI library as the reproducer.

## Verification at the stop

At ec28380a the shared checkout counted docs-app 5 → 5, stress 4 → 3, tests 147 → 113 and gui-internal 21 → 18. The workspace test count rose from 2,773 to 2,798 during concurrent work. No test was removed. The measure command reported nine cases, zero regressions and one failed harness command. The workspace check encountered a type mismatch in the concurrent k4green_identity test at line 37.

The full typed_elements (14), sources (15), cold_focus_within (5), theme_groups (3) and theme_reactive (5) test targets passed both plain and cold. The port has not reached its acceptance criteria or review.

## Follow-up after D130

RELOCATE will provide `Positioning::InFlow` after POPFIX. The original layer-move fixture is intact. Running rustfmt on components.rs alone produced no Git diff.

Stress now has one scored site. The churn scene uses a show control around the card collection. Each card creates its checkbox model once per mount. The dashboard binds the active-customer count to its title text. The stress example passes `cargo check --locked -p shadcn --example stress`.

Both scenes also passed through the built stress inspector, plain and with GUI_COLD_CHECK=1. Churn mounted, unmounted and remounted its cards. The dashboard saved a customer edit, returned to Overview and displayed +574 in the card title.

| Remaining site | Dependency |
| --- | --- |
| stress/scenes.rs, grid_button | The displayed button changes from Outline to Default as its counter leaves zero, and back on Reset. PORT-base owns the button API, which currently takes a fixed variant. Issue 161 asks for a reactive variant on the same mounted button so changing its appearance preserves focus and transitions. |
| docs/docs/component.rs, demo_block | The Preview tab re-evaluates a family's opaque page-render closure to select a demo by filename. Rendering it once freezes direct signal reads, including the busy state and transcript in message_scroller. Preview needs a demo description that owns its changing values and structure inside the tab. The page families own those reads. |
| docs/docs/mod.rs, page_view | The gallery calls the same render closure and lifts its current demo list and playground into sections. Demo membership can change after setup, and verdict reloads must update badges while retaining tab selection and page state. This wrapper can run once when the page contract supplies reactive keyed demo membership, a reactive playground, and bound verdict output. |
| docs/docs/mod.rs, impl Part | The docs-local type is a table-of-contents section with a key, title and body. Issue 155 covers this false positive. |
| docs/pages/message_scroller.rs, scrolled and opening_tabs | Both sites belong to PORT-content's message-scroller demo, as specified in the family plan. |

The nine cases recorded for 472fac04 at 14:31 in measures.tsv all came from LAYOUT-MEASURE. The failed command was `cargo test -q --release --locked -p shadcn --test slice_measure -- --ignored --nocapture --test-threads=1`. Running it separately returned 101 during compilation of PORT-base's card.rs:23. The assignment called `into()` on a float and `LineHeight` lacks `From<f32>`. The original scoreboard discarded stderr, so the separate run establishes a reproduced failure, not the historical diagnostic. A later standalone run of the expanded overflow_measure also failed its newly added positioned_size_change case.

After card.rs switched to `LineHeight::Px`, the identical slice_measure command passed all three tests and printed ten cases.

POPFIX holds the guard claim for gui/tests/k4green_identity.rs. Its uncommitted alignment-anchor test passed NodeRef values into Positioning::Over while the placement fields still expected u64. The last commit touching the file was 24985d1b by nguyenvanduocit (K4GREEN/L2 checkpoint). The failing lines belong to the current POPFIX diff, independently of the PORT-rest edits.
