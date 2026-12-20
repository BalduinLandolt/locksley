// Derived from maud-0.28.0/tests/warnings/dynamic-attribute-names.rs.
use locksley::html;

fn main() {
    let name = "href";
    html! {
        a (name)="about:blank" {}
    };
}
