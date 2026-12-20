// A list of one is written without parentheses: `attr=#a`, or `attr=(x)` for a splice.
use locksley::{Id, html};

mod id {
    locksley::ids! { a, task-(i64) }
}

fn main() {
    let x = Id::new("x");
    let _ = html! {
        p aria-labelledby=(#a) {}
        label for=(#a) { "Title" }
        p aria-labelledby=(#(x)) {}
        label for=(#task-(1)) {}
    };
}
