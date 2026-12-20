// List-valued id-reference attributes take ids, not strings; the error points at the
// value.
use locksley::html;

mod id {
    locksley::ids! { title }
}

fn main() {
    let some_str = "note";
    let _ = html! {
        p aria-labelledby=(vec!["a"]) {}
        p aria-labelledby=(&["a", "b"][..]) {}
        p aria-labelledby=[Some("a")] {}
        p aria-labelledby=(#title #(some_str)) {}
    };
}
