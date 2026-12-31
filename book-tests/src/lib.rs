//! The README and the book's chapters (`book/src/`) as doctests.
//!
//! Each file is the documentation of one empty module, so rustdoc compiles and runs its
//! Rust blocks. `just test` runs them twice: `cargo test --doc -p locksley-book-tests`
//! for the README and every chapter but one (they show the permissive default), and
//! `cargo test --doc -p locksley-book-tests --features strict-values` for the
//! `strict-values` chapter alone, whose `compile_fail` blocks fail only with the feature.
//! `tests/sync.rs` checks that this list and `book/src/SUMMARY.md` agree.

#[cfg(not(feature = "strict-values"))]
#[doc = include_str!("../../README.md")]
pub mod readme {}

#[cfg(not(feature = "strict-values"))]
#[doc = include_str!("../../book/src/introduction.md")]
pub mod introduction {}

#[cfg(not(feature = "strict-values"))]
#[doc = include_str!("../../book/src/tutorial/first-page.md")]
pub mod tutorial_first_page {}

#[cfg(not(feature = "strict-values"))]
#[doc = include_str!("../../book/src/tutorial/classes-and-ids.md")]
pub mod tutorial_classes_and_ids {}

#[cfg(not(feature = "strict-values"))]
#[doc = include_str!("../../book/src/tutorial/datastar-form.md")]
pub mod tutorial_datastar_form {}

#[cfg(not(feature = "strict-values"))]
#[doc = include_str!("../../book/src/tutorial/js-function.md")]
pub mod tutorial_js_function {}

#[cfg(not(feature = "strict-values"))]
#[doc = include_str!("../../book/src/how-to/classes-from-css.md")]
pub mod how_to_classes_from_css {}

#[cfg(not(feature = "strict-values"))]
#[doc = include_str!("../../book/src/how-to/ids-and-families.md")]
pub mod how_to_ids_and_families {}

#[cfg(not(feature = "strict-values"))]
#[doc = include_str!("../../book/src/how-to/id-references.md")]
pub mod how_to_id_references {}

#[cfg(not(feature = "strict-values"))]
#[doc = include_str!("../../book/src/how-to/signals.md")]
pub mod how_to_signals {}

#[cfg(not(feature = "strict-values"))]
#[doc = include_str!("../../book/src/how-to/js-actions.md")]
pub mod how_to_js_actions {}

#[cfg(not(feature = "strict-values"))]
#[doc = include_str!("../../book/src/how-to/axum.md")]
pub mod how_to_axum {}

#[cfg(not(feature = "strict-values"))]
#[doc = include_str!("../../book/src/how-to/routes.md")]
pub mod how_to_routes {}

#[cfg(not(feature = "strict-values"))]
#[doc = include_str!("../../book/src/how-to/move-from-maud.md")]
pub mod how_to_move_from_maud {}

#[cfg(not(feature = "strict-values"))]
#[doc = include_str!("../../book/src/reference/syntax.md")]
pub mod reference_syntax {}

#[cfg(not(feature = "strict-values"))]
#[doc = include_str!("../../book/src/reference/classes-and-ids.md")]
pub mod reference_classes_and_ids {}

#[cfg(not(feature = "strict-values"))]
#[doc = include_str!("../../book/src/reference/datastar.md")]
pub mod reference_datastar {}

#[cfg(not(feature = "strict-values"))]
#[doc = include_str!("../../book/src/reference/js.md")]
pub mod reference_js {}

#[cfg(feature = "strict-values")]
#[doc = include_str!("../../book/src/reference/strict-values.md")]
pub mod reference_strict_values {}

#[cfg(not(feature = "strict-values"))]
#[doc = include_str!("../../book/src/reference/formatting.md")]
pub mod reference_formatting {}

#[cfg(not(feature = "strict-values"))]
#[doc = include_str!("../../book/src/reference/checking.md")]
pub mod reference_checking {}

#[cfg(not(feature = "strict-values"))]
#[doc = include_str!("../../book/src/reference/lints.md")]
pub mod reference_lints {}

#[cfg(not(feature = "strict-values"))]
#[doc = include_str!("../../book/src/reference/crates-and-features.md")]
pub mod reference_crates_and_features {}

#[cfg(not(feature = "strict-values"))]
#[doc = include_str!("../../book/src/reference/coming-from-maud.md")]
pub mod reference_coming_from_maud {}

#[cfg(not(feature = "strict-values"))]
#[doc = include_str!("../../book/src/explanation/why-locksley.md")]
pub mod explanation_why_locksley {}

#[cfg(not(feature = "strict-values"))]
#[doc = include_str!("../../book/src/explanation/datastar-with-locksley.md")]
pub mod explanation_datastar_with_locksley {}
