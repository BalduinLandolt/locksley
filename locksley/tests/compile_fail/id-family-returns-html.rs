// A family's function must return an `Id`: a hand-written one returning markup is
// rejected where it is used.
use locksley::html;

mod id {
    use locksley::{html, Html};

    pub fn row__(_n: i32) -> Html {
        html! { b onclick="x()" {} }
    }
}

fn main() {
    let n = 1;
    let _ = html! { p #row-(n) {} };
}
