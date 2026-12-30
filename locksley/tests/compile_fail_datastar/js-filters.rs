// A filter is the value of `data-json-signals` and `data-on-signal-patch-filter` only, and
// these take nothing else.
use locksley::{Signals, html};

#[derive(Signals)]
struct PageSignals {
    pop: String,
    open: bool,
}

mod signal {
    pub(crate) use super::page_signals::*;
}

fn main() {
    let _ = html! {
        pre data-json-signals=js!{ $pop } {}
        pre data-json-signals=js!{ $pop = "" } {}
        pre data-json-signals=js!{ include = [$pop]; $pop = "" } {}
        pre data-json-signals=js!{} {}
        pre data-json-signals=$pop {}
        pre data-json-signals="{}" {}
        div data-on-signal-patch=js!{ $open = true } data-on-signal-patch-filter {}
        p data-text=js!{ include = [$pop] } {}
        button data-on:click=js!{ include = [$pop] } {}
        button data-on:click=js!{ if $open { exclude = [$pop] } } {}
    };
    let _ = html! {
        pre data-json-signals=js!{ include = [$pop], include = [$open] } {}
        pre data-json-signals=js!{ include = $pop } {}
        pre data-json-signals=js!{ include = "/^pop$/i" } {}
        pre data-json-signals=js!{ include = "/pop/" } {}
        pre data-json-signals=js!{ include = "pop"x } {}
    };
    let _ = html! {
        pre data-json-signals=js!{ include = /^pop$/ } {}
        pre data-json-signals=js!{ { include: /^pop$/ } } {}
        pre data-json-signals=js!{ includes = [$pop] } {}
        pre data-json-signals=js!{ include = ["pop"] } {}
        pre data-json-signals=js!{ include = [$pop.length] } {}
        pre data-json-signals=js!{ include = [$pop], $open } {}
        pre data-json-signals=js!{ include = [$pop] exclude = [$open] } {}
    };
}
