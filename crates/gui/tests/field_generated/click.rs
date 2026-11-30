// field: f71cbdc1b6099b24
#[test]
fn field_f71cbdc1b6099b24() {
    let result = gui::field::replay(include_str!("click.log"), super::setup);
    assert_eq!(result, gui::field::Replayed::Clean);
}
