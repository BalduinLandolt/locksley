// The less common id-reference attributes do not take string literals either.
use locksley::html;

fn main() {
    let _ = html! {
        button commandfor="menu" {}
        input aria-activedescendant="option-1";
        input aria-errormessage="name-error";
        input aria-details="details";
        div aria-owns="list-a list-b" {}
        td headers="col-title row-3" {}
        div itemref="Not Checkable" {}
    };
}
