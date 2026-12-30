use locksley::{Signals, js, js::Route, json};

struct Save;

impl std::fmt::Display for Save {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("/save")
    }
}

impl Route for Save {}

#[derive(serde::Serialize)]
struct Filter {
    page: u64,
}

#[derive(Signals)]
struct PageSignals {
    title: String,
}

mod signal {
    pub(crate) use super::page_signals::*;
}

mod action {
    use locksley::js::{Any, Arg, Call, Str};

    pub fn show(x: impl Arg<Str>) -> Call<Any> {
        Call::new("show", [x.into_arg()])
    }
}

fn main() {
    let filter = Filter { page: 1 };
    // One thing is sent.
    let _ = js! { @post(Save, payload = $title, form) };
    let _ = js! { @post(Save, signals = all, payload = {}) };
    let _ = js! { @post(Save, payload) };
    // Names in an object.
    let _ = js! { @post(Save, payload = { a: 1, "a": 2 }) };
    let _ = js! { @post(Save, payload = { a: { "__proto__": 1 } }) };
    let _ = js! { @post(Save, payload = { $title }) };
    let _ = js! { @post(Save, payload = { title }) };
    let _ = js! { @post(Save, payload = { a-b: 1 }) };
    // Headers have checked names and one value.
    let _ = js! { @post(Save, headers = filter) };
    let _ = js! { @post(Save, headers = { "X Name": 1 }) };
    let _ = js! { @post(Save, headers = { accept: "a/b" }) };
    let _ = js! { @post(Save, headers = { Cookie: "a" }) };
    let _ = js! { @post(Save, headers = { "X-A": 1, "x-a": 2 }) };
    let _ = js! { @post(Save, headers = { "X-A": { b: 1 } }) };
    // Other options and positions take no object.
    let _ = js! { @post(Save, retryInterval = { a: 1 }) };
    let _ = js! { @show({ a: 1 }) };
    // The kinds.
    let _ = js! { @post(Save, payload = filter) };
    let _ = js! { @post(Save, payload = { a: @post(Save) }) };
    let _ = js! { @post(Save, headers = { "X-A": json(&filter) }) };
    let _ = js! { $title = json(&filter) };
    let _ = js! { @show(json(&filter)) };
    let _ = js! { @post(Save, payload = $title == json(&1)) };
    let _ = js! { @post(Save, payload = $title == "" ? json(&1) : 2) };
    let _ = js! { @post(Save, payload = $title == "" ? null : json(&1)) };
}
