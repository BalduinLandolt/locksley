#![deny(dead_code)]

//! A patch of local signals, checked against `signal::_pop` and `signal::_menu_x`.

use locksley::Signals;

#[derive(Signals)]
pub(crate) struct PageSignals {
    pub(crate) _pop: String,
    pub(crate) _menu_x: i64,
}

#[derive(Signals)]
#[signals(patch)]
pub(crate) struct PopPatch {
    pub(crate) _pop: &'static str,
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
    let patch = PopPatch {
        _pop: "",
        _menu_x: 1,
    };
    assert_eq!(patch.to_string(), r#"{"_pop":"","_menu_x":1}"#);
}
