// Rust lexes `"a"b` as one literal with a suffix, which would be dropped.
use locksley::html;

mod id {
    locksley::ids! { hint }
}

fn main() {
    let _ = html! { p "title"xyz="t" {} };
    let _ = html! { input value="x"required; };
    let _ = html! { p title={ "a"b (1) } {} };
    let _ = html! { p."md:flex"hidden {} };
    let _ = html! { p # "Intro"hidden {} };
    let _ = html! { label for=# "Name"hidden {} };
    let _ = html! { p aria-labelledby=(# "Name"b #hint) {} };
    let _ = html! { p { "Total: "b { "3" } } };
}
