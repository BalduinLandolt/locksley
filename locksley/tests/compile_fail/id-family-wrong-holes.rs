// The holes of a family: their number and their types are rustc's.
use locksley::{html, id};

mod id {
    locksley::ids! {
        task-(i64),
        row-(&'static str)-(i64),
    }
}

fn main() {
    let _ = html! {
        // Too many holes: another shape.
        div #task-(1)-(2) {}
        div #row-(1)-(2) {}
        // The wrong type.
        div #task-("x") {}
        div #task-(1.5) {}
    };
    let _ = id!{task-("x")};
}
