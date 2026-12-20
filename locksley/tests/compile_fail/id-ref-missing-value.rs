// An id-reference attribute without an id value.
use locksley::html;

fn main() {
    let open = true;
    let _ = html! {
        label for { "Title" }
        button popovertarget[open] {}
        p aria-labelledby={ "a" } {}
    };
}
