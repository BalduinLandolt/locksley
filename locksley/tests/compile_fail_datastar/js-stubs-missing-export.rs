#![allow(dead_code)]

// Each stub without its export is an error at the stub's name.
mod action {
    locksley::js_stubs! {
        "../js_actions/menu.js":
        fn menuLeft(x: Num) -> Str;
        // Misspelt.
        fn menuLefft(x: Num) -> Str;
    }
    locksley::js_stubs! {
        "../js_actions/unusual.js":
        // `export async function`.
        fn loadMore(page: Num);
        // Only in a line comment.
        fn hidden(a: Any);
    }
}

fn main() {}
