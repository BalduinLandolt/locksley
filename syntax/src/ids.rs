//! Parsing the input of `locksley::ids!`.
//!
//! The input is a comma-separated list of id names written as in templates
//! (`page-title, new-title`), each with optional doc comments. An entry with holes
//! declares an id family (`book-(i64)`, `row-(&'static str)-(i64)`), the holes holding
//! the types of the parts.

use std::collections::HashMap;

use proc_macro2::{Delimiter, Group, Span, TokenStream, TokenTree};
use syn::{
    Attribute, Meta, Token, Type,
    parse::{ParseStream, Parser},
};

use crate::{
    ast::HtmlName,
    diagnostic::Diagnostic,
    names::{self, NameKind, Segment},
    parse::DiagnosticParse,
    walk::span_range,
};

/// One valid entry of `ids!`.
#[derive(Debug, Clone)]
pub struct IdEntry {
    /// The entry's doc comments (`#[doc = ".."]` attributes).
    pub docs: Vec<Attribute>,
    /// The id as written, such as `page-title` or `user-(i64)-access`.
    pub name: String,
    /// What the entry declares.
    pub kind: IdKind,
    /// The span of the name's first token.
    pub span: Span,
    /// The span of its last token.
    pub end_span: Span,
}

/// What an entry declares.
#[derive(Debug, Clone)]
pub enum IdKind {
    /// A fixed id: a constant.
    Fixed {
        /// Its constant, such as `PAGE_TITLE`.
        const_name: String,
    },
    /// An id family: a function.
    Family(Family),
}

/// An id family: `user-(i64)-access`.
#[derive(Debug, Clone)]
pub struct Family {
    /// Its function, such as `user___access` ([`names::family_fn_name`]).
    pub fn_name: String,
    /// The text around the holes (`["user-", "-access"]`), one more than the holes.
    pub pieces: Vec<String>,
    /// The type of each hole, in order, at most [`names::MAX_HOLES`].
    pub holes: Vec<Type>,
}

impl IdEntry {
    /// The name of the item the entry declares: the constant or the function.
    pub fn item_name(&self) -> &str {
        match &self.kind {
            IdKind::Fixed { const_name } => const_name,
            IdKind::Family(family) => &family.fn_name,
        }
    }
}

/// Parses the input of `ids!`. Invalid entries are reported and left out; parsing goes
/// on after the next comma.
pub fn parse_ids(tokens: TokenStream) -> (Vec<IdEntry>, Vec<Diagnostic>) {
    let mut entries = Vec::new();
    let mut diagnostics = Vec::new();
    let result = Parser::parse2(
        |input: ParseStream| {
            parse_entries(input, &mut entries, &mut diagnostics);
            Ok(())
        },
        tokens,
    );
    if let Err(error) = result {
        diagnostics.extend(Diagnostic::from_syn(error));
    }
    (entries, diagnostics)
}

fn parse_entries(
    input: ParseStream,
    entries: &mut Vec<IdEntry>,
    diagnostics: &mut Vec<Diagnostic>,
) {
    // The declared items by key (constants and family functions are separate key
    // spaces), each with its entry as written, for the duplicate message.
    let mut seen: HashMap<String, String> = HashMap::new();
    while !input.is_empty() {
        match parse_entry(input, diagnostics) {
            Ok(Some(entry)) => {
                let key = match &entry.kind {
                    IdKind::Fixed { const_name } => format!("const {const_name}"),
                    IdKind::Family(family) => format!("fn {}", family.fn_name),
                };
                if let Some(first) = seen.get(&key) {
                    let diagnostic = match &entry.kind {
                        IdKind::Fixed { .. } => {
                            Diagnostic::new(entry.span, format!("duplicate id `{}`", entry.name))
                                .help("each id is declared once; remove this entry")
                        }
                        IdKind::Family(_) => Diagnostic::spanning(
                            entry.span,
                            entry.end_span,
                            format!("duplicate id family `{}`", entry.name),
                        )
                        .help(format!(
                            "`{first}` has the same shape (the type of a part does not make a \
                             second family); remove this entry"
                        )),
                    };
                    diagnostics.push(diagnostic);
                } else {
                    seen.insert(key, entry.name.clone());
                    entries.push(entry);
                }
            }
            Ok(None) => {}
            Err(error) => {
                diagnostics.extend(Diagnostic::from_syn(error));
                while !input.is_empty() && !input.peek(Token![,]) {
                    if input.parse::<TokenTree>().is_err() {
                        return;
                    }
                }
            }
        }
        if input.peek(Token![,]) {
            let _ = input.parse::<Token![,]>();
        } else if !input.is_empty() {
            diagnostics.push(Diagnostic::new(
                input.span(),
                "expected `,` between the entries of `ids!`",
            ));
            // The next loop round reports what follows as an entry, or skips it.
        }
    }
}

