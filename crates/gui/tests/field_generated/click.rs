// field: 623ee0420a719e93
#[test]
fn field_623ee0420a719e93() {
    let result = gui::field::replay(include_str!("click.log"), super::setup);
    assert_eq!(result, gui::field::Replayed::Clean);
}
