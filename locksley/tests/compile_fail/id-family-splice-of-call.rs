// A family has a literal form: `#book-(1)`, not a splice of its function or of `id!`.
use locksley::{html, id};

mod id {
    locksley::ids! { book-(i64), user-(i64)-access }
}

fn main() {
    let _ = html! {
        div #(id::book__(1)) {}
        label for=(id::book__(1)) {}
        p aria-labelledby=(#book-(1) #(id::user___access(2))) {}
        div #(id!{book-(1)}) {}
    };
}
