// `1.5s` lexes as one float literal: times are whole numbers with `ms` or `s`.
use locksley::{html, js};

fn main() {
    // A value every Datastar value attribute takes (`null` has the kind `Any`).
    let e = js! { null };
    let _ = html! {
        button data-on:click__throttle.1.5s=(e) {}
        p data-text=(e) {}
    };
}
