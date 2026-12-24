#![deny(dead_code)]

//! Local signals (names starting with `_`) that only `js!` uses, through a `signal`
//! module that re-exports the derive's module, give no `dead_code` error. `_menu_x` is
//! next to `menu_x` and `local_signal_menu_x`, the name its helper would have.

use locksley::{Signals, js};

#[derive(Signals)]
pub(crate) struct PageSignals {
    pub(crate) _pop: String,
    pub(crate) menu_x: i64,
    pub(crate) _menu_x: i64,
    pub(crate) local_signal_menu_x: i64,
}

mod signal {
    pub(crate) use super::page_signals::*;
}

fn main() {
    let state = PageSignals {
        _pop: String::new(),
        menu_x: 0,
        _menu_x: 0,
        local_signal_menu_x: 0,
    };
    let _ = (
        state._pop,
        state.menu_x,
        state._menu_x,
        state.local_signal_menu_x,
    );
    let _ = js! { $_pop == "" && $menu_x > $_menu_x && $local_signal_menu_x > 0 };
}
