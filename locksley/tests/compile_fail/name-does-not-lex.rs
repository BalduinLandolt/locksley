// Names that Rust does not lex: its error, then Locksley's with the way out.
use locksley::html;

mod id {
    locksley::ids! {
        "col-2__element",
        "card-",
        "Big_x",
        m-2e,
    }
}

fn main() {
    let _ = html! {
        p.col-2__element {}
    };
    let _ = locksley::id!{col-2__element};
}
