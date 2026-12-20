#![allow(dead_code)]

use locksley::Signals;

#[derive(Signals)]
struct PageSignals {
    menu__x: i64,
}

#[derive(Signals)]
struct Tuple(bool);

fn main() {}
