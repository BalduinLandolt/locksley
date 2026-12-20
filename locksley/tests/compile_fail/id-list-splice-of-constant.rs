// `#(id::X)` in an id list has a checked literal form, `#x`.
use locksley::html;

mod id {
    locksley::ids! { title, new-title }
}

fn main() {
    let _ = html! {
        p aria-labelledby=(#title #(id::NEW_TITLE)) {}
    };
}
