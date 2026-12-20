// An id no template uses is reported by `dead_code`.
#![deny(dead_code)]

use locksley::html;

mod id {
    locksley::ids! {
        used,
        unused,
        used-(i64),
        unused-(i64),
    }
}

fn main() {
    let _ = html! { p #used {} p #used-(1) {} };
}
