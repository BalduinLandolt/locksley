// `data-bind` with `__prop` sets only properties where any value is harmless, or a quoted
// property at the end of the name.
use locksley::{Signals, html};

#[derive(Default, Signals)]
pub(crate) struct PageSignals {
    pub url: String,
}

mod signal {
    pub(crate) use super::page_signals::*;
}

fn main() {
    let signals = PageSignals::default();
    let _ = html! {
        div data-signals=(signals) data-on:click=js!{ $url = "/" } {
            a data-bind:url__prop.href {}
            a data-bind__prop.href=$url {}
            div data-bind:url__prop.inner-h-t-m-l {}
            button data-bind:url__prop.form-action {}
            input data-bind:url__prop.valueasnumber;
            iframe data-bind:url__prop.srcDoc {}
            x-tags data-bind:url__prop.selected-tags__event.change {}
            x-tags data-bind:url__prop."selected-tags"__event.change {}
            x-tags data-bind:url__evnt.change__prop."selected-tags" {}
        }
    };
}
