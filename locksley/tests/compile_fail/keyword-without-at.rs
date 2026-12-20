// Derived from maud-0.28.0/tests/warnings/keyword-without-at.rs.
use locksley::html;

fn main() {
    html! {
        if {}
        else {}
        for {}
        while {}
        match {}
    };
}
