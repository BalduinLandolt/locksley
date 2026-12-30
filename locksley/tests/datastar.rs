//! Datastar attributes with the `datastar` feature (on in Locksley's own tests through
//! its self dev-dependency): one valid template per table row, modifiers in rendered
//! names, escaping of values, options, `html_lazy!` and the quoted escape hatch.
//!
//! The attributes with a value kind take `js!` values (`tests/js.rs` covers the
//! language); the object forms without a key take an app's `Expression`.

#![cfg(feature = "datastar")]

use std::fmt;

use locksley::{
    datastar::{Expression, SignalName, Signals, VERSION},
    html, html_lazy, js,
    js::{Bool, Js},
};

mod class {
    pub const CARD: &str = "card";
}

/// The signals the `js!` values below use.
#[expect(dead_code, reason = "only the signal constants are used")]
#[derive(locksley::Signals)]
struct TestSignals {
    x: bool,
    n: i64,
    t: String,
}

mod signal {
    pub(crate) use super::test_signals::*;
}

/// A test expression for the object forms: its text as given.
struct Expr(&'static str);

impl fmt::Display for Expr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.0)
    }
}

impl Expression for Expr {}

/// A test signal name.
struct Signal(&'static str);

impl fmt::Display for Signal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.0)
    }
}

impl SignalName for Signal {}

/// A test signals object.
struct Object(&'static str);

impl fmt::Display for Object {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.0)
    }
}

impl Signals for Object {}

/// The facts stand in for the table, which `locksley` does not depend on;
/// `syntax/tests/datastar_table.rs` compares the two.
#[test]
fn version_is_the_tables() {
    let facts = include_str!("../../syntax/tests/data/datastar.facts");
    let version = facts.lines().find_map(|line| line.strip_prefix("version "));
    assert_eq!(version, Some(VERSION));
}

#[test]
fn one_template_per_attribute() {
    let e = Expr("{a: $x}");
    let set = js! { $x = true };
    let x = js! { $x };
    let t = js! { $t };
    let name = Signal("title");
    let signals = Object("{open: false}");
    let nonce = "n0nce";
    let filter = js! { include = [$x] };
    let markup = html! {
        div data-attr:title=(x) data-attr=(e) {}
        input data-bind=(name) data-bind:title;
        div data-class:hidden=(x) data-class=(e) {}
        div data-computed:total=(x) data-computed=(e) {}
        div data-effect=(set) {}
        div data-ignore {}
        div data-ignore-morph {}
        div data-indicator=(name) data-indicator:loading {}
        div data-init=(set) {}
        pre data-json-signals {}
        pre data-json-signals=(filter) {}
        html data-nonce=(nonce) {}
        button data-on:click=(set) {}
        div data-on-intersect=(set) {}
        div data-on-interval=(set) {}
        div data-on-signal-patch=(set) data-on-signal-patch-filter=(filter) {}
        details data-preserve-attr="open" {}
        dialog data-ref=(name) data-ref:dialog {}
        p data-show=(x) {}
        div data-signals=(signals) data-signals:open=(x) data-signals:form.title=(t) {}
        div data-style:display=(t) data-style=(e) {}
        p data-text=(t) {}
    };
    assert_eq!(
        markup.into_string(),
        concat!(
            r#"<div data-attr:title="$x" data-attr="{a: $x}"></div>"#,
            r#"<input data-bind="title" data-bind:title>"#,
            r#"<div data-class:hidden="$x" data-class="{a: $x}"></div>"#,
            r#"<div data-computed:total="$x" data-computed="{a: $x}"></div>"#,
            r#"<div data-effect="$x = true"></div>"#,
            r#"<div data-ignore></div>"#,
            r#"<div data-ignore-morph></div>"#,
            r#"<div data-indicator="title" data-indicator:loading></div>"#,
            r#"<div data-init="$x = true"></div>"#,
            r#"<pre data-json-signals></pre>"#,
            r#"<pre data-json-signals="{&quot;include&quot;: &quot;^(x)(\\.|$)&quot;}"></pre>"#,
            r#"<html data-nonce="n0nce"></html>"#,
            r#"<button data-on:click="$x = true"></button>"#,
            r#"<div data-on-intersect="$x = true"></div>"#,
            r#"<div data-on-interval="$x = true"></div>"#,
            r#"<div data-on-signal-patch="$x = true" data-on-signal-patch-filter="{&quot;include&quot;: &quot;^(x)(\\.|$)&quot;}"></div>"#,
            r#"<details data-preserve-attr="open"></details>"#,
            r#"<dialog data-ref="title" data-ref:dialog></dialog>"#,
            r#"<p data-show="$x"></p>"#,
            r#"<div data-signals="{open: false}" data-signals:open="$x" data-signals:form.title="$t"></div>"#,
            r#"<div data-style:display="$t" data-style="{a: $x}"></div>"#,
            r#"<p data-text="$t"></p>"#,
        )
    );
}

#[test]
fn rendered_names_keep_modifiers_and_tags() {
    let go = js! { $n = 1 };
    let markup = html! {
        input data-on:input__debounce.300ms.leading=(go);
        div data-on:click__throttle.1s.noleading.trailing__prevent__stop=(go) {}
        div data-on-intersect__threshold.25__once=(go) {}
        div data-signals:my-key__case.camel__ifmissing=js!{ $n } {}
        div data-on:keydown__window=(go) {}
        div.card data-ignore__self {}
    };
    assert_eq!(
        markup.into_string(),
        concat!(
            r#"<input data-on:input__debounce.300ms.leading="$n = 1">"#,
            r#"<div data-on:click__throttle.1s.noleading.trailing__prevent__stop="$n = 1"></div>"#,
            r#"<div data-on-intersect__threshold.25__once="$n = 1"></div>"#,
            r#"<div data-signals:my-key__case.camel__ifmissing="$n"></div>"#,
            r#"<div data-on:keydown__window="$n = 1"></div>"#,
            r#"<div class="card" data-ignore__self></div>"#,
        )
    );
}

