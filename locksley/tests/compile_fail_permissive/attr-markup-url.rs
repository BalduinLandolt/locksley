// Markup in a URL attribute does not compile. (Without `strict-values`; with it the
// bound asks for a typed route and the message differs.)
use locksley::html;

fn main() {
    let markup = html! { b { "x" } };

    let _ = html! { a href=(markup.clone()) {} };
    let _ = html! { a href=[Some(markup.clone())] {} };
    let _ = html! { a href={ "/x" (markup.clone()) } {} };
}
