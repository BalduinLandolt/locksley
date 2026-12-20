// Modifiers: unknown ones, on an attribute without any, missing or bad tags, repeated
// modifiers and flags, empty modifiers, `__case` without a key, and more than one
// `__prop` name.
use locksley::{
    datastar::{SignalName, Signals},
    html, js,
};

/// A signals object and a signal name, for the attributes that take those.
struct S;

impl std::fmt::Display for S {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("x")
    }
}

impl Signals for S {}

impl SignalName for S {}

fn main() {
    // A value every Datastar value attribute takes (`null` has the kind `Any`).
    let e = js! { null };
    let s = S;
    let _ = html! {
        button data-on:click__debounse.300ms=(e) {}
        p data-show__once=(e) {}
        button data-on:click__debounce=(e) {}
        button data-on:click__debounce.300ms.fast=(e) {}
        div data-signals:my-key__case.upper=(e) {}
        button data-on:click__once.300ms=(e) {}
        div data-ignore__self .card {}
        button data-on:click__once__once=(e) {}
        div data-signals__case.camel=(s) {}
        button data-on:click__debounce.300ms.leading.leading=(e) {}
        button data-on:click____once=(e) {}
        button data-on:click__=(e) {}
        input data-bind__prop.value.checked=(s);
    };
}