/// Whether the entry (up to the next comma) holds a parenthesised group: a family.
fn is_family(input: ParseStream) -> bool {
    let fork = input.fork();
    while !fork.is_empty() && !fork.peek(Token![,]) {
        match fork.parse::<TokenTree>() {
            Ok(TokenTree::Group(group)) if group.delimiter() == Delimiter::Parenthesis => {
                return true;
            }
            Ok(_) => {}
            Err(_) => return false,
        }
    }
    false
}

/// Parses one entry. `Ok(None)` when the entry was parsed but is invalid (reported).
fn parse_entry(
    input: ParseStream,
    diagnostics: &mut Vec<Diagnostic>,
) -> syn::Result<Option<IdEntry>> {
    let attrs = input.call(Attribute::parse_outer)?;
    let mut valid = true;
    for attr in &attrs {
        let is_doc = matches!(&attr.meta, Meta::NameValue(meta) if meta.path.is_ident("doc"));
        if !is_doc {
            let start = attr.pound_token.span;
            let end = attr.bracket_token.span.close();
            diagnostics.push(
                Diagnostic::spanning(
                    start,
                    end,
                    "only doc comments are allowed on `ids!` entries",
                )
                .help("write `/// ...` above the entry"),
            );
            valid = false;
        }
    }

    if is_family(input) {
        let entry = parse_family(input, diagnostics)?;
        return Ok(entry
            .filter(|_| valid)
            .map(|(name, span, end_span, family)| IdEntry {
                docs: attrs,
                name,
                kind: IdKind::Family(family),
                span,
                end_span,
            }));
    }

    let mut name: HtmlName = HtmlName::diagnostic_parse(input, diagnostics)?;
    let span = names::first_span(&name);
    let (start, end) = span_range(&mut name).unwrap_or((span, span));
    let text = name.to_string();
    let message = match names::classify(&name) {
        NameKind::Checked(_) => None,
        NameKind::Unlexable(_) => Some(
            Diagnostic::spanning(start, end, names::unlexable_message("id", &text)).help(format!(
                "it cannot be declared; write `{}` in the template (unchecked)",
                names::quoted("#", &text)
            )),
        ),
        NameKind::Quoted if !names::is_bare(&text) => {
            let diagnostic = Diagnostic::spanning(start, end, format!("id `{text}` is quoted"));
            let diagnostic = if names::is_checkable(&text) {
                diagnostic
            } else {
                diagnostic.help(names::ID_RULE_HELP)
            };
            Some(diagnostic.help(format!(
                "it cannot be declared, quoted or not; write `{}` in the template (unchecked)",
                names::quoted("#", &text)
            )))
        }
        NameKind::Quoted => Some(
            Diagnostic::spanning(start, end, format!("id `{text}` is quoted"))
                .help(format!("declare it unquoted: `{text}`"))
                .help(names::ID_RULE_HELP)
                .help(format!(
                    "an id outside that rule cannot be declared; write `{}` in the template \
                     (unchecked)",
                    names::quoted("#", &text)
                )),
        ),
        NameKind::Uncheckable(_) | NameKind::Mixed(_) => Some(
            Diagnostic::spanning(start, end, format!("id `{text}` cannot be declared"))
                .help(names::ID_RULE_HELP)
                .help(format!(
                    "for an id outside that rule write `{}` in the template (unchecked)",
                    names::quoted("#", &text)
                )),
        ),
    };
    if let Some(diagnostic) = message {
        diagnostics.push(diagnostic);
        return Ok(None);
    }
    let Some(const_name) = names::const_name(&text) else {
        return Ok(None);
    };
    Ok(valid.then_some(IdEntry {
        docs: attrs,
        name: text,
        kind: IdKind::Fixed { const_name },
        span,
        end_span: span,
    }))
}

