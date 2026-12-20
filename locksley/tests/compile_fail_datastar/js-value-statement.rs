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
    // A value where a statement belongs does nothing.
    let _ = js! { if $open { "x" } };
    let _ = js! { $pop == "x"; $open = true };
    let _ = html! {
        button data-on:click=js!{ $pop == "x" } {}
        button data-on:click=js!{ el.focus(); evt.key } {}
    };
}
