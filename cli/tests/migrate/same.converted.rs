//! Templates for Maud that render the same document after the conversion.
#![allow(
    dead_code,
    unused_imports,
    reason = "the conversion leaves the import, and only its result uses the constants"
)]

use std::fmt;

use maud::html;

mod class {
    pub const A: &str = "a";
    pub const A·B: &str = "a_b";
    pub const B: &str = "b";
    pub const CARD: &str = "card";
    pub const CARD··TITLE: &str = "card__title";
    pub const COL_2··E: &str = "col-2__e";
    pub const C2: &str = "c2";
    pub const MT_4: &str = "mt-4";
}

mod id {
    locksley::ids! { a, a_b, b, card-title }
}

/// Renders as HTML in Maud and as text with `Display`.
struct Book;

impl maud::ToHtml for Book {
    fn append_html_to(&self, output: &mut maud::Output) {
        output.push("<b>book</b>");
    }
}

impl fmt::Display for Book {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("displayed")
    }
}

fn literal_classes() -> String {
    locksley::html! {
        p.a {}
        p.card.a.mt-4 title="x" {}
        p."w-1/2".a title="x" {}
        p.b { "text" }
        div."Wide"."md:flex".a_b { span.a { "x" } }
        input.card type="text" value="v";
    }
    .into_string()
}

fn literal_ids() -> String {
    locksley::html! {
        p #a {}
        p #b.a title="x" {}
        p # "Card" {}
        p #card-title { "x" }
        p # "row-" {}
    }
    .into_string()
}

fn id_references() -> String {
    locksley::html! {
        label for=#a { "x" }
        label.a for=# "Big" { "x" }
        p #b aria-labelledby=#a {}
        p aria-labelledby=(#a #b) {}
        p aria-describedby=(#a # "B_1") title="x" {}
        button popovertarget=#a { "x" }
    }
    .into_string()
}

fn names_outside_the_rule() -> String {
    locksley::html! {
        p."Wide" {}
        p.a."md:flex".b {}
        p.a_b.card__title {}
        p.(class::COL_2··E).a {}
        p."w-1/2".a {}
        p # "Big" {}
        p #a_b."Wide" {}
        p.mt-4 ."x y" {}
    }
    .into_string()
}

fn toggles(on: bool) -> String {
    locksley::html! {
        p.a[on] {}
        p.a.b[on] {}
        p.a."Wide"[on].c2[!on] {}
        p.a[on].b[!on] {}
        input disabled[on] checked[!on];
        input disabled?[on];
        p title=[on.then_some("x")] {}
        p.a.b[on] title="x" {}
    }
    .into_string()
}

fn blocks_of_names(value: &str, on: bool) -> String {
    locksley::html! {
        p.{ "a " (value) } {}
        p.{ "a-" (value) " b" } title="x" {}
        p.{
                @if on { "a" } @else { (value) }
                " b"
            } #{ "x-" (value) }
            title="x" {}
        p #{ (value) "-x" }.a { "x" }
        p.{} {}
        input.{
                // A comment.
                "a " (value)
            }
            type="text";
        div.card #{ "x" (on) } "data-x:y" {}
    }
    .into_string()
}

fn classes_after_data_names(on: bool) -> String {
    locksley::html! {
        div.card data-indicator:busy { "x" }
        div.card "data-a__b" {}
        div.card."Wide" "data-a__b" title="x" {}
        div.card[on] #a "data-x:y" {}
        div.card "data-x:y" {}
        div.a.b "data-x:y__z" {}
        div."300ms" "data-x:y" {}
        div.card title="x" {}
        div #a title="x" {}
        div.card #a title="x" hidden {}
    }
    .into_string()
}

fn data_names(value: &str) -> String {
    locksley::html! {
        div "data-theme"="dark" {}
        div "data-theme"=(value) "data-role"[true] {}
        div.a "data-testid"="a" {}
        div "data-x"="y" {}
        div "data-1"="y" {}
    }
    .into_string()
}

fn splices(value: &str, n: usize) -> String {
    let class = "a b";
    locksley::html! {
        p { (value) " " (n) }
        p.(class) {}
        p.a.(class) {}
        p.{ "x-" (n) } {}
        p #(value) {}
        p #{ "row-" (n) } {}
        p title=(value) {}
        p title={ "a" (value) "b" } {}
        p { (class::CARD) }
        p.card {}
        a href="https://example.com/?a=1&b=2" {}
        a href="/books" {}
        p { (Book) }
        iframe srcdoc="plain" {}
        iframe srcdoc=(locksley::html! { p { "x" } }) {}
    }
    .into_string()
}

fn nested(value: &str, on: bool) -> String {
    let inner = locksley::html! { span.a { (value) } };
    locksley::html! {
        p { (inner) }
        p { (locksley::html! { b #a { (locksley::html! { i .card "data-x:y" { (value) } }) } }) }
        p.a title="x" {
            @if on {
                (locksley::html! { em ."Wide" {} })
            } @else {
                "no"
            }
        }
        (locksley::html! { u.a { (value) } }.into_string().len())
        (vec![locksley::html! { s.b {} }].len())
    }
    .into_string()
}

fn control_flow(on: bool) -> String {
    let items = ["x", "y"];
    locksley::html! {
        ul {
            @for item in items { li.a { (item) } }
        }
        @if on {
            p.a {}
        } @else if items.is_empty() {
            p.b {}
        } @else {
            p {}
        }
        @match items.len() {
            0 => { "none" },
            2 => p.b { "two" },
            _ => "many",
        }
        @let length = items.len();
        (length)
        @if let Some(first) = items.first() { (first) }
    }
    .into_string()
}

fn text() -> String {
    locksley::html! {
        (maud::DOCTYPE)
        p { "a < b & \"c\" 'd' > e" }
        p title="a < b & \"c\"" {}
        textarea { "x\n" }
        pre {
            ""
            b { "x" }
            "\n"
        }
        script src="/a.js" {}
        script { "let a = 1;" }
        svg {
            style { "a < b" }
            title { "x" }
        }
        p { r#"raw "text""# }
        br;
        "a" "b"
        { "c" { "d" } }
    }
    .into_string()
}

fn elements(on: bool) -> String {
    locksley::html! {
        #a { "x" }
        .a.b { "x" }
        .a #b title="x" { "x" }
        my-element some-attribute="x" { "y" }
        table { tr { td.a colspan="2" { "x" } } }
        // A comment.
        p /* inside */ .a {
            "x"
        } // at the end
        details open[on] { summary { "x" } }
        svg viewBox="0 0 1 1" xlink:href="#a" { path d="M0 0"; }
    }
    .into_string()
}

pub fn all() -> Vec<(&'static str, String)> {
    let mut all = vec![
        ("literal_classes", literal_classes()),
        ("literal_ids", literal_ids()),
        ("id_references", id_references()),
        ("names_outside_the_rule", names_outside_the_rule()),
        ("data_names", data_names("a < \"b\"")),
        ("splices", splices("a < \"b\"", 7)),
        ("text", text()),
    ];
    for on in [true, false] {
        all.extend([
            ("toggles", toggles(on)),
            ("blocks_of_names", blocks_of_names("a < \"b\"", on)),
            ("blocks_of_names", blocks_of_names("", on)),
            ("classes_after_data_names", classes_after_data_names(on)),
            ("nested", nested("a < \"b\"", on)),
            ("control_flow", control_flow(on)),
            ("elements", elements(on)),
        ]);
    }
    all
}
