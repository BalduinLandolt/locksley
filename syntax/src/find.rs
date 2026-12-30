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
/// A bare `html!` or `html_lazy!` is not Locksley's where a `use` in its module or block, or
/// in a block around it, brings in Maud's (`use maud::html`, or `use super::*` in a module):
/// apps convert from Maud step by step. A `use` behind `#[cfg(..)]` does not count.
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
    // Each with the bare names that are Locksley's there, and in the module around it.
    let mut pending: Vec<(Vec<TokenTree>, BareNames, BareNames)> = vec![{
        let trees: Vec<TokenTree> = tokens.into_iter().collect();
        let bare = bare_names(&trees, [true; 2], true);
        (trees, bare, bare)
    }];
    while let Some((trees, bare, in_module)) = pending.pop() {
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
            let kind = macro_call(before, bare);
            if let Some(kind) = kind {
                found.push(Invocation {
                    kind,
                    open: group.span_open().byte_range().start,
                    close: group.span_close().byte_range().start,
                    group: group.clone(),
                });
            }
            if kind != Some(Kind::Template) {
                let inner: Vec<TokenTree> = group.stream().into_iter().collect();
                let module = matches!(before, [.., TokenTree::Ident(keyword), TokenTree::Ident(_)]
                    if keyword == "mod");
                pending.push(if module {
                    let bare = bare_names(&inner, in_module, true);
                    (inner, bare, bare)
                } else {
                    let bare = bare_names(&inner, bare, false);
                    (inner, bare, in_module)
                });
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

/// The macro names that Locksley and Maud share.
const SHARED_NAMES: [&str; 2] = ["html", "html_lazy"];

/// For each of [`SHARED_NAMES`], whether a call without a path is Locksley's.
type BareNames = [bool; 2];

/// The [`BareNames`] directly in `trees`, the content of a `module` or a block; `outer` are
/// those of the code around.
fn bare_names(trees: &[TokenTree], outer: BareNames, module: bool) -> BareNames {
    std::array::from_fn(|index| is_bare_name(SHARED_NAMES[index], trees, outer[index], module))
}

/// Whether a bare `macro_name!` directly in `trees` is Locksley's. As in Rust, a name
/// imported on its own goes before one from `*`, and a module sees the code around it only
/// through `super`. Where it depends on a `#[cfg(..)]`, it is: a finding too many is seen, a
/// missing one is not.
fn is_bare_name(macro_name: &str, trees: &[TokenTree], outer: bool, module: bool) -> bool {
    let mut imports = Vec::new();
    for (index, tree) in trees.iter().enumerate() {
        if matches!(tree, TokenTree::Ident(word) if word == "use") {
            let path = &trees[index + 1..];
            let mut found = Vec::new();
            let path = path_after(path).unwrap_or(path);
            macro_imports(macro_name, path, &[], &mut found);
            let conditional = has_cfg(&trees[..index]);
            found.retain(|import| {
                let maud = match import.from.as_str() {
                    "maud" => true,
                    "super" => module && !outer,
                    _ => false,
                };
                !(conditional && maud)
            });
            imports.append(&mut found);
        }
    }
    let glob = |krate: &str| {
        imports
            .iter()
            .any(|import| !import.named && import.from == krate)
    };
    let mut named = imports.iter().filter(|import| import.named).peekable();
    if named.peek().is_some() {
        // An import from elsewhere can be a re-export of Locksley's.
        named.any(|import| match import.from.as_str() {
            "maud" => false,
            "super" if module => outer,
            _ => true,
        })
    } else if glob("locksley") {
        true
    } else if glob("maud") {
        false
    } else {
        outer || (module && !glob("super"))
    }
}

/// Whether the item after `before` has an attribute `#[cfg(..)]`.
fn has_cfg(before: &[TokenTree]) -> bool {
    let mut before = before;
    loop {
        before = match before {
            [
                rest @ ..,
                TokenTree::Punct(pound),
                TokenTree::Group(attribute),
            ] if pound.as_char() == '#' => {
                let name = attribute.stream().into_iter().next();
                if matches!(name, Some(TokenTree::Ident(name)) if name == "cfg") {
                    return true;
                }
                rest
            }
            // `pub`, `pub(crate)`
            [rest @ .., TokenTree::Ident(word)] if word == "pub" => rest,
            [rest @ .., TokenTree::Ident(word), TokenTree::Group(_)] if word == "pub" => rest,
            _ => return false,
        };
    }
}

/// A `use` that can bring a macro into scope.
struct MacroImport {
    /// The path before the macro's name or `*`.
    from: String,
    /// The macro itself, not `*`.
    named: bool,
}

/// Collects the imports of `macro_name` in the `use` tree `path`, which continues the
/// segments `from`.
fn macro_imports(
    macro_name: &str,
    path: &[TokenTree],
    from: &[String],
    imports: &mut Vec<MacroImport>,
) {
    let mut import = |named| {
        imports.push(MacroImport {
            from: from.join("::"),
            named,
        });
    };
    match path {
        [TokenTree::Group(list), ..] => {
            let items: Vec<TokenTree> = list.stream().into_iter().collect();
            for item in items
                .split(|tree| matches!(tree, TokenTree::Punct(comma) if comma.as_char() == ','))
            {
                macro_imports(macro_name, path_after(item).unwrap_or(item), from, imports);
            }
        }
        [TokenTree::Punct(star), ..] if star.as_char() == '*' => import(false),
        [
            TokenTree::Ident(_),
            TokenTree::Ident(word),
            TokenTree::Ident(name),
            ..,
        ] if word == "as" => {
            if name == macro_name {
                import(true);
            }
        }
        [TokenTree::Ident(name), rest @ ..] => match path_after(rest) {
            Some(rest) => {
                let from = [from, &[name.to_string()]].concat();
                macro_imports(macro_name, rest, &from, imports);
            }
            None if name == macro_name => import(true),
            None => {}
        },
        _ => {}
    }
}

/// If `trees` starts with `::`, returns the trees after it.
fn path_after(trees: &[TokenTree]) -> Option<&[TokenTree]> {
    match trees {
        [TokenTree::Punct(first), TokenTree::Punct(second), rest @ ..]
            if first.as_char() == ':' && second.as_char() == ':' =>
        {
            Some(rest)
        }
        _ => None,
    }
}

/// The macro that the trees before a group call (`html!`, `locksley::html!`,
/// `::locksley::html!`).
fn macro_call(before: &[TokenTree], bare: BareNames) -> Option<Kind> {
    let [rest @ .., TokenTree::Ident(name), TokenTree::Punct(bang)] = before else {
        return None;
    };
    if bang.as_char() != '!' {
        return None;
    }
    let kind = Kind::of(&name.to_string())?;
    let Some(rest) = path_before(rest) else {
        let shared = SHARED_NAMES.iter().position(|shared| name == shared);
        return shared.is_none_or(|index| bare[index]).then_some(kind);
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
    fn skips_the_html_of_maud() {
        for source in [
            "use maud::html; html! { a }",
            "use ::maud::{Markup, html}; fn f() { html! { a } }",
            "use crate::prelude::*; mod views { use maud::*; fn f() { vec![html! { a }] } }",
            "use locksley::html; fn f() { use maud::html; html! { a } }",
            "use maud::html; mod tests { use super::*; fn f() { html! { a } } }",
            "use maud::html; mod tests { use super::html; fn f() { html! { a } } }",
            "use maud::html; use locksley::*; html! { a }",
            "mod tests { use super::*; use maud::*; html! { a } }",
            "use maud::html; fn f() { use super::*; html! { a } }",
            "use {maud::html as html}; html! { a }",
            "use {maud::html, maud::Markup}; html! { a }",
            "use {std::fmt, ::maud::{Markup, html_lazy}}; html_lazy! { a }",
            "use maud::html_lazy; html_lazy! { a }",
            "use maud::*; fn f() { html_lazy! { a } }",
            "use locksley::html; use maud::html_lazy; html_lazy! { a }",
            "use maud::html_lazy as html; html! { a }",
            "#![cfg(a)] #[allow(unused)] pub use maud::html; html! { a }",
            "use maud::html; #[cfg(a)] use maud::Markup; #[cfg(test)] mod t {} html! { a }",
        ] {
            assert!(bodies(source).is_empty(), "{source}");
        }
        for source in [
            "use maud::html; js! { a }",
            "use maud::*; js! { a }",
            "use maud::html; html_lazy! { a }",
            "use maud::html_lazy; html! { a }",
            "use maud::html_lazy as lazy; html_lazy! { a }",
            "use maud::*; use locksley::html_lazy; html_lazy! { a }",
            "#[cfg(a)] use maud::html_lazy; html_lazy! { a }",
            "use locksley::html; mod v { use maud::*; #[cfg(a)] use super::html; html! { a } }",
            "mod v { use maud::html; fn f() { #[cfg(a)] use super::html; html! { a } } }",
            "use maud::html; mod v { #[cfg(a)] use super::*; html! { a } }",
            "use maud::html; locksley::html! { a }",
            "use maud::Markup; html! { a }",
            "use maud::html as maud_html; html! { a }",
            "use maud::{html as maud_html, Markup}; html! { a }",
            "use maud::macro_private::*; html! { a }",
            "use other::html; html! { a }",
            "#[cfg(a)] use maud::html; #[cfg(not(a))] use locksley::html; html! { a }",
            "#[cfg(a)] use maud::html; #[cfg(not(a))] use locksley::*; html! { a }",
            "#[cfg(a)] #[doc(hidden)] pub(crate) use maud::*; use crate::ui::*; html! { a }",
            "use locksley::html; fn f() { #[cfg(a)] use maud::html; html! { a } }",
            "use maud::html; mod v { #[cfg(a)] use super::html; use crate::ui::*; html! { a } }",
            "fn f() { use maud::html; mod x { use super::*; html! { a } } }",
            "use maud::*; use crate::ui::html; fn f() { html! { a } }",
            "use maud::html; fn f() { use crate::ui::html; html! { a } }",
            "use maud::html; mod n { use super::*; use crate::ui::html; html! { a } }",
            "use {locksley::html}; mod old { use maud::html; } html! { a }",
            "use maud::*; fn f() -> impl use<> Sized { use locksley::*; html! { a } }",
            "use maud::html; mod new { use crate::prelude::*; html! { a } }",
            "use maud::html; fn f() { use locksley::html; html! { a } }",
            "use crate::prelude::*; html! { a } mod tests { use maud::html; }",
            "macro_rules! m { () => { use maud::html; } } html! { a }",
        ] {
            let found: Vec<_> = all(source).into_iter().map(|(_, body)| body).collect();
            assert_eq!(found, [" a "], "{source}");
        }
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
