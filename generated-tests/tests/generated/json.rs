//! Strings in `js!` values and signals: JSON that gives the string back, through the HTML
//! parser too.

use locksley::{Id, Signals, html, js, js::Route, json};
use proptest::{prelude::*, test_runner::TestCaseResult};

use crate::{
    document::{PLACEHOLDER, attribute, renders_as},
    strings,
};

#[derive(Signals)]
pub(crate) struct PageSignals {
    #[signals(server)]
    count: i64,
    title: String,
}

mod signal {
    pub(crate) use super::page_signals::*;
}

struct Path<'a>(&'a str);

impl std::fmt::Display for Path<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.0)
    }
}

impl Route for Path<'_> {}

/// Checks that `code` is `before`, `value` as a JSON string, and `after`. Datastar splits
/// expressions at `;`, so the string holds none.
fn holds_string(code: &str, before: &str, value: &str, after: &str) -> TestCaseResult {
    let string = code
        .strip_prefix(before)
        .and_then(|rest| rest.strip_suffix(after));
    prop_assert!(
        string.is_some(),
        "{:?} is not {:?} .. {:?}",
        code,
        before,
        after
    );
    let string = string.unwrap_or_default();
    prop_assert!(!string.contains(';'), "{:?}", string);
    let decoded = serde_json::from_str::<String>(string);
    prop_assert_eq!(decoded.as_deref().ok(), Some(value), "{:?}", string);
    Ok(())
}

/// The id that a CSS selector `#id` selects, by the escapes and the identifiers of CSS
/// Syntax (<https://drafts.csswg.org/css-syntax/#consume-name>). `None` for another selector.
fn selected_id(selector: &str) -> Option<String> {
    let name = selector.strip_prefix('#')?;
    let start = name.strip_prefix('-').unwrap_or(name);
    if start.is_empty() || start.starts_with(|c: char| c.is_ascii_digit()) {
        return None;
    }
    let mut id = String::new();
    let mut rest = name;
    while let Some(c) = rest.chars().next() {
        rest = &rest[c.len_utf8()..];
        if c == '\\' {
            let digits = rest.len()
                - rest
                    .trim_start_matches(|c: char| c.is_ascii_hexdigit())
                    .len();
            let (code, after) = rest.split_at(digits.min(6));
            let code = u32::from_str_radix(code, 16).ok()?;
            id.push(
                char::from_u32(code)
                    .filter(|&c| c != '\0')
                    .unwrap_or('\u{fffd}'),
            );
            rest = after.strip_prefix(' ').unwrap_or(after);
        } else if c.is_ascii_alphanumeric() || matches!(c, '-' | '_') || !c.is_ascii() {
            id.push(c);
        } else {
            return None;
        }
    }
    Some(id)
}

