#![allow(dead_code, unused_imports)]

use locksley::{Signals, html};

#[derive(Signals)]
struct PageSignals {
    pop: String,
    open: bool,
}

mod signal {
    pub(crate) use super::page_signals::*;
}

fn main() {
    let _ = html! {
        div data-show=js!{ if $open { $pop = "" } } {}
        p data-text=js!{ $pop = "x"; $pop } {}
        div title=js!{ $pop } {}
        input data-bind=js!{ $pop };
        div data-on:click=js!{} {}
        // A statement that did not parse: only its own error, not "one value".
        p data-show=js!{ $open + 1 } {}
    };
}
