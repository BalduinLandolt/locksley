//! Templates as call arguments, in match arms, closures and nested blocks, and the
//! macro paths the formatter knows.

use locksley::{Html, html};

fn wrap(title: &str, body: Html) -> Html {
    html! {
        section {
            h2 { (title) }
            (body)
        }
    }
}

pub fn arguments() -> Html {
    wrap("Tiny", html! { p { "Hello" } })
}

pub fn last_argument(items: &[&str]) -> Html {
    wrap(
        "Long",
        html! {
            ul.items {
                @for item in items { li { (item) } }
            }
        },
    )
}

pub fn in_vec() -> Vec<Html> {
    vec![html! { b { "1" } }, html! { i { "2" } }, locksley::html! { u { "3" } }]
}

pub fn in_match(kind: u8) -> Html {
    match kind {
        0 => html! { span.zero { "none" } },
        1 => html! {
            span.one { "one" }
        },
        _ => {
            let label = format!("{kind}");
            html! { span.many { (label) } }
        }
    }
}

pub fn closures(items: &[&str]) -> Html {
    let row = |item: &str| {
        html! {
            li.row { a href={ "/items/" (item) } { (item) } }
        }
    };
    let lazy = ::locksley::html_lazy! { p { "later" } };
    html! {
        ul {
            @for item in items { (row(item)) }
        }
        (lazy)
    }
}

pub fn one_line_too_long(name: &str) -> Html {
    html! {
        p.greeting.intro { "Hello, " (name) "! Good to see you here, and thanks for reading." }
    }
}

pub fn empty() -> Html {
    html! {}
}

pub fn not_ours() -> String {
    // Someone else's macro, and invocations with other delimiters, stay as written.
    let a = maud::html! { p{"maud"} };
    let b = html!(p{"parens"});
    let c = html![p{"brackets"}];
    format!("{a:?}{b:?}{c:?}")
}

pub fn nested(flag: bool) -> Html {
    html! {
        div { (if flag { html! { b{"nested"} } } else { html! {} }) }
    }
}
