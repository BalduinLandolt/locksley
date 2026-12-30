// Signals and `js!` values on attributes that are not Datastar's.
use locksley::{Signals, html};

#[derive(Signals)]
#[allow(dead_code)]
struct PageSignals {
    url: String,
}

mod signal {
    pub(crate) use super::page_signals::*;
}

fn main() {
    let _ = html! { input "data-bind__prop.href"=$url; };
    let _ = html! { input "data-bind__prop.href"=js!{ $url }; };
    let _ = html! { button onclick=$url {} };
    let _ = html! { svg { a { animate attributeName="href" values=$url {} } } };
}
