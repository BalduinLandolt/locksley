// `for=#name` refers to the id constant; a misspelling is rustc's error at the name.
use locksley::html;

mod id {
    locksley::ids! { new-title }
}

fn main() {
    let _ = html! {
        label for=#new-titel { "Title" }
        input #new-title;
    };
}
