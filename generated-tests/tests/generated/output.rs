//! Generated values in the value positions of a template, checked with an HTML parser.
//! `raw_text` has those directly inside `script` and `style`, `json` those in `js!`.

use std::fmt;

use locksley::{
    DOCTYPE, Id, ToHtml,
    datastar::{Expression, SignalName, Signals},
    display, html, html_lazy,
    js::Route,
    macro_private::URL_REJECTED,
};
use proptest::{collection::vec, prelude::*, sample::select, test_runner::TestCaseResult};

use crate::{
    document::{Nul, PLACEHOLDER, attribute, only_value_differs, renders_as, text_of},
    strings,
};

mod class {
    pub const CARD: &str = "card";
}

mod id {
    locksley::ids! {
        row-(&'static str),
        row-(&'static str)-title,
    }
}

/// An app type for every trait that hands its `Display` text to an attribute. Writes one
/// character at a time, as a `Display` impl may.
struct App<'a>(&'a str);

impl fmt::Display for App<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.chars().try_for_each(|c| write!(f, "{c}"))
    }
}

impl Expression for App<'_> {}
impl SignalName for App<'_> {}
impl Signals for App<'_> {}
impl Route for App<'_> {}

/// The scheme a browser reads in a URL, by the first states of the URL Standard's basic
/// URL parser (<https://url.spec.whatwg.org/#concept-basic-url-parser>).
fn browser_scheme(url: &str) -> Option<String> {
    let url: String = url
        .trim_start_matches(|c| c <= ' ')
        .chars()
        .filter(|c| !matches!(c, '\t' | '\n' | '\r'))
        .collect();
    let (scheme, _) = url.split_once(':')?;
    let is_scheme = scheme.starts_with(|c: char| c.is_ascii_alphabetic())
        && scheme
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'));
    is_scheme.then(|| scheme.to_ascii_lowercase())
}

/// The schemes a URL attribute accepts.
const ALLOWED: [&str; 4] = ["http", "https", "mailto", "tel"];

/// Whether a URL attribute must accept a URL: it starts with an allowed scheme, or it has no
/// `:` before the first `/`, `?` or `#` and no whitespace or control character at the start.
fn is_harmless(url: &str) -> bool {
    match url.find([':', '/', '?', '#']) {
        Some(end) if url[end..].starts_with(':') => {
            ALLOWED.contains(&url[..end].to_ascii_lowercase().as_str())
        }
        _ => !url.starts_with(|c: char| c.is_ascii_whitespace() || c.is_ascii_control()),
    }
}

/// Checks a template whose attribute `href` holds `prefix` and the value: a browser reads
/// only an allowed scheme there, or the whole URL is replaced, and nothing else differs.
fn href_is_safe(prefix: &str, value: &str, render: impl Fn(&str) -> String) -> TestCaseResult {
    let href = attribute(&render(value), "href");
    if href == URL_REJECTED {
        let url = format!("{prefix}{value}");
        prop_assert!(!is_harmless(&url), "{:?} is rejected", url);
        let placeholder = format!("{prefix}{PLACEHOLDER}");
        return renders_as(
            value,
            |text| text.replace(&placeholder, URL_REJECTED),
            render,
        );
    }
    if let Some(scheme) = browser_scheme(&href) {
        prop_assert!(
            ALLOWED.contains(&scheme.as_str()),
            "the scheme `{}` in {:?}",
            scheme,
            href
        );
    }
    only_value_differs(value, render)
}

