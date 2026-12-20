// A family's function must return an `Id`: a hand-written one returning a `String` is
// rejected where it is used: as an element id, in an id reference and in `id!` (`js!`:
// `compile_fail_permissive_datastar/js-id-family-not-id.rs`).
use locksley::{html, id};

mod id {
    pub fn row__(n: i32) -> String {
        format!("row-{n}")
    }
}

fn main() {
    let n = 1;
    let _ = html! { p #row-(n) {} };
    let _ = html! { label for=#row-(n) {} };
    let _ = id! { row-(n) };
}
