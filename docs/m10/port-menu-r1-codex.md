# PORT-menu round 1 — FAIL

1. **IMPORTANT · stale model label (class 18).** In the Prompt Input demo, select “Claude Sonnet 4.5” from the “GPT-5” trigger. The panel closes, but the chosen model name disappears. `crates/shadcn/examples/docs/pages/prompt_input.rs:58` reads the model while constructing the description and line 81 inserts a fixed string. The mounted dropdown builds its trigger once at `crates/shadcn/src/dropdown_menu.rs:271`. Bind the displayed text to the model. The effort trigger uses the same pattern at lines 88 and 104.
2. **IMPORTANT · wrong-parent navigation link compiles (class 7, K6).** At `crates/shadcn/src/navigation_menu.rs:331`, building a link with the outer panel returns an ordinary `Element` carrying that item's behaviour. Line 355 accepts it directly as a child of a different navigation menu’s panel. The positive compile probe below succeeds where K6 requires a scope mismatch. Preserve the owning panel’s identity through placement and add this case to the compile-fail fixtures.

## Independent checks

The first test imports the actual demo and strips only the page and demo wrappers. The second requires only Rust type checking. Both produced the same outcome plain and with `GUI_COLD_CHECK=1`.

```rust
use gui::{Element, IntoElement, Scenario};
type Render = Box<dyn Fn() -> Element>;
type Shot = Scenario;
fn page(_: &str, content: impl IntoElement) -> Element { content.into_element() }
fn demo(_: &str, content: impl IntoElement) -> Element { content.into_element() }
#[allow(dead_code)]
#[path = "../examples/docs/pages/prompt_input.rs"]
mod composer;

#[test]
fn picked_model_becomes_the_closed_trigger_label() -> Result<(), gui::ScenarioError> {
    let render = composer::render();
    let mut s = Scenario::measuring(render, 800, 600, 1.0)?;
    s.settle()?;
    s.click_text("GPT-5")?;
    s.settle()?;
    s.click_text("Claude Sonnet 4.5")?;
    s.settle()?;
    assert!(s.locate("OpenAI").is_err(), "model menu closed");
    assert!(s.locate("Claude Sonnet 4.5").is_ok(), "trigger shows the selected model");
    Ok(())
}

#[test]
fn a_link_built_for_one_panel_compiles_as_another_panels_child() {
    use shadcn::*;
    let _outer = navigation_menu_content().body(|outer| {
        let misplaced = outer.link(navigation_menu_link(false, |()| {}).child("Wrong owner"));
        navigation_menu().default_value("inner").child(navigation_menu_list().child(
            navigation_menu_item("inner")
                .child(navigation_menu_trigger("Inner"))
                .child(navigation_menu_content().child(misplaced)),
        ))
    });
}
```

Output from `cargo test --locked -p shadcn --test qa_portmenu`:

```text
running 2 tests
test a_link_built_for_one_panel_compiles_as_another_panels_child ... ok
test picked_model_becomes_the_closed_trigger_label ... FAILED

failures:

---- picked_model_becomes_the_closed_trigger_label stdout ----

thread 'picked_model_becomes_the_closed_trigger_label' (15706160) panicked at crates/shadcn/tests/qa_portmenu.rs:20:5:
trigger shows the selected model
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace


failures:
    picked_model_becomes_the_closed_trigger_label

test result: FAILED. 1 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 2.19s

error: test failed, to rerun pass `-p shadcn --test qa_portmenu`
```

The temporary check file was deleted and its absence verified.

## Other evidence

All 119 tests in the five named suites passed in each mode. The optional release measurement was stopped after waiting for the shared build lock, so the measurement counts remain those in the author's report.

The primitive and styled suites exercise focus, keyboard navigation, typeahead, disabled rows, submenus, accessibility, Tab order, and cross-component flows. The navigation viewport binds its Tab target to the selected trigger on one deferred layer. The styled list retains zero gap and the link retains 8 px padding. The scoreboard exited 0 with zero menu legacy sites. Its cached full-workspace visual verdict was 21 hours old.