#[test]
fn dotted_names_without_quotes_next_to_a_class_written_first() {
    // Classes come before attributes, so a `.` after a modifier or a key of a `data-`
    // name is unambiguous.
    let go = js! { $n = 1 };
    let markup = html! {
        div.card data-on:click__debounce.500ms=(go) {}
        input.card data-bind:form.title;
        div.card data-signals:form.title=js!{ $t } data-on:input__debounce.300ms.leading=(go) {}
    };
    assert_eq!(
        markup.into_string(),
        concat!(
            r#"<div class="card" data-on:click__debounce.500ms="$n = 1"></div>"#,
            r#"<input class="card" data-bind:form.title>"#,
            r#"<div class="card" data-signals:form.title="$t" data-on:input__debounce.300ms.leading="$n = 1"></div>"#,
        )
    );
}

#[test]
fn values_are_escaped() {
    let e = Expr(r#"{a: $a && $b < 1 ? "x" : 'y'}"#);
    let markup = html! {
        p data-text=js!{ $x && $n < 1 ? "x" : "y" } data-attr=(e) {}
    };
    assert_eq!(
        markup.into_string(),
        concat!(
            r#"<p data-text="$x &amp;&amp; $n &lt; 1 ? &quot;x&quot; : &quot;y&quot;""#,
            r#" data-attr="{a: $a &amp;&amp; $b &lt; 1 ? &quot;x&quot; : 'y'}"></p>"#,
        )
    );
}

#[test]
fn options_render_only_for_some() {
    let some = Some(js! { $x });
    let none: Option<Js<Bool>> = None;
    let name = Some(Signal("title"));
    let markup = html! {
        p data-show=[some] {}
        p data-show=[none] {}
        input data-bind=[name];
    };
    assert_eq!(
        markup.into_string(),
        r#"<p data-show="$x"></p><p></p><input data-bind="title">"#
    );
}

#[test]
fn lazy_templates_borrow_values() {
    let toggle = js! { $x = !$x };
    let fragment = html_lazy! { button data-on:click=(toggle) { "+" } };
    let markup = html! { (fragment) (fragment) };
    assert_eq!(
        markup.into_string(),
        r#"<button data-on:click="$x = !$x">+</button><button data-on:click="$x = !$x">+</button>"#
    );
}

#[test]
fn values_by_reference() {
    let (shown, text) = (js! { $x }, js! { $t });
    let (shown, text) = (&shown, &text);
    let markup = html! { p data-show=(shown) data-text=(*text) data-attr=(&Expr("{a: $x}")) {} };
    assert_eq!(
        markup.into_string(),
        r#"<p data-show="$x" data-text="$t" data-attr="{a: $x}"></p>"#
    );
    let shown = &js! { $x == true };
    let markup =
        html! { p data-show=(&shown) data-attr:aria-expanded=(&shown) data-text=[Some(&text)] {} };
    assert_eq!(
        markup.into_string(),
        r#"<p data-show="$x === true" data-attr:aria-expanded="String($x === true)" data-text="$t"></p>"#
    );
}

#[test]
fn quoted_names_are_unchecked() {
    let theme = "dark";
    let markup = html! {
        html "data-theme"=(theme) "data-x"="free" "data-on:click"="raw()" {}
    };
    assert_eq!(
        markup.into_string(),
        r#"<html data-theme="dark" data-x="free" data-on:click="raw()"></html>"#
    );
}

#[test]
fn nonce_and_preserve_attr_take_any_value() {
    let nonce = String::from("abc\"def");
    let names = "open class";
    let markup = html! {
        html data-nonce=(nonce) {}
        details data-preserve-attr=(names) {}
        details data-preserve-attr="open" {}
    };
    assert_eq!(
        markup.into_string(),
        concat!(
            r#"<html data-nonce="abc&quot;def"></html>"#,
            r#"<details data-preserve-attr="open class"></details>"#,
            r#"<details data-preserve-attr="open"></details>"#,
        )
    );
}

/// A value whose `ToHtml` writes raw markup and whose `Display` writes the same text.
struct Raw;

impl locksley::ToHtml for Raw {
    fn append_html_to(&self, output: &mut locksley::Output) {
        locksley::Html::from_already_escaped_const("<b>\"x\"</b>").append_html_to(output);
    }
}

impl fmt::Display for Raw {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("<b>\"x\"</b>")
    }
}

#[test]
fn nonce_and_preserve_attr_values_are_escaped_not_to_html() {
    // Attribute values are text: a plain attribute writes the `Display` text escaped, as
    // the Datastar attributes do, never the `ToHtml` markup.
    let markup = html! {
        p title=(Raw) {}
        html data-nonce=(Raw) {}
        details data-preserve-attr=[Some(Raw)] {}
    };
    assert_eq!(
        markup.into_string(),
        concat!(
            r#"<p title="&lt;b&gt;&quot;x&quot;&lt;/b&gt;"></p>"#,
            r#"<html data-nonce="&lt;b&gt;&quot;x&quot;&lt;/b&gt;"></html>"#,
            r#"<details data-preserve-attr="&lt;b&gt;&quot;x&quot;&lt;/b&gt;"></details>"#,
        )
    );
}

#[test]
fn static_datastar_templates_stay_constant() {
    const STATIC: locksley::Html = html! { div data-ignore__self data-ignore-morph {} };
    assert_eq!(
        STATIC.into_string(),
        r#"<div data-ignore__self data-ignore-morph></div>"#
    );
}
