//! Finding Locksley's macro invocations in a Rust file: templates, `js!` and `ids!`.
//!
//! The file is lexed with `proc-macro2`, not parsed with `syn`, so invocations are found in
//! files `syn` cannot parse and inside other macro calls (`vec![html! { .. }]`).

use std::ops::Range;

use proc_macro2::{Delimiter, Group, LexError, Spacing, TokenStream, TokenTree};

use crate::{
    ast::Template,
    walk::{Leaf, Walk},
};

/// The deepest bracket nesting (`{}`, `()`, `[]`) of an invocation that the tools parse:
/// the parser recurses per level.
pub const MAX_DEPTH: usize = 128;

/// The most token trees of an invocation that the tools parse.
///
/// The parser and the printer can recurse once per token (`!!!!x`, long `@else if`
/// chains); this bound keeps that recursion well inside a stack of 256 MiB (a debug build
/// overflows 64 MiB at about 15000 nested `!`). Large real templates have about 2100.
pub const MAX_TOKENS: usize = 20_000;

/// The stack of a thread that parses a file: the parser and the printer recurse per nesting
/// level and in some constructs per token. Reserved, not committed, memory.
pub const STACK_SIZE: usize = 256 << 20;

/// Which macro an [`Invocation`] calls.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// `html!` or `html_lazy!`.
    Template,
    /// `js!` outside a template (`attr=js!{ .. }` is part of its template).
    Js,
    /// `ids!`.
    Ids,
}

impl Kind {
    fn of(name: &str) -> Option<Self> {
        match name {
            "html" | "html_lazy" => Some(Self::Template),
            "js" => Some(Self::Js),
            "ids" => Some(Self::Ids),
            _ => None,
        }
    }
}

/// A macro invocation. Offsets are bytes of the source that was lexed.
#[derive(Debug, Clone)]
pub struct Invocation {
    /// The macro.
    pub kind: Kind,
    /// Offset of the opening delimiter.
    pub open: usize,
    /// Offset of the closing delimiter.
    pub close: usize,
    /// The delimited group as lexed with the file.
    pub group: Group,
}

impl Invocation {
    /// The range of the body, without the delimiters.
    pub fn body(&self) -> Range<usize> {
        self.open + 1..self.close
    }

    /// Why the body is too large to parse ([`MAX_DEPTH`], [`MAX_TOKENS`]), if it is.
    ///
    /// Ask before anything that recurses over the tokens: printing them, parsing.
    pub fn oversized(&self) -> Option<String> {
        let Size { depth, tokens } = size(self.group.stream());
        if depth > MAX_DEPTH {
            Some(format!("is nested more than {MAX_DEPTH} brackets deep"))
        } else if tokens > MAX_TOKENS {
            Some(format!("is too large (more than {MAX_TOKENS} tokens)"))
        } else {
            None
        }
    }
}

/// Finds every invocation in `source`, in source order.
///
/// Matched: the macro name with an empty path, `locksley::` or `::locksley::`, with any
/// delimiter. Not matched: other paths (`maud::html!`), the bodies of `macro_rules!`
/// definitions, and anything inside a matched template ([`nested`] finds that).
///
/// # Errors
///
/// `source` does not lex as Rust.
pub fn find(source: &str) -> Result<Vec<Invocation>, LexError> {
    Ok(find_in(source.parse()?))
}

/// The invocations in the Rust code of a template from [`parse_str`](crate::parse_str):
/// `(html! { .. })`, `@let save = js!{ .. };`. Offsets are those of the template's source.
pub fn nested(template: &Template) -> Vec<Invocation> {
    let mut found = Vec::new();
    template.clone().walk(&mut |leaf| {
        if let Leaf::Text { tokens, .. } = leaf {
            found.extend(find_in(tokens));
        }
    });
    found
}

