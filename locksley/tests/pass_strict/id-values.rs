// With the feature `strict-values`, element ids take an `Id`: a family member, a computed
// `Id::new` or a reference to one.
use locksley::{Id, html};

mod id {
    locksley::ids! { row-(i64) }
}

fn main() {
    let name = String::from("row-1");
    let computed = Id::new(&name);
    let family = locksley::id! {row-(1)};
    let _ = html! {
        div #(family) {}
        div #(&family) {}
        div #(computed) {}
        div #(Id::new("literal")) {}
    };
}
