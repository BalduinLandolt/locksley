#![allow(dead_code)]

mod action {
    locksley::js_stubs! {
        "../js_actions/missing.js":
        fn menuLeft(x: Num) -> Str;
        fn anchorLeft() -> Num;
    }
}

fn main() {}
