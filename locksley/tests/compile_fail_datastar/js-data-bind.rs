#![allow(dead_code)]

use locksley::{Signals, html};

#[derive(Signals)]
struct PageSignals {
    title: String,
    open: bool,
}

mod signal {
    pub(crate) use super::page_signals::*;
}

fn main() {
    let _ = html! {
        input data-bind=$titel;
        div data-show=$open {}
    };
}
