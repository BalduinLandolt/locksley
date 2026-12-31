//! Templates for Maud that compile after the conversion and render another document.
#![allow(
    dead_code,
    unused_imports,
    reason = "the conversion leaves the import, and only its result uses the constants"
)]

use std::fmt;

use maud::html;

mod class {
    pub const ACTIVE: &str = "active";
    pub const ITEM: &str = "item";
}

/// Renders as HTML in Maud and as text with `Display`.
struct Book;

impl maud::ToHtml for Book {
    fn append_html_to(&self, output: &mut maud::Output) {
        output.push("book");
    }
}

impl fmt::Display for Book {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("displayed")
    }
}

fn text_in_script() -> String {
    html! { script { "if (a < b) {}" } }.into_string()
}

fn text_in_style() -> String {
    html! { style { @if true { "a > b {}" } } }.into_string()
}

fn quotes_in_style() -> String {
    html! { style { "p::before { content: \"x\" }" } }.into_string()
}

fn ampersand_in_script() -> String {
    html! { script { "a && b" } }.into_string()
}

fn newline() -> String {
    html! { textarea { @if true { "" "\nx" } } }.into_string()
}

fn newline_in_a_match(n: usize) -> String {
    html! { textarea { @match n { 0 => "x", _ => { "\nx" } } } }.into_string()
}

fn newline_after_an_empty_loop(items: &[&str]) -> String {
    html! { pre { @for item in items { (item) } "\nx" } }.into_string()
}

fn newline_after_a_value(value: &str) -> String {
    html! { pre { (value) @if value.is_empty() { "\nx" } } }.into_string()
}

fn newline_of_windows() -> String {
    html! { pre { "\r\nx" } }.into_string()
}

fn newline_of_a_value(value: &str) -> String {
    html! { pre { @for _ in 0..1 { (value) } "x" } }.into_string()
}

fn document() -> String {
    html! { iframe srcdoc="<p>Hi</p>" {} }.into_string()
}

fn document_with_an_entity() -> String {
    html! { iframe srcdoc="a &lt; b" {} }.into_string()
}

fn document_of_a_template() -> String {
    html! { iframe srcdoc=(html! { p { "a <b>" } }) {} }.into_string()
}

fn document_of_a_value(value: &str) -> String {
    html! { iframe srcdoc=(value) {} }.into_string()
}

fn condition_on_the_first_class(on: bool) -> String {
    html! { p.active[on].item {} }.into_string()
}

fn scheme(url: &str) -> String {
    html! { a href=(url) {} }.into_string()
}

fn scheme_in_control_flow(on: bool) -> String {
    html! { a href={ @if on { "tauri://localhost" } } {} }.into_string()
}

fn optional_scheme(url: &str) -> String {
    html! { a href=[Some(url)] {} }.into_string()
}

fn attribute() -> String {
    html! { p title=(Book) {} }.into_string()
}

fn class_of_a_value() -> String {
    html! { p.(Book) {} }.into_string()
}

fn class_of_a_block() -> String {
    html! { p class={ "a " (Book) } {} }.into_string()
}

fn counted_class_after_an_attribute() -> String {
    let mut count = 0;
    let mut next = || {
        count += 1;
        count
    };
    html! { p title=(next()) class={ "a-" (next()) } {} }.into_string()
}

fn counted_id_after_an_attribute() -> String {
    let mut count = 0;
    let mut next = || {
        count += 1;
        count
    };
    html! { p title=(next()) id={ "a-" (next()) } {} }.into_string()
}

fn counted_class_after_an_id() -> String {
    let mut count = 0;
    let mut next = || {
        count += 1;
        count
    };
    html! { p id={ "a-" (next()) } class={ "a-" (next()) } {} }.into_string()
}

fn id_of_a_value() -> String {
    html! { p #(Book) {} }.into_string()
}

fn nested_attribute() -> String {
    html! {
        p {
            (html! { b title={ "a " (Book) } {} })
        }
    }
    .into_string()
}

pub fn all() -> Vec<(&'static str, String)> {
    vec![
        ("text_in_script", text_in_script()),
        ("text_in_style", text_in_style()),
        ("quotes_in_style", quotes_in_style()),
        ("ampersand_in_script", ampersand_in_script()),
        ("newline", newline()),
        ("newline_in_a_match", newline_in_a_match(1)),
        (
            "newline_after_an_empty_loop",
            newline_after_an_empty_loop(&[]),
        ),
        ("newline_after_a_value", newline_after_a_value("")),
        ("newline_of_windows", newline_of_windows()),
        ("newline_of_a_value", newline_of_a_value("\nx")),
        ("document", document()),
        ("document_with_an_entity", document_with_an_entity()),
        ("document_of_a_template", document_of_a_template()),
        ("document_of_a_value", document_of_a_value("<p>Hi</p>")),
        (
            "condition_on_the_first_class",
            condition_on_the_first_class(true),
        ),
        ("scheme", scheme("tauri://localhost")),
        ("scheme_in_control_flow", scheme_in_control_flow(true)),
        ("optional_scheme", optional_scheme("tauri://localhost")),
        ("attribute", attribute()),
        ("class_of_a_value", class_of_a_value()),
        ("class_of_a_block", class_of_a_block()),
        (
            "counted_class_after_an_attribute",
            counted_class_after_an_attribute(),
        ),
        (
            "counted_id_after_an_attribute",
            counted_id_after_an_attribute(),
        ),
        ("counted_class_after_an_id", counted_class_after_an_id()),
        ("id_of_a_value", id_of_a_value()),
        ("nested_attribute", nested_attribute()),
    ]
}
