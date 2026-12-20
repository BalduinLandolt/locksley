// An id after a named attribute is an error. After a list-valued
// id-reference attribute with one id it was probably meant as a list (a forgotten
// bracket): the help shows the list first. On a single-id attribute or after another
// attribute only the reordered element is shown.
use locksley::html;

mod id {
    locksley::ids! { a, b, c, main }
}

fn main() {
    let _ = html! {
        p aria-labelledby=#a #b {}
        p aria-labelledby=#a #b #c { "x" }
        label for=#a #b {}
        p title="x" #main {}
    };
}
