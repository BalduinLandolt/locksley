// A quoted attribute name must be a valid attribute name.
use locksley::html;

fn main() {
    let _ = html! { p "x onclick"="y" {} };
    let _ = html! { p "a=b"="y" {} };
    let _ = html! { p ""="y" {} };
    let _ = html! { p "a\"b"="y" {} };
    let _ = html! { p "a'b"="y" {} };
    let _ = html! { p "a/b"="y" {} };
    let _ = html! { p "a\tb"="y" {} };
    let _ = html! { p "a\nb"="y" {} };
}
