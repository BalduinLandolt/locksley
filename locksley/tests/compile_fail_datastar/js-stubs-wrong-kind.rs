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
    locksley::js_stubs! {
        "../js_actions/menu.js":
        fn menuLeft(x: Num) -> Str;
        fn anchorLeft() -> Num;
    }
    locksley::js_stubs! {
        "../js_actions/press.js":
        fn pressStart();
        fn pressReleased();
    }
    locksley::js_stubs! {
        "../js_actions/many.js":
        fn eightArguments(a: Num, b: Num, c: Num, d: Num, e: Str, f: Str, g: Bool, h: Any);
    }
}

fn main() {
    // `menuLeft` takes a number.
    let _ = js! { @menuLeft($title) };
    // `menuLeft` returns a string.
    let _ = js! { $open = @menuLeft(1) };
}
