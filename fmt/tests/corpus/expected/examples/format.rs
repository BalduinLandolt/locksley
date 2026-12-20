//! Formatting helpers for prices, dates and counts, and the small components built from
//! them. Mostly Rust; the templates sit in match arms, closures and call arguments.

use locksley::{Html, html};

use crate::{Date, HitKind, Weekday};

/// A price in pence as `£12.50`.
pub fn price(pence: u32) -> String {
    format!("\u{a3}{}.{:02}", pence / 100, pence % 100)
}

/// `Tue 14 May`, or `Today` and `Tomorrow`.
pub fn date(date: Date) -> String {
    let today = crate::today();
    if date == today {
        "Today".to_owned()
    } else if date == today.next() {
        "Tomorrow".to_owned()
    } else {
        format!(
            "{} {} {}",
            weekday(date.weekday()),
            date.day(),
            month(date.month())
        )
    }
}

fn weekday(day: Weekday) -> &'static str {
    match day {
        Weekday::Mon => "Mon",
        Weekday::Tue => "Tue",
        Weekday::Wed => "Wed",
        Weekday::Thu => "Thu",
        Weekday::Fri => "Fri",
        Weekday::Sat => "Sat",
        Weekday::Sun => "Sun",
    }
}

fn month(month: u8) -> &'static str {
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    MONTHS[usize::from(month - 1)]
}

pub fn kind(kind: HitKind) -> &'static str {
    match kind {
        HitKind::Book => "book",
        HitKind::Author => "author",
        HitKind::Shelf => "shelf",
    }
}

/// `1 book`, `3 books`: the count and the noun.
pub fn count(count: usize, one: &str, many: &str) -> Html {
    match count {
        0 => html! { span.muted { "no " (many) } },
        1 => html! {
            "1 " (one)
        },
        _ => {
            let noun = many.to_owned();
            html! { (count) " " (noun) }
        }
    }
}

/// A labelled value, in a definition list or on its own.
pub fn labelled(label: &str, value: Html) -> Html {
    let row = |label: &str| html! { dt.label { (label) } };
    html! {
        div.labelled {
            (row(label))
            dd { (value) }
        }
    }
}

/// Price ranges as a list of chips; built in a `vec!` and joined.
pub fn price_chips(bounds: &[u32]) -> Vec<Html> {
    vec![
        html! { span.chip { "under " (price(bounds[0])) } },
        html! { span.chip { "any price" } },
        locksley::html! { span.chip { "over " (price(bounds[1])) } },
    ]
}

/// A date with the full form in the title.
pub fn date_tag(value: Date) -> Html {
    let full = format!("{}-{:02}-{:02}", value.year(), value.month(), value.day());
    wrap(
        "date",
        html! {
            time datetime=(full) title=(full) { (date(value)) }
        },
    )
}

fn wrap(class: &str, inner: Html) -> Html {
    html! { span.(class) { (inner) } }
}

/// Rendered on first use only.
pub fn colophon() -> impl locksley::Render {
    ::locksley::html_lazy! {
        p.colophon { "Set in Literata and printed on paper from responsible sources." }
    }
}

/// Multi-line Rust in a template: continuation lines move with their line.
pub fn opening_hours(days: &[(Weekday, Option<(u8, u8)>)]) -> Html {
    html! {
        dl.hours {
            @for (day, hours) in days {
                dt { (weekday(*day)) }
                dd {
                    (hours.map(|(open, close)| format!(
                        "{open}:00 to {close}:00",
                    )).unwrap_or_else(|| "closed".to_owned()))
                }
            }
        }
        p.small {
            "Hours on public
holidays vary."
        }
        pre.address {
            r#"Paper Lantern Books
4 Quill Lane"#
        }
    }
}

/// Not ours: someone else's macro and other delimiters stay as written.
pub fn foreign() -> String {
    let a = maud::html! { p{"maud"} };
    let b = html!(p{"parens"});
    let c = html![p{"brackets"}];
    format!("{a:?}{b:?}{c:?}")
}

macro_rules! chip {
    ($text:expr) => {
        html! { span.chip{($text)} }
    };
}

/// A call of a macro whose body holds a template.
pub fn genre_chips() -> Html {
    html! { div.chips { (chip!("Fiction")) (chip!("Poetry")) (chip!("Essays")) } }
}

/// A template nested in a splice of another.
pub fn maybe_signed(signed: bool) -> Html {
    html! {
        p {
            "Signed copy: "
            (if signed { html! { strong{"yes"} } } else { html! { "no" } })
        }
    }
}

pub fn nothing() -> Html {
    html! {}
}
