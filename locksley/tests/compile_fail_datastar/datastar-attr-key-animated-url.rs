// `data-attr:` keys that set `values`, `to`, `from` or `by` on `animate`, `animateTransform`
// or `set` where `attributeName` is a URL attribute or not known at compile time, and the
// helps on other values there.
use locksley::html;

mod id {
    locksley::ids! { books }
}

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
    let _ = html! { svg { a { set attributeName="opacity" data-attr:attributename=js!{ (name) } to=(url) {} } } };
    let _ = html! { svg { a { set attributeName="href" to=#books {} } } };
}
