#![allow(dead_code)]

use locksley::Signals;

#[derive(Signals)]
struct PageSignals {
    r#type: String,
    new: bool,
}

fn main() {}
