#![deny(dead_code)]

use locksley::{Signals, js};

#[derive(Signals)]
struct PageSignals {
    menu_x: i64,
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
    assert_eq!(js! { @pressStart() }.to_string(), "@pressStart()");
    assert_eq!(js! { @pressReleased() }.to_string(), "@pressReleased()");
    assert_eq!(js! { $menu_x = @anchorLeft() }.to_string(), "$menu_x = @anchorLeft()");
    assert_eq!(js! { @menuLeft($menu_x) }.to_string(), "@menuLeft($menu_x)");
    let _ = js! { @eightArguments(1, 2, 3, $menu_x, "e", "f", true, null) };
    let _ = PageSignals { menu_x: 0 }.menu_x;
}
