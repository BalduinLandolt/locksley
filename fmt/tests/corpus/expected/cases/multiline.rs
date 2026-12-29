//! Multi-line Rust fragments and literals: continuation lines move with their line.

use locksley::{Html, html};

pub fn multiline(items: &[&str], name: &str) -> Html {
    html! {
        div {
            @let joined = items
                .iter()
                .map(|item| item.to_uppercase())
                .collect::<Vec<_>>();
            (joined.join(
                ", ",
            ))
            p {
                "one
second line"
            }
            (format!("{name}
  stays as it is {}", name.len()))
        }
    }
}

pub fn attribute(items: &[&str]) -> Html {
    html! {
        button type="button" data-on:click=(items.join(
            ";",
        )) { "Go" }
    }
}

pub fn overflow(items: &[&str]) -> Html {
    html! {
        ul {
            li {
                input type="hidden" name="items" value=(items.iter()
                    .map(|item| item.trim())
                    .collect::<String>());
            }
        }
    }
}

pub fn wrapped(items: &[&str]) -> Html {
    html! {
        input
            type="hidden"
            value=(items.join(
                ";",
            ))
            name="items";
    }
}

pub fn raw() -> Html {
    html! {
        pre { r#"a "raw" literal"# }
    }
}
