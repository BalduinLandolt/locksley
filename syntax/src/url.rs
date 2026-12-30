//! The scheme rule for URL attributes (`href`, `src`, `action`, `formaction`,
//! `xlink:href`), applied to literals at compile time.
//!
//! KEEP IN SYNC with `locksley::macro_private::url_allowed` in `locksley/src/lib.rs`,
//! which applies the same rule to rendered values (the runtime never depends on this
//! crate). Both run the cases of `syntax/tests/data/url_cases.rs`.

use crate::ast::{Markup, NoElement};

/// The compile-time text of a URL attribute's value: a literal, or a block of only literals.
pub fn literal_text(value: &Markup<NoElement>) -> Option<String> {
    match value {
        Markup::Lit(lit) => Some(lit.value()),
        Markup::Block(block) => block
            .markups
            .markups
            .iter()
            .map(|markup| match markup {
                Markup::Lit(lit) => Some(lit.value()),
                _ => None,
            })
            .collect(),
        _ => None,
    }
}

const SCHEMES: &[&str] = &["http", "https", "mailto", "tel"];

/// The schemes [`is_allowed_url`] accepts, in words, for diagnostics. Keep in sync with
/// `SCHEMES`.
pub const ALLOWED_SCHEMES: &str = "`http`, `https`, `mailto` or `tel`";

/// Whether `text` is a URL a URL attribute accepts: relative, or with the scheme `http`,
/// `https`, `mailto` or `tel`.
///
/// Leading whitespace or control characters are rejected, and so are whitespace or
/// control characters before the first `:` when no `/`, `?` or `#` comes first: browsers
/// strip them from a scheme (`java\tscript:`). Without a `:` first the text is relative.
pub fn is_allowed_url(text: &str) -> bool {
    let bytes = text.as_bytes();
    if bytes
        .first()
        .is_some_and(|byte| byte.is_ascii_whitespace() || byte.is_ascii_control())
    {
        return false;
    }
    let end = bytes
        .iter()
        .position(|byte| matches!(byte, b':' | b'/' | b'?' | b'#'))
        .unwrap_or(bytes.len());
    if bytes.get(end) != Some(&b':') {
        return true;
    }
    let scheme = &bytes[..end];
    if scheme
        .iter()
        .any(|byte| byte.is_ascii_whitespace() || byte.is_ascii_control())
    {
        return false;
    }
    let is_scheme = scheme.first().is_some_and(u8::is_ascii_alphabetic)
        && scheme
            .iter()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'+' | b'.' | b'-'));
    !is_scheme
        || SCHEMES
            .iter()
            .any(|allowed| scheme.eq_ignore_ascii_case(allowed.as_bytes()))
}

pub(crate) fn has_allowed_scheme(text: &str) -> bool {
    text.split_once(':').is_some_and(|(scheme, _)| {
        SCHEMES
            .iter()
            .any(|allowed| scheme.eq_ignore_ascii_case(allowed))
    })
}

#[cfg(test)]
mod tests {
    use super::is_allowed_url;

    include!("../tests/data/url_cases.rs");

    #[test]
    fn accepted_texts() {
        for text in ACCEPTED {
            assert!(is_allowed_url(text), "{text:?} should be accepted");
        }
    }

    #[test]
    fn rejected_texts() {
        for text in REJECTED {
            assert!(!is_allowed_url(text), "{text:?} should be rejected");
        }
    }
}
