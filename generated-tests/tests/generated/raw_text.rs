//! Generated values directly inside `script` and `style`, checked with an HTML parser.
//!
//! The templates avoid the stated limits of `docs/decisions/0015-raw-text.md`:
//!
//! - A tag split over two values or literals (`"</" "script>"`) ends the element. Here a
//!   space separates a `Trusted` from other code where tags are read.
//! - MathML is approximated. Here `math` holds `script` and `style` only as direct children,
//!   not in `mtext`, `mi`, `mo`, `mn`, `ms`, `foreignObject`, `desc`, `title` or `svg`.
//! - A template with a `script` or `style` is written for HTML. Here none is spliced into the
//!   `svg` or `math` of another template.
//! - A `[` in `json(..)` keeps a regular expression literal open past its `/`. An HTML parser
//!   reads no JavaScript, so nothing here would notice; no template has such a literal.

use locksley::{Trusted, html, html_lazy, json};
use proptest::{collection::vec, prelude::*, sample::select, test_runner::TestCaseResult};
use serde_json::{
    Value,
    value::{RawValue, to_raw_value},
};

use crate::{
    document::{Nul, PLACEHOLDER, only_value_differs, renders_as, text_of},
    strings,
};

/// Code with the escapes of `Trusted` undone: `\/` and `\u0073` are `/` and `s` in a string.
fn without_escapes(code: &str) -> String {
    code.replace("\\/", "/")
        .replace("\\u0073", "s")
        .replace("\\u0053", "S")
}

/// A page with the splices `$value` in every `script`, where tags are read and where
/// entities are decoded.
macro_rules! scripts {
    ($($value:tt)*) => {
        html! {
            script { $($value)* }
            svg {
                script { $($value)* }
                foreignObject { script { $($value)* } }
                desc { script { $($value)* } }
                title { script { $($value)* } }
            }
            math { script { $($value)* } }
            noscript { script { $($value)* } }
            p { "after" }
        }
        .into_string()
    };
}

/// [`scripts`] for `style`. The `noscript` stands in the `head`, where the parser allows a
/// `style` with scripting off.
macro_rules! styles {
    ($($value:tt)*) => {
        html! {
            style { $($value)* }
            noscript { style { $($value)* } }
            svg {
                style { $($value)* }
                foreignObject { style { $($value)* } }
                desc { style { $($value)* } }
                title { style { $($value)* } }
            }
            math { style { $($value)* } }
            p { "after" }
        }
        .into_string()
    };
}

/// JSON text as a `RawValue` may hold it: any whitespace between tokens, any escapes.
fn json_text() -> impl Strategy<Value = String> {
    let space = || select(&["", "", " ", "\n", "\r\n", "\r", "\t"][..]);
    let piece = prop_oneof![
        select(
            &[
                "/",
                r"\/",
                r"\\",
                r"\\/",
                r"\u002f",
                r"\u003C",
                r#"\""#,
                r"\n",
                r"\u2028",
                "</script>",
                "<!--",
                "*/",
                "'",
                "&",
                "\u{2028}",
                "\u{2029}",
            ][..]
        )
        .prop_map(str::to_owned),
        strings::text().prop_map(|text| {
            let string = Value::from(text).to_string();
            string[1..string.len() - 1].to_owned()
        }),
    ];
    let string = vec(piece, 0..5).prop_map(|pieces| format!("\"{}\"", pieces.concat()));
    let leaf = prop_oneof![
        4 => string.clone(),
        1 => select(&["null", "true", "false", "-0", "1E+2", "0.5e-3"][..]).prop_map(str::to_owned),
        1 => any::<i64>().prop_map(|number| number.to_string()),
    ];
    leaf.prop_recursive(3, 12, 3, move |inner| {
        let item = (space(), inner, space()).prop_map(|(a, value, b)| format!("{a}{value}{b}"));
        let member = (space(), string.clone(), space(), item.clone())
            .prop_map(|(a, key, b, value)| format!("{a}{key}{b}:{value}"));
        prop_oneof![
            vec(item, 0..3).prop_map(|items| format!("[{}]", items.join(","))),
            vec(member, 0..3).prop_map(|members| format!("{{{}}}", members.join(","))),
        ]
    })
}

/// Checks the output of `json(..)` as it is written: the JSON of `value`, without a character
/// that could end the element, a string between single quotes or a comment.
fn is_safe_json(code: &str, value: &Value) -> TestCaseResult {
    let decoded = serde_json::from_str::<Value>(code);
    prop_assert_eq!(decoded.as_ref().ok(), Some(value), "{:?}", code);
    let unsafe_char = ['<', '>', '&', '\'', '\u{2028}', '\u{2029}', '\n', '\r'];
    prop_assert!(!code.contains(unsafe_char), "{:?}", code);
    // What is left after the escaped backslashes and slashes is a raw `/`.
    let rest = code.replace(r"\\", "").replace(r"\/", "");
    prop_assert!(!rest.contains('/'), "{:?}", code);
    Ok(())
}

/// The content of the only element of `html`, a `script`, as it is written.
fn written(html: &str) -> &str {
    html.strip_prefix("<script>")
        .and_then(|rest| rest.strip_suffix("</script>"))
        .expect("one `script`")
}

