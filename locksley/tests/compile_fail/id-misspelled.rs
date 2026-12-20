// A literal id that is not declared: rustc's error at the id.
use locksley::html;

mod id {
    locksley::ids! { page-title }
}

fn main() {
    let _ = html! {
        h1 #page-titel { "Tasks" }
        h1 #page-title { "Tasks" }
    };
}
