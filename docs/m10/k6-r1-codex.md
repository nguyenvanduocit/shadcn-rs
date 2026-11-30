# K6 round 1 Codex review

**FAIL.** Three IMPORTANT findings reproduced through the public shadcn API.

1. **IMPORTANT · architectural · class 7. A trigger can be built outside its list, and a panel can be appended inside it.** In `crates/shadcn/src/tabs.rs:171`, the closure receives an owned list context. A caller can save it in a local variable, return from the closure, and then use `trigger` (line 251) and `IntoElement` (line 331) to put a tab beside the list. A second path needs no saved context. The same method returns a plain `Div`, whose `child` at `crates/gui/src/element.rs:2052` accepts a panel. Both tests below compiled, settled and found the misplaced part in the frame. The typed iterator checks only the children returned from the callback. Add compile-fail coverage for both public composition paths.
2. **IMPORTANT · architectural · classes 8, 9 and 18. A retained tab cannot bind its mandatory label.** The keyed row callback in `crates/shadcn/src/tabs.rs:184` runs when the row is built. A retained row receives new item data through its signal (`crates/gui/src/component/control.rs:84`), but `trigger` immediately converts the label to fixed text (tabs.rs:251). The custom trigger also requires a fixed accessible name (line 256). Changing key 1's label from First to Renamed left the new text absent after settling. The seeded permutation scenario derives labels from keys, so its labels never change. Cover a data edit with a stable key and check both visible text and accessible name.
3. **IMPORTANT · local · class 18. A keyboard-focused tab keeps the previous scheme's focus colour.** `trigger_look` snapshots `theme()` in `crates/shadcn/src/tabs.rs:354` and passes it to `focus_ring_on` at line 394. In `crates/shadcn/src/focus.rs:47` the focus flag switches between fixed colours. With focus held, switching from light to dark painted a border with red channel 0.63016. An independent dark mount with identical keyboard focus painted 0.45152. The existing scheme scenario does not drive keyboard focus. This capture predates K6 and persists in its extracted trigger styling.

## Acceptance evidence

- I ran the primitive and shadcn slice targets plain and with `GUI_COLD_CHECK=1`. Both runs passed all 7 primitive and 21 shadcn scenarios, including the class 4/8 reorder checks.
- I ran `cargo test --locked -p shadcn --test typed_parts`. All three fixtures matched the intended diagnostics (missing label argument, panel/trigger mismatch, and missing group-label method).
- `python3 tools/score.py --family slice` reported 13. The engineer recorded 20.79 s for the incremental docs build under concurrent load and eight passing measure cases. Those build and measure results are from the engineer's run.
- The select viewport/layer assembly uses a non-generic `content_tree(&dyn Parts, ...)`, and tab trigger styling uses non-generic `trigger_look`. I did not measure binary size or establish a code-size regression.

## Reproduction

`cargo test --locked -p shadcn --test poc_k6_typed_list` produced the following results. The two passing tests demonstrate successful construction and mounting of invalid structures. The temporary test file was removed after the run.

```text
test kept_row_rename_updates_the_tab_name ... FAILED
test misplaced_panel_compiles_and_mounts ... ok
test trigger_can_be_built_after_its_list_returns ... ok
test focused_trigger_uses_current_scheme ... FAILED

assertion failed: gui::inspect::find_text(&s.last().nodes, "Renamed").is_some()

assertion `left == right` failed
  left: Some(Color { r: 0.63016325, g: 0.63016325, b: 0.6301632, a: 1.0 })
 right: Some(Color { r: 0.4515192, g: 0.45151925, b: 0.4515192, a: 1.0 })

test result: FAILED. 2 passed; 2 failed; 0 ignored; 0 measured; 0 filtered out
```

