// Directly inside `script` and `style` a value says what it is: text does not compile.
use std::fmt;

use locksley::{Output, ToHtml, Trusted, html, json};

struct Badge;

impl ToHtml for Badge {
    fn append_html_to(&self, output: &mut Output) {
        output.push("badge");
    }
}

struct Color;

impl fmt::Display for Color {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("red")
    }
}

fn main() {
    let name = "Ada";

    let _ = html! { script { "let x = \"" (name) "\";" } };
    let _ = html! { script { (String::from(name)) } };
    let _ = html! { script { ('a') } };
    let _ = html! { script { (Badge) } };
    let _ = html! { style { "a { color: " (Color) " }" } };
    let _ = html! { style { (json(name)) } };
    let _ = html! { svg { style { (name) } } };
    let _ = html! { p { (Trusted(name)) } };
    let _ = html! { p title=(Trusted(name)) {} };
}
