//! The values that go directly into `script` and `style`.

#[cfg(target_has_atomic = "ptr")]
use alloc::sync::Arc;
use alloc::{boxed::Box, string::String};
use core::fmt::Display;

use crate::{Html, HtmlLazy, Output, ToHtml, display, escape};

/// JavaScript, JSON or CSS you vouch for, written as code directly inside `script` or
/// `style`: `script { (Trusted(include_str!("app.js"))) }`.
///
/// Never wrap text from a user. Tags that would end the element are escaped (`</script` as
/// `<\/script`, `<script` in a `script` as `<\u0073cript`); strings keep their value. For HTML
/// you vouch for, use [`Html::from_already_escaped`]. The rules:
/// <https://balduinlandolt.github.io/locksley/reference/syntax.html#script-and-style>.
///
/// ```
/// use locksley::{Trusted, html};
///
/// const THEME: &str = "nav > a { color: teal }";
/// let markup = html! { style { (Trusted(THEME)) } };
/// assert_eq!(
///     markup.into_string(),
///     "<style>nav > a { color: teal }</style>",
/// );
/// ```
#[derive(Debug, Clone, Copy)]
pub struct Trusted<T>(pub T);

/// A value as JSON, for a `script` or a `js!` payload; made by [`json`].
#[cfg(feature = "json")]
#[derive(Debug, Clone)]
pub struct Json(String);

/// Data as JSON (feature `json`): for a `script`, in a data island or as a JavaScript value,
/// and for the `payload` of a backend action in `js!`.
///
/// Write no quotes around it: a string brings its own. `<`, `>`, `&`, `'`, `/` and the line
/// separators U+2028 and U+2029 are written as JSON escapes, so the data cannot end the
/// element or a JavaScript comment.
///
/// As JavaScript, a `__proto__` key sets the prototype and integers above 2^53 lose
/// precision, as in any JSON pasted into a script.
///
/// ```
/// use locksley::{html, json};
///
/// let title = "Dune</script>";
/// let markup = html! { script { "let title = " (json(title)) ";" } };
/// assert_eq!(
///     markup.into_string(),
///     r#"<script>let title = "Dune\u003c\/script\u003e";</script>"#,
/// );
/// ```
///
/// # Panics
///
/// If the value's `Serialize` fails, such as for a map with struct keys. To handle the
/// error, call `serde_json::to_value` first and pass its result.
#[cfg(feature = "json")]
pub fn json(value: impl serde_core::Serialize) -> Json {
    let text = match serde_json::to_string(&value) {
        Ok(text) => text,
        Err(error) => panic!("`locksley::json`: the value does not serialize: {error}"),
    };
    // JSON has these characters only inside strings. The `/` ends a comment and a regular
    // expression, and U+2028 and U+2029 end a line comment.
    let mut escaped = String::with_capacity(text.len());
    // A `serde_json::value::RawValue` can hold a `/` that is escaped already.
    let mut after_backslash = false;
    for char in text.chars() {
        match char {
            '/' if !after_backslash => escaped.push_str("\\/"),
            // Between tokens, from a `RawValue`: a line break would end a line comment.
            '\n' | '\r' => escaped.push(' '),
            '\u{2028}' => escaped.push_str("\\u2028"),
            '\u{2029}' => escaped.push_str("\\u2029"),
            '<' => escaped.push_str("\\u003c"),
            '>' => escaped.push_str("\\u003e"),
            '&' => escaped.push_str("\\u0026"),
            '\'' => escaped.push_str("\\u0027"),
            _ => escaped.push(char),
        }
        after_backslash = char == '\\' && !after_backslash;
    }
    Json(escaped)
}

#[cfg(feature = "datastar")]
impl Json {
    pub(crate) fn text(&self) -> &str {
        &self.0
    }
}

/// The raw text element a value goes into.
pub trait RawTextElement {
    /// Whether it is `script`.
    const SCRIPT: bool;
}

/// `script`.
pub enum Script {}

/// `style`.
pub enum Style {}

impl RawTextElement for Script {
    const SCRIPT: bool = true;
}

impl RawTextElement for Style {
    const SCRIPT: bool = false;
}

