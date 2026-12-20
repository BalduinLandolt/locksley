//! Safety checks on a formatted body. Idempotence is checked per file in `lib.rs`.

use proc_macro2::{Delimiter, TokenStream, TokenTree};

use crate::comments::scan;

/// Checks that `formatted` (a body without its braces) parses without diagnostics and has
/// the same tokens and comments as `original`. Returns the name of the failed check.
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
    if comments(original, before) != comments(formatted, after) {
        return Err("the comments changed");
    }
    Ok(())
}

/// A token, compared by kind and spelling.
///
/// The spacing of punctuation (whether it is joined to the next one) is not compared:
/// moving `;;` apart or together changes it without changing the template. Template
/// syntax uses only single-character punctuation apart from `=>`, which the printer
/// always prints joined (the parse check would catch it otherwise); Rust fragments are verbatim,
/// so their spacing never changes.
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

/// The comments of a body as (number of tokens before it, text), each comment's lines
/// with leading and trailing whitespace trimmed. Delimiters count as tokens, so a comment
/// that moves across a token (or into or out of a group) changes the list.
fn comments(source: &str, tokens: TokenStream) -> Vec<(usize, String)> {
    let mut ranges = Vec::new();
    spans(tokens, &mut ranges);
    let mut gaps: Vec<(usize, &str)> = Vec::new();
    let mut last = 0;
    for (index, range) in ranges.iter().enumerate() {
        // Overlapping spans (the tokens of a doc comment) have no gap between them.
        if range.start >= last {
            gaps.push((index, source.get(last..range.start).unwrap_or_default()));
            last = range.end;
        }
    }
    gaps.push((ranges.len(), source.get(last..).unwrap_or_default()));
    let mut found = Vec::new();
    for (index, gap) in gaps {
        for comment in scan(gap).comments {
            let lines: Vec<&str> = comment.text.lines().map(str::trim).collect();
            found.push((index, lines.join("\n")));
        }
    }
    found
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
}
