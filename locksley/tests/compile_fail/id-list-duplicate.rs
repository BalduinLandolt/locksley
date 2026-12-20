// A name appears at most once in an id list.
use locksley::html;

mod id {
    locksley::ids! { title, subtitle }
}

fn main() {
    let _ = html! {
        section aria-labelledby=(#title #subtitle #title) {}
        td headers=(# "x" # "x") {}
    };
}
