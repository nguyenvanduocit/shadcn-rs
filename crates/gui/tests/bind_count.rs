//! BIND-COUNT (D140): a PhaseBinding closure run counts in `bindings`.

use gui::prelude::*;
use gui::{Layer, Positioning, Scenario, Signal, TextField, deferred, div, text_input};

#[test]
fn phase_bindings_count_each_changed_source_once() -> Result<(), gui::ScenarioError> {
    let locked = Signal::new(false);
    let modal = Signal::new(false);
    let field = TextField::new("");
    let mut scene = Scenario::measuring(
        move || {
            div()
                .child(text_input(&field).read_only(move || locked.get()))
                .child(deferred(
                    Positioning::Fill,
                    div().layer(move || Layer::new().modal(modal.get())),
                ))
                .into_element()
        },
        200,
        100,
        1.0,
    )?;
    scene.settle()?;
    assert_eq!(scene.frame("steady")?.bindings, 0);
    scene.act("lock input", || locked.set(true));
    assert_eq!(scene.frame("only the input changed")?.bindings, 1);

    // Generate independent input and layer edits, including repeated values.
    let mut seed = 195_u32;
    let mut previous = (true, false);
    for _ in 0..32 {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        let next = (seed >> 31 != 0, seed & (1 << 30) != 0);
        scene.act("edit sources", || {
            locked.set(next.0);
            modal.set(next.1);
        });
        let expected = u64::from(previous.0 != next.0) + u64::from(previous.1 != next.1);
        assert_eq!(scene.frame("edited")?.bindings, expected);
        previous = next;
    }
    Ok(())
}
