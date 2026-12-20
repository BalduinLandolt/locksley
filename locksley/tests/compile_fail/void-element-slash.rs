// Derived from maud-0.28.0/tests/warnings/void-element-slash.rs.
use locksley::html;

fn main() {
    html! {
        br /
        // Make sure we're not stopping on the first error
        input type="text" /
    };
}
