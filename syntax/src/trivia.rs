//! Tools mode: attach trivia and verbatim text from the source string.
//!
//! The walk visits every leaf in source order. A cursor `last_end` tracks the end of the
//! previous leaf; each leaf gets `source[last_end..start]` as its trivia, Rust fragments
//! and error nodes get `source[start..end]` as their text, and whatever follows the last
//! leaf becomes [`Template::trailing`].
//!
//! Byte ranges come from `proc-macro2`'s fallback source map (`span-locations`), which
//! numbers bytes per lexed string. Spans at `0..0` (call-site spans that `syn` may
//! synthesise) carry no position and are ignored.
//!
//! Known limitation: `proc-macro2` turns `///` and `//!` doc comments into `#[doc = ..]`
//! tokens whose spans all cover the comment. Inside a template that is a syntax error
//! (as in Maud), and the tokens end up in an error node whose text is the comment, so the
//! round trip still holds.

use std::ops::Range;

use proc_macro2::{Span, TokenStream};

use crate::{
    ast::Template,
    walk::{Leaf, Walk, for_each_span},
};

/// Fills in trivia and text of every leaf of `template` from `source`, the string it was
/// lexed from.
pub(crate) fn attach(template: &mut Template, source: &str) {
    let mut last_end = 0;
    let slice = |range: Range<usize>| source.get(range).unwrap_or_default().to_owned();

    template.walk(&mut |leaf| {
        let (trivia, text, range) = match leaf {
            Leaf::Token { trivia, tokens } => (trivia, None, stream_range(tokens)),
            Leaf::Delim { trivia, span, .. } => (trivia, None, span_range(span)),
            Leaf::Text {
                trivia,
                text,
                tokens,
            } => (trivia, Some(text), stream_range(tokens)),
        };
        let Some(range) = range else {
            return;
        };
        debug_assert!(
            range.start >= last_end,
            "leaf at {range:?} starts before the previous leaf ends ({last_end})"
        );
        let start = range.start.max(last_end);
        let end = range.end.max(start);
        *trivia = slice(last_end..start);
        if let Some(text) = text {
            *text = Some(slice(start..end));
        }
        last_end = end;
    });

    template.trailing = slice(last_end..source.len());
    template.from_source = true;
}

fn span_range(span: Span) -> Option<Range<usize>> {
    let range = span.byte_range();
    (range != (0..0)).then_some(range)
}

/// The smallest range covering all located spans in `tokens`.
fn stream_range(tokens: TokenStream) -> Option<Range<usize>> {
    let mut covered: Option<Range<usize>> = None;
    for_each_span(tokens, &mut |span| {
        if let Some(range) = span_range(span) {
            covered = Some(match covered.take() {
                Some(covered) => covered.start.min(range.start)..covered.end.max(range.end),
                None => range,
            });
        }
    });
    covered
}

/// The ranges of `source` between its tokens: whitespace and comments (a doc comment is a
/// token).
pub(crate) fn gaps(source: &str, tokens: TokenStream) -> Vec<Range<usize>> {
    let mut gaps = Vec::new();
    let mut last_end = 0;
    for_each_span(tokens, &mut |span| {
        if let Some(range) = span_range(span) {
            if range.start > last_end {
                gaps.push(last_end..range.start);
            }
            last_end = last_end.max(range.end);
        }
    });
    if last_end < source.len() {
        gaps.push(last_end..source.len());
    }
    gaps
}

/// The comments of `source` (doc comments left out) without the whitespace around them;
/// `None` when it does not lex.
pub(crate) fn comments(source: &str) -> Option<Vec<&str>> {
    let tokens = source.parse().ok()?;
    let comments = gaps(source, tokens)
        .into_iter()
        .map(|gap| source[gap].trim())
        .filter(|text| !text.is_empty())
        .collect();
    Some(comments)
}

#[cfg(test)]
mod tests {
    use proc_macro2::TokenStream;

    use crate::{
        parse_str, test_bodies as bodies,
        walk::{Leaf, Walk},
    };

    /// Asserts that every trivia string of the parsed `source` (and the trailing trivia)
    /// holds only whitespace and comments, so no consumed token is missing from the tree.
    /// The round trip alone cannot show this: a dropped token would end up in the next
    /// leaf's trivia and still print.
    fn assert_trivia_holds_no_tokens(name: &str, source: &str) {
        let mut parsed = parse_str(source).unwrap_or_else(|error| panic!("{name}: {error}"));
        let mut trivias = Vec::new();
        parsed.template.walk(&mut |leaf| {
            let (Leaf::Token { trivia, .. }
            | Leaf::Delim { trivia, .. }
            | Leaf::Text { trivia, .. }) = leaf;
            trivias.push(trivia.clone());
        });
        trivias.push(parsed.template.trailing.clone());
        for trivia in trivias {
            let tokens: TokenStream = trivia
                .parse()
                .unwrap_or_else(|error| panic!("{name}: trivia {trivia:?} does not lex: {error}"));
            assert!(tokens.is_empty(), "{name}: trivia {trivia:?} holds tokens");
        }
    }

    #[test]
    fn corpus_trivia_holds_no_tokens() {
        for (name, source) in bodies::corpus() {
            assert_trivia_holds_no_tokens(&name, &source);
        }
    }

    #[test]
    fn ported_test_trivia_holds_no_tokens() {
        for (name, body) in bodies::ported_test_bodies() {
            assert_trivia_holds_no_tokens(&name, &body);
        }
    }
}
