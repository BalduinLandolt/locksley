// `data-attr:` keys that set `values`, `to` or `from` on an `animate` or `set` whose
// `attributeName` is a URL attribute or not known at compile time.
use locksley::html;

fn main() {
    let url = "/books";
    let name = "href";
    let _ = html! { svg { a { animate attributeName="href" data-attr:values=js!{ (url) } {} } } };
    let _ = html! { svg { a { animate attributeName="href" data-attr:to=js!{ (url) } {} } } };
    let _ = html! { svg { a { animate attributeName="href" data-attr:from=js!{ (url) } {} } } };
    let _ = html! { svg { a { set attributeName="xlink:href" data-attr:values=js!{ (url) } {} } } };
    let _ = html! { svg { a { set attributeName="href" data-attr:to=js!{ (url) } {} } } };
    let _ = html! { svg { a { set attributeName="href" data-attr:from=js!{ (url) } {} } } };
    let _ = html! { svg { a { set attributeName=(name) data-attr:to=js!{ (url) } {} } } };
    let _ = html! { svg { a { set data-attr:attributename=js!{ (name) } to=(url) {} } } };
}
