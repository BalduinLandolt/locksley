#![allow(dead_code)]

use locksley::js;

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
    let _ = js! { @menuLeft() };
    let _ = js! { @pressStart(1) };
}