proptest! {
    #![proptest_config(crate::config())]

    #[test]
    fn js_strings_survive(value in strings::text()) {
        let v = value.as_str();
        holds_string(&js! { v }.to_string(), "", v, "")?;
        holds_string(&js! { $title = v }.to_string(), "$title = ", v, "")?;
        holds_string(&js! { @post(Path(v)) }.to_string(), "@post(", v, ")")?;
    }

    #[test]
    fn strings_in_objects_survive(value in strings::text()) {
        let v = value.as_str();
        let code = js! { @post(Path("/"), payload = { a: v }) }.to_string();
        holds_string(&code, r#"@post("/", {payload: {"a": "#, v, "}})")?;
        let code = js! { @post(Path("/"), payload = json(v)) }.to_string();
        holds_string(&code, r#"@post("/", {payload: "#, v, "})")?;
        let code = js! { @post(Path("/"), headers = { "X-A": v }) }.to_string();
        holds_string(&code, r#"@post("/", {headers: {"X-A": "#, v, "}})")?;
    }

    #[test]
    fn js_ids_survive(value in strings::id_text()) {
        let id = Id::new(&value);
        holds_string(&js! { #(id) }.to_string(), "", &value, "")?;
    }

    #[test]
    fn form_selectors_select_the_id(value in strings::id_text()) {
        let id = Id::new(&value);
        let code = js! { @post(Path("/"), form = #(id)) }.to_string();
        let selector = code
            .strip_prefix(r#"@post("/", {contentType: "form", selector: "#)
            .and_then(|rest| rest.strip_suffix("})"))
            .expect("the options of a form");
        let selector: String = serde_json::from_str(selector).expect("a JSON string");
        // The HTML parser reads NUL in the `id` attribute as U+FFFD.
        prop_assert_eq!(selected_id(&selector), Some(value.replace('\0', "\u{fffd}")));
    }

    #[test]
    fn signals_survive(title in strings::text(), count in any::<i64>()) {
        let json = PageSignals { count, title: title.clone() }.to_string();
        prop_assert!(!json.contains(';'));
        prop_assert_eq!(
            serde_json::from_str::<serde_json::Value>(&json).expect("JSON"),
            serde_json::json!({ "count": count, "title": title })
        );
    }

    #[test]
    fn datastar_attributes_hold_the_string(value in strings::text(), id in strings::id_text()) {
        let v = value.as_str();
        // A `/` at an end of a pattern is written differently.
        let pattern = format!("^{v}$");
        let html = html! {
            p data-text=js!{ v }
                data-show=js!{ $title == v }
                data-attr:title=js!{ v }
                data-attr:aria-pressed=js!{ v }
                data-computed:x=js!{ #(Id::new(&id)) }
                data-json-signals=js!{ include = pattern.as_str() }
                data-on:click=js!{ $title = v; @post(Path(v)) }
            { "text" }
        }
        .into_string();
        holds_string(&attribute(&html, "data-text"), "", v, "")?;
        holds_string(&attribute(&html, "data-show"), "$title === ", v, "")?;
        holds_string(&attribute(&html, "data-attr:title"), "", v, "")?;
        holds_string(&attribute(&html, "data-attr:aria-pressed"), "", v, "")?;
        holds_string(&attribute(&html, "data-computed:x"), "", &id, "")?;
        holds_string(&attribute(&html, "data-json-signals"), r#"{"include": "#, &pattern, "}")?;
        let code = attribute(&html, "data-on:click");
        let (first, second) = code.split_once(';').expect("two statements");
        holds_string(first, "$title = ", v, "")?;
        holds_string(second.trim_start(), "@post(", v, ")")?;
    }

    #[test]
    fn datastar_attributes_keep_the_document(value in strings::text()) {
        // The value stands inside a JSON string.
        let json = js! { (value.as_str()) }.to_string();
        let written = &json[1..json.len() - 1];
        renders_as(&value, |text| text.replace(PLACEHOLDER, written), |v| {
            let signals = PageSignals { count: 1, title: v.to_owned() };
            let text = js! { v };
            let condition = js! { $title == v };
            let code = js! { $title = v; @post(Path(v)) };
            let pattern = format!("^{v}$");
            let filter = js! { exclude = pattern.as_str() };
            html! {
                p data-signals=(signals) data-signals:title=js!{ v } data-init=js!{ $title = v }
                    data-text=js!{ v } data-show=js!{ $title == v } data-class:on=js!{ $title == v }
                    data-style:color=js!{ v } data-attr:title=js!{ v } data-computed:x=js!{ v }
                    data-attr:aria-pressed=js!{ $title == v } data-attr:aria-current=js!{ v }
                    data-on:click=js!{ $title = v; @post(Path(v)) }
                    data-json-signals=js!{ include = pattern.as_str() }
                { "after" }
                p data-signals:title=(text) data-effect=(code) data-text=(text)
                    data-show=(condition) data-class:on=(condition) data-style:color=(text)
                    data-attr:title=(text) data-computed:x=(text)
                    data-attr:aria-pressed=(condition) data-attr:aria-expanded=(text)
                    data-on:click=(code) data-on-signal-patch-filter=(filter)
                { "after" }
                p data-text=[Some(&text)] data-show=[Some(&condition)] data-attr:title=[Some(&text)]
                    data-attr:aria-pressed=[Some(&condition)] data-attr:aria-expanded=[Some(&text)]
                    data-on:click=[Some(&code)] data-json-signals=[Some(&filter)]
                { "after" }
            }
            .into_string()
        })?;
    }
}
