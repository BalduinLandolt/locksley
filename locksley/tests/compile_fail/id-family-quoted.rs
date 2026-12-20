// A quoted id is unchecked and has no holes.
use locksley::html;

mod id {
    locksley::ids! { task-(i64) }
}

fn main() {
    let _ = html! {
        div # "task"-(1) {}
        p aria-labelledby=(#task-(1) # "x"-(2)) {}
    };
}
