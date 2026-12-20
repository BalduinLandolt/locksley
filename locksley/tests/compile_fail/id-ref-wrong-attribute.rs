// `#name` values are only for id-reference attributes.
use locksley::html;

mod id {
    locksley::ids! { note }
}

fn main() {
    let _ = html! {
        p title=#note {}
        p "for"=#note {}
        p #note {}
    };
}