/// A type as written in a declaration: `i64`, `&'static str`.
fn type_text(ty: &Type) -> String {
    quote::quote!(#ty)
        .to_string()
        .replace(" :: ", "::")
        .replace("& ", "&")
}

/// The tokens of a hole as written: `(i64)`, `(&'static str)`.
fn hole_text(group: &Group) -> String {
    format!("({})", group.stream().to_string().replace("& ", "&"))
}

/// The entry repaired as far as it goes: lower case, `_` and `:` as `-`, quotes removed, a
/// `-` where one is missing or doubled. `None` when that is no valid shape.
fn repaired_entry(trees: &[TokenTree]) -> Option<String> {
    let mut out = String::new();
    let mut holes = 0;
    for tree in trees {
        match tree {
            TokenTree::Ident(_) | TokenTree::Literal(_) => {
                let text = tree
                    .to_string()
                    .trim_matches('"')
                    .to_ascii_lowercase()
                    .replace('_', "-");
                let valid = text
                    .split('-')
                    .enumerate()
                    .all(|(index, piece)| names::is_segment(piece, out.is_empty() && index == 0));
                if !valid {
                    return None;
                }
                if !out.is_empty() && !out.ends_with('-') {
                    out.push('-');
                }
                out.push_str(&text);
            }
            TokenTree::Punct(punct) if matches!(punct.as_char(), '-' | ':') => {
                if !out.is_empty() && !out.ends_with('-') {
                    out.push('-');
                }
            }
            TokenTree::Group(group) if group.delimiter() == Delimiter::Parenthesis => {
                if out.is_empty() {
                    return None;
                }
                if !out.ends_with('-') {
                    out.push('-');
                }
                out.push_str(&hole_text(group));
                holes += 1;
            }
            _ => return None,
        }
    }
    let out = out.trim_end_matches('-').to_owned();
    (holes > 0 && holes <= names::MAX_HOLES).then_some(out)
}

/// What the previous token of a family entry was.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Prev {
    Start,
    Fragment,
    Hole,
    Hyphen,
}