/// The values a splice directly inside the raw text element `E` accepts.
#[diagnostic::on_unimplemented(
    message = "`{Self}` cannot be spliced directly into `script` or `style`",
    label = "would be code",
    note = "data, in a `script` only: `(locksley::json(&value))`, without quotes around it (feature `json`)",
    note = "JavaScript or CSS you vouch for: `(locksley::Trusted(text))`",
    note = "text in a page template (`script type=\"text/template\"`): inside a nested element, `p {{ (text) }}`"
)]
pub trait RawTextValue<E> {
    /// Writes the value. In `foreign` content (`svg`, `math`) the parser decodes entities.
    fn write_raw_text(&self, output: &mut Output, foreign: bool);
}

/// Writes a splice directly inside the raw text element `E`.
pub fn raw_text<E, T: RawTextValue<E> + ?Sized>(output: &mut Output, value: &T, foreign: bool) {
    value.write_raw_text(output, foreign);
}

macro_rules! forward_raw_text {
    ($($(#[$attr:meta])* $pointer:ty)*) => {$(
        $(#[$attr])*
        impl<E, T: RawTextValue<E> + ?Sized> RawTextValue<E> for $pointer {
            fn write_raw_text(&self, output: &mut Output, foreign: bool) {
                T::write_raw_text(self, output, foreign);
            }
        }
    )*};
}

forward_raw_text! {
    &T
    &mut T
    Box<T>
    #[cfg(target_has_atomic = "ptr")]
    Arc<T>
}

fn write_display(value: &dyn Display, output: &mut Output) {
    display(value).append_html_to(output);
}

macro_rules! display_raw_text {
    ($($ty:ty)*) => {$(
        impl<E> RawTextValue<E> for $ty {
            fn write_raw_text(&self, output: &mut Output, _foreign: bool) {
                write_display(self, output);
            }
        }
    )*};
}

display_raw_text! {
    i8 i16 i32 i64 i128 isize
    u8 u16 u32 u64 u128 usize
    f32 f64 bool
}

impl<E> RawTextValue<E> for Html {
    fn write_raw_text(&self, output: &mut Output, _foreign: bool) {
        self.append_html_to(output);
    }
}

impl<E, F: Fn(&mut Output)> RawTextValue<E> for HtmlLazy<F> {
    fn write_raw_text(&self, output: &mut Output, _foreign: bool) {
        self.append_html_to(output);
    }
}

#[cfg(feature = "maud")]
impl<E> RawTextValue<E> for maud::Html {
    fn write_raw_text(&self, output: &mut Output, _foreign: bool) {
        self.append_html_to(output);
    }
}

#[cfg(feature = "json")]
impl RawTextValue<Script> for Json {
    fn write_raw_text(&self, output: &mut Output, _foreign: bool) {
        // XSS-SAFETY: `json` leaves no `<` and no `&`.
        output.push_already_escaped(&self.0);
    }
}

impl<E: RawTextElement, T: AsRef<str>> RawTextValue<E> for Trusted<T> {
    fn write_raw_text(&self, output: &mut Output, foreign: bool) {
        let text = self.0.as_ref();
        if foreign {
            escape::escape_to_string(text, &mut output.buffer);
        } else {
            write_code(text, E::SCRIPT, &mut output.buffer);
        }
    }
}

/// Writes `text`, escaping each tag that would end the element or hide its end tag.
// `\u0073` is `s` in a JavaScript identifier too, so `i<scripts.length` keeps its meaning.
//
// KEEP IN SYNC with `RAW_TEXT_TAGS` in `syntax/src/check.rs`, the rule for literals.
fn write_code(text: &str, script: bool, output: &mut String) {
    let starts_with = |rest: &str, name: &str| {
        rest.get(..name.len())
            .is_some_and(|start| start.eq_ignore_ascii_case(name))
    };
    let mut rest = text;
    while let Some(index) = rest.find('<') {
        let (before, after) = rest.split_at(index + 1);
        output.push_str(before);
        rest = after;
        if ["/script", "/style", "/noscript"]
            .iter()
            .any(|tag| starts_with(rest, tag))
        {
            output.push('\\');
        } else if script && starts_with(rest, "script") {
            output.push_str(if rest.starts_with('s') {
                "\\u0073"
            } else {
                "\\u0053"
            });
            rest = &rest[1..];
        }
    }
    output.push_str(rest);
}
