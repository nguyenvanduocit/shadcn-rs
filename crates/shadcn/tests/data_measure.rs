//! Deterministic work in the windowed table and accordion.

use std::cell::Cell;
use std::rc::Rc;

use gui::component::once;
use gui::list::{Columns, ListState, Width};
use gui::prelude::*;
use gui::{Scenario, Signal};
use shadcn::{AccordionOptions, SectionItem, accordion, input, table_body_virtual, table_cell, table_row_on};

#[expect(clippy::print_stdout, reason = "score.py reads deterministic interaction counts")]
fn measure(
    scene: &mut Scenario,
    label: &str,
    keys: &Cell<u64>,
    act: impl FnOnce(&mut Scenario),
) -> Result<(u64, u64, u64), gui::ScenarioError> {
    keys.set(0);
    let before = gui::component::stats();
    act(scene);
    let frame = scene.frame(label)?;
    let after = gui::component::stats();
    let setups = after.setups.abs_diff(before.setups);
    let unmounts = after.unmounts.abs_diff(before.unmounts);
    let bindings = frame.bindings;
    let key_reads = keys.get();
    // The quiet test runner can leave a progress dot on the current line.
    println!("\nDATA-MEASURE {label}: setups {setups} unmounts {unmounts} bindings {bindings} key_reads {key_reads}");
    Ok((setups, unmounts, bindings))
}

#[test]
#[ignore = "score.py --measure"]
fn table_interactions() -> Result<(), gui::ScenarioError> {
    const ROWS: u64 = 100_000;
    let keys = Rc::new(Cell::new(0_u64));
    let counted = Rc::clone(&keys);
    let list = ListState::new(32.0);
    let reversed = Signal::new(false);
    let draft = Signal::new("editable".to_owned());
    let mut scene = Scenario::measuring(
        move || {
            let keys = Rc::clone(&counted);
            once::component(move || {
                let columns = Columns::new([Width::Fr(1.0)]);
                table_body_virtual(
                    &list,
                    || ROWS,
                    move |i| {
                        keys.set(keys.get().saturating_add(1));
                        if reversed.get() { ROWS - 1 - i } else { i }
                    },
                    move |row| {
                        let cell = if row.key() == 1 {
                            table_cell(input().model(draft).height(32.0))
                        } else {
                            table_cell(format!("Row {}", row.key()))
                        };
                        table_row_on(&columns, false, [cell.padding(0.0)]).height(32.0)
                    },
                )
                .width(320.0)
                .height(256.0)
            })
            .into_element()
        },
        320,
        256,
        1.0,
    )?;
    scene.settle()?;
    let (setups, unmounts, bindings) = measure(&mut scene, "scroll", &keys, |scene| {
        scene.act("one row", || list.scroll_to_row(1))
    })?;
    assert_eq!((setups, unmounts), (0, 0));
    assert!(bindings <= 3, "one-row scroll ran {bindings} bindings");
    #[cfg(not(debug_assertions))]
    assert!(keys.get() < (list.window().end - list.window().start) * 4);
    scene.settle()?;
    // In window coordinates: under the list's scroller a node's bounds are
    // in its content space (ADR-0048).
    let frame = scene.last();
    let input = gui::testing::window_bounds(
        frame,
        frame.walk().find(|n| n.name == Some("input")).expect("editable row"),
    );
    scene.click(input.x + 4.0, input.y + 4.0);
    scene.settle()?;
    assert_eq!(measure(&mut scene, "type", &keys, |s| s.type_text("x"))?, (0, 0, 0));
    assert_eq!(keys.get(), 0, "typing visited list keys");
    assert!(draft.get_untracked().contains('x'));
    measure(&mut scene, "sort", &keys, |scene| {
        scene.act("reverse", || reversed.set(true))
    })?;
    #[cfg(not(debug_assertions))]
    assert!(keys.get() < (list.window().end - list.window().start) * 128);
    Ok(())
}

#[test]
#[ignore = "score.py --measure"]
fn open_accordion_panel() -> Result<(), gui::ScenarioError> {
    let mut scene = Scenario::measuring(
        || {
            accordion(gui::Bind::default_value(None), AccordionOptions::default(), |root| {
                vec![root.item(SectionItem::new("one".to_owned()), |item| {
                    vec![item.trigger("Details"), item.content("Panel body")]
                })]
            })
            .into_element()
        },
        320,
        240,
        1.0,
    )?;
    scene.settle()?;
    let (x, y) = scene.locate("Details")?;
    let (setups, unmounts, bindings) = measure(&mut scene, "accordion", &Cell::new(0), |scene| {
        scene.click(x, y);
    })?;
    scene.settle()?;
    scene.locate("Panel body")?;
    assert_eq!((setups, unmounts), (0, 0));
    assert!(bindings <= 3, "D142: opening one panel ran {bindings} bindings");
    Ok(())
}
