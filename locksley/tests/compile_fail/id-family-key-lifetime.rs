// A key is `&'static str`: a `String` borrowed from data does not live long enough. (Alone
// in its file: rustc reports lifetimes only when the types check.)
use locksley::{html, id};

mod id {
    locksley::ids! { detail-pop-(&'static str) }
}

fn main() {
    let name = String::from("assignee");
    let _ = html! {
        div #detail-pop-(&name) {}
        div #detail-pop-(name.as_str()) {}
    };
    let _ = id!{detail-pop-(&name)};
    // Literals and constants are fine.
    let _ = id!{detail-pop-("assignee")};
}
