// Derived from maud-0.28.0/tests/warnings/let-without-block.rs.
use locksley::html;

fn main() {
    html! {
        p.@let x = 1; {
            (x)
        }
    };
}
