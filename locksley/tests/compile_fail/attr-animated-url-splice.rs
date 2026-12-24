// `animate`, `animateTransform` and `set` take only literals in `values`, `to`, `from` and
// `by` where `attributeName`, the attribute they write to, is a URL attribute or no literal.
use locksley::html;

fn main() {
    let url = "/books";
    let name = "href";
    let _ = html! { svg { a { animate attributeName="href" values=(url) {} text { "click" } } } };
    let _ = html! { svg { a { set attributeName="xlink:href" to=[Some(url)] {} } } };
    let _ = html! { svg { a { animate attributeName=(name) from="/" to={ "/a/" (url) } {} } } };
}