proptest! {
    #![proptest_config(crate::config())]

    #[test]
    fn element_text(value in strings::text()) {
        only_value_differs(&value, |v| {
            html! {
                (DOCTYPE)
                html {
                    head { title { (v) } }
                    body {
                        p { (v) }
                        p { "<" (v) "!--" (v) ">" b { (v) } (v) }
                        p { (App(v).to_string()) (display(App(v))) (format_args!("{v}")) }
                        textarea { (v) }
                        pre { (v) }
                        select { option { (v) } }
                        table { tr { td { (v) } } }
                        svg { title { (v) } text { (v) } }
                        template { p { (v) } }
                        @if let Some(v) = Some(v) { p { (v) } }
                        @for v in [v, v] { li { (v) } }
                        (html! { p { (v) } })
                        (html_lazy! { p { (v) } })
                    }
                }
            }
            .into_string()
        })?;
    }

    /// The parser drops a line break after the start tag of `textarea`, `pre` and `listing`.
    #[test]
    fn leading_line_breaks(
        breaks in vec(select(&["\n", "\r\n", "\r"][..]), 0..3),
        text in strings::text(),
    ) {
        let value = &*(breaks.concat() + &text);
        for html in [
            html! { textarea { (value) } },
            html! { textarea { (App(value).to_string()) } },
            html! { textarea { "" (value) } },
            html! { textarea { @if true { (value) } } },
            html_lazy! { textarea { (html_lazy! { (value) }) } }.to_html(),
        ] {
            let html = html.into_string();
            prop_assert_eq!(text_of(&html, "textarea"), Nul::Replaced.normalize(value), "{}", html);
        }
        let literal = html! { textarea { "\n" (value) } }.into_string();
        prop_assert_eq!(text_of(&literal, "textarea"), Nul::Replaced.normalize(&format!("\n{value}")));
        only_value_differs(value, |v| {
            html! {
                textarea { (v) } "after"
                pre { (v) } "after"
                pre title=(v) { (v) b { (v) } (v) }
                pre { "\n" (v) }
                pre { @for v in [v, v] { (v) } }
                listing { (html! { (v) }) }
                svg { textarea { (v) } }
            }
            .into_string()
        })?;
        let pre = html! { pre { (value) } }.into_string();
        prop_assert_eq!(text_of(&pre, "pre"), Nul::Dropped.normalize(value), "{}", pre);
        let listing = html! { listing { (value) } }.into_string();
        prop_assert_eq!(text_of(&listing, "listing"), Nul::Dropped.normalize(value), "{}", listing);
    }

    #[test]
    fn attribute_values(value in strings::text()) {
        only_value_differs(&value, |v| {
            html! {
                p title=(v) lang=[Some(v)] { "after" }
                p title={ "a" (v) "=" (v) } { "after" }
                p title={ @if v.is_empty() { (v) } @else { (v) } } { "after" }
                p title=(App(v)) "data-quoted"=(v) style=(v) { "after" }
                input value=(v) checked;
                (html_lazy! { p title=(v) { "after" } })
            }
            .into_string()
        })?;
    }

    #[test]
    fn classes(value in strings::text()) {
        only_value_differs(&value, |v| {
            html! {
                p.(v) { "after" }
                p.card.(v).(App(v))[true] title="x" { "after" }
                p.{ "a" (v) } { "after" }
                p class=(v) { "after" }
            }
            .into_string()
        })?;
    }

    #[test]
    fn ids(value in strings::id_text()) {
        only_value_differs(&value, |v| {
            // The keys of a family are `&'static str`.
            let key: &'static str = String::leak(v.to_owned());
            let v = Id::new(v);
            html! {
                p #(v) title="x" { "after" }
                p #row-(key) { (v) }
                p #row-(key)-title { "after" }
                label for=(v) { "after" }
                label for=[Some(v)] { "after" }
                label for=#row-(key) { "after" }
                p aria-labelledby=(v) aria-describedby=([v, v]) { "after" }
                p aria-labelledby=(#(v) #row-(key)) headers=[Some(vec![v])] { "after" }
            }
            .into_string()
        })?;
    }

    #[test]
    fn typed_routes(value in strings::text()) {
        href_is_safe("", &value, |v| {
            html! { a href=(App(v)) { "after" } }.into_string()
        })?;
        href_is_safe("", &value, |v| {
            html! { a href=[Some(App(v))] { "after" } }.into_string()
        })?;
    }

    #[test]
    fn srcdoc(value in strings::text()) {
        only_value_differs(&value, |v| {
            // The parser drops whitespace at the start of a document.
            let text = format!("x{v}");
            let markup = html! { title { (v) } p title=(v) { (v) } };
            html! {
                iframe srcdoc=(text) title=(v) {}
                iframe srcdoc=[Some(&text)] {}
                iframe srcdoc=(markup) {}
                iframe srcdoc={ "x" (v) (markup) "<" (v) } {}
                iframe srcdoc=(html! { iframe srcdoc=(markup) {} }) {}
                p { "after" }
            }
            .into_string()
        })?;
    }

    #[test]
    fn datastar_app_types(value in strings::text()) {
        only_value_differs(&value, |v| {
            html! {
                p data-signals=(App(v)) data-class=(App(v)) data-attr=(App(v)) { "after" }
                p data-style=[Some(App(v))] data-computed=(App(v)) { "after" }
                a data-bind__prop."href"=(App(v)) { "after" }
                input data-bind=(App(v)) data-ref=(App(v)) data-indicator=(App(v));
                p data-json-signals=(App(v)) data-preserve-attr=(v) { "after" }
                html data-nonce=(v) data-on-signal-patch-filter=(App(v)) { "after" }
            }
            .into_string()
        })?;
    }
}

/// Values that do not compile with `strict-values`.
#[cfg(not(feature = "strict-values"))]
mod permissive {
    use super::*;

    proptest! {
        #![proptest_config(crate::config())]

        #[test]
        fn id_strings(value in strings::text()) {
            only_value_differs(&value, |v| {
                html! {
                    p #(v) title="x" { "after" }
                    p #{ "a" (v) } { "after" }
                }
                .into_string()
            })?;
        }

        #[test]
        fn url_strings(value in strings::text()) {
            href_is_safe("", &value, |v| {
                html! { a href=(v) title="x" { "after" } }.into_string()
            })?;
            href_is_safe("", &value, |v| {
                html! { a href=[Some(v)] { "after" } }.into_string()
            })?;
            href_is_safe("", &value, |v| {
                html! { a href={ (v) (App("")) } { "after" } }.into_string()
            })?;
            for value in [&value, &format!("script:{value}")] {
                href_is_safe("java", value, |v| {
                    html! { a href={ "java" (v) } { "after" } }.into_string()
                })?;
            }
        }

        #[test]
        fn url_attributes(value in strings::text()) {
            let href = attribute(&html! { a href=(value) {} }.into_string(), "href");
            let html = html! {
                form action=(value) { button formaction=(value) { "x" } }
                img src=(value);
                svg { use xlink:href=(value) {} }
            }
            .into_string();
            for name in ["action", "formaction", "src", "xlink:href"] {
                prop_assert_eq!(&attribute(&html, name), &href, "{}", name);
            }
        }
    }
}
