// A fixed id is not a family and a family is not a fixed id.
use locksley::html;

mod id {
    locksley::ids! {
        page-title,
        task-(i64),
    }
}

fn main() {
    let _ = html! {
        h1 #page-title-(1) {}
        h1 #task {}
        h1 #page-title {}
        h1 #task-(1) {}
    };
}
