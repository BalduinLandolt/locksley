// Derived from maud-0.28.0/tests/absolute_paths.rs.
// Make sure `std` is available but the prelude isn't
#![no_std]
//! Maud's absolute-path tests: templates without the prelude.
extern crate std;

use locksley::html;

#[test]
fn issue_170() {
    let number = 42;
    let _ = html! { (number) };
}
