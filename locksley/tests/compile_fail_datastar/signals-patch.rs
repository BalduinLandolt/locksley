#![allow(dead_code)]

use locksley::Signals;

#[derive(Signals)]
struct PageSignals {
    pop: String,
    new_assignee: i64,
}

mod signal {
    pub(crate) use super::page_signals::*;
}

/// A field that names no declared signal, and one of the wrong kind.
#[derive(Signals)]
#[signals(patch)]
struct ComposerPatch {
    popp: &'static str,
    new_assignee: String,
}

fn main() {}
