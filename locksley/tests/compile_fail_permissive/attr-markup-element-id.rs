// An element's `#(expr)` is text: markup in it does not compile. (Without
// `strict-values`; with it the value must be an `Id`.)
use locksley::html;

fn main() {
    let markup = html! { b { "x" } };

    let _ = html! { p #(markup) {} };
    let _ = html! { p #(&markup) {} };
}
