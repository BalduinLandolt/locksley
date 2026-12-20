//! Compile errors against the stubs `build.rs` generates from `js/actions/`: an unknown
//! function, a wrong arity, a wrong argument kind, and an unused export under
//! `#![deny(dead_code)]`; plus a case that compiles. The cases include the stubs with
//! `include!(locksley_build_fixture::stubs_path!())`, since a trybuild case is its own
//! crate without this crate's `OUT_DIR`.
//!
//! The `.stderr` files depend on rustc's output; after a toolchain bump, regenerate them
//! with `TRYBUILD=overwrite` and review the diff.

#[test]
fn stubs_check_calls() {
    let cases = trybuild::TestCases::new();
    cases.compile_fail("tests/compile_fail/*.rs");
    cases.pass("tests/pass/*.rs");
}
