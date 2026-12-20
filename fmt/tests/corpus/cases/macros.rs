//! Templates in `macro_rules!` bodies are not formatted; a call of the macro is.

use locksley::{Html, html};

macro_rules! item {
    ($x:expr) => {
        html! { li{($x)} }
    };
}

pub fn list() -> Html {
    html! { ul { (item!("a")) (item!("b")) } }
}
