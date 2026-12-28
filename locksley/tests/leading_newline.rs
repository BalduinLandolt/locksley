//! `textarea`, `pre` and `listing` whose content starts with a line break: the parser drops
//! one, <https://html.spec.whatwg.org/multipage/parsing.html#parsing-main-inbody>.

use locksley::{Html, html, html_lazy};

const CONTENTS: &[(&str, &str)] = &[
    ("", ""),
    ("foo", "foo"),
    (" \nfoo", " \nfoo"),
    ("foo\n", "foo\n"),
    ("\n", "\n\n"),
    ("\nfoo", "\n\nfoo"),
    ("\n\nfoo", "\n\n\nfoo"),
    ("\r\nfoo", "\n\r\nfoo"),
    ("\rfoo", "\n\rfoo"),
    ("\n<&", "\n\n&lt;&amp;"),
];

#[test]
fn a_value() {
    for &(text, written) in CONTENTS {
        assert_eq!(
            html! { textarea { (text) } pre { (text) } listing { (text) } }.into_string(),
            format!(
                "<textarea>{written}</textarea><pre>{written}</pre><listing>{written}</listing>"
            ),
            "{text:?}"
        );
    }
}

#[test]
fn a_nested_template() {
    for &(text, written) in CONTENTS {
        let expected = format!("<pre>{written}</pre>");
        let eager = html! { (text) };
        let trusted = Html::from_already_escaped(eager.clone().into_string());
        let lazy = html_lazy! { (text) };
        assert_eq!(html! { pre { (eager) } }.into_string(), expected);
        assert_eq!(html! { pre { (trusted) } }.into_string(), expected);
        assert_eq!(html! { pre { (lazy) } }.into_string(), expected);
        let outer = html_lazy! { pre { (text) } };
        assert_eq!(html! { (outer) }.into_string(), expected);
    }
}

#[test]
fn control_flow_and_empty_values() {
    for &(text, written) in CONTENTS {
        let expected = format!("<pre>{written}</pre>");
        let some = Some(text);
        let results = [
            html! { pre { @if let Some(text) = some { (text) } @else { "x" } } },
            html! { pre { @match some { Some(text) => (text), None => "x" } } },
            html! { pre { @for text in ["", text, ""] { (text) } } },
            html! { pre { @let copy = text; (copy) } },
            html! { pre { { { (text) } } } },
            html! { pre { "" (String::new()) (text) } },
            html! { pre { @if text.is_empty() {} (text) } },
        ];
        for result in results {
            assert_eq!(result.into_string(), expected, "{text:?}");
        }
    }
}

#[test]
fn a_literal() {
    assert_eq!(
        html! {
            textarea { "\nfoo" }
            pre { "\r\nfoo" }
            listing { "\rfoo" }
            pre { "" "\n" "\nfoo" }
            pre { { "\nfoo" } (1) }
            pre { "foo\n" }
            pre { "" }
            pre {}
        }
        .into_string(),
        concat!(
            "<textarea>\n\nfoo</textarea>",
            "<pre>\n\r\nfoo</pre>",
            "<listing>\n\rfoo</listing>",
            "<pre>\n\n\nfoo</pre>",
            "<pre>\n\nfoo1</pre>",
            "<pre>foo\n</pre>",
            "<pre></pre>",
            "<pre></pre>",
        )
    );
}

#[test]
fn a_literal_after_generated_code() {
    let mut rounds = 0..1;
    assert_eq!(
        html! {
            pre { @let n = 1; "\nfoo" (n) }
            pre { @if n == 1 { "\r\nfoo" } }
            pre { @while rounds.next().is_some() { "\nfoo" } }
        }
        .into_string(),
        "<pre>\n\nfoo1</pre><pre>\n\r\nfoo</pre><pre>\n\nfoo</pre>"
    );
}

#[test]
fn only_the_start_of_the_body_counts() {
    let text = "\nfoo";
    assert_eq!(
        html! {
            pre { "a" (text) }
            pre { b { (text) } "\n" }
            p { (text) "\n" }
            pre title=(text) { "a" }
        }
        .into_string(),
        concat!(
            "<pre>a\nfoo</pre>",
            "<pre><b>\nfoo</b>\n</pre>",
            "<p>\nfoo\n</p>",
            "<pre title=\"\nfoo\">a</pre>",
        )
    );
}

#[test]
fn nested_and_sibling_elements() {
    for (first, second) in [("\na", "\nb"), ("\na", "b"), ("a", "\nb"), ("", "\nb")] {
        let keep = |text: &str| {
            let newline = if text.starts_with('\n') { "\n" } else { "" };
            format!("{newline}{text}")
        };
        let (a, b) = (keep(first), keep(second));
        assert_eq!(
            html! {
                pre { (first) textarea { (second) } pre { (second) } }
                pre { (second) }
            }
            .into_string(),
            format!("<pre>{a}<textarea>{b}</textarea><pre>{b}</pre></pre><pre>{b}</pre>")
        );
    }
}

#[test]
fn a_binding_stays_in_scope_after_the_element() {
    assert_eq!(
        html! { pre { @let text = "\nfoo"; (text) } p { (text) } }.into_string(),
        "<pre>\n\nfoo</pre><p>\nfoo</p>"
    );
}

#[test]
fn names_are_case_insensitive() {
    let text = "\nfoo";
    assert_eq!(
        html! { PRE { (text) } TextArea { "\nfoo" } }.into_string(),
        "<PRE>\n\nfoo</PRE><TextArea>\n\nfoo</TextArea>"
    );
}

#[test]
fn foreign_content() {
    let text = "\nfoo";
    assert_eq!(
        html! {
            svg {
                textarea { (text) }
                foreignObject { textarea { (text) } }
                pre { (text) }
            }
            math { textarea { "\nfoo" } }
            textarea { (text) }
        }
        .into_string(),
        concat!(
            "<svg><textarea>\nfoo</textarea>",
            "<foreignObject><textarea>\n\nfoo</textarea></foreignObject>",
            "<pre>\n\nfoo</pre></svg>",
            "<math><textarea>\nfoo</textarea></math>",
            "<textarea>\n\nfoo</textarea>",
        )
    );
}

#[test]
fn srcdoc() {
    let text = "\nfoo";
    assert_eq!(
        html! { iframe srcdoc=(html! { pre { (text) } }) {} }.into_string(),
        "<iframe srcdoc=\"&lt;pre&gt;\n\nfoo&lt;/pre&gt;\"></iframe>"
    );
}
