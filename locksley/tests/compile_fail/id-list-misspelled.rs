// Every `#name` in an id list refers to its constant; a misspelling is rustc's error at
// that item.
use locksley::html;

mod id {
    locksley::ids! { title, subtitle }
}

fn main() {
    let _ = html! {
        section aria-labelledby=(#title #subtitel) {}
    };
}