fn find_in(tokens: TokenStream) -> Vec<Invocation> {
    let mut found = Vec::new();
    // Iterative (a stack of token lists), so a file with very deep nesting outside any
    // template cannot overflow the stack here. `proc-macro2` lexes and drops token
    // streams iteratively too.
    let mut pending: Vec<Vec<TokenTree>> = vec![tokens.into_iter().collect()];
    while let Some(trees) = pending.pop() {
        for (index, tree) in trees.iter().enumerate() {
            let TokenTree::Group(group) = tree else {
                continue;
            };
            // `None` groups come from macro expansion, never from source.
            if group.delimiter() == Delimiter::None {
                continue;
            }
            let before = &trees[..index];
            if is_macro_rules_body(before) {
                continue;
            }
            let kind = macro_call(before);
            if let Some(kind) = kind {
                found.push(Invocation {
                    kind,
                    open: group.span_open().byte_range().start,
                    close: group.span_close().byte_range().start,
                    group: group.clone(),
                });
            }
            if kind != Some(Kind::Template) {
                pending.push(group.stream().into_iter().collect());
            }
        }
    }
    found.sort_by_key(|invocation| invocation.open);
    found
}

/// The deepest bracket nesting of `tokens`, computed without recursion.
pub fn depth(tokens: TokenStream) -> usize {
    size(tokens).depth
}

/// The size of a token stream: its deepest group nesting (1 for a group without groups
/// inside) and its number of token trees (a group counts once, plus its contents).
#[derive(Debug, PartialEq, Eq)]
struct Size {
    depth: usize,
    tokens: usize,
}

fn size(tokens: TokenStream) -> Size {
    // Iterative, so a pathological template cannot overflow the stack here.
    let mut size = Size {
        depth: 0,
        tokens: 0,
    };
    let mut stack = vec![(tokens.into_iter(), 0usize)];
    while let Some((mut trees, level)) = stack.pop() {
        if let Some(tree) = trees.next() {
            stack.push((trees, level));
            size.tokens += 1;
            if let TokenTree::Group(group) = tree {
                size.depth = size.depth.max(level + 1);
                stack.push((group.stream().into_iter(), level + 1));
            }
        }
    }
    size
}

/// The macro that the trees before a group call (`html!`, `locksley::html!`,
/// `::locksley::html!`).
fn macro_call(before: &[TokenTree]) -> Option<Kind> {
    let [rest @ .., TokenTree::Ident(name), TokenTree::Punct(bang)] = before else {
        return None;
    };
    if bang.as_char() != '!' {
        return None;
    }
    let kind = Kind::of(&name.to_string())?;
    let Some(rest) = path_before(rest) else {
        return Some(kind);
    };
    let [rest @ .., TokenTree::Ident(krate)] = rest else {
        return None;
    };
    // `locksley::html!` or `::locksley::html!`, but not `x::locksley::html!` (a keyword
    // before an absolute path is fine: `return ::locksley::html! {..}`).
    let other_crate = krate != "locksley"
        || matches!(
            path_before(rest),
            Some([.., TokenTree::Ident(segment)]) if !is_keyword(&segment.to_string())
        );
    (!other_crate).then_some(kind)
}

/// Rust keywords that can stand before an absolute path (`crate`, `self`, `super` and
/// `Self` are path segments, so they are not in the list).
fn is_keyword(word: &str) -> bool {
    matches!(
        word,
        "as" | "async"
            | "await"
            | "box"
            | "break"
            | "const"
            | "continue"
            | "do"
            | "dyn"
            | "else"
            | "false"
            | "fn"
            | "for"
            | "if"
            | "impl"
            | "in"
            | "let"
            | "loop"
            | "match"
            | "move"
            | "mut"
            | "pub"
            | "ref"
            | "return"
            | "static"
            | "true"
            | "type"
            | "unsafe"
            | "where"
            | "while"
            | "yield"
    )
}

/// If `trees` ends with `::`, returns the trees before it.
fn path_before(trees: &[TokenTree]) -> Option<&[TokenTree]> {
    match trees {
        [rest @ .., TokenTree::Punct(first), TokenTree::Punct(second)]
            if first.as_char() == ':'
                && first.spacing() == Spacing::Joint
                && second.as_char() == ':' =>
        {
            Some(rest)
        }
        _ => None,
    }
}

