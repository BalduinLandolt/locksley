// A string literal with a suffix in `js!`: a value and a quoted id, then in a template.
use locksley::{html, js};

fn main() {
    let _ = js! { "a"b == "c" };
    let _ = js! { # "Name"b };
    let _ = html! { p data-text=js!{ "c"d } {} };
}
