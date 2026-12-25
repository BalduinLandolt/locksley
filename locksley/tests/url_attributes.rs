//! URL attributes (`href`, `src`, `action`, `formaction`, `xlink:href`): the scheme rule
//! at render time, and `srcdoc` rendered like an element body.

use locksley::{Html, html, macro_private::url_allowed};

include!("../../syntax/tests/data/url_cases.rs");

#[test]
fn the_scheme_rule_matches_the_shared_cases() {
    for text in ACCEPTED {
        assert!(url_allowed(text), "{text:?} should be accepted");
    }
    for text in REJECTED {
        assert!(!url_allowed(text), "{text:?} should be rejected");
    }
}

/// Without `strict-values` URL attributes take any `Display`, checked when rendered.
#[cfg(not(feature = "strict-values"))]
mod checked_at_render_time {
    use super::*;

    const REJECTED_URL: &str = "about:invalid#locksley";

    #[test]
    fn rejected_texts_render_as_the_replacement_in_every_form() {
        for text in REJECTED {
            let text = *text;
            let expected = format!(r#"<a href="{REJECTED_URL}"></a>"#);
            let owned = text.to_owned();
            assert_eq!(
                html! { a href=(owned) {} }.into_string(),
                expected,
                "{text:?}"
            );
            assert_eq!(
                html! { a href=(text) {} }.into_string(),
                expected,
                "{text:?}"
            );
            assert_eq!(
                html! { a href=[Some(text)] {} }.into_string(),
                expected,
                "{text:?}"
            );
            assert_eq!(
                html! { a href={ (text) } {} }.into_string(),
                expected,
                "{text:?}"
            );
        }
    }

    #[test]
    fn accepted_texts_render_as_before() {
        for text in ACCEPTED {
            let text = *text;
            let escaped = html! { (text) }.into_string();
            let expected = format!(r#"<a href="{escaped}"></a>"#);
            assert_eq!(
                html! { a href=(text) {} }.into_string(),
                expected,
                "{text:?}"
            );
            assert_eq!(
                html! { a href=[Some(text)] {} }.into_string(),
                expected,
                "{text:?}"
            );
            assert_eq!(
                html! { a href={ (text) } {} }.into_string(),
                expected,
                "{text:?}"
            );
        }
    }

    #[test]
    fn every_url_attribute_is_checked() {
        let bad = "javascript:x";
        assert_eq!(
            html! { iframe src=(bad) {} }.into_string(),
            format!(r#"<iframe src="{REJECTED_URL}"></iframe>"#)
        );
        assert_eq!(
            html! { form action=(bad) { button formaction=(bad) {} } }.into_string(),
            format!(
                r#"<form action="{REJECTED_URL}"><button formaction="{REJECTED_URL}"></button></form>"#
            )
        );
        assert_eq!(
            html! { svg { a xlink:href=(bad) {} } }.into_string(),
            format!(r#"<svg><a xlink:href="{REJECTED_URL}"></a></svg>"#)
        );
        assert_eq!(
            html! { a HREF=(bad) {} }.into_string(),
            format!(r#"<a HREF="{REJECTED_URL}"></a>"#)
        );
    }

    #[test]
    fn block_values_are_checked_as_a_whole() {
        let scheme = "java";
        assert_eq!(
            html! { a href={ (scheme) "script:x" } {} }.into_string(),
            format!(r#"<a href="{REJECTED_URL}"></a>"#)
        );
        assert_eq!(
            html! { a href={ (scheme) "script:alert(1)" } {} }.into_string(),
            format!(r#"<a href="{REJECTED_URL}"></a>"#)
        );
        let base = "/books";
        assert_eq!(
            html! { a href={ (base) "/" (7) } {} }.into_string(),
            r#"<a href="/books/7"></a>"#
        );
        let c = true;
        assert_eq!(
            html! { a href={ @if c { "javascript:x" } @else { "/ok" } } {} }.into_string(),
            format!(r#"<a href="{REJECTED_URL}"></a>"#)
        );
    }

    #[test]
    fn a_block_of_literals_keeps_the_template_constant() {
        const LINK: Html = html! { a href={ "/x" "y" } {} };
        assert_eq!(LINK.into_string(), r#"<a href="/xy"></a>"#);
    }

    #[test]
    fn a_rejected_value_does_not_touch_the_rest_of_the_output() {
        let bad = "javascript:x";
        assert_eq!(
            html! { p { "before" a href=(bad) title="t" { "x" } "after" } }.into_string(),
            format!(r#"<p>before<a href="{REJECTED_URL}" title="t">x</a>after</p>"#)
        );
        assert_eq!(
            html! { a href=(bad) {} a href="/x" {} }.into_string(),
            format!(r#"<a href="{REJECTED_URL}"></a><a href="/x"></a>"#)
        );
    }

    #[test]
    fn none_omits_the_attribute() {
        let none: Option<&str> = None;
        assert_eq!(html! { a href=[none] {} }.into_string(), "<a></a>");
    }

    #[test]
    fn the_quoted_name_is_unchecked() {
        let bad = "javascript:x";
        assert_eq!(
            html! { a "href"=(bad) {} }.into_string(),
            r#"<a href="javascript:x"></a>"#
        );
        assert_eq!(
            html! { a "href"="data:x" {} }.into_string(),
            r#"<a href="data:x"></a>"#
        );
    }

    #[test]
    fn escaping_does_not_change_the_verdict() {
        // The check reads the escaped text; the browser decodes the entities (the HTML
        // tokenizer) before it parses the URL, so it sees the raw text. Escaping changes
        // only `&<>"`, none a scheme character or a delimiter, so both get one verdict.
        let cases = [
            ("javascript&colon;alert(1)", true),
            ("java&#115;cript:alert(1)", true),
            ("/a?b=c&d=\"e\"", true),
            ("javascript:alert(\"&\")", false),
            ("x\"y:z", true),
            ("http://example.org/?a=b&c=d", true),
        ];
        for (text, accepted) in cases {
            assert_eq!(url_allowed(text), accepted, "{text:?}");
            let escaped = html! { (text) }.into_string();
            assert_eq!(url_allowed(&escaped), accepted, "{escaped:?}");
            let expected = if accepted {
                escaped
            } else {
                REJECTED_URL.to_owned()
            };
            assert_eq!(
                html! { a href=(text) {} }.into_string(),
                format!(r#"<a href="{expected}"></a>"#),
                "{text:?}"
            );
        }
    }

    #[test]
    fn literals_render_as_written() {
        assert_eq!(
            html! { a href="/books?a=1&b=2" {} }.into_string(),
            r#"<a href="/books?a=1&amp;b=2"></a>"#
        );
        assert_eq!(
            html! { a href="mailto:shop@example.org" {} }.into_string(),
            r#"<a href="mailto:shop@example.org"></a>"#
        );
    }
}

/// With `strict-values` URL attributes take literals and typed routes.
#[cfg(feature = "strict-values")]
mod typed_routes {
    use axum_extra::routing::TypedPath;
    use serde::Deserialize;

    use super::*;

    #[derive(TypedPath, Deserialize)]
    #[typed_path("/books/{id}")]
    struct BookPage {
        id: u32,
    }

    #[test]
    fn typed_routes_and_literals_render() {
        let page = BookPage { id: 7 };
        assert_eq!(
            html! { a href=(page) {} a href="/x" {} }.into_string(),
            r#"<a href="/books/7"></a><a href="/x"></a>"#
        );
        assert_eq!(
            html! { a href=[Some(BookPage { id: 1 })] {} }.into_string(),
            r#"<a href="/books/1"></a>"#
        );
    }

    #[test]
    fn references_to_a_route_render_as_the_route() {
        let page = &BookPage { id: 7 };
        let none: Option<&BookPage> = None;
        assert_eq!(
            html! { a href=(page) {} a href=(&page) {} a href=[Some(page)] {} a href=[none] {} }
                .into_string(),
            r#"<a href="/books/7"></a><a href="/books/7"></a><a href="/books/7"></a><a></a>"#
        );
    }

    #[test]
    fn a_reference_to_a_route_with_a_rejected_scheme_renders_the_replacement() {
        struct Script;

        impl std::fmt::Display for Script {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("javascript:x")
            }
        }

        impl locksley::js::Route for Script {}

        let script = &Script;
        assert_eq!(
            html! { a href=(script) {} }.into_string(),
            r#"<a href="about:invalid#locksley"></a>"#
        );
    }

    #[test]
    fn a_block_of_literals_compiles_and_stays_constant() {
        const PAGE: Html = html! { a href={ "/books/" "7" } {} };
        assert_eq!(PAGE.into_string(), r#"<a href="/books/7"></a>"#);
    }

    #[test]
    fn the_quoted_name_stays_unchecked() {
        let s = String::from("javascript:x");
        assert_eq!(
            html! { a "href"=(s) {} }.into_string(),
            r#"<a href="javascript:x"></a>"#
        );
    }
}

#[test]
fn a_typed_route_with_an_encoded_capture_is_accepted() {
    use axum_extra::routing::TypedPath;
    use serde::Deserialize;

    #[derive(TypedPath, Deserialize)]
    #[typed_path("/tags/{name}")]
    struct Tag {
        name: String,
    }

    let tag = Tag {
        name: "a b/javascript:x".to_owned(),
    };
    assert_eq!(
        html! { a href=(tag) {} }.into_string(),
        r#"<a href="/tags/a%20b%2Fjavascript:x"></a>"#
    );
}

#[test]
fn animated_values_other_than_urls_compile() {
    let values = "0;1";
    assert_eq!(
        html! {
            animate attributeName="opacity" values=(values) {}
            animate attributeName="href" values="/a;/b" {}
            set attributeName="href" "to"=(values) {}
        }
        .into_string(),
        concat!(
            r#"<animate attributeName="opacity" values="0;1"></animate>"#,
            r#"<animate attributeName="href" values="/a;/b"></animate>"#,
            r#"<set attributeName="href" to="0;1"></set>"#,
        )
    );
}

mod srcdoc {
    use super::*;

    #[test]
    fn a_string_is_text_escaped_twice() {
        let user = String::from("<b>");
        assert_eq!(
            html! { iframe srcdoc=(user) {} }.into_string(),
            r#"<iframe srcdoc="&amp;lt;b&amp;gt;"></iframe>"#
        );
        let quoted = "say \"hi\" & bye";
        assert_eq!(
            html! { iframe srcdoc=(quoted) {} }.into_string(),
            r#"<iframe srcdoc="say &amp;quot;hi&amp;quot; &amp;amp; bye"></iframe>"#
        );
    }

    #[test]
    fn html_goes_in_as_markup_escaped_once() {
        let body: Html = html! { p { "hi" } };
        assert_eq!(
            html! { iframe srcdoc=(body) {} }.into_string(),
            r#"<iframe srcdoc="&lt;p&gt;hi&lt;/p&gt;"></iframe>"#
        );
        assert_eq!(
            html! { iframe srcdoc=(html! { p { "hi" } }) {} }.into_string(),
            r#"<iframe srcdoc="&lt;p&gt;hi&lt;/p&gt;"></iframe>"#
        );
    }

    #[test]
    fn a_literal_is_text_as_in_a_body() {
        assert_eq!(
            html! { iframe srcdoc="<p>" {} }.into_string(),
            r#"<iframe srcdoc="&amp;lt;p&amp;gt;"></iframe>"#
        );
    }

    #[test]
    fn a_literal_keeps_the_template_constant() {
        const FRAME: Html = html! { iframe srcdoc="<p>" {} };
        assert_eq!(
            FRAME.into_string(),
            r#"<iframe srcdoc="&amp;lt;p&amp;gt;"></iframe>"#
        );
    }

    #[test]
    fn a_block_mixes_text_and_markup() {
        let name = "<Ada>";
        let signature = html! { em { "x" } };
        assert_eq!(
            html! { iframe srcdoc={ "Hello " (name) (signature) } {} }.into_string(),
            r#"<iframe srcdoc="Hello &amp;lt;Ada&amp;gt;&lt;em&gt;x&lt;/em&gt;"></iframe>"#
        );
    }

    #[test]
    fn an_option_renders_or_omits() {
        let some = Some(html! { b { "x" } });
        assert_eq!(
            html! { iframe srcdoc=[some] {} }.into_string(),
            r#"<iframe srcdoc="&lt;b&gt;x&lt;/b&gt;"></iframe>"#
        );
        let text = Some("<i>");
        assert_eq!(
            html! { iframe srcdoc=[text] {} }.into_string(),
            r#"<iframe srcdoc="&amp;lt;i&amp;gt;"></iframe>"#
        );
        let none: Option<&str> = None;
        assert_eq!(
            html! { iframe srcdoc=[none] {} }.into_string(),
            "<iframe></iframe>"
        );
    }

    #[test]
    fn other_attributes_around_it_are_unchanged() {
        let user = "<b>";
        assert_eq!(
            html! { iframe title=(user) srcdoc=(user) src="/x" {} }.into_string(),
            r#"<iframe title="&lt;b&gt;" srcdoc="&amp;lt;b&amp;gt;" src="/x"></iframe>"#
        );
    }
}
