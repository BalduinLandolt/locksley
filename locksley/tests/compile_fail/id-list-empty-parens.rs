// `attr=()` does not start with `#`, so it is not a list of ids: it is a splice, and an
// empty one does not parse (as in Maud).
use locksley::html;

fn main() {
    let _ = html! {
        p aria-labelledby=() {}
    };
}
