//! The Maud bridge (feature `maud`): either kind of template splices the other, and the
//! already escaped HTML passes through unchanged (no double escaping).

use std::fmt;

use locksley::{Html, Output, ToHtml, html, html_lazy};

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

/// Maud's `ToHtml` writes markup, `Display` text.
struct Badge(&'static str);

impl maud::ToHtml for Badge {
    fn append_html_to(&self, output: &mut maud::Output) {
        output.push(maud::html! { b { (self.0) } });
    }
}

impl fmt::Display for Badge {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "text {}", self.0)
    }
}

/// Writes something else through each trait.
struct Both;

impl ToHtml for Both {
    fn append_html_to(&self, output: &mut Output) {
        output.push(html! { i { "locksley" } });
    }
}

impl maud::ToHtml for Both {
    fn append_html_to(&self, output: &mut maud::Output) {
        output.push(maud::html! { i { "maud" } });
    }
}

impl fmt::Display for Both {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("text")
    }
}

const BADGE: &str = "<b>a &lt; b</b>";

#[test]
fn mauds_to_html_goes_before_display() {
    let badge = Badge("a < b");
    assert_eq!(html! { (badge) }.into_string(), BADGE);
    assert_eq!(html! { (&badge) (&&badge) }.into_string(), BADGE.repeat(2));
    assert_eq!(html! { (Box::new(Badge("a < b"))) }.into_string(), BADGE);
    assert_eq!(html_lazy! { (badge) }.to_html().into_string(), BADGE);
}

#[test]
fn locksleys_to_html_goes_before_mauds() {
    assert_eq!(
        html! { (Both) (&Both) }.into_string(),
        "<i>locksley</i>".repeat(2)
    );
}

#[test]
fn a_type_with_only_display_renders_its_text() {
    struct Text;
    impl fmt::Display for Text {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str("a < b")
        }
    }
    assert_eq!(html! { (Text) }.into_string(), "a &lt; b");
}

#[test]
fn a_type_with_only_mauds_to_html_renders() {
    let lazy = maud::html_lazy! { u { "<" } };
    assert_eq!(html! { (lazy) }.into_string(), "<u>&lt;</u>");
}

#[test]
fn trait_objects_render_through_mauds_to_html() {
    trait View: maud::ToHtml + fmt::Display {}
    impl View for Badge {}

    let badge = Badge("a < b");
    let object: &dyn maud::ToHtml = &badge;
    let view: &dyn View = &badge;
    let boxed: Box<dyn View> = Box::new(Badge("a < b"));
    assert_eq!(
        html! { (object) (*object) (view) (*view) (boxed) (*boxed) }.into_string(),
        BADGE.repeat(6)
    );
}

#[test]
fn a_bound_decides_what_a_generic_value_renders() {
    fn maud_only<T: maud::ToHtml>(value: T) -> Html {
        html! { (value) }
    }
    fn maud_and_display<T: maud::ToHtml + fmt::Display + ?Sized>(value: &T) -> Html {
        html! { (value) (*value) }
    }
    fn all<T: ToHtml + maud::ToHtml + fmt::Display>(value: T) -> Html {
        html! { (value) }
    }
    fn display_only<T: fmt::Display>(value: T) -> Html {
        html! { (value) }
    }
    assert_eq!(maud_only(Badge("a < b")).into_string(), BADGE);
    assert_eq!(
        maud_and_display(&Badge("a < b")).into_string(),
        BADGE.repeat(2)
    );
    assert_eq!(all(Both).into_string(), "<i>locksley</i>");
    assert_eq!(display_only(Badge("a < b")).into_string(), "text a &lt; b");
}

#[test]
fn impl_trait_renders_through_mauds_to_html() {
    fn argument(value: impl maud::ToHtml + fmt::Display) -> Html {
        html! { (value) }
    }
    fn returned() -> impl maud::ToHtml + fmt::Display {
        Badge("a < b")
    }
    assert_eq!(argument(Badge("a < b")).into_string(), BADGE);
    assert_eq!(html! { (returned()) }.into_string(), BADGE);
}

#[test]
fn append_html_to_renders_even_if_the_type_has_its_own_to_html() {
    struct Own;
    impl maud::ToHtml for Own {
        fn append_html_to(&self, output: &mut maud::Output) {
            output.push("appended");
        }
        fn to_html(&self) -> maud::Html {
            maud::html! { "own" }
        }
    }
    assert_eq!(html! { (Own) }.into_string(), "appended");
}

#[test]
fn srcdoc_renders_mauds_to_html_like_an_element_body() {
    let expected = r#"<iframe srcdoc="&lt;b&gt;x&lt;/b&gt;"></iframe>"#;
    let splice = html! { iframe srcdoc=(Badge("x")) {} };
    assert_eq!(splice.into_string(), expected);
    let option = html! { iframe srcdoc=[Some(Badge("x"))] {} };
    assert_eq!(option.into_string(), expected);
    let block = html! { iframe srcdoc={ (Badge("x")) } {} };
    assert_eq!(block.into_string(), expected);
}

#[test]
fn attributes_render_display_never_mauds_to_html() {
    let badge = Badge("\"");
    let markup = html! { p.(badge) title=(badge) lang={ "x-" (badge) } dir=[Some(&badge)] {} };
    assert_eq!(
        markup.into_string(),
        r#"<p class="text &quot;" title="text &quot;" lang="x-text &quot;" dir="text &quot;"></p>"#
    );
}

#[cfg(not(feature = "strict-values"))]
#[test]
fn element_ids_and_urls_render_display_never_mauds_to_html() {
    let badge = Badge("\"");
    let markup = html! { a #(badge) href=(badge) {} };
    assert_eq!(
        markup.into_string(),
        r#"<a id="text &quot;" href="text &quot;"></a>"#
    );
}

#[test]
fn locksleys_html_lazy_fits_into_a_maud_template() {
    let lazy = html_lazy! { u { "<" } };
    assert_eq!(
        maud::html! { p { (lazy) } }.into_string(),
        "<p><u>&lt;</u></p>"
    );
}
