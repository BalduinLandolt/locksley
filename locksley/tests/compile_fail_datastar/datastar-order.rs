// Classes come before attributes, also Datastar ones. After a value the
// class is misplaced (the ordering error); after a modifier a `.` continues the name, so
// `.card` is a tag, and `__self` takes none.
use locksley::{html, js};

mod class {
    pub(crate) const CARD: &str = "card";
}

fn main() {
    let e = js! { true };
    let _ = html! {
        div data-show=(e) .card {}
        div data-ignore__self .card {}
    };
}