/// `macro_rules! name { .. }`: the body is not searched.
fn is_macro_rules_body(before: &[TokenTree]) -> bool {
    matches!(
        before,
        [.., TokenTree::Ident(keyword), TokenTree::Punct(bang), TokenTree::Ident(_)]
            if keyword == "macro_rules" && bang.as_char() == '!'
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The bodies of the braced templates, as the formatter takes them.
    fn bodies(source: &str) -> Vec<String> {
        find(source)
            .expect("lexes")
            .into_iter()
            .filter(|invocation| {
                invocation.kind == Kind::Template
                    && invocation.group.delimiter() == Delimiter::Brace
            })
            .map(|invocation| source[invocation.body()].to_owned())
            .collect()
    }

    /// Every invocation with its kind and body.
    fn all(source: &str) -> Vec<(Kind, &str)> {
        find(source)
            .expect("lexes")
            .into_iter()
            .map(|invocation| (invocation.kind, &source[invocation.body()]))
            .collect()
    }

    #[test]
    fn finds_bare_and_locksley_paths() {
        let source = "fn f() { html! { a } locksley::html! { b } ::locksley::html_lazy! { c } }";
        assert_eq!(bodies(source), [" a ", " b ", " c "]);
    }

    #[test]
    fn skips_other_paths_and_delimiters() {
        let source = "maud::html! { a } x::locksley::html! { b } html!(c) html![d] html! { e }";
        assert_eq!(bodies(source), [" e "]);
        let source = "crate::locksley::html! { a } self::locksley::html! { b }";
        assert!(bodies(source).is_empty());
    }

    #[test]
    fn finds_absolute_paths_after_keywords() {
        let source =
            "fn f() { return ::locksley::html! { a }; } loop { break ::locksley::html! { b } }";
        assert_eq!(bodies(source), [" a ", " b "]);
    }

    #[test]
    fn finds_nested_call_arguments_but_not_nested_templates() {
        let source = "vec![f(html! { a (html! { b }) })]";
        assert_eq!(bodies(source), [" a (html! { b }) "]);
    }

    #[test]
    fn skips_macro_rules() {
        let source = "macro_rules! m { () => { html! { $x } } } html! { y }";
        assert_eq!(bodies(source), [" y "]);
    }

    #[test]
    fn finds_every_kind_with_any_delimiter() {
        let source = "ids! { a } fn f() { js!($a = 1); locksley::html_lazy![p {}]; js { x } }";
        assert_eq!(
            all(source),
            [
                (Kind::Ids, " a "),
                (Kind::Js, "$a = 1"),
                (Kind::Template, "p {}"),
            ]
        );
    }

    #[test]
    fn finds_templates_inside_js() {
        let source = "js!{ f(html! { a }) }";
        assert_eq!(
            all(source),
            [(Kind::Js, " f(html! { a }) "), (Kind::Template, " a ")]
        );
    }

    #[test]
    fn nested_finds_invocations_in_the_rust_code_of_a_template() {
        let source = "@let save = js!{ $a }; p title=(f(html!(b))) data-x=js!{ $c } { (html! { d (html! { e }) }) }";
        let parsed = crate::parse_str(source).expect("lexes");
        assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
        let found: Vec<_> = nested(&parsed.template)
            .into_iter()
            .map(|invocation| (invocation.kind, &source[invocation.body()]))
            .collect();
        assert_eq!(
            found,
            [
                (Kind::Js, " $a "),
                (Kind::Template, "b"),
                (Kind::Template, " d (html! { e }) "),
            ]
        );
    }

    #[test]
    fn size_counts_depth_and_tokens() {
        let measure = |source: &str| {
            let Size { depth, tokens } = size(source.parse().expect("lexes"));
            (depth, tokens)
        };
        assert_eq!(measure("a b"), (0, 2));
        assert_eq!(measure("p { a (b [c]) } d {}"), (3, 9));
    }
}
