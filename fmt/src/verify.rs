//! Safety checks on a formatted body. Idempotence is checked per file in `lib.rs`.

use locksley_syntax::Template;
use proc_macro2::{Delimiter, LexError, Spacing, TokenStream, TokenTree};

use crate::{comments::scan, joins};

/// Checks that `formatted` (a body without its braces) parses without diagnostics, has the
/// same tokens, Rust fragments and comments as `original`, and adds no join of two tokens
/// that rustc's lexer rejects. Returns the name of the failed check.
///
/// The tokens are compared by spelling, so a malformed literal in the output was in the
/// input; only joins can be new.
pub(crate) fn check(original: &str, formatted: &str) -> Result<(), &'static str> {
    let parsed = locksley_syntax::parse_str(formatted).map_err(|_| "the output does not lex")?;
    if !parsed.diagnostics.is_empty() {
        return Err("the output does not parse");
    }
    let before: TokenStream = original.parse().map_err(|_| "the input does not lex")?;
    let after: TokenStream = formatted.parse().map_err(|_| "the output does not lex")?;
    if flatten(before.clone()) != flatten(after.clone()) {
        return Err("the tokens changed");
    }
    // The tokens are the same, so their indexes match. A join the input has too is the
    // author's (`##` in a nested macro call is valid before edition 2024).
    let known = rejected_joins(original, before.clone());
    if rejected_joins(formatted, after.clone())
        .iter()
        .any(|index| known.binary_search(index).is_err())
    {
        return Err("rustc would reject the output");
    }
    let source = locksley_syntax::parse_str(original).map_err(|_| "the input does not lex")?;
    let old = fragments(&source.template).map_err(|_| "a Rust fragment does not lex")?;
    let new = fragments(&parsed.template).map_err(|_| "a Rust fragment does not lex")?;
    if old != new {
        return Err("a Rust fragment changed");
    }
    if comments(original, before) != comments(formatted, after) {
        return Err("the comments changed");
    }
    Ok(())
}

/// A token, compared by kind and spelling.
///
/// The spacing of punctuation (whether it is joined to the next one) is not part of it:
/// the printer changes it on purpose (`; ;` to `;;`, `a: :b` to `a::b`, `f::<u8>==$a` to
/// `f::<u8> == $a`). A change that matters to the template or `js!` does not parse. In a
/// Rust fragment, which is printed verbatim, a [`Fragment`] compares the operators.
#[derive(Debug, PartialEq, Eq)]
enum Flat {
    Open(char),
    Close(char),
    Ident(String),
    Punct(char),
    Literal(String),
}

fn flatten(tokens: TokenStream) -> Vec<Flat> {
    let mut flat = Vec::new();
    flatten_into(tokens, &mut flat);
    flat
}

fn flatten_into(tokens: TokenStream, flat: &mut Vec<Flat>) {
    for tree in tokens {
        match tree {
            TokenTree::Group(group) => {
                let (open, close) = match group.delimiter() {
                    Delimiter::Parenthesis => ('(', ')'),
                    Delimiter::Brace => ('{', '}'),
                    Delimiter::Bracket => ('[', ']'),
                    Delimiter::None => (' ', ' '),
                };
                flat.push(Flat::Open(open));
                flatten_into(group.stream(), flat);
                flat.push(Flat::Close(close));
            }
            TokenTree::Ident(ident) => flat.push(Flat::Ident(ident.to_string())),
            TokenTree::Punct(punct) => flat.push(Flat::Punct(punct.as_char())),
            TokenTree::Literal(literal) => flat.push(Flat::Literal(literal.to_string())),
        }
    }
}

/// The tokens that are no groups, in source order.
fn leaves(tokens: TokenStream) -> Vec<TokenTree> {
    let mut found = Vec::new();
    leaves_into(tokens, &mut found);
    found
}

fn leaves_into(tokens: TokenStream, found: &mut Vec<TokenTree>) {
    for tree in tokens {
        match tree {
            TokenTree::Group(group) => leaves_into(group.stream(), found),
            leaf => found.push(leaf),
        }
    }
}

/// The indexes of the leaves whose join with the following text rustc rejects, ascending.
fn rejected_joins(source: &str, tokens: TokenStream) -> Vec<usize> {
    leaves(tokens)
        .iter()
        .enumerate()
        .filter(|(_, leaf)| joins::rustc_rejects(leaf, leaf.span().byte_range(), source))
        .map(|(index, _)| index)
        .collect()
}

