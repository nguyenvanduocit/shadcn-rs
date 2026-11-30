#[test]
fn misplaced_parts() {
    trybuild::TestCases::new().compile_fail("tests/ui/parts/*.rs");
}
