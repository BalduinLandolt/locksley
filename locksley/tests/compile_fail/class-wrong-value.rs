// A class constant whose value differs from its name (an out-of-date `class` module).
use locksley::html;

mod class {
    pub(crate) const LIST_PANE: &str = "list-panel";
}

fn main() {
    let _ = html! {
        div.list-pane {}
    };
}
