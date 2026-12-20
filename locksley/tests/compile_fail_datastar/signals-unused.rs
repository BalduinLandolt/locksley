#![deny(dead_code)]

use locksley::{Signals, js};

/// `pop` is used by a `js!`; `menu_x` by nothing.
#[derive(Signals)]
pub(crate) struct PageSignals {
    pub(crate) pop: String,
    pub(crate) menu_x: i64,
}

mod signal {
    pub(crate) use super::page_signals::*;
}

fn main() {
    let state = PageSignals {
        pop: String::new(),
        menu_x: 0,
    };
    let _ = (state.pop, state.menu_x);
    let _ = js! { $pop == "" };
}