/// A Rust fragment of a template: its tokens and the indexes of the leaves that form an
/// operator with the next one (`..`, `==`).
#[derive(Debug, PartialEq, Eq)]
struct Fragment {
    tokens: Vec<Flat>,
    operators: Vec<usize>,
}

fn fragments(template: &Template) -> Result<Vec<Fragment>, LexError> {
    locksley_syntax::rust_fragments(template)
        .iter()
        .map(|text| {
            let tokens: TokenStream = text.parse()?;
            Ok(Fragment {
                tokens: flatten(tokens.clone()),
                operators: operators(&leaves(tokens)),
            })
        })
        .collect()
}

fn operators(leaves: &[TokenTree]) -> Vec<usize> {
    leaves
        .windows(2)
        .enumerate()
        .filter(|(_, pair)| {
            matches!(pair, [TokenTree::Punct(first), TokenTree::Punct(second)]
                if first.spacing() == Spacing::Joint
                    && joins::forms_operator(first.as_char(), second.as_char()))
        })
        .map(|(index, _)| index)
        .collect()
}

/// The comments of a body as (number of tokens before it, text), each comment's lines
/// with leading and trailing ASCII whitespace trimmed. Delimiters count as tokens, so a comment
/// that moves across a token (or into or out of a group) changes the list.
fn comments(source: &str, tokens: TokenStream) -> Vec<(usize, String)> {
    let mut found = Vec::new();
    for (index, _, gap) in gaps(source, tokens) {
        for comment in scan(gap).comments {
            let lines: Vec<&str> = comment.text.lines().map(str::trim_ascii).collect();
            found.push((index, lines.join("\n")));
        }
    }
    found
}

/// The first character between the tokens of `source` that is neither part of a comment
/// nor whitespace in Rust, with its byte offset. `proc-macro2` lexes such text.
pub(crate) fn stray_character(source: &str, tokens: TokenStream) -> Option<(usize, char)> {
    gaps(source, tokens)
        .into_iter()
        .find_map(|(_, start, gap)| {
            let gap = scan(gap);
            let stray = gap.comments.iter().find(|comment| comment.is_stray())?;
            Some((start + stray.start, stray.text.chars().next()?))
        })
}

/// The text between the tokens of `source`: the number of tokens before it, its byte
/// offset and the text.
fn gaps(source: &str, tokens: TokenStream) -> Vec<(usize, usize, &str)> {
    let mut ranges = Vec::new();
    spans(tokens, &mut ranges);
    let mut gaps = Vec::new();
    let mut last = 0;
    for (index, range) in ranges.iter().enumerate() {
        // Overlapping spans (the tokens of a doc comment) have no gap between them.
        if range.start >= last {
            gaps.push((
                index,
                last,
                source.get(last..range.start).unwrap_or_default(),
            ));
            last = range.end;
        }
    }
    gaps.push((ranges.len(), last, source.get(last..).unwrap_or_default()));
    gaps
}

