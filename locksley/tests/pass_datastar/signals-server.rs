#![deny(dead_code)]

//! `signals-unused.rs` with `#[signals(server)]` on the field only the server reads: no
//! `dead_code` error.

use locksley::{Signals, js};

#[derive(Signals)]
pub(crate) struct PageSignals {
    pub(crate) pop: String,
    #[signals(server)]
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
