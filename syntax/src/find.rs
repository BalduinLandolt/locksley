//! Finding Locksley's macro invocations in a Rust file: templates, `js!` and `ids!`.
//!
//! The file is lexed with `proc-macro2`, not parsed with `syn`, so invocations are found in
//! files `syn` cannot parse and inside other macro calls (`vec![html! { .. }]`).

use std::{ops::Range, rc::Rc};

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

/// Whose macro an [`Invocation`] calls, as far as the file shows it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Library {
    /// Maud's: `maud::html!`, or bound by a `use` of `maud`.
    Maud,
    /// Locksley's: `locksley::html!`, bound by a `use` of `locksley`, or a macro that Maud
    /// does not have.
    Locksley,
    /// Not visible: from a prelude, from another module, or dependent on a `#[cfg(..)]`.
    Unknown,
}

/// Why a call that [`find_with_maud`] found cannot be read as a template of Maud's or
/// Locksley's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Obstacle {
    /// The macro has another name here: `use maud::html as markup;`.
    Renamed,
    /// It stands in the body of a `macro_rules!`; where that is used decides whose macro it is.
    MacroRules,
}

/// A macro invocation. Offsets are bytes of the source that was lexed.
#[derive(Debug, Clone)]
pub struct Invocation {
    /// The macro.
    pub kind: Kind,
    /// Whose macro it is.
    pub library: Library,
    /// Offset of the start of the call, its path included.
    pub start: usize,
    /// Offset of the macro's name.
    pub name: usize,
    /// Offset of the opening delimiter.
    pub open: usize,
    /// Offset of the closing delimiter.
    pub close: usize,
    /// The delimited group as lexed with the file.
    pub group: Group,
    /// Only from [`find_with_maud`].
    pub obstacle: Option<Obstacle>,
    /// What the search knew here, for [`nested`].
    context: Context,
}

impl Invocation {
    /// The macros that get this call as an argument, the outermost first: `layout` and `vec` in
    /// `layout!(vec![html! { .. }])`. `js!` and templates do not count.
    pub fn argument_of(&self) -> &[String] {
        &self.context.argument_of
    }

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

/// Finds every invocation of Locksley's macros in `source`, in source order.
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
    find_from_file(source, false)
}

/// Like [`find`], but also matches Maud's `html!` and `html_lazy!`, and those behind any other
/// path (`super::html!`), which are [`Library::Unknown`], and the calls with an [`Obstacle`].
///
/// # Errors
///
/// `source` does not lex as Rust.
pub fn find_with_maud(source: &str) -> Result<Vec<Invocation>, LexError> {
    find_from_file(source, true)
}

/// The invocations in the Rust code of `template`, the parsed body of `invocation`:
/// `(html! { .. })`, `@let save = js!{ .. };`.
///
/// Matches what the search that found `invocation` matches. Offsets are those of the
/// template's source.
pub fn nested(template: &Template, invocation: &Invocation) -> Vec<Invocation> {
    let mut found = Vec::new();
    template.clone().walk(&mut |leaf| {
        if let Leaf::Text { tokens, .. } = leaf {
            // A `use` can only stand in a group of this code, which the search looks into.
            found.extend(find_in(
                tokens.into_iter().collect(),
                invocation.context.clone(),
            ));
        }
    });
    found
}

/// What the search knows at a place in the file.
#[derive(Debug, Clone)]
struct Context {
    /// Whose the bare names are there.
    bare: BareNames,
    /// The same directly in the module around it, which is what `super` in a module there sees.
    in_module: BareNames,
    /// Whether the search also matches macros that are not Locksley's ([`find_with_maud`]).
    with_maud: bool,
    /// The other names of Maud's macros there, for that search.
    renamed: Rc<[String]>,
    /// Whether it is in the body of a `macro_rules!`.
    in_macro_rules: bool,
    argument_of: Rc<[String]>,
}

impl Context {
    fn block(&self, trees: &[TokenTree]) -> Self {
        self.inside(trees, false)
    }

    fn module(&self, trees: &[TokenTree]) -> Self {
        self.inside(trees, true)
    }

