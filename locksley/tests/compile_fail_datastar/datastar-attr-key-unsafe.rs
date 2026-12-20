// `data-attr:` keys that set code (event handlers, `srcdoc`) do not compile.
use locksley::html;

fn main() {
    let _ = html! { button data-attr:onclick=js!{ 1 } {} };
    let _ = html! { button data-attr:onpointerdown=js!{ 1 } {} };
    let _ = html! { iframe data-attr:srcdoc=js!{ "x" } {} };
}
