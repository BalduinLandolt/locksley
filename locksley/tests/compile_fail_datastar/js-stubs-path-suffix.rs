// The path takes no suffix, with and without stubs.
#![allow(dead_code)]

mod action {
    locksley::js_stubs! {
        "../js_actions/menu.js"x:
        fn menuLeft(x: Num) -> Str;
    }
}

mod no_stubs {
    locksley::js_stubs! {
        "../js_actions/menu.js"x:
    }
}

fn main() {}
