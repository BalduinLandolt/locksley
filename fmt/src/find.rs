//! Finding template invocations in a file's token stream.
//!
//! The file is lexed with `proc-macro2`, not parsed with `syn`, so templates are found in
//! files `syn` cannot parse and inside other macro calls (`vec![html! { .. }]`).

use proc_macro2::{Delimiter, Group, LexError, Spacing, TokenStream, TokenTree};

/// The macro names whose bodies are templates.
const TEMPLATE_MACROS: &[&str] = &["html", "html_lazy"];

/// A template invocation with a brace-delimited body.
#[derive(Debug, Clone)]
pub(crate) struct Invocation {
    /// Byte offset of the opening `{`.
    pub open: usize,
    /// Byte offset of the closing `}`.
    pub close: usize,
    /// The brace group as lexed with the file, to guard the offsets. Kept as tokens (not
    /// printed) until the template's size is known to be bounded.
    pub group: Group,
}

/// Finds every brace-delimited `html!` and `html_lazy!` invocation in `source`, in source
/// order.
///
/// Matched: the macro name with an empty path, `locksley::` or `::locksley::`. Not
/// matched: other paths (`maud::html!`), invocations with `(..)` or `[..]`, the bodies of
/// `macro_rules!` definitions, and templates nested inside a matched template.
pub(crate) fn find(source: &str) -> Result<Vec<Invocation>, LexError> {
    let tokens: TokenStream = source.parse()?;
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
            let before = &trees[..index];
            if is_macro_rules_body(before) {
                continue;
            }
            if is_template_call(before) {
                // Non-brace invocations are skipped (rustfmt may format their insides)
                // and nested templates are not searched.
                if group.delimiter() == Delimiter::Brace {
                    found.push(Invocation {
                        open: group.span_open().byte_range().start,
                        close: group.span_close().byte_range().start,
                        group: group.clone(),
                    });
                }
                continue;
            }
            pending.push(group.stream().into_iter().collect());
        }
    }
    found.sort_by_key(|invocation| invocation.open);
    Ok(found)
}

/// True if the trees before a group end with a template macro call (`html!`,
/// `locksley::html!`, `::locksley::html!`).
fn is_template_call(before: &[TokenTree]) -> bool {
    let [rest @ .., TokenTree::Ident(name), TokenTree::Punct(bang)] = before else {
        return false;
    };
    if bang.as_char() != '!' || !TEMPLATE_MACROS.iter().any(|candidate| name == candidate) {
        return false;
    }
    let Some(rest) = path_before(rest) else {
        return true;
    };
    let [rest @ .., TokenTree::Ident(krate)] = rest else {
        return false;
    };
    // `locksley::html!` or `::locksley::html!`, but not `x::locksley::html!` (a keyword
    // before an absolute path is fine: `return ::locksley::html! {..}`).
    krate == "locksley"
        && !matches!(
            path_before(rest),
            Some([.., TokenTree::Ident(segment)]) if !is_keyword(&segment.to_string())
        )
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

    fn bodies(source: &str) -> Vec<String> {
        find(source)
            .expect("lexes")
            .into_iter()
            .map(|invocation| source[invocation.open + 1..invocation.close].to_owned())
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
}
