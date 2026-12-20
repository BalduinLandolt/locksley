#![allow(dead_code)]

use locksley::{Signals, html, js};

#[derive(Signals)]
struct PageSignals {
    detail_title: String,
}

mod signal {
    pub(crate) use super::page_signals::*;
}

fn main() {
    let name = "novel";
    let _ = html! {
        button data-on:click=js!{ (format!("$detail_title = '{name}'")) } { "Kopie" }
    };
    let close = String::from("$detail_title = ''");
    let _ = js! { $detail_title = ""; close };
}
