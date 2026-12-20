// A literal class without a constant of that name: rustc's error at the class.
use locksley::html;

mod class {
    pub(crate) const LIST_PANE: &str = "list-pane";
}

fn main() {
    let _ = html! {
        div.list-panel {}
        div.list-pane {}
    };
}
