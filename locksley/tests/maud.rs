//! The Maud bridge (feature `maud`): either kind of template splices the other, and the
//! already escaped HTML passes through unchanged (no double escaping).

use locksley::{Html, ToHtml, html};

const NAME: &str = "<Lyra & \"Bon Bon\">";
const ESCAPED: &str = r#"<b title="&lt;Lyra &amp; &quot;Bon Bon&quot;&gt;">&lt;Lyra &amp; &quot;Bon Bon&quot;&gt;</b>"#;

#[test]
fn maud_html_spliced_into_locksley_is_not_escaped_again() {
    let inner = maud::html! { b title=(NAME) { (NAME) } };
    let outer = html! { p { (inner) } };
    assert_eq!(outer.into_string(), format!("<p>{ESCAPED}</p>"));
}

#[test]
fn locksley_html_spliced_into_maud_is_not_escaped_again() {
    let inner = html! { b title=(NAME) { (NAME) } };
    let outer = maud::html! { p { (inner) } };
    assert_eq!(outer.into_string(), format!("<p>{ESCAPED}</p>"));
}

#[test]
fn a_round_trip_through_both_keeps_the_text() {
    let inner = html! { i { "a < b" } };
    let middle = maud::html! { span { (inner) } };
    let outer = html! { p { (middle) } };
    assert_eq!(outer.into_string(), "<p><span><i>a &lt; b</i></span></p>");
}

#[test]
fn from_converts_both_ways_without_escaping() {
    let locksley = html! { i { "&" } };
    let maud: maud::Html = locksley.clone().into();
    assert_eq!(maud.clone().into_string(), "<i>&amp;</i>");
    let back: Html = maud.into();
    assert_eq!(back.into_string(), locksley.into_string());
}

#[test]
fn a_function_taking_to_html_accepts_either_kind() {
    fn wrap(body: impl ToHtml) -> Html {
        html! { div { (body) } }
    }
    assert_eq!(
        wrap(maud::html! { "<m>" }).into_string(),
        "<div>&lt;m&gt;</div>"
    );
    assert_eq!(wrap(html! { "<l>" }).into_string(), "<div>&lt;l&gt;</div>");
}

#[test]
fn references_and_options_work_across_the_bridge() {
    let label: Option<maud::Html> = Some(maud::html! { "x" });
    let markup = html! { p { @if let Some(l) = &label { (l) } } };
    assert_eq!(markup.into_string(), "<p>x</p>");
    let inner = html! { "y" };
    let markup = maud::html! { p { (&inner) } };
    assert_eq!(markup.into_string(), "<p>y</p>");
}
