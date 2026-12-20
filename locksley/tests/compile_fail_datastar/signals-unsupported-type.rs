#![allow(dead_code)]

use locksley::Signals;

struct Nested {
    a: bool,
}

#[derive(Signals)]
struct PageSignals {
    deadline: Option<String>,
    big: u64,
    nested: Nested,
}

fn main() {}
