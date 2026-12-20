// With the feature `strict-values`, the block form `#{ .. }` of an element id is an error.
use locksley::html;

fn main() {
    let n = 3;
    let _ = html! {
        div #{ "row-" (n) } {}
    };
}
