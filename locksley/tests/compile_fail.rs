// Derived from maud-0.28.0/tests/errors.rs.

//! Compile-fail cases: Maud's nine warning cases plus Locksley's recovery cases.
//!
//! Maud checks its cases on nightly only, because its rich diagnostics differ on stable.
//! Locksley's diagnostics are plain `compile_error!`s on every toolchain, so the cases run
//! unconditionally. The `.stderr` files depend on rustc's own output; after a toolchain
//! bump, regenerate them with `TRYBUILD=overwrite` and review the diff.
//!
//! The Datastar cases (`*_datastar/`) need the `datastar` feature, which Locksley's own
//! tests always have (self dev-dependency); the other cases do not depend on it. One
//! `TestCases` runs all directories, so they share one trybuild project.

use trybuild::TestCases;

#[test]
fn run_compile_fail() {
    let config = TestCases::new();
    config.compile_fail("tests/compile_fail/*.rs");
    #[cfg(feature = "datastar")]
    config.compile_fail("tests/compile_fail_datastar/*.rs");
    // The value checks of the feature `strict-values`: with it strings and the block form
    // are rejected in element ids and URL attributes (`compile_fail_strict/`) and `js!` ids
    // (`compile_fail_strict_datastar/`); without it they compile (`pass_permissive/`,
    // `pass_permissive_datastar/`). `compile_fail_permissive/` holds cases whose errors
    // differ under the feature (an extra error, or another message);
    // `compile_fail_permissive_datastar/` is the same for `js!`.
    #[cfg(not(feature = "strict-values"))]
    {
        config.compile_fail("tests/compile_fail_permissive/*.rs");
        config.pass("tests/pass_permissive/*.rs");
    }
    #[cfg(all(feature = "datastar", not(feature = "strict-values")))]
    {
        config.compile_fail("tests/compile_fail_permissive_datastar/*.rs");
        config.pass("tests/pass_permissive_datastar/*.rs");
    }
    // `pass_strict/` also keeps a pass case in the project with `strict-values`, so
    // trybuild always builds instead of only checking: a build adds notes to some
    // `.stderr` files (`id-new-invalid.stderr`).
    #[cfg(feature = "strict-values")]
    {
        config.compile_fail("tests/compile_fail_strict/*.rs");
        config.pass("tests/pass_strict/*.rs");
    }
    #[cfg(all(feature = "datastar", feature = "strict-values"))]
    config.compile_fail("tests/compile_fail_strict_datastar/*.rs");
    // Cases that must compile (with `#![deny(..)]` lints), the counterparts of
    // compile-fail cases.
    #[cfg(feature = "datastar")]
    config.pass("tests/pass_datastar/*.rs");
}