fn spans(tokens: TokenStream, ranges: &mut Vec<std::ops::Range<usize>>) {
    for tree in tokens {
        match tree {
            TokenTree::Group(group) => {
                ranges.push(group.span_open().byte_range());
                spans(group.stream(), ranges);
                ranges.push(group.span_close().byte_range());
            }
            other => ranges.push(other.span().byte_range()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_whitespace_changes() {
        assert_eq!(
            check("p{\"a\"  // c\n}", "\n    p { \"a\" // c\n    }\n"),
            Ok(())
        );
    }

    #[test]
    fn rejects_token_and_comment_changes() {
        assert_eq!(
            check("p { \"a\" }", "p { \"b\" }"),
            Err("the tokens changed")
        );
        assert_eq!(
            check("p { /* a */ }", "p { /* b */ }"),
            Err("the comments changed")
        );
        assert_eq!(
            check("p {} // a\u{a0}\n", "p {} // a\n"),
            Err("the comments changed")
        );
        // The same comment on the other side of a token.
        assert_eq!(
            check("p { /* a */ \"x\" }", "p { \"x\" /* a */ }"),
            Err("the comments changed")
        );
        assert_eq!(
            check("p { /* a */ }", "p /* a */ { }"),
            Err("the comments changed")
        );
        assert_eq!(
            check("p { \"a\" }", "p { \"a\""),
            Err("the output does not lex")
        );
    }

    /// Asserts that `original` is accepted as its own output and `formatted`, which has the
    /// same tokens, is not. Which check fails depends on the version of `proc-macro2`.
    fn assert_rejected(original: &str, formatted: &str) {
        assert_eq!(check(original, original), Ok(()), "{original}");
        assert!(check(original, formatted).is_err(), "{formatted}");
    }

    #[test]
    fn rejects_radix_floats() {
        assert_rejected("p.mt-0x1 .(x) {}", "p.mt-0x1.(x) {}");
        assert_rejected("p.mt-0o7 .\"on\" {}", "p.mt-0o7.\"on\" {}");
        assert_rejected("p.mt-0b1 . /* c */ on {}", "p.mt-0b1. /* c */ on {}");
        assert_rejected("p.a-0x_F .\n  on {}", "p.a-0x_F.\n  on {}");
    }

    #[test]
    fn rejects_reserved_prefixes() {
        assert_rejected("section #main {}", "section#main {}");
        assert_rejected("p { (m!(a \"b\")) }", "p { (m!(a\"b\")) }");
        assert_rejected("p { (m!(a 'b')) }", "p { (m!(a'b')) }");
        assert_rejected("p { (m!('a #)) }", "p { (m!('a#)) }");
        assert_rejected("p { (m!(k #a)) }", "p { (m!(k#a)) }");
    }

    #[test]
    fn rejects_guarded_strings() {
        assert_rejected("p # \"a\" {}", "p #\"a\" {}");
        assert_rejected("p { (m!(# #)) }", "p { (m!(##)) }");
    }

    #[test]
    fn rejects_operators_joined_or_split_in_rust() {
        // Every pair of punctuation that rustc reads as one operator, and `.=`, the end of
        // `..=`.
        for operator in [
            "==", "!=", "<=", ">=", "&&", "||", "+=", "-=", "*=", "/=", "%=", "^=", "&=", "|=",
            "<<", ">>", "->", "<-", "=>", "..", "::", ".=",
        ] {
            let (first, second) = operator.split_at(1);
            let apart = format!("p {{ (m!({first} {second})) }}");
            let joined = format!("p {{ (m!({operator})) }}");
            let error = Err("a Rust fragment changed");
            assert_eq!(check(&apart, &joined), error, "{operator}");
            assert_eq!(check(&joined, &apart), error, "{operator}");
            assert_eq!(check(&joined, &joined), Ok(()), "{operator}");
        }
        assert_rejected("p { (m!(.. =)) }", "p { (m!(..=)) }");
        assert_rejected("p { (#[a] m!(: :)) }", "p { (#[a] m!(::)) }");
        assert_rejected("p for=(#a-(m!(: :))) {}", "p for=(#a-(m!(::))) {}");
        assert_rejected("@if m!{: :} {}", "@if m!{::} {}");
        assert_rejected("@let a = m!{. .};", "@let a = m!{..};");
        assert_rejected(
            "p data-text=js!{ (m!(. .)) } {}",
            "p data-text=js!{ (m!(..)) } {}",
        );
    }

    #[test]
    fn rejects_operators_split_in_js() {
        // The parse check.
        assert_rejected(
            "p data-text=js!{ $a == 1 } {}",
            "p data-text=js!{ $a = = 1 } {}",
        );
    }

    #[test]
    fn accepts_other_punctuation_joined_or_split() {
        assert_eq!(check("p { ; ; }", "p { ;; }"), Ok(()));
        assert_eq!(check("a: :b {}", "a::b {}"), Ok(()));
        assert_eq!(check("p for=(#a: :b #c) {}", "p for=(#a::b #c) {}"), Ok(()));
        assert_eq!(check("p { (m!(! !x)) }", "p { (m!(!!x)) }"), Ok(()));
    }

    #[test]
    fn accepts_joins_that_rustc_accepts() {
        for (original, formatted) in [
            ("p.a-0x1 .on {}", "p.a-0x1.on {}"),
            ("p.a-0x1u8 .(x) {}", "p.a-0x1u8.(x) {}"),
            ("p.h2 .(x) {}", "p.h2.(x) {}"),
            ("p { (m!(0x1 ..)) }", "p { (m!(0x1..)) }"),
            ("p { (m!(0x1 ._a)) }", "p { (m!(0x1._a)) }"),
            ("p { (m!(r#a #)) }", "p { (m!(r#a#)) }"),
            ("p { (m!(/** d */ #)) }", "p { (m!(/** d */#)) }"),
        ] {
            assert_eq!(check(original, formatted), Ok(()), "{formatted}");
        }
    }

    #[test]
    fn accepts_a_rejected_join_of_the_input() {
        // `m!(##)` is valid before edition 2024.
        assert_eq!(check("p  { (m!(##)) }", "p { (m!(##)) }"), Ok(()));
        // A second one is the printer's.
        assert_rejected("p { (m!(## # #)) }", "p { (m!(## ##)) }");
    }
}
