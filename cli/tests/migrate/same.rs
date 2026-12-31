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
    html! {
        p class="a" {}
        p class="card  a mt-4" title="x" {}
        p title="x" class="w-1/2 a" {}
        p CLASS="b" { "text" }
        div class="Wide md:flex a_b" { span class="a" { "x" } }
        input type="text" class="card" value="v";
    }
    .into_string()
}

fn literal_ids() -> String {
    html! {
        p id="a" {}
        p title="x" id="b" class="a" {}
        p id="Card" {}
        p id="card-title" { "x" }
        p id="row-" {}
    }
    .into_string()
}

fn id_references() -> String {
    html! {
        label for="a" { "x" }
        label for="Big" class="a" { "x" }
        p aria-labelledby="a" id="b" {}
        p aria-labelledby="a b" {}
        p aria-describedby="a B_1" title="x" {}
        button popovertarget="a" { "x" }
    }
    .into_string()
}

fn names_outside_the_rule() -> String {
    html! {
        p.Wide {}
        p.a.md:flex.b {}
        p.a_b.card__title {}
        p class="col-2__e a" {}
        p."w-1/2".a {}
        p #Big {}
        p #a_b.Wide {}
        p.mt-4 ."x y" {}
    }
    .into_string()
}

fn toggles(on: bool) -> String {
    html! {
        p.a[on] {}
        p.a.b[on] {}
        p.a.Wide[on].c2[!on] {}
        p.a[on].b[!on] {}
        input disabled[on] checked[!on];
        input disabled?[on];
        p title=[on.then_some("x")] {}
        p.a title="x" .b[on] {}
    }
    .into_string()
}

fn blocks_of_names(value: &str, on: bool) -> String {
    html! {
        p class={ "a " (value) } {}
        p class={ "a-" (value) " b" } title="x" {}
        p title="x" class={ @if on { "a" } @else { (value) } " b" } id={ "x-" (value) } {}
        p id={ (value) "-x" } class="a" { "x" }
        p class={} {}
        input type="text" class={
            // A comment.
            "a " (value)
        };
        div data-x:y .card id={ "x" (on) } {}
    }
    .into_string()
}

fn classes_after_data_names(on: bool) -> String {
    html! {
        div data-indicator:busy .card { "x" }
        div data-a__b ."card" {}
        div data-a__b .card.Wide title="x" {}
        div data-x:y .card[on] #a {}
        div data-x:y.card {}
        div data-x:y__z.a.b {}
        div data-x:y .300ms {}
        div title="x" .card {}
        div title="x" #a {}
        div title="x" .card #a hidden {}
    }
    .into_string()
}

fn data_names(value: &str) -> String {
    html! {
        div data-theme="dark" {}
        div data-theme=(value) data-role[true] {}
        div data-testid="a" .a {}
        div "data-x"="y" {}
        div data-1="y" {}
    }
    .into_string()
}

fn splices(value: &str, n: usize) -> String {
    let class = "a b";
    html! {
        p { (value) " " (n) }
        p.(class) {}
        p.a.(class) {}
        p.{ "x-" (n) } {}
        p #(value) {}
        p #{ "row-" (n) } {}
        p title=(value) {}
        p title={ "a" (value) "b" } {}
        p { (class::CARD) }
        p.(class::CARD) {}
        a href="https://example.com/?a=1&b=2" {}
        a href="/books" {}
        p { (Book) }
        iframe srcdoc="plain" {}
        iframe srcdoc=(html! { p { "x" } }) {}
    }
    .into_string()
}

fn nested(value: &str, on: bool) -> String {
    let inner = html! { span class="a" { (value) } };
    html! {
        p { (inner) }
        p { (html! { b id="a" { (html! { i data-x:y .card { (value) } }) } }) }
        p title="x" class="a" { @if on { (maud::html! { em.Wide {} }) } @else { "no" } }
        (locksley::html! { u.a { (value) } }.into_string().len())
        (vec![html! { s.b {} }].len())
    }
    .into_string()
}

fn control_flow(on: bool) -> String {
    let items = ["x", "y"];
    html! {
        ul {
            @for item in items { li class="a" { (item) } }
        }
        @if on { p.a {} } @else if items.is_empty() { p.b {} } @else { p {} }
        @match items.len() {
            0 => { "none" },
            2 => p class="b" { "two" },
            _ => "many",
        }
        @let length = items.len();
        (length)
        @if let Some(first) = items.first() { (first) }
    }
    .into_string()
}

fn text() -> String {
    html! {
        (maud::DOCTYPE)
        p { "a < b & \"c\" 'd' > e" }
        p title="a < b & \"c\"" {}
        textarea { "x\n" }
        pre { "" b { "x" } "\n" }
        script src="/a.js" {}
        script { "let a = 1;" }
        svg { style { "a < b" } title { "x" } }
        p { r#"raw "text""# }
        br;
        "a" "b"
        { "c" { "d" } }
    }
    .into_string()
}

fn elements(on: bool) -> String {
    html! {
        #a { "x" }
        .a.b { "x" }
        .a #b title="x" { "x" }
        my-element some-attribute="x" { "y" }
        table { tr { td.a colspan="2" { "x" } } }
        // A comment.
        p /* inside */ class="a" { "x" } // at the end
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