/// Parses an entry with holes: its text, the span of its first token and the family. At
/// most one diagnostic per entry, covering the whole entry; `Ok(None)` when it was
/// reported.
fn parse_family(
    input: ParseStream,
    diagnostics: &mut Vec<Diagnostic>,
) -> syn::Result<Option<(String, Span, Span, Family)>> {
    let mut trees: Vec<TokenTree> = Vec::new();
    while !input.is_empty() && !input.peek(Token![,]) {
        trees.push(input.parse()?);
    }
    let Some(first) = trees.first() else {
        return Ok(None);
    };
    let span = first.span();
    let last = trees.last().map_or(span, TokenTree::span);
    let fail = |message: String| Diagnostic::spanning(span, last, message);

    // The entry as written, and as it would read with a `-` wherever one is missing.
    let written: String = trees
        .iter()
        .map(|tree| match tree {
            TokenTree::Group(group) if group.delimiter() == Delimiter::Parenthesis => {
                hole_text(group)
            }
            other => other.to_string(),
        })
        .collect();
    let mut suggested = String::new();
    let mut previous = Prev::Start;
    for tree in &trees {
        let is_part = match tree {
            TokenTree::Ident(_) | TokenTree::Literal(_) => Some(Prev::Fragment),
            TokenTree::Group(group) if group.delimiter() == Delimiter::Parenthesis => {
                Some(Prev::Hole)
            }
            _ => None,
        };
        if is_part.is_some() && matches!(previous, Prev::Fragment | Prev::Hole) {
            suggested.push('-');
        }
        previous = is_part.unwrap_or(Prev::Hyphen);
        match tree {
            TokenTree::Group(group) if group.delimiter() == Delimiter::Parenthesis => {
                suggested.push_str(&hole_text(group));
            }
            other => suggested.push_str(&other.to_string()),
        }
    }

    // The rule, and the entry repaired where that gives a valid shape.
    let repaired = repaired_entry(&trees).filter(|fixed| *fixed != written);
    let rule_help = |diagnostic: Diagnostic, fallback: &str| match &repaired {
        Some(fixed) => diagnostic
            .help(names::FAMILY_RULE_HELP)
            .help(format!("write `{fixed}`")),
        None => diagnostic.help(names::FAMILY_RULE_HELP).help(fallback),
    };

    let mut segments: Vec<Segment> = Vec::new();
    let mut holes: Vec<Type> = Vec::new();
    let mut previous = Prev::Start;
    for tree in &trees {
        match tree {
            TokenTree::Ident(_) | TokenTree::Literal(_) => {
                let text = tree.to_string();
                if text.starts_with('"') {
                    diagnostics.push(rule_help(
                        fail(format!("id family `{written}` is quoted")),
                        "write a family unquoted, like the id it renders",
                    ));
                    return Ok(None);
                }
                if matches!(previous, Prev::Fragment | Prev::Hole) {
                    diagnostics.push(missing_hyphen(&fail, &written, &suggested));
                    return Ok(None);
                }
                if !names::is_segment(&text, segments.is_empty()) {
                    diagnostics.push(rule_help(
                        fail(format!("id `{written}` cannot be declared")),
                        "write a family like the id it renders",
                    ));
                    return Ok(None);
                }
                segments.push(Segment::Literal(text));
                previous = Prev::Fragment;
            }
            TokenTree::Punct(punct) if punct.as_char() == '-' => {
                match previous {
                    Prev::Start => {
                        diagnostics.push(fail(format!("`{written}` starts with `-`")).help(
                            "an id family starts with a name and has its holes after a `-`: \
                             `task-(i64)`",
                        ));
                        return Ok(None);
                    }
                    Prev::Hyphen => {
                        diagnostics.push(empty_part(&fail, &written));
                        return Ok(None);
                    }
                    Prev::Fragment | Prev::Hole => {}
                }
                previous = Prev::Hyphen;
            }
            TokenTree::Punct(punct) if punct.as_char() == ':' => {
                diagnostics.push(rule_help(
                    fail(format!("id `{written}` cannot be declared")),
                    "write a family like the id it renders",
                ));
                return Ok(None);
            }
            TokenTree::Group(group) if group.delimiter() == Delimiter::Parenthesis => {
                match previous {
                    Prev::Start => {
                        diagnostics.push(
                            fail(format!("the id family `{written}` starts with a hole"))
                                .help("write a name first and the hole after a `-`: `task-(i64)`"),
                        );
                        return Ok(None);
                    }
                    Prev::Fragment | Prev::Hole => {
                        diagnostics.push(missing_hyphen(&fail, &written, &suggested));
                        return Ok(None);
                    }
                    Prev::Hyphen => {}
                }
                let Some(ty) = parse_hole(group, &written, &fail, diagnostics) else {
                    return Ok(None);
                };
                holes.push(ty);
                segments.push(Segment::Hole);
                previous = Prev::Hole;
            }
            other => {
                diagnostics.push(
                    fail(format!(
                        "unexpected `{other}` in the id family `{written}`: id names use a-z, \
                         0-9 and `-`"
                    ))
                    .help(names::FAMILY_RULE_HELP)
                    .help("write a family like the id it renders: `user-(i64)-access`"),
                );
                return Ok(None);
            }
        }
    }
    if previous == Prev::Hyphen {
        diagnostics.push(
            fail(format!("`{written}` ends with `-`"))
                .help("a `-` is followed by a part: `user-(i64)-access`"),
        );
        return Ok(None);
    }
    if holes.len() > names::MAX_HOLES {
        diagnostics.push(
            fail(format!(
                "an id family has at most {} holes, `{written}` has {}",
                names::MAX_HOLES,
                holes.len()
            ))
            .help("for an id with more parts build it with `Id::new(&format!(..))`"),
        );
        return Ok(None);
    }
    let texts: Vec<String> = holes.iter().map(type_text).collect();
    Ok(Some((
        names::family_shape(&segments, &texts),
        span,
        last,
        Family {
            fn_name: names::family_fn_name(&segments),
            pieces: names::family_pieces(&segments),
            holes,
        },
    )))
}

