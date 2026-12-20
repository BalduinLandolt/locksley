#![allow(dead_code)]

mod action {
    locksley::js_stubs! {
        "../js_actions/menu.js":
        fn menuLeft() -> Str;
        fn anchorLeft(x: Num) -> Num;
    }
}

fn main() {}
