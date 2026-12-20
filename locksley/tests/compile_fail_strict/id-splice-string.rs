// With the feature `strict-values`, an element's `#(expr)` takes an `Id`, not a string.
use locksley::html;

fn main() {
    let name = String::from("row-1");
    let _ = html! {
        div #(name) {}
        div #("literal") {}
    };
}