proptest! {
    #![proptest_config(crate::config())]

    #[test]
    fn numbers_and_booleans(
        integers in any::<(i128, u128, i64, u8)>(),
        double in prop::num::f64::ANY,
        single in prop::num::f32::ANY,
        flag in any::<bool>(),
    ) {
        let (a, b, c, d) = integers;
        let text = format!("{a} {b} {c} {d} {double} {single} {flag}");
        let change = |document: &str| document.replace(PLACEHOLDER, &text);
        renders_as(&text, change, |v| if v == PLACEHOLDER {
            scripts!((Trusted(v)))
        } else {
            scripts!((a) " " (b) " " (c) " " (d) " " (double) " " (single) " " (flag))
        })?;
        renders_as(&text, change, |v| if v == PLACEHOLDER {
            styles!((Trusted(v)))
        } else {
            styles!((a) " " (b) " " (c) " " (d) " " (double) " " (single) " " (flag))
        })?;
    }

    #[test]
    fn json_of_any_value(text in json_text()) {
        let value: Value = serde_json::from_str(&text).expect("generated JSON");
        let raw = |text: &str| RawValue::from_string(text.to_owned());
        let markup = html! { script { (json(&value)) } }.into_string();
        is_safe_json(written(&markup), &value)?;
        let markup = html! { script { (json(raw(&text).expect("generated JSON"))) } }.into_string();
        let code = written(&markup);
        is_safe_json(code, &value)?;

        // The placeholder is no JSON, so it goes in as a string.
        let placeholder = format!("\"{PLACEHOLDER}\"");
        renders_as(&text, |document| document.replace(&placeholder, code), |v| {
            let v = raw(v).or_else(|_| to_raw_value(v)).expect("JSON");
            scripts!("let a = " (json(&v)) ", b = " (json([&v])) "; // " (json(&v)))
        })?;
    }

    /// HTML in `script` and `style` is written as it is, so its text stays escaped.
    #[test]
    fn spliced_templates_hold_escaped_text(value in strings::text()) {
        let escaped = html! { (value) }.into_string();
        let change = |text: &str| text.replace(PLACEHOLDER, &escaped);
        renders_as(&value, change, |v| {
            let text = html! { (v) };
            let element = html! { p title=(v) { (v) } };
            html! {
                script { (text) " " (element) " " (html_lazy! { b { (v) } }) }
                style { (text) " " (element) " " (html_lazy! { b { (v) } }) }
                noscript { style { (text) } }
                p { "after" }
                noscript { script { (element) } }
                svg { foreignObject { script { (text) } style { (element) } } }
                p { "after" }
            }
            .into_string()
        })?;
        // The parser decodes entities in `svg` and `math`.
        only_value_differs(&value, |v| {
            let text = html! { (v) };
            html! {
                svg { script { (text) } style { "a" (html_lazy! { (v) }) } }
                math { script { (text) } style { "a" (html_lazy! { (v) }) } }
                p { "after" }
            }
            .into_string()
        })?;
    }

    #[test]
    fn json_survives(value in strings::text()) {
        let script = |v: &str| html! { script { (json(v)) } p { "after" } }.into_string();
        let code = text_of(&script(&value), "script");
        let decoded = serde_json::from_str::<String>(&code);
        prop_assert_eq!(decoded.as_deref().ok(), Some(value.as_str()), "{:?}", code);

        let placeholder = format!("\"{PLACEHOLDER}\"");
        renders_as(&value, |text| text.replace(&placeholder, &code), script)?;
    }

    #[test]
    fn trusted_code_stays_in_its_element(value in strings::text()) {
        let script = |v: &str| html! { script { (Trusted(v)) } p { "after" } }.into_string();
        let style = |v: &str| html! { style { (Trusted(v)) } p { "after" } }.into_string();
        let expected = Nul::Replaced.normalize(&value);
        let lowercase = value.to_ascii_lowercase();
        let has_tag = |tag: &&str| lowercase.contains(tag);
        for (name, render) in [("script", &script as &dyn Fn(&str) -> String), ("style", &style)] {
            let code = text_of(&render(&value), name);
            prop_assert_eq!(without_escapes(&code), without_escapes(&expected));
            let has_end_tag = ["</script", "</style", "</noscript"].iter().any(has_tag);
            if !has_end_tag && !(name == "script" && has_tag(&"<script")) {
                prop_assert_eq!(&code, &expected);
            }
            let change = |text: &str| text.replace(PLACEHOLDER, &code);
            renders_as(&value, change, render)?;
            renders_as(&value, change, |v| {
                html! {
                    @if name == "script" {
                        script { "/* " (Trusted(v)) " */" }
                        svg {
                            foreignObject { script { (Trusted(v)) } }
                            desc { script { (Trusted(v)) } }
                            title { script { (Trusted(v)) } }
                        }
                        noscript { script { (Trusted(v)) } }
                    } @else {
                        style { "/* " (Trusted(v)) " */" }
                        noscript { style { (Trusted(v)) } }
                        svg {
                            foreignObject { style { (Trusted(v)) } }
                            desc { style { (Trusted(v)) } }
                            title { style { (Trusted(v)) } }
                        }
                    }
                    p { "after" }
                }
                .into_string()
            })?;
        }
        // The parser decodes entities in `svg` and `math`.
        only_value_differs(&value, |v| {
            html! {
                svg { script { (Trusted(v)) } style { "a" (Trusted(v)) } }
                math { script { (Trusted(v)) } style { "a" (Trusted(v)) } }
                p { "after" }
            }
            .into_string()
        })?;
    }

    #[test]
    fn page_templates_hold_escaped_text(value in strings::text()) {
        let escaped = html! { (value) }.into_string();
        renders_as(&value, |text| text.replace(PLACEHOLDER, &escaped), |v| {
            html! {
                script type="text/template" { p title=(v) { (v) } }
                p { "after" }
            }
            .into_string()
        })?;
    }
}
