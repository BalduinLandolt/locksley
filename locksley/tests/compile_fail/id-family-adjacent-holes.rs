// Two holes side by side would render ambiguously (`1` `23` and `12` `3`): separate them
// with `-`.
use locksley::html;

mod id {
    locksley::ids! { a-(i64)-(i64) }
}

fn main() {
    let _ = html! {
        div #a-(1)(2) {}
        div #a-(1)-(2) {}
    };
}
