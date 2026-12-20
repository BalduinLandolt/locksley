//! Control flow: `@if` chains, `@for`, `@while`, `@match` arms with and without commas
//! and guards, and `@let`.

use locksley::{Html, html};

pub enum Kind {
    A,
    B(u8),
    C,
}

pub fn control(flag: bool, items: &[u8], kind: Kind, mut n: u8) -> Html {
    html! {
        @if flag { "yes" } @else { "no" }
        @if flag {
            p { "yes" }
        } @else if items.is_empty() {
            p { "empty" }
        } @else {
            p { "other" }
        }
        @if flag { (items.len()) }
        @if items.len() > 3 && flag && items.iter().any(|item| *item > 10) {
            p { "many, and some are big" }
        }
        @for item in items { span { (item) } }
        @for (index, item) in items.iter().enumerate() { li { (index) ": " (item) } }
        @while n > 0 {
            (n)
            @let _ = { n -= 1; };
        }
        @let total: u32 = items.iter().map(|item| u32::from(*item)).sum();
        @match kind {
            Kind::A => "a",
            Kind::B(x) if x > 2 => { b { (x) } }
            Kind::B(x) => span.b { (x) }
            Kind::C => {
                @if flag { "c" } @else { (total) }
            }
        }
        @match n {
            0 => {}
            _ => { "n" }
        }
    }
}
