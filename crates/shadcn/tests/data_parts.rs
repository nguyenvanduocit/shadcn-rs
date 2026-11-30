#[test]
fn data_parts_require_their_own_parent() {
    trybuild::TestCases::new().compile_fail("tests/ui/data/*.rs");
}
