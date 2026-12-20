// The block form of an element id is text: markup in it does not compile. (Without
// `strict-values`; with it the block form is rejected as a whole.)
use locksley::html;

fn main() {
    let markup = html! { b { "x" } };

    let _ = html! { p #{ (markup.clone()) } {} };
    let _ = html! { p #{ "row-" (markup.clone()) } {} };
}
