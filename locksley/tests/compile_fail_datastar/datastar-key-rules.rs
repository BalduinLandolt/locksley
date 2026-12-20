// Required and forbidden keys, an empty key (Datastar ignores the attribute), a `.` in
// a key that is not a signal path, and a key starting with `:`.
use locksley::{html, js};

fn main() {
    // A value every Datastar value attribute takes (`null` has the kind `Any`).
    let e = js! { null };
    let _ = html! {
        button data-on=(e) {}
        p data-show:x=(e) {}
        div data-init:x=(e) {}
        div data-init:__delay.1s=(e) {}
        button data-on:click.x=(e) {}
        button data-on::click=(e) {}
    };
}
