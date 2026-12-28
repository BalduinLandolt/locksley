//! The printer.
//!
//! For a tree from [`parse_str`](crate::parse_str) printing is lossless: each leaf prints
//! its trivia and then its text, followed by the trailing trivia, so
//! `print(&parse_str(s)?.template) == s` for every `s` that lexes, syntax errors
//! included. For a tree from [`parse_tokens`](crate::parse_tokens) (macro mode, no
//! trivia) the leaves are joined by single spaces; that output is not lossless.

use crate::{
    ast::Template,
    walk::{Leaf, Walk},
};

/// Prints a template back to source text.
pub fn print(template: &Template) -> String {
    // The walk needs mutable access (it is shared with trivia attachment); printing
    // works on a copy.
    let mut template = template.clone();
    let lossless = template.from_source;
    let mut out = String::new();
    let mut first = true;

    template.walk(&mut |leaf| {
        let (trivia, text) = match leaf {
            Leaf::Token { trivia, tokens } => (trivia, tokens.to_string()),
            Leaf::Delim { trivia, text, .. } => (trivia, text.to_owned()),
            Leaf::Text {
                trivia,
                text,
                tokens,
            } => (trivia, text.clone().unwrap_or_else(|| tokens.to_string())),
        };
        if lossless {
            out.push_str(trivia);
        } else if !first {
            out.push(' ');
        }
        first = false;
        out.push_str(&text);
    });

    if lossless {
        out.push_str(&template.trailing);
    }
    out
}

/// The verbatim source of every [`Rust`](crate::ast::Rust) node and error node of a template
/// from [`parse_str`](crate::parse_str), in source order.
pub fn rust_fragments(template: &Template) -> Vec<String> {
    let mut template = template.clone();
    let mut fragments = Vec::new();
    template.walk(&mut |leaf| {
        if let Leaf::Text { text, .. } = leaf {
            fragments.extend(text.take());
        }
    });
    fragments
}
