// Values that are needed, forbidden, or exclusive with a key.
use locksley::{datastar::SignalName, html};

struct Name;

impl std::fmt::Display for Name {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("title")
    }
}

impl SignalName for Name {}

fn main() {
    let x = 1;
    let name = Name;
    let _ = html! {
        p data-show {}
        div data-ignore=(x) {}
        input data-bind:title=(name);
        div data-signals {}
        div data-signals:open {}
        div data-ignore__self=(x) {}
    };
}
