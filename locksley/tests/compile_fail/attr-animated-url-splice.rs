// `animate` and `set` write `values`, `to` and `from` into the attribute named by
// `attributeName`: where that is a URL attribute or not a literal, they take only literals.
use locksley::html;

fn main() {
    let url = "/books";
    let name = "href";
    let _ = html! { svg { a { animate attributeName="href" values=(url) {} text { "click" } } } };
    let _ = html! { svg { a { set attributeName="xlink:href" to=[Some(url)] {} } } };
    let _ = html! { svg { a { animate attributeName=(name) from="/" to={ "/a/" (url) } {} } } };
}