/// The type in a hole, or a diagnostic (pushed) and `None`.
fn parse_hole(
    group: &Group,
    written: &str,
    fail: &dyn Fn(String) -> Diagnostic,
    diagnostics: &mut Vec<Diagnostic>,
) -> Option<Type> {
    if group.stream().is_empty() {
        diagnostics.push(fail(format!("the hole in `{written}` is empty")).help(
            "a hole holds the type of the part: `i64` or `&'static str`, as in `task-(i64)`",
        ));
        return None;
    }
    let Ok(ty) = syn::parse2::<Type>(group.stream()) else {
        diagnostics.push(
            fail(format!(
                "a hole holds a type, found `{}` in `{written}`",
                group.stream()
            ))
            .help(
                "id family parts are integers or `&'static str` keys: `task-(i64)`, \
                 `row-(&'static str)-(i64)`",
            ),
        );
        return None;
    };
    if let Type::Reference(reference) = &ty {
        let is_static = reference
            .lifetime
            .as_ref()
            .is_some_and(|lifetime| lifetime.ident == "static");
        if !is_static {
            diagnostics.push(
                fail(format!(
                    "write `&'static str`: family keys come from the code (in `{written}`)"
                ))
                .help(
                    "a key is a constant or a `key()` of the code, never data; for an id built \
                     from data use `Id::new(&s)`",
                ),
            );
            return None;
        }
    }
    Some(ty)
}

fn empty_part(fail: &dyn Fn(String) -> Diagnostic, written: &str) -> Diagnostic {
    fail(format!("`{written}` has an empty part between `-`"))
        .help("separate the parts with a single `-`: `user-(i64)-access`")
}

/// Two neighbours without a `-` between them: a name and a hole (`task(i64)`), a hole and
/// a name, or two holes (`a-(i64)(i64)`).
fn missing_hyphen(
    fail: &dyn Fn(String) -> Diagnostic,
    written: &str,
    suggested: &str,
) -> Diagnostic {
    fail(format!("`{written}` needs a `-` between its parts")).help(format!(
        "write `{suggested}`: holes are separated from their neighbours by `-`, and two holes \
         side by side would render ambiguously (`1` `23` and `12` `3`)"
    ))
}

#[cfg(test)]
mod tests {
    use quote::quote;

    use super::*;

    fn names_of(entries: &[IdEntry]) -> Vec<(&str, &str)> {
        entries
            .iter()
            .map(|entry| (entry.name.as_str(), entry.item_name()))
            .collect()
    }

    fn messages(diagnostics: &[Diagnostic]) -> Vec<&str> {
        diagnostics.iter().map(|d| d.message.as_str()).collect()
    }

    #[test]
    fn parses_entries_with_docs() {
        let (entries, diagnostics) = parse_ids(quote! {
            /// The page heading.
            page-title,
            composer,
            h2,
        });
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        assert_eq!(
            names_of(&entries),
            [
                ("page-title", "PAGE_TITLE"),
                ("composer", "COMPOSER"),
                ("h2", "H2")
            ]
        );
        assert_eq!(entries[0].docs.len(), 1);
        assert!(entries[1].docs.is_empty());
    }

    #[test]
    fn trailing_comma_is_optional() {
        let (entries, diagnostics) = parse_ids(quote!(a, b));
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        assert_eq!(names_of(&entries), [("a", "A"), ("b", "B")]);
    }

