// A literal directly inside `script` or `style` is written as it is, so it must not end the
// element or hide its end tag.
use locksley::html;

fn main() {
    let _ = html! { script { "let x = '</script>';" } };
    let _ = html! { style { @if true { "a::after { content: '</STYLE>' }" } } };
    let _ = html! { noscript { style { "a::after { content: '</noscript>' }" } } };
    let _ = html! { script { "<!-- old" } };
    let _ = html! { script { "let x = '<script>';" } };
}
