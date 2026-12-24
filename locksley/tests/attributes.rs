//! Attribute values are text: every `Display` type renders as before in a splice, an
//! option and a block, and the names that stay allowed compile and render as written.

use std::{borrow::Cow, fmt};

use axum_extra::routing::TypedPath;
use locksley::{Id, html};
use serde::Deserialize;

#[derive(TypedPath, Deserialize)]
#[typed_path("/books/{id}")]
struct BookPage {
    id: u32,
}

/// A type with `Display` only.
struct Label;

impl fmt::Display for Label {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a<b>\"c\" & d")
    }
}

/// A type whose `ToHtml` and `Display` differ: the attribute takes `Display`.
struct Both;

impl fmt::Display for Both {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("<text>")
    }
}

impl locksley::ToHtml for Both {
    fn append_html_to(&self, output: &mut locksley::Output) {
        output.push_already_escaped("<markup>");
    }
}

/// Renders `$value` as a splice, an option and a block value and checks the three.
macro_rules! all_forms {
    ($value:expr, $expected:expr) => {{
        let expected: &str = $expected;
        assert_eq!(
            html! { p title=($value) {} }.into_string(),
            format!(r#"<p title="{expected}"></p>"#)
        );
        assert_eq!(
            html! { p title=[Some($value)] {} }.into_string(),
            format!(r#"<p title="{expected}"></p>"#)
        );
        assert_eq!(
            html! { p title={ "<" ($value) ">" } {} }.into_string(),
            format!(r#"<p title="&lt;{expected}&gt;"></p>"#)
        );
    }};
}

#[test]
fn display_types_render_in_every_form() {
    all_forms!("text", "text");
    all_forms!(String::from("a&b"), "a&amp;b");
    all_forms!(Cow::Borrowed("c\"d"), "c&quot;d");
    all_forms!(&String::from("ref"), "ref");
    all_forms!(Box::new("boxed"), "boxed");
    all_forms!(7u8, "7");
    all_forms!(-8i64, "-8");
    all_forms!(u128::MAX, "340282366920938463463374607431768211455");
    all_forms!(isize::MIN, &isize::MIN.to_string());
    all_forms!(1.5f32, "1.5");
    all_forms!(0.1f64, "0.1");
    all_forms!('<', "&lt;");
    all_forms!(true, "true");
    all_forms!(Id::new("page-title"), "page-title");
    all_forms!(Label, "a&lt;b&gt;&quot;c&quot; &amp; d");
    all_forms!(format_args!("{}-{}", 1, 2), "1-2");
    all_forms!(BookPage { id: 3 }, "/books/3");
}

#[test]
fn block_element_ids_are_text() {
    #[cfg(not(feature = "strict-values"))]
    {
        let row = String::from("a\" onclick=\"x");
        assert_eq!(
            html! { p #{ "row-" (row) } {} }.into_string(),
            r#"<p id="row-a&quot; onclick=&quot;x"></p>"#
        );
        assert_eq!(html! { p #{ (7) } {} }.into_string(), r#"<p id="7"></p>"#);
    }
}

#[test]
fn display_wins_over_to_html_in_attributes() {
    assert_eq!(
        html! { p title=(Both) {} }.into_string(),
        r#"<p title="&lt;text&gt;"></p>"#
    );
    assert_eq!(html! { (Both) }.into_string(), "<markup>");
}

#[test]
fn nested_splices_are_text() {
    let items = [1, 2, 3];
    let on = true;
    let result = html! {
        p title={
            @let n = items.len();
            "n=" (n)
            @if on { " on " (Label) } @else { " off" }
            @for item in items { "," (item) }
            @match n { 3 => { "!" (n) } _ => {} }
        } {}
    };
    assert_eq!(
        result.into_string(),
        r#"<p title="n=3 on a&lt;b&gt;&quot;c&quot; &amp; d,1,2,3!3"></p>"#
    );
}

#[test]
fn class_splices_are_text() {
    let extra = "x&y";
    assert_eq!(
        html! { p.(extra) {} }.into_string(),
        r#"<p class="x&amp;y"></p>"#
    );
    assert_eq!(html! { p.(7) {} }.into_string(), r#"<p class="7"></p>"#);
}

#[test]
fn element_text_still_renders_markup() {
    let markup = html! { b { "x" } };
    assert_eq!(html! { p { (markup) } }.into_string(), "<p><b>x</b></p>");
}

#[test]
fn event_handlers_take_a_literal_or_nothing() {
    let on = true;
    assert_eq!(
        html! { button onclick="history.back()" {} }.into_string(),
        r#"<button onclick="history.back()"></button>"#
    );
    assert_eq!(
        html! { button onclick {} }.into_string(),
        "<button onclick></button>"
    );
    assert_eq!(
        html! { button onclick[on] {} }.into_string(),
        "<button onclick></button>"
    );
    assert_eq!(
        html! { button onclick[!on] {} }.into_string(),
        "<button></button>"
    );
}

#[test]
fn quoted_names_are_the_escape_hatch() {
    let handler = "go(\"x\")";
    assert_eq!(
        html! { button "onclick"=(handler) {} }.into_string(),
        r#"<button onclick="go(&quot;x&quot;)"></button>"#
    );
    assert_eq!(
        html! { p "data-theme"=("dark") "data-x"=[Some(1)] {} }.into_string(),
        r#"<p data-theme="dark" data-x="1"></p>"#
    );
}

#[test]
fn names_that_only_start_with_on_are_plain() {
    assert_eq!(
        html! { p only=(1) onboarding-step=("two") {} }.into_string(),
        r#"<p only="1" onboarding-step="two"></p>"#
    );
}

#[cfg(feature = "datastar")]
mod datastar {
    use locksley::{html, js};

    mod signal {
        pub(super) use super::flags::*;
    }

    #[expect(dead_code, reason = "only the signal constant is used")]
    #[derive(locksley::Signals)]
    struct Flags {
        open: bool,
    }

    #[test]
    fn js_and_signal_render_in_every_form() {
        let expr = js! { $open };
        assert_eq!(
            html! { p title=(&expr) {} }.into_string(),
            r#"<p title="$open"></p>"#
        );
        assert_eq!(
            html! { p title=[Some(&expr)] {} }.into_string(),
            r#"<p title="$open"></p>"#
        );
        assert_eq!(
            html! { p title={ "<" (&expr) ">" } {} }.into_string(),
            r#"<p title="&lt;$open&gt;"></p>"#
        );
        assert_eq!(
            html! { p title=(signal::open) {} }.into_string(),
            r#"<p title="open"></p>"#
        );
        assert_eq!(
            html! { p title=[Some(signal::open)] {} }.into_string(),
            r#"<p title="open"></p>"#
        );
        assert_eq!(
            html! { p title={ "<" (signal::open) ">" } {} }.into_string(),
            r#"<p title="&lt;open&gt;"></p>"#
        );
    }

    #[test]
    fn quoted_datastar_names_are_unchecked() {
        let handler = "alert(1)";
        assert_eq!(
            html! { button "data-on:click"=(handler) {} }.into_string(),
            r#"<button data-on:click="alert(1)"></button>"#
        );
        assert_eq!(
            html! { p "data-theme"=("dark") {} }.into_string(),
            r#"<p data-theme="dark"></p>"#
        );
    }

    #[test]
    fn data_attr_keys_other_than_code_and_urls_compile() {
        assert_eq!(
            html! { a data-attr:title=js!{ "/x" } {} }.into_string(),
            r#"<a data-attr:title="&quot;/x&quot;"></a>"#
        );
        assert_eq!(
            html! { animate attributeName="opacity" data-attr:values=js!{ "0.5" } {} }
                .into_string(),
            r#"<animate attributeName="opacity" data-attr:values="&quot;0.5&quot;"></animate>"#
        );
    }
}

#[cfg(not(feature = "strict-values"))]
#[test]
fn element_id_splices_are_text() {
    let string = String::from("a&b");
    let number = 7;
    assert_eq!(
        html! { p #(string) {} p #(number) {} p #(&string) {} }.into_string(),
        r#"<p id="a&amp;b"></p><p id="7"></p><p id="a&amp;b"></p>"#
    );
    assert_eq!(
        html! { p #(Both) {} }.into_string(),
        r#"<p id="&lt;text&gt;"></p>"#
    );
}

#[test]
fn element_id_splices_render_ids() {
    let id = Id::new("row-1");
    assert_eq!(
        html! { p #(id) {} p #(&id) {} }.into_string(),
        r#"<p id="row-1"></p><p id="row-1"></p>"#
    );
}