    fn inside(&self, trees: &[TokenTree], module: bool) -> Self {
        let mut imports = imports(trees);
        if !self.with_maud {
            // A `macro_rules!` holds only after its place, so a call before it can still be Maud's.
            imports.retain(|import| import.from != OWN);
        }
        let outer = if module { self.in_module } else { self.bare };
        let bare = std::array::from_fn(|index| {
            bare_name(SHARED_NAMES[index], &imports, outer[index], module)
        });
        Self {
            bare,
            in_module: if module { bare } else { self.in_module },
            renamed: if self.with_maud {
                renamed(&imports, &self.renamed, module)
            } else {
                Rc::clone(&self.renamed)
            },
            ..self.clone()
        }
    }
}

fn find_from_file(source: &str, with_maud: bool) -> Result<Vec<Invocation>, LexError> {
    let trees: Vec<TokenTree> = source.parse::<TokenStream>()?.into_iter().collect();
    let around = Context {
        bare: [Library::Unknown; 2],
        in_module: [Library::Unknown; 2],
        with_maud,
        renamed: Rc::new([]),
        in_macro_rules: false,
        argument_of: Rc::new([]),
    };
    let context = around.module(&trees);
    Ok(find_in(trees, context))
}

/// The invocations in `trees`, whose own `use`s are in `context`.
fn find_in(trees: Vec<TokenTree>, context: Context) -> Vec<Invocation> {
    let mut found = Vec::new();
    // Iterative (a stack of token lists), so a file with very deep nesting outside any
    // template cannot overflow the stack here. `proc-macro2` lexes and drops token
    // streams iteratively too.
    let mut pending: Vec<(Vec<TokenTree>, Context)> = vec![(trees, context)];
    while let Some((trees, context)) = pending.pop() {
        for (index, tree) in trees.iter().enumerate() {
            let TokenTree::Group(group) = tree else {
                continue;
            };
            // `None` groups come from macro expansion, never from source.
            if group.delimiter() == Delimiter::None {
                continue;
            }
            let before = &trees[..index];
            let in_macro_rules = is_macro_rules_body(before);
            if in_macro_rules && !context.with_maud {
                continue;
            }
            let call = macro_call(before, &context);
            if let Some(Call {
                kind,
                library,
                renamed,
            }) = call
            {
                found.push(Invocation {
                    kind,
                    library,
                    start: call_start(before),
                    name: before[before.len() - 2].span().byte_range().start,
                    obstacle: if renamed {
                        Some(Obstacle::Renamed)
                    } else {
                        context.in_macro_rules.then_some(Obstacle::MacroRules)
                    },
                    open: group.span_open().byte_range().start,
                    close: group.span_close().byte_range().start,
                    group: group.clone(),
                    context: context.clone(),
                });
            }
            if !matches!(&call, Some(call) if call.kind == Kind::Template) {
                let inner: Vec<TokenTree> = group.stream().into_iter().collect();
                let module = matches!(before, [.., TokenTree::Ident(keyword), TokenTree::Ident(_)]
                    if keyword == "mod");
                let mut inside = if module {
                    context.module(&inner)
                } else {
                    context.block(&inner)
                };
                inside.in_macro_rules |= in_macro_rules;
                if call.is_none()
                    && let [.., TokenTree::Ident(name), TokenTree::Punct(bang)] = before
                    && bang.as_char() == '!'
                    && !is_keyword(&name.to_string())
                {
                    let outer = context.argument_of.iter().cloned();
                    inside.argument_of = outer.chain([name.to_string()]).collect();
                }
                pending.push((inner, inside));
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

/// For each of [`SHARED_NAMES`], whose macro a call without a path is.
type BareNames = [Library; 2];

/// Whose macro a bare `macro_name!` is where `imports` are those of its module or block. As in
/// Rust, a name imported on its own goes before one from `*`, and a module sees the code around
/// it only through `super`. Where it depends on a `#[cfg(..)]`, it is not Maud's: a finding too
/// many is seen, a missing one is not.
fn bare_name(macro_name: &str, imports: &[Import], outer: Library, module: bool) -> Library {
    let library = |import: &Import| match import.from.as_str() {
        "maud" => Library::Maud,
        "locksley" => Library::Locksley,
        "super" if module => outer,
        _ => Library::Unknown,
    };
    let named = || {
        let named = imports.iter().filter(|import| import.binds(macro_name));
        named.map(|import| (library(import), import.by_cfg))
    };
    let mut depends_on_cfg = named().any(|(_, by_cfg)| by_cfg);
    let mut certain = named().filter(|(library, by_cfg)| !by_cfg || *library != Library::Maud);
    let found = if let Some((first, _)) = certain.next() {
        if certain.all(|(other, _)| other == first) {
            first
        } else {
            Library::Unknown
        }
    } else {
        depends_on_cfg |= imports
            .iter()
            .any(|import| import.is_glob() && import.by_cfg);
        let glob = |krate: &str| {
            imports.iter().any(|import| {
                import.is_glob()
                    && import.from == krate
                    && (!import.by_cfg || library(import) != Library::Maud)
            })
        };
        match (glob("locksley"), glob("maud")) {
            (true, true) => Library::Unknown,
            (true, false) => Library::Locksley,
            (false, true) => Library::Maud,
            (false, false) if module && !glob("super") => Library::Unknown,
            (false, false) => outer,
        }
    };
    if depends_on_cfg && found != Library::Maud {
        Library::Unknown
    } else {
        found
    }
}

/// The other names that Maud's macros have where `imports` are those of the module or block, and
/// `outer` the other names around it.
fn renamed(imports: &[Import], outer: &Rc<[String]>, module: bool) -> Rc<[String]> {
    let new = |import: &&Import| {
        import.from == "maud"
            && SHARED_NAMES.contains(&import.name.as_str())
            && !SHARED_NAMES.contains(&import.new_name.as_str())
    };
    let inherited = |name: &&String| {
        let from_super = |import: &Import| {
            import.from == "super"
                && (import.is_glob() || import.binds(name) && import.name == **name)
        };
        let mut rebound = imports.iter().filter(|import| import.binds(name));
        if module {
            imports.iter().any(from_super) && rebound.all(from_super)
        } else {
            rebound.next().is_none()
        }
    };
    if !imports.iter().any(|import| new(&import)) && outer.is_empty() {
        return Rc::clone(outer);
    }
    let new = imports.iter().filter(new).map(|import| &import.new_name);
    outer.iter().filter(inherited).chain(new).cloned().collect()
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

/// Where a `macro_rules!` of the app's own comes from: a path that no `use` has.
const OWN: &str = "macro_rules!";

/// What a `use` brings into scope, or a `macro_rules!` of the app's own.
struct Import {
    /// The path before the name or `*`.
    from: String,
    /// The name there; empty for `*`.
    name: String,
    /// The name here, another one with `as`.
    new_name: String,
    /// Whether it depends on a `#[cfg(..)]`.
    by_cfg: bool,
}

impl Import {
    fn is_glob(&self) -> bool {
        self.name.is_empty()
    }

    fn binds(&self, name: &str) -> bool {
        !self.is_glob() && self.new_name == name
    }
}

/// The imports directly in `trees`, the content of a module or a block.
fn imports(trees: &[TokenTree]) -> Vec<Import> {
    let mut imports = Vec::new();
    for (index, tree) in trees.iter().enumerate() {
        let TokenTree::Ident(word) = tree else {
            continue;
        };
        if word == "use" {
            let path = &trees[index + 1..];
            let first = imports.len();
            add_imports(path_after(path).unwrap_or(path), &[], &mut imports);
            if has_cfg(&trees[..index]) {
                for import in &mut imports[first..] {
                    import.by_cfg = true;
                }
            }
        } else if is_macro_rules_body(&trees[..=index]) {
            imports.push(Import {
                from: OWN.to_owned(),
                name: word.to_string(),
                new_name: word.to_string(),
                by_cfg: false,
            });
        }
    }
    imports
}

/// Collects the imports of the `use` tree `path`, which continues the segments `from`.
fn add_imports(path: &[TokenTree], from: &[String], imports: &mut Vec<Import>) {
    let mut import = |name: String, new_name: String| {
        imports.push(Import {
            from: from.join("::"),
            name,
            new_name,
            by_cfg: false,
        });
    };
    match path {
        [TokenTree::Group(list), ..] => {
            let items: Vec<TokenTree> = list.stream().into_iter().collect();
            for item in items
                .split(|tree| matches!(tree, TokenTree::Punct(comma) if comma.as_char() == ','))
            {
                add_imports(path_after(item).unwrap_or(item), from, imports);
            }
        }
        [TokenTree::Punct(star), ..] if star.as_char() == '*' => {
            import(String::new(), String::new());
        }
        [
            TokenTree::Ident(name),
            TokenTree::Ident(word),
            TokenTree::Ident(new_name),
            ..,
        ] if word == "as" => import(name.to_string(), new_name.to_string()),
        [TokenTree::Ident(name), rest @ ..] => match path_after(rest) {
            Some(rest) => {
                let from = [from, &[name.to_string()]].concat();
                add_imports(rest, &from, imports);
            }
            None => import(name.to_string(), name.to_string()),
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

struct Call {
    kind: Kind,
    library: Library,
    /// Whether the macro has another name here.
    renamed: bool,
}

/// The macro that the trees before a group call (`html!`, `locksley::html!`,
/// `::locksley::html!`), if the search matches it.
fn macro_call(before: &[TokenTree], context: &Context) -> Option<Call> {
    let [rest @ .., TokenTree::Ident(name), TokenTree::Punct(bang)] = before else {
        return None;
    };
    if bang.as_char() != '!' {
        return None;
    }
    if path_before(rest).is_none() && context.renamed.iter().any(|renamed| name == renamed) {
        return Some(Call {
            kind: Kind::Template,
            library: Library::Maud,
            renamed: true,
        });
    }
    let kind = Kind::of(&name.to_string())?;
    let call = |library| Call {
        kind,
        library,
        renamed: false,
    };
    let shared = SHARED_NAMES.iter().position(|shared| name == shared);
    let Some(rest) = path_before(rest) else {
        let library = shared.map_or(Library::Locksley, |index| context.bare[index]);
        return (context.with_maud || library != Library::Maud).then(|| call(library));
    };
    let [rest @ .., TokenTree::Ident(krate)] = rest else {
        return None;
    };
    // `locksley::html!` or `::locksley::html!`, but not `x::locksley::html!` (a keyword
    // before an absolute path is fine: `return ::locksley::html! {..}`).
    let from_root = !matches!(
        path_before(rest),
        Some([.., TokenTree::Ident(segment)]) if !is_keyword(&segment.to_string())
    );
    if from_root && krate == "locksley" {
        return Some(call(Library::Locksley));
    }
    let library = if from_root && krate == "maud" {
        Library::Maud
    } else {
        Library::Unknown
    };
    (context.with_maud && shared.is_some()).then(|| call(library))
}

/// Offset of the start of the call whose path, name and `!` end `before`.
fn call_start(before: &[TokenTree]) -> usize {
    let mut start = before.len() - 2;
    while let Some(rest) = path_before(&before[..start]) {
        start = rest.len();
        match rest.last() {
            Some(TokenTree::Ident(segment)) if !is_keyword(&segment.to_string()) => start -= 1,
            _ => break,
        }
    }
    before[start].span().byte_range().start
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

/// Whether `macro_rules! name` ends `before`: [`find`] does not search the body after it.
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
        let found: Vec<_> = nested(&parsed.template, &template(source))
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

    /// The first invocation with `body` as it stands in a file, for [`nested`].
    fn template(body: &str) -> Invocation {
        let source = format!("html! {{{body}}}");
        find(&source).expect("lexes").remove(0)
    }

    /// The library of every template in `source`, the nested ones included.
    fn libraries(source: &str) -> Vec<Library> {
        fn add(text: &str, invocations: Vec<Invocation>, libraries: &mut Vec<Library>) {
            for invocation in invocations {
                libraries.push(invocation.library);
                let body = &text[invocation.body()];
                let parsed = crate::parse_maud(body).expect("lexes");
                add(body, nested(&parsed.template, &invocation), libraries);
            }
        }
        let mut libraries = Vec::new();
        let found = find_with_maud(source).expect("lexes");
        add(source, found, &mut libraries);
        libraries
    }

    #[test]
    fn tells_whose_a_template_is() {
        use Library::{Locksley, Maud, Unknown};
        for (source, expected) in [
            ("maud::html! { a }", Maud),
            ("fn f() { return ::maud::html_lazy! { a } }", Maud),
            ("use locksley::html; maud::html!(a)", Maud),
            ("use maud::html; html! { a }", Maud),
            ("use maud::*; use crate::ui::*; html! { a }", Maud),
            ("use maud::html; #[cfg(a)] use maud::*; html! { a }", Maud),
            ("use maud::html; mod v { use super::*; html! { a } }", Maud),
            ("locksley::html! { a }", Locksley),
            ("::locksley::html! { a }", Locksley),
            ("use locksley::html; html! { a }", Locksley),
            ("use ::locksley::{Html, html}; html! { a }", Locksley),
            ("use locksley::*; use crate::ui::*; html! { a }", Locksley),
            (
                "use maud::html; fn f() { use locksley::*; html! { a } }",
                Locksley,
            ),
            (
                "use locksley::html; mod v { use super::*; html! { a } }",
                Locksley,
            ),
            (
                "use locksley::html; mod v { use super::html; html! { a } }",
                Locksley,
            ),
            (
                "use locksley::html; fn f() { use crate::ui::*; html! { a } }",
                Locksley,
            ),
            ("html! { a }", Unknown),
            ("super::html! { a }", Unknown),
            ("x::maud::html! { a }", Unknown),
            ("crate::locksley::html! { a }", Unknown),
            ("use crate::prelude::*; html! { a }", Unknown),
            ("use crate::ui::html; html! { a }", Unknown),
            ("use locksley::html_lazy; html! { a }", Unknown),
            ("use locksley::html; mod v { html! { a } }", Unknown),
            ("mod v { use super::*; html! { a } }", Unknown),
            ("use maud::*; use locksley::*; html! { a }", Unknown),
            (
                "use locksley::html; #[cfg(a)] use std::fmt::*; html! { a }",
                Locksley,
            ),
            (
                "use locksley::*; #[cfg(a)] use crate::ui::*; html! { a }",
                Unknown,
            ),
            (
                "use maud::html; #[cfg(a)] use locksley::html; html! { a }",
                Unknown,
            ),
            (
                "use maud::*; macro_rules! html { () => {} } html! { a }",
                Unknown,
            ),
            ("#[cfg(a)] use locksley::html; html! { a }", Unknown),
            ("#[cfg(a)] use maud::html; html! { a }", Unknown),
            (
                "#[cfg(a)] use maud::html; #[cfg(not(a))] use locksley::html; html! { a }",
                Unknown,
            ),
            (
                "use locksley::html; fn f() { #[cfg(a)] use maud::html; html! { a } }",
                Unknown,
            ),
        ] {
            assert_eq!(libraries(source), [expected], "{source}");
            // Only what is not visibly Maud's, and no unknown path, is Locksley's for the tools.
            let path = source.contains("super::html!") || source.contains("::maud::html!");
            let path = path || source.contains("crate::locksley::html!");
            // They do not know where the app's own macro starts to hold.
            let own = source.contains("macro_rules!");
            let taken = expected != Maud && !path && !own;
            assert_eq!(
                find(source).expect("lexes").len(),
                usize::from(taken),
                "{source}"
            );
        }
    }

    #[test]
    fn a_call_starts_with_its_path() {
        for call in [
            "html! { a }",
            "maud::html!(a)",
            "::maud::html_lazy![a]",
            "super::super::html! { a }",
        ] {
            for before in ["", "return ", "x = ", "f(ü); "] {
                let source = format!("{before}{call}");
                let found = find_with_maud(&source).expect("lexes");
                assert_eq!(found[0].start, before.len(), "{source}");
                let name = source.find("html").expect("the name");
                assert_eq!(found[0].name, name, "{source}");
            }
        }
        // Maud has neither.
        let found = find_with_maud("x::js! { a } maud::ids! { a }").expect("lexes");
        assert!(found.is_empty(), "{found:?}");
    }

    #[test]
    fn tells_what_stands_in_the_way_of_a_call() {
        for (source, obstacle, argument_of) in [
            ("maud::html! { a }", None, vec![]),
            (
                "use maud::html as markup; fn f() { markup! { a } }",
                Some(Obstacle::Renamed),
                vec![],
            ),
            (
                "use {std::fmt, ::maud::{Markup, html_lazy as lazy}}; lazy! { a }",
                Some(Obstacle::Renamed),
                vec![],
            ),
            (
                "macro_rules! m { () => { html! { $x } } }",
                Some(Obstacle::MacroRules),
                vec![],
            ),
            ("vec![f(html! { a })]", None, vec!["vec"]),
            (
                "x::slot!(vec![{ maud::html! { a } }])",
                None,
                vec!["slot", "vec"],
            ),
            ("js!{ f(html! { a }) }", None, vec![]),
            ("return !(html! { a })", None, vec![]),
            (
                "use maud::html as markup; mod v { use super::*; fn f() { markup! { a } } }",
                Some(Obstacle::Renamed),
                vec![],
            ),
            (
                "use maud::html as markup; mod v { use super::markup; markup! { a } }",
                Some(Obstacle::Renamed),
                vec![],
            ),
        ] {
            let mut found = find_with_maud(source).expect("lexes");
            found.retain(|call| call.kind == Kind::Template);
            let [call] = found.as_slice() else {
                panic!("{source}: {found:?}");
            };
            assert_eq!(
                (call.obstacle, call.argument_of().to_vec()),
                (
                    obstacle,
                    argument_of.into_iter().map(str::to_owned).collect()
                ),
                "{source}"
            );
        }
        for source in [
            "use maud::Markup as M; M! { a }",
            "use other::html as markup; markup! { a }",
            "use maud::html as markup; x::markup! { a }",
            "use maud::html as markup; mod v { markup! { a } }",
            "use maud::html as markup; mod v { use super::*; use x::markup; markup! { a } }",
            "use maud::html as markup; fn f() { use x::markup; markup! { a } }",
            "use maud::html as markup; fn f() { macro_rules! markup { () => {} } markup! { a } }",
            "fn f() { use maud::html as markup; } fn g() { markup! { a } }",
        ] {
            assert!(
                find_with_maud(source).expect("lexes").is_empty(),
                "{source}"
            );
        }
    }

    #[test]
    fn nested_templates_see_the_names_around() {
        use Library::{Locksley, Maud, Unknown};
        for (source, expected) in [
            (
                "use maud::html; html! { (html! { (html! { a }) }) }",
                vec![Maud, Maud, Maud],
            ),
            (
                "use maud::html; html! { (locksley::html! { (html! { a }) }) }",
                vec![Maud, Locksley, Maud],
            ),
            (
                "use maud::html; html! { ({ use locksley::html; html! { a } }) (html! { b }) }",
                vec![Maud, Locksley, Maud],
            ),
            (
                "use maud::html; fn f() { use locksley::html; html! { \
                 ({ mod m { use super::*; fn g() { html! { a } } } }) } }",
                vec![Locksley, Maud],
            ),
            ("html! { (html! { a }) }", vec![Unknown, Unknown]),
            (
                "maud::html! { (super::html! { a }) p title=(x(html! { b })) {} }",
                vec![Maud, Unknown, Unknown],
            ),
        ] {
            assert_eq!(libraries(source), expected, "{source}");
        }
    }

    /// `find` leaves out Maud's nested templates and finds Locksley's inside them.
    #[test]
    fn nested_leaves_out_the_html_of_maud() {
        let source = "use maud::html; locksley::html! { (html! { (locksley::html! { a }) }) }";
        let template = find(source).expect("lexes").remove(0);
        let body = &source[template.body()];
        let parsed = crate::parse_str(body).expect("lexes");
        let found: Vec<_> = nested(&parsed.template, &template)
            .into_iter()
            .map(|invocation| (&body[invocation.body()], invocation.library))
            .collect();
        assert_eq!(found, [(" a ", Library::Locksley)]);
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
