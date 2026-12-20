#![allow(dead_code)]

use locksley::{Signals, js};

#[derive(Signals)]
struct PageSignals {
    pop: String,
    count: i64,
    open: bool,
}

mod signal {
    pub(crate) use super::page_signals::*;
}

fn main() {
    // `==` needs two values of one kind.
    let _ = js! { $count == "3" };
    // `<` compares numbers.
    let _ = js! { $pop < 3 };
    // `&&` takes `Bool` values.
    let _ = js! { $pop && $open };
    // The branches of `? :` have one kind.
    let _ = js! { $open ? "a" : 1 };
    // The condition of `? :` is a `Bool`.
    let _ = js! { $pop ? "a" : "b" };
    // An assignment takes the signal's kind.
    let _ = js! { $count = "x" };
    // The condition of `if` is a `Bool`.
    let _ = js! { if $pop { $open = true } };
    // `? :` chooses values; statements choose with `if`/`else` (one error, not two).
    let _ = js! { $open ? el.focus() : el.blur() };
}
