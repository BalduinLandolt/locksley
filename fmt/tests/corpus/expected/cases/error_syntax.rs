//! Templates with syntax errors are reported and left as they are; the other templates
//! of the file are formatted.

use locksley::{Html, html};

pub fn broken() -> Html {
    html! {
        p    { "text" }
        input type=;
    }
}

pub fn keyword() -> Html {
    html! { if true { "x" } }
}

pub fn fine() -> Html {
    html! { p { "formatted" } }
}
