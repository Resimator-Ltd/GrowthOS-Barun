#[test]
fn r04_gate_types_an_approval_made_or_copied_elsewhere_does_not_compile() {
    trybuild::TestCases::new().compile_fail("tests/compile-fail/*.rs");
}
