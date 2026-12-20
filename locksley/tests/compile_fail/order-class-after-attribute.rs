// An element's `#id` and `.class`es come before its named attributes: a
// class after an attribute is an error with the reordered element. Toggled classes,
// several misplaced items and unnamed elements too.
use locksley::html;

mod class {
    pub(crate) const LEAD: &str = "lead";
    pub(crate) const OPEN: &str = "open";
    pub(crate) const WIDE: &str = "wide";
    pub(crate) const CARD: &str = "card";
}

mod id {
    locksley::ids! { title }
}

fn main() {
    let is_open = true;
    let _ = html! {
        p title="x" .lead {}
        details open[is_open] .open[is_open] { "x" }
        input type="text" .wide name="n" #title;
        .card title="x" .lead { "x" }
    };
}
