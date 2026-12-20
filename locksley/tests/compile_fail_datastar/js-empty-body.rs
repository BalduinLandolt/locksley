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
    // An empty body is reported by `js!`, not as a type error.
    let _ = js! { if $open {} };
    let _ = html! {
        div data-on:click=js!{ if $open { $pop = "" } else {} } {}
        // A statement that does not parse: only its own error, the others still typed.
        div data-on:click=js!{ $pop + 1; $pop = "" } {}
    };
}
