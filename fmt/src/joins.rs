//! What becomes of two tokens that are glued together: an error of rustc's lexer, which
//! `proc-macro2`'s fallback lexer reports only in part, or one operator of Rust.

use std::ops::Range;

use proc_macro2::TokenTree;

/// Whether rustc (edition 2024) rejects the join between `token`, which spans `range` in
/// `source`, and the text directly after it.
///
/// Which of these joins `proc-macro2` rejects itself depends on its version; the rules
/// here do not rely on it.
pub(crate) fn rustc_rejects(token: &TokenTree, range: Range<usize>, source: &str) -> bool {
    // The tokens of a doc comment all span the comment.
    if source.get(range.clone()) != Some(token.to_string().as_str()) {
        return false;
    }
    let before = source.get(..range.start).unwrap_or_default();
    let mut rest = source.get(range.end..).unwrap_or_default().chars();
    let next = rest.next();
    match token {
        // A reserved prefix: `section#id`, `a"b"`, `a'b'`. A raw identifier is none, and a
        // lifetime may touch a string.
        TokenTree::Ident(ident) => match next {
            Some('#' | '\'') => !ident.to_string().starts_with("r#"),
            Some('"') => !ident.to_string().starts_with("r#") && !before.ends_with('\''),
            _ => false,
        },
        // A reserved guarded string: `#"a"`, `##`.
        TokenTree::Punct(punct) => punct.as_char() == '#' && matches!(next, Some('#' | '"')),
        // A float with a radix prefix: `0x1.` before anything but a name or another `.`.
        TokenTree::Literal(literal) => {
            next == Some('.')
                && !rest
                    .next()
                    .is_some_and(|c| c.is_alphabetic() || matches!(c, '_' | '.'))
                && is_radix_integer(&literal.to_string())
        }
        TokenTree::Group(_) => false,
    }
}

/// The name that `source` starts with and the `#` or quote directly after it, if the two are
/// a reserved prefix and not the start of a literal (`b"`, `r#"`) or raw identifier.
pub(crate) fn reserved_prefix(source: &str) -> Option<(&str, char)> {
    let end = source.find(|c: char| !(c.is_alphanumeric() || c == '_'))?;
    let (name, rest) = source.split_at(end);
    let next = rest.chars().next()?;
    let rust_syntax = match next {
        '"' => matches!(name, "b" | "c" | "r" | "br" | "cr"),
        '\'' => name == "b",
        '#' => {
            name == "r"
                || matches!(name, "br" | "cr") && rest.trim_start_matches('#').starts_with('"')
        }
        _ => return None,
    };
    let is_name = name.starts_with(|c: char| c.is_alphabetic() || c == '_');
    (is_name && !rust_syntax).then_some((name, next))
}

/// Whether `first` and `second` are one operator of Rust when glued, or the start or end of
/// a longer one (`..=`, `<<=`).
pub(crate) fn forms_operator(first: char, second: char) -> bool {
    match second {
        '=' => "=!<>+-*/%^&|.".contains(first),
        '>' => "-=>".contains(first),
        '-' => first == '<',
        '&' | '|' | '<' | '.' | ':' => first == second,
        _ => false,
    }
}

/// Whether `literal` is a hexadecimal, octal or binary integer without a suffix.
fn is_radix_integer(literal: &str) -> bool {
    let (digits, radix) = match literal.get(..2) {
        Some("0x") => (&literal[2..], 16),
        Some("0o" | "0b") => (&literal[2..], 10),
        _ => return false,
    };
    digits.chars().all(|c| c == '_' || c.is_digit(radix))
}
