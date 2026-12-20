// Without the feature `strict-values`, element ids may be strings and the block form is
// allowed.
use locksley::html;

fn main() {
    let name = String::from("row-1");
    let n = 3;
    let _ = html! {
        div #(name) {}
        div #("literal") {}
        div #{ "row-" (n) } {}
    };
}
