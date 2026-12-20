// Attribute values are text: markup in a value does not compile.
use locksley::{HtmlLazy, Output, ToHtml, html};

struct Badge;

impl ToHtml for Badge {
    fn append_html_to(&self, output: &mut Output) {
        output.push_already_escaped("<b>badge</b>");
    }
}

fn main() {
    let markup = html! { b { "x" } };
    let condition = true;
    let lazy: HtmlLazy<_> = html_lazy_value();

    let _ = html! { p title=(html! { b { "x" } }) {} };
    let _ = html! { p title=(&markup) {} };
    let _ = html! { p title=[Some(markup.clone())] {} };
    let _ = html! { p.(markup.clone()) {} };
    let _ = html! { p title={ "a" (markup.clone()) } {} };
    let _ = html! { p title={ @if condition { (markup.clone()) } } {} };
    let _ = html! { p title=(Badge) {} };
    let _ = html! { p title=(lazy) {} };
    let _ = html! { a href=(markup.clone()) {} };
}

fn html_lazy_value() -> HtmlLazy<impl Fn(&mut Output)> {
    locksley::html_lazy! { "x" }
}
