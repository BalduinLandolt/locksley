// Id-reference attributes take an `Id`, not a string; the error points at the value.
use locksley::html;

fn main() {
    let some_str = "new-title";
    let maybe = Some("note");
    let _ = html! {
        label for=(some_str) { "Title" }
        button popovertarget=[maybe] {}
    };
}