```rust
use gui::prelude::*;
use gui::{Bind, Scenario, Signal};
use shadcn::tabs;

#[test]
fn misplaced_panel_compiles_and_mounts() {
    let mut s = Scenario::measuring(|| {
        tabs(Bind::default_value(1u8), |cx| {
            [cx.list(|l| [l.trigger(1, "First")])
                .child(cx.content(1).child("Misplaced panel"))]
        }).into_element()
    }, 400, 200, 1.0).unwrap();
    s.settle().unwrap();
    assert!(gui::inspect::find_text(&s.last().nodes, "Misplaced panel").is_some());
}

#[test]
fn kept_row_rename_updates_the_tab_name() {
    let items = Signal::new(vec![(1u8, "First")]);
    let mut s = Scenario::measuring(move || {
        tabs(Bind::default_value(1u8), move |cx| {
            [cx.list_each(move || items.get(), |v| v.0,
                |l, row| l.trigger(row.key(), row.item().1))]
        }).into_element()
    }, 400, 200, 1.0).unwrap();
    s.settle().unwrap();
    assert!(gui::inspect::find_text(&s.last().nodes, "First").is_some());
    s.act("Rename", || items.set(vec![(1u8, "Renamed")]));
    s.settle().unwrap();
    assert!(gui::inspect::find_text(&s.last().nodes, "Renamed").is_some());
}

#[test]
fn focused_trigger_uses_current_scheme() {
    use shadcn::theme::{Scheme, Theme, install};
    use std::{cell::Cell, rc::Rc};
    let border = |scheme, switch| {
        let handle = Rc::new(Cell::new(None));
        let put = handle.clone();
        let mut s = Scenario::measuring(move || {
            let put = put.clone();
            gui::component((), move |_| {
                let (theme, _) = install(Theme::default().scheme(scheme), shadcn::design::VEGA);
                put.set(Some(theme));
                let root = tabs(Bind::default_value(1u8), |cx|
                    [cx.list(|l| [l.trigger(1, "First")])]).into_element();
                move || root.clone()
            }).into_element()
        }, 400, 200, 1.0).unwrap();
        s.settle().unwrap();
        s.press(gui::NamedKey::Tab, gui::Modifiers::default());
        s.settle().unwrap();
        if switch {
            s.act("Dark", || handle.get().unwrap().update(|t| t.scheme = Scheme::Dark));
            s.settle().unwrap();
        }
        s.last().nodes.iter().find(|n| n.name == Some("tabs-trigger")).unwrap().look.border_color
    };
    assert_eq!(border(Scheme::Light, true), border(Scheme::Dark, false));
}

#[test]
fn trigger_can_be_built_after_its_list_returns() {
    let mut s = Scenario::measuring(|| {
        tabs(Bind::default_value(1u8), |cx| {
            let mut saved = None;
            let list = cx.list(|l| {
                saved = Some(l);
                [l.trigger(1, "Inside")]
            });
            [list.into_element(), saved.unwrap().trigger(2, "Outside").into_element()]
        }).into_element()
    }, 400, 200, 1.0).unwrap();
    s.settle().unwrap();
    assert!(gui::inspect::find_text(&s.last().nodes, "Outside").is_some());
}
```

## r2 verify

**PASS.** All four round-one cases gave the expected result both plain and with `GUI_COLD_CHECK=1`.

| Round-one finding | Verdict | Output in both runs and regression coverage |
| --- | --- | --- |
| Misplaced panel and escaped list context | FIXED | `panel_beside_triggers.rs ... ok` matched E0599 at the attempted `.child` on the scoped list. `escaped_list.rs ... ok` matched E0521 at `saved = Some(l)`, where the list context would leave its closure. Both fixtures exercise the original invalid operation. |
| Retained keyed tab label | FIXED | `kept_row_rename_updates_the_tab_name ... ok`. With the new bound-label argument, renaming key 1 displayed “Renamed”. The permanent slice test also checks that “First” disappears and the selected tab exposes “Renamed” to accessibility. |
| Focus colour after a scheme switch | FIXED | `focused_trigger_uses_current_scheme ... ok`. The keyboard-focused tab's painted border matched an independent dark mount. The permanent comparator also requires a visible ring and compares its paint. |

I ran `cargo test --locked -p shadcn --test poc_k6_verify --test typed_parts` in both modes. Each run passed both runtime tests and matched all ten trybuild diagnostics. I removed the temporary runtime test after verification.

## r3 verify

**PASS.** Issue 139 is verified on the shared tree. The open-group rename result includes the uncommitted LAYFIX change under separate review.

| Check | Observed result |
| --- | --- |
| Retained option rename | The option kept its node ID. “Poire” replaced “Pear” on screen and became the option’s AccessKit name. Closing the popup showed “Poire” on the trigger. |
| One required group label | `ContentCx::group` takes one label and inserts one heading before the item slots. Renaming the open group changed its visible heading and accessible name to “Fruits frais”. The label-less call in `group_without_label.rs` matched E0061 and E0277. |
| Keyed insert in a group | Inserting “Apple” before “Pear” left both options visible and raised the visible separator count from one to two. |
| Local verification | `cargo test --locked -p shadcn --test slice --test typed_parts` passed plain and with `GUI_COLD_CHECK=1`. Each run passed all 26 slice scenarios and matched all ten trybuild fixtures. `python3 tools/score.py --family slice` reported 13 legacy sites. |
