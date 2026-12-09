// Append to crates/gui/tests/k4d_presence.rs to run the reproduced failure.
#[test]
fn a_hidden_descendant_does_not_end_its_rows_visible_exit() {
    let open = Signal::new(true);
    let ended = Rc::new(Cell::new(false));
    let cleaned = Rc::clone(&ended);
    let mut s = scenario(move || {
        let cleaned = Rc::clone(&cleaned);
        div()
            .child(show(
                move || open.get(),
                move || {
                    let cleaned = Rc::clone(&cleaned);
                    on_cleanup(move || cleaned.set(true));
                    leaving(div())
                        .width(100.0)
                        .height(20.0)
                        .child(text("leaving row"))
                        .child(div().display(Display::None))
                        .into_element()
                },
            ))
            .into_element()
    });
    assert!(shows(&s, "leaving row"));
    act(&mut s, "remove the row", || open.set(false));
    assert!(shows(&s, "leaving row"));
    assert!(!ended.get());
    wait(&mut s, ms(400));
    assert!(ended.get());
    assert!(!shows(&s, "leaving row"));
}
