// `.(class::X)`, `#(id::X)` and `for=(id::X)` have a checked literal form.
use locksley::html;

mod class {
    pub(crate) const BOOK_LIST: &str = "book-list";
}

mod id {
    locksley::ids! { new-title }
}

fn main() {
    let active = true;
    let _ = html! {
        div.(class::BOOK_LIST) {}
        div.(crate::class::BOOK_LIST)[active] {}
        input #(id::NEW_TITLE);
        label for=(id::NEW_TITLE) {}
    };
}
