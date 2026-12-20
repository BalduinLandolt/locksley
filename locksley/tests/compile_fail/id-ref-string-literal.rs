// Id-reference attributes do not take string literals.
use locksley::html;

fn main() {
    let _ = html! {
        label for="new-title" { "Title" }
        button aria-controls="Not Checkable" {}
    };
}
