// Derived from maud-0.28.0/tests/warnings/non-closed-element.rs.
use locksley::html;

fn main() {
    html! {
        p
    };
}
