// A literal class without a constant of that name: rustc's error at the class.
use locksley::html;

mod class {
    pub(crate) const LIST_PANE: &str = "list-pane";
    pub(crate) const CARD··TITLE: &str = "card__title";
    pub(crate) const CARD__ACTIVE: &str = "card--active";
}

fn main() {
    let _ = html! {
        div.list-panel {}
        div.list-pane {}
        div.card__titel {}
        div.card__active {}
        div.card__title.card--active {}
    };
}