    #[test]
    fn reports_bad_entries_and_keeps_the_rest() {
        let (entries, diagnostics) = parse_ids(quote! {
            good,
            Bad_name,
            "quoted",
            good,
            #[allow(dead_code)] other,
            md:flex,
            last,
        });
        assert_eq!(names_of(&entries), [("good", "GOOD"), ("last", "LAST")]);
        assert_eq!(
            messages(&diagnostics),
            [
                "id `Bad_name` cannot be declared",
                "id `quoted` is quoted",
                "duplicate id `good`",
                "only doc comments are allowed on `ids!` entries",
                "id `md:flex` cannot be declared",
            ]
        );
        assert!(diagnostics.iter().all(|d| !d.help.is_empty()));
    }

    #[test]
    fn missing_comma_is_reported() {
        let (entries, diagnostics) = parse_ids(quote!(a b));
        assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
        assert_eq!(names_of(&entries), [("a", "A"), ("b", "B")]);
    }

    #[test]
    fn empty_input() {
        let (entries, diagnostics) = parse_ids(TokenStream::new());
        assert!(entries.is_empty());
        assert!(diagnostics.is_empty());
    }

    #[test]
    fn parses_families() {
        let (entries, diagnostics) = parse_ids(quote! {
            /// A task row.
            task-(i64),
            user-(i64)-access,
            row-(&'static str)-(i64),
            a-(u8)-(u16)-(u32)-(u64),
            type-(usize),
            page-title,
        });
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        assert_eq!(
            names_of(&entries),
            [
                ("task-(i64)", "task__"),
                ("user-(i64)-access", "user___access"),
                ("row-(&'static str)-(i64)", "row____"),
                ("a-(u8)-(u16)-(u32)-(u64)", "a________"),
                ("type-(usize)", "type__"),
                ("page-title", "PAGE_TITLE"),
            ]
        );
        assert_eq!(entries[0].docs.len(), 1);
        let IdKind::Family(family) = &entries[1].kind else {
            panic!("a family");
        };
        assert_eq!(family.pieces, ["user-", "-access"]);
        assert_eq!(family.holes.len(), 1);
        let IdKind::Family(family) = &entries[3].kind else {
            panic!("a family");
        };
        assert_eq!(family.pieces, ["a-", "-", "-", "-", ""]);
    }

    #[test]
    fn family_errors_are_one_per_entry() {
        let (entries, diagnostics) = parse_ids(quote! {
            task-(),
            task(i64),
            (i64)-task,
            a-(i64)(i64),
            a-(i64)-(i64)-(i64)-(i64)-(i64),
            task-(42),
            task-(i64),
            task-(u32),
            task-(&str),
            task-(&'a str),
            "task"-(i64),
            Task-(i64),
            task--(i64),
            task-(i64)-,
            -task-(i64),
            task:(i64),
            ok-(i64),
        });
        assert_eq!(
            names_of(&entries),
            [("task-(i64)", "task__"), ("ok-(i64)", "ok__")]
        );
        assert_eq!(
            messages(&diagnostics),
            [
                "the hole in `task-()` is empty",
                "`task(i64)` needs a `-` between its parts",
                "the id family `(i64)-task` starts with a hole",
                "`a-(i64)(i64)` needs a `-` between its parts",
                "an id family has at most 4 holes, `a-(i64)-(i64)-(i64)-(i64)-(i64)` has 5",
                "a hole holds a type, found `42` in `task-(42)`",
                "duplicate id family `task-(u32)`",
                "write `&'static str`: family keys come from the code (in `task-(&str)`)",
                "write `&'static str`: family keys come from the code (in `task-(&'a str)`)",
                "id family `\"task\"-(i64)` is quoted",
                "id `Task-(i64)` cannot be declared",
                "`task--(i64)` has an empty part between `-`",
                "`task-(i64)-` ends with `-`",
                "`-task-(i64)` starts with `-`",
                "id `task:(i64)` cannot be declared",
            ]
        );
        assert!(diagnostics.iter().all(|d| !d.help.is_empty()));
    }
}
