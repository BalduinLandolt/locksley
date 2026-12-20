#![allow(dead_code, unused_imports)]

use locksley::{Signals, js};

#[derive(Signals)]
struct PageSignals {
    pop: String,
}

mod signal {
    pub(crate) use super::page_signals::*;
}

fn main() {
    let _ = js! { $pops != "" };
}
