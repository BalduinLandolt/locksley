// `script` and `style` without a block write no end tag.
use locksley::html;

fn main() {
    let name = "Ada";
    let _ = html! { script src="/app.js"; p { (name) } };
    let _ = html! { style; };
}
