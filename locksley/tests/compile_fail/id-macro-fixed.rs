// `id!` is for families; a fixed id is its constant.
use locksley::id;

mod id {
    locksley::ids! { page-title, task-(i64) }
}

fn main() {
    let _ = id!{page-title};
    let _ = id!{task-()};
    let _ = id!{task-(1) 2};
    let _ = id!{Task-(1)};
    let _ = id!{a-(1)(2)};
    let _ = id!{task-(1)};
}
