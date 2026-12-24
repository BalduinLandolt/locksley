// Spliced values must implement the attribute's value trait; rustc points at the value.
// An app `Expression` is only for the object forms: an attribute with a kind takes `js!`.
use locksley::{
    datastar::{Expression, SignalName},
    html,
};

/// Only an expression.
struct E;

impl std::fmt::Display for E {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("$x")
    }
}

impl Expression for E {}

/// Only a signal name.
struct Name;

impl std::fmt::Display for Name {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("title")
    }
}

impl SignalName for Name {}

fn main() {
    let e = E;
    let name = Name;
    // `data-nonce` takes a `Display` value, written escaped: an `Html` is not one.
    let markup = locksley::Html::from_already_escaped_const("<b>x</b>");
    let _ = html! {
        p data-show=("x") {}
        p data-show=(name) {}
        button data-on:click=(e) data-show=(e) {}
        div data-attr=(e) {}
        input data-bind=(e);
        div data-signals=(e) {}
        p data-text=[Some("x")] {}
        html data-nonce=(markup) {}
    };
    // A reference to another type is not a value either.
    let _ = html! {
        button data-on:click=(&e) data-show=(&name) {}
        p data-text=[Some(&name)] data-attr:title=(&name) data-attr:aria-expanded=(&name) {}
    };
}
