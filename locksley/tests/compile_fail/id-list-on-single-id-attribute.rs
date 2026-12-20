// Single-id attributes take one id, not a list in parentheses.
use locksley::html;

mod id {
    locksley::ids! { a, b }
}

fn main() {
    let _ = html! {
        label for=(#a #b) { "Title" }
        button commandfor=(#a # "b") {}
    };
}
