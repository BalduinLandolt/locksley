// What rustc checks of a filter: the signals exist, a pattern is a string of Rust and never a
// `js!` value (which may hold a signal), and the attributes take only a filter.
use locksley::{Signals, html, js};

#[derive(Signals)]
struct PageSignals {
    pop: String,
}

mod signal {
    pub(crate) use super::page_signals::*;
}

struct E;

impl std::fmt::Display for E {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("{include: /x/}")
    }
}

impl locksley::datastar::Expression for E {}

fn main() {
    let pattern = js! { $pop.trim() };
    let text = "pop";
    let filter = js! { include = [$pop] };
    let _ = html! {
        pre data-json-signals=js!{ include = [$pup] } {}
        pre data-json-signals=js!{ include = (pattern) } {}
        pre data-json-signals=js!{ include = (1) } {}
        pre data-json-signals=js!{ text } {}
        pre data-json-signals=(E) {}
        pre data-json-signals=(js! { null }) {}
        pre data-json-signals=(js! { $pop == "" ? filter : filter }) {}
        p data-text=(filter) data-on:click=js!{ filter } {}
    };
}
