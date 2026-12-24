// With the feature `strict-values`, URL attributes take literals and typed routes only.
use locksley::html;

fn main() {
    let url = String::from("/books");
    let _ = html! { a href=(url) {} };
    let _ = html! { a href=[Some(url.clone())] {} };
    let _ = html! { a href={ "/books/" (url) } {} };
    let _ = html! { iframe src=(url) {} };
    let _ = html! { form action=(url) {} };
    let _ = html! { button formaction=(url) {} };
    let _ = html! { svg { a xlink:href=(url) {} } };
    let _ = html! { iframe src={ "/b/" (url) } {} };
    let _ = html! { form action={ "/b/" (url) } {} };
    let _ = html! { button formaction={ "/b/" (url) } {} };
    let _ = html! { svg { a xlink:href={ "/b/" (url) } {} } };
    let _ = html! { a href=(&url) {} };
    let _ = html! { a href=[Some(&url)] {} };
    let _ = html! { a href=(7) {} };
    // The type is known only after the template.
    let link = |url| html! { a href=(url) {} };
    let _ = link(String::new());
}
