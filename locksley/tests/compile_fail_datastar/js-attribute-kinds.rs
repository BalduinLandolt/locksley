#![allow(dead_code)]

use locksley::{Signals, html, js};

#[derive(Signals)]
struct PageSignals {
    pop: String,
    open: bool,
}

mod signal {
    pub(crate) use super::page_signals::*;
}

fn main() {
    let close = js! { $pop = "" };
    let _ = html! {
        // `data-show` takes a `Bool`.
        div data-show=js!{ $pop } {}
        // `data-text` takes text or a number.
        p data-text=js!{ $open } {}
        // A statement is not a value.
        div data-show=(close) {}
    };
}
