// Derived from maud-0.28.0/tests/warnings/attribute-missing-value.rs.
use locksley::html;

fn main() {
    html! {
        a href=
    };
}
