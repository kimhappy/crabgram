use rstest::rstest;

#[rstest]
#[cfg_attr(miri, ignore = "trybuild runs rustc, which Miri cannot")]
fn mistakes_fail_to_compile() {
    trybuild::TestCases::new().compile_fail("tests/ui/*.rs");
}

#[rstest]
#[cfg_attr(miri, ignore = "trybuild runs rustc, which Miri cannot")]
fn edge_cases_compile() {
    trybuild::TestCases::new().pass("tests/pass/*.rs");
}
