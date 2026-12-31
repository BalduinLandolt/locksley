//! The corpus of `locksley migrate`, compiled as it is written for Maud and as it is converted.
//!
//! The converted files are those that the CLI's test `corpus` checks, so rustfmt leaves them as
//! `locksley migrate` writes them.

use crate::document::unordered;

#[path = "../../../cli/tests/migrate/differs.rs"]
mod differs;
#[path = "../../../cli/tests/migrate/differs.converted.rs"]
#[rustfmt::skip]
mod differs_converted;
#[path = "../../../cli/tests/migrate/same.rs"]
mod same;
#[path = "../../../cli/tests/migrate/same.converted.rs"]
#[rustfmt::skip]
mod same_converted;

#[test]
fn converted_templates_render_the_same() {
    let before = same::all();
    let after = same_converted::all();
    assert_eq!(before.len(), after.len());
    for ((name, before), (_, after)) in before.into_iter().zip(after) {
        assert_eq!(
            unordered(&before),
            unordered(&after),
            "{name}:\n{before}\n{after}"
        );
    }
}

/// What the report says about the difference of a function in `differs.rs`.
fn message(name: &str) -> &'static str {
    match name {
        "text_in_script" | "ampersand_in_script" => "Maud escapes text in `script`",
        "text_in_style" | "quotes_in_style" => "Maud escapes text in `style`",
        "newline_of_a_value" => "a value that starts with a newline",
        name if name.starts_with("newline") => "drops a newline at the start",
        "document_of_a_template" => "a template in `srcdoc`",
        name if name.starts_with("document") => "escapes the value of `srcdoc` once",
        "condition_on_the_first_class" => "the first class has a condition",
        "counted_class_after_an_attribute" => "`.{ .. }` before `title`",
        "counted_id_after_an_attribute" => "`#{ .. }` before `title`",
        "counted_class_after_an_id" => "`.{ .. }` before `id`",
        name if name.contains("scheme") => "a computed URL",
        _ => "gives its `Display` text in an attribute",
    }
}

/// Every known difference is one, and the report names it with the line of its template.
#[test]
fn differences_are_reported() {
    let source = include_str!("../../../cli/tests/migrate/differs.rs");
    let report = include_str!("../../../cli/tests/migrate/differs.stderr");
    let mut reported: Vec<(&str, usize)> = Vec::new();
    let mut message_before = "";
    for text in report.lines() {
        let place = text.trim_start_matches(['-', '>', ' ']);
        if let Some(lines) = place.strip_prefix("differs.rs:") {
            let lines = lines.split(", ");
            reported.extend(lines.map(|line| (message_before, line.parse().expect("a line"))));
        } else {
            message_before = text;
        }
    }
    let before = differs::all();
    let after = differs_converted::all();
    assert_eq!(before.len(), after.len());
    for ((name, before), (_, after)) in before.into_iter().zip(after) {
        assert_ne!(unordered(&before), unordered(&after), "{name}: {before}");
        let function = source.find(&format!("fn {name}(")).expect("the function");
        let call = function + source[function..].find("html!").expect("a template");
        let line = source[..call].matches('\n').count() + 1;
        let expected = message(name);
        assert!(
            reported
                .iter()
                .any(|(message, at)| *at == line && message.contains(expected)),
            "{name}, line {line}: {expected}\n{report}"
        );
    }
}

/// The help on a string in `srcdoc`.
#[test]
fn html_in_a_string_stays_html_in_srcdoc() {
    let html = "<p class=\"a\">x &amp; y</p>".to_owned();
    let maud = maud::html! { iframe srcdoc=(html) {} }.into_string();
    let html = locksley::Html::from_already_escaped(html);
    let locksley = locksley::html! { iframe srcdoc=(html) {} }.into_string();
    assert_eq!(unordered(&maud), unordered(&locksley));
}

/// The comparison sees a class that is lost.
#[test]
fn only_another_path_loses_a_class() {
    let maud = maud::html! { div data-indicator:busy .card {} }.into_string();
    let locksley = locksley::html! { div data-indicator:busy .card {} }.into_string();
    assert_ne!(unordered(&maud), unordered(&locksley));
}
