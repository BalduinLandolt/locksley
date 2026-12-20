#![deny(dead_code)]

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
    // `menuLeft` is never called.
    let _ = js! { @pressStart() };
    let _ = js! { @pressReleased() };
    let _ = js! { @anchorLeft() };
    let _ = js! { @eightArguments(1, 2, 3, 4, "e", "f", true, null) };
}
