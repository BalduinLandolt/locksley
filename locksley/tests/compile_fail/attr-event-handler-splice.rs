// Event handler attributes take only a literal: a splice, an option or a block would run
// text as script.
use locksley::html;

fn main() {
    let s = "go()";
    let id = 7;
    let _ = html! { button onclick=(s) {} };
    let _ = html! { button OnClick=(s) {} };
    let _ = html! { body onload=[Some(s)] {} };
    let _ = html! { button onclick={ "go(" (id) ")" } {} };
    let _ = html! { svg { animate onbegin=(s); } };
    let _ = html! { div onanimationend=(s) {} };
    let _ = html! { div onscrollsnapchange=(s) {} };
}
