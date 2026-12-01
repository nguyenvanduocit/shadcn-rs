// field: 1ba4976151f161c2
#[test]
fn field_1ba4976151f161c2() {
    let result = gui::field::replay(include_str!("click.log"), super::setup);
    assert_eq!(result, gui::field::Replayed::Clean);
}
