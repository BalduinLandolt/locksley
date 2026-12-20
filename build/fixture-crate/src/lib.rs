//! A test fixture for `locksley-build`: an app crate whose `build.rs` generates the stubs
//! for `js/actions/*.js`, and a view that calls each of them through `js!`. Its tests
//! render the view (`tests/render.rs`) and check the compile errors a wrong call gives
//! (`tests/compile_fail.rs`).

use locksley::{Html, Signals, html};

// `stubs_path!()`, the generated file's path, for the trybuild cases.
include!(concat!(env!("OUT_DIR"), "/stubs_path.rs"));

#[expect(
    dead_code,
    reason = "the fixture only needs the signal, not the struct"
)]
#[derive(Signals)]
struct RowSignals {
    menu_x: i64,
}

mod signal {
    pub(crate) use super::row_signals::*;
}

/// The stubs, as an app includes them: `js!` resolves `@name(..)` to `action::name`.
mod action {
    include!(concat!(env!("OUT_DIR"), "/actions.rs"));
}

/// A row calling every action of `js/actions/` (`eightArguments` also checks that the
/// stubs pass clippy under `just lint` and that a JSDoc code fence is no doctest).
pub fn row() -> Html {
    html! {
        li data-on:pointerdown=js!{ @pressStart() }
            data-on:pointerup=js!{ @pressReleased() }
            data-on:click=js!{ $menu_x = @anchorLeft() }
            data-style:--menu-x=js!{ @menuLeft($menu_x) }
            data-init=js!{ @eightArguments(1, 2, 3, $menu_x, "e", "f", true, null) } { "Row" }
    }
}
