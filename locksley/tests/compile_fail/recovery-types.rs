// A syntax error and a type error in a splice: both are reported, which shows that the
// expansion survives the syntax error.
use locksley::html;

struct NotRenderable;

fn main() {
    let _ = html! {
        a (dynamic)="about:blank" {}
        p { (NotRenderable) }
    };
}
