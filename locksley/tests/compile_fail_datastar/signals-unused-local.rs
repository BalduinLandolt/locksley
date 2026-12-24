#![deny(dead_code)]

//! `signals-unused.rs` for local signals (names starting with `_`): rustc does not
//! report unused `_` items, so the derive's helper constant carries the error.

use locksley::{Signals, js};

/// `_pop` is used by a `js!`; `_menu_x` by nothing.
#[derive(Signals)]
pub(crate) struct PageSignals {
    pub(crate) _pop: String,
    pub(crate) _menu_x: i64,
}

mod signal {
    pub(crate) use super::page_signals::*;
}

fn main() {
    let state = PageSignals {
        _pop: String::new(),
        _menu_x: 0,
    };
    let _ = (state._pop, state._menu_x);
    let _ = js! { $_pop == "" };
}
