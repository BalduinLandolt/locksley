//! Generated values directly inside `script` and `style`, checked with an HTML parser.

use locksley::{Trusted, html, json};
use proptest::prelude::*;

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

proptest! {
    #![proptest_config(crate::config())]

    #[test]
    fn json_survives(value in strings::text()) {
        let script = |v: &str| html! { script { (json(v)) } p { "after" } }.into_string();
        let code = text_of(&script(&value), "script");
        let decoded = serde_json::from_str::<String>(&code);
        prop_assert_eq!(decoded.as_deref().ok(), Some(value.as_str()), "{:?}", code);
        // It ends no comment of the script around it.
        let ends_comment = code.contains("*/") || code.contains(['\n', '\r', '\u{2028}', '\u{2029}']);
        prop_assert!(!ends_comment, "{:?}", code);

        let placeholder = format!("\"{PLACEHOLDER}\"");
        let change = |text: &str| text.replace(&placeholder, &code);
        renders_as(&value, change, script)?;
        renders_as(&value, change, |v| {
            html! {
                script { "let a = " (json(v)) ", b = " (json([v])) "; // " (json(v)) }
                svg { script { "a(" (json(v)) ")" } }
                noscript { script { (json(v)) } }
                p { "after" }
            }
            .into_string()
        })?;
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
                        noscript { script { (Trusted(v)) } }
                    } @else {
                        style { "/* " (Trusted(v)) " */" }
                        noscript { style { (Trusted(v)) } }
                    }
                    p { "after" }
                }
                .into_string()
            })?;
        }
        // The parser decodes entities in `svg`.
        only_value_differs(&value, |v| {
            html! { svg { script { (Trusted(v)) } style { "a" (Trusted(v)) } } p { "after" } }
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
