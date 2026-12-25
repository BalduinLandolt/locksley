// `data-attr:` keys that set code (event handlers, `srcdoc`) or a URL do not compile.
use locksley::html;

fn main() {
    let _ = html! { button data-attr:onclick=js!{ 1 } {} };
    let _ = html! { button data-attr:onpointerdown=js!{ 1 } {} };
    let _ = html! { iframe data-attr:srcdoc=js!{ "x" } {} };
    let _ = html! { a data-attr:href=js!{ "/x" } {} };
    let _ = html! { svg { a data-attr:xlink:href=js!{ "/x" } {} } };
}
