#[test]
fn overlay_parts_need_their_root() {
    trybuild::TestCases::new().compile_fail("tests/ui/overlay/*.rs");
}
