//! The names of an app win over those of the code that a splice expands to.

use std::fmt;

use locksley::html;

enum Step {
    One,
}

impl fmt::Display for Step {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Step::One => f.write_str("one"),
        }
    }
}

struct Splice {
    text: &'static str,
}

const URL_REJECTED: &str = "rejected";

#[test]
fn a_splice_sees_the_names_of_the_app() {
    let markup = html! { (Step::One) " " (Splice { text: "splice" }.text) " " (URL_REJECTED) };
    assert_eq!(markup.into_string(), "one splice rejected");
}
