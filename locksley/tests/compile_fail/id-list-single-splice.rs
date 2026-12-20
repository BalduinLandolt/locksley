// A value that is a single `#(expr)` is written `attr=(expr)`.
use locksley::{Id, html};

fn main() {
    let x = Id::new("x");
    let _ = html! {
        label for=#(x) { "Title" }
        p aria-labelledby=#(x) {}
    };
}
