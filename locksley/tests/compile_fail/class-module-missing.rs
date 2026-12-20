// A literal class with no `class` module in scope.
use locksley::html;

fn main() {
    let _ = html! {
        p.greeting { "Hi" }
    };
}
