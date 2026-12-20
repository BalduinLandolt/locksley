#![allow(dead_code)]

use locksley::{Signals, js};

#[derive(Signals)]
struct PageSignals {
    title: String,
    open: bool,
}

mod signal {
    pub(crate) use super::page_signals::*;
}

mod action {
    include!(locksley_build_fixture::stubs_path!());
}

fn main() {
    // `menuLeft` takes a number.
    let _ = js! { @menuLeft($title) };
    // `menuLeft` returns a string.
    let _ = js! { $open = @menuLeft(1) };
}
