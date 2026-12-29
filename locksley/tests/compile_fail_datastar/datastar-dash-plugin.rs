// The `data-on-*` plugins written as an event of `data-on`.
use locksley::{html, js};

fn main() {
    let e = js! { null };
    let _ = html! {
        div data-on:interval__duration.1s=(e) {}
        div data-on:intersect=(e) {}
        div data-on:signal-patch=(e) {}
    };
}
