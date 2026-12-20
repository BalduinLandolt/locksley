// A family shape that is not declared: rustc's error at the id, in every place (`js!` is in
// `compile_fail_datastar/js-id-family.rs`).
use locksley::{html, id};

mod id {
    locksley::ids! { task-(i64) }
}

fn main() {
    let _ = html! {
        div #tsk-(1) {}
        label for=#tsk-(1) {}
        p aria-labelledby=(#tsk-(1) #task-(2)) {}
    };
    let _ = id!{tsk-(1)};
    let _ = id!{task-(1)};
}
