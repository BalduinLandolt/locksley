// Browsers lowercase attribute names; an uppercase key is written in kebab-case with
// `__case`.
use locksley::{html, js};

fn main() {
    // A value every Datastar value attribute takes (`null` has the kind `Any`).
    let e = js! { null };
    let _ = html! {
        div data-on:keyDown=(e) {}
        div data-signals:myKey=(e) {}
        p data-Show=(e) {}
        input data-bind:newTitle;
        div data-on:myEvent=(e) {}
    };
}
