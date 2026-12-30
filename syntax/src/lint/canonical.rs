//! The canonical-form lints: a splice or a list where the literal form exists.
//!
//! These spellings mean the same as the literal form, so they compile; an `id` or `class`
//! attribute can render in another order. Expressions are copied from the source text, so
//! that a fix loses nothing.

use std::ops::Range;

use proc_macro2::{TokenStream, TokenTree};
use quote::ToTokens;
use syn::{Expr, ExprPath};

use super::{
    Finding,
    expr::{constant_path, in_module},
    range_of, range_of_parens,
    template::{Kind, Linter, is_bare, range_of_expr},
};
use crate::{
    ast::{
        Attribute, Element, ElementId, HtmlNameFragment, IdFragment, IdRefItem, IdRefValue, Markup,
    },
    check::{CheckOptions, check},
    diagnostic::Fix,
    names, parse_str,
};

/// Where a splice stands.
#[derive(Clone, Copy)]
pub(super) enum Place<'a> {
    /// `.(x)`.
    Class,
    /// `#(x)`.
    Id,
    /// `class=(x)` or `id=(x)` on an element.
    Named(Kind, &'a Element),
    /// The value of an id-reference attribute, with the attribute's name.
    Reference(&'a str),
    /// An item of a list with several, and whether the list names the same id again.
    Item { repeated: bool },
}

/// The literal form of a spliced expression.
struct Literal {
    /// Without the sigil: `page-title`, `book-(x)`.
    name: String,
    family: bool,
}

impl Linter<'_> {
    /// `constant_splice` and `family_splice` for the splice of `expr`; `range` is what the
    /// literal form replaces. Returns whether it reported something.
    pub(super) fn splice_of_literal(
        &mut self,
        place: Place<'_>,
        range: Range<usize>,
        expr: &Expr,
    ) -> bool {
        let kind = match place {
            Place::Class | Place::Named(Kind::Class, _) => Kind::Class,
            _ => Kind::Id,
        };
        let Some(literal) = self.literal(kind, expr) else {
            return false;
        };
        let text = format!("{}{}", kind.sigil(), literal.name);
        // The value alone of a reference; the message shows the attribute too.
        let prefix = match place {
            Place::Reference(name) => format!("{name}="),
            _ => String::new(),
        };
        let written = one_line(self.slice(range.clone()));
        let repeated = matches!(place, Place::Item { repeated: true });
        let certain = match place {
            Place::Named(kind, element) => is_only_name(element, kind, range.start),
            Place::Item { repeated } => !repeated,
            _ => true,
        };
        let fix = if certain {
            self.fix(range.clone(), text.clone())
        } else {
            None
        };
        let (lint, declared) = if literal.family {
            ("family_splice", "the declared family")
        } else {
            ("constant_splice", "the same constant")
        };
        let shown = one_line(&text);
        let help = if repeated {
            format!("the list names `{shown}` twice: remove one of them")
        } else {
            format!(
                "`{shown}` is checked against {declared} when compiling; splices are for \
                 dynamic values"
            )
        };
        self.report(
            Finding::new(
                lint,
                range,
                format!("write `{prefix}{shown}` instead of `{prefix}{written}`"),
            )
            .help(help)
            .fix(fix),
        );
        true
    }

    /// `attr=#(x)`.
    pub(super) fn single_id_reference(&mut self, attr: &str, item: &IdRefItem) {
        let IdRefValue::Splice { paren, expr } = &item.value else {
            return;
        };
        let range = range_of(item);
        if self.splice_of_literal(Place::Reference(attr), range.clone(), &expr.node) {
            return;
        }
        let value = self.slice(range_of_parens(paren));
        let fix = self.fix_with_value(range.clone(), value);
        let value = one_line(value);
        self.report(
            Finding::new(
                "spliced_id_reference",
                range,
                format!("write `{attr}={value}` for a single spliced id"),
            )
            .help("`#(expr)` is for items of a list: `aria-labelledby=(#title #(extra))`")
            .fix(fix),
        );
    }

    /// `attr=(..)` with ids in it; `range` covers the parentheses.
    pub(super) fn id_list(&mut self, attr: &str, range: Range<usize>, items: &[IdRefItem]) {
        let [item] = items else {
            let names: Vec<Option<String>> = items
                .iter()
                .map(|item| match &item.value {
                    IdRefValue::Name(name) => Some(without_trivia(&name.to_string())),
                    IdRefValue::Splice { expr, .. } => self
                        .literal(Kind::Id, &expr.node)
                        .map(|literal| without_trivia(&literal.name)),
                })
                .collect();
            for (item, name) in items.iter().zip(&names) {
                if let IdRefValue::Splice { expr, .. } = &item.value {
                    let repeated = names.iter().filter(|other| *other == name).count() > 1;
                    self.splice_of_literal(Place::Item { repeated }, range_of(item), &expr.node);
                }
            }
            return;
        };
        let value = match &item.value {
            IdRefValue::Splice { paren, expr } => {
                if self.splice_of_literal(Place::Reference(attr), range.clone(), &expr.node) {
                    return;
                }
                self.slice(range_of_parens(paren))
            }
            IdRefValue::Name(_) => self.slice(range_of(item)),
        };
        let fix = self.fix_with_value(range.clone(), value);
        let value = one_line(value);
        self.report(
            Finding::new(
                "id_list_of_one",
                range,
                format!("a single id is written without a list: `{attr}={value}`"),
            )
            .help("lists are for two or more ids: `aria-labelledby=(#title #subtitle)`")
            .fix(fix),
        );
    }

    /// The fix that writes `value` after `attr=`. An attribute or a doc comment in front of
    /// the expression starts with a `#` token, and `(#` starts a list of ids there.
    fn fix_with_value(&self, range: Range<usize>, value: &str) -> Option<Fix> {
        let tokens: TokenStream = value.parse().ok()?;
        if let Some(TokenTree::Group(group)) = tokens.into_iter().next()
            && let Some(TokenTree::Punct(first)) = group.stream().into_iter().next()
            && first.as_char() == '#'
        {
            return None;
        }
        self.fix(range, value)
    }

    /// The literal form of `expr`, when it has one that lexes.
    fn literal(&self, kind: Kind, expr: &Expr) -> Option<Literal> {
        if let Some((_, name)) = constant_path(expr, kind.word()) {
            return is_bare(kind, &name).then_some(Literal {
                name,
                family: false,
            });
        }
        if kind == Kind::Class {
            return None;
        }
        let name = self.family_call(expr).or_else(|| self.family_macro(expr))?;
        is_family(&name).then_some(Literal { name, family: true })
    }

    /// `id::book__(x)`: a call of the function of a family, with one argument per hole.
    fn family_call(&self, expr: &Expr) -> Option<String> {
        let Expr::Call(call) = expr else {
            return None;
        };
        let Expr::Path(ExprPath {
            qself: None, path, ..
        }) = &*call.func
        else {
            return None;
        };
        let shape = names::segments_of_fn(&in_module(path, "id")?)?;
        if names::hole_count(&shape) != call.args.len() {
            return None;
        }
        let args: Vec<String> = call
            .args
            .iter()
            .map(|arg| self.slice(range_of_expr(arg)).to_owned())
            .collect();
        Some(names::family_shape(&shape, &args))
    }

    /// `id!{book-(x)}`.
    fn family_macro(&self, expr: &Expr) -> Option<String> {
        let Expr::Macro(mac) = expr else {
            return None;
        };
        let path: Vec<String> = mac
            .mac
            .path
            .segments
            .iter()
            .map(|segment| segment.ident.to_string())
            .collect();
        if path != ["id"] && path != ["locksley", "id"] {
            return None;
        }
        // The last token of the expression is the group.
        let TokenTree::Group(group) = expr.to_token_stream().into_iter().last()? else {
            return None;
        };
        let inside = group.span_open().byte_range().end..group.span_close().byte_range().start;
        Some(self.slice(inside).trim().to_owned())
    }
}

/// Whether `#name` is an id family without errors that rustc lexes as written.
fn is_family(name: &str) -> bool {
    // On lines of its own, because it can end in a comment.
    let Ok(parsed) = parse_str(&format!("p #{name}\n{{}}")) else {
        return false;
    };
    let [Markup::Element(element)] = parsed.template.markups.markups.as_slice() else {
        return false;
    };
    let [
        Attribute::Id {
            id: ElementId::Value(IdRefValue::Name(name)),
            ..
        },
    ] = element.attrs.as_slice()
    else {
        return false;
    };
    parsed.diagnostics.is_empty()
        && check(&parsed.template, &CheckOptions::default()).is_empty()
        && name.has_holes()
        && name.name.iter().all(|fragment| match fragment {
            IdFragment::Name(HtmlNameFragment::Empty) => false,
            IdFragment::Name(fragment) => names::lexes_in_a_name(&fragment.to_string()),
            IdFragment::Hole(_) => true,
        })
}

/// Whether an `id=(..)` or `class=(..)` (`kind`) at `start` can be written as a literal in
/// place: no named attribute stands before it, and the element has no other id or class of
/// this kind, with which the literal would merge.
fn is_only_name(element: &Element, kind: Kind, start: usize) -> bool {
    element.attrs.iter().all(|attr| match attr {
        Attribute::Named { name, .. } => {
            let at = range_of(attr).start;
            at == start || (at > start && !name.to_string().eq_ignore_ascii_case(kind.word()))
        }
        Attribute::Class { .. } => kind != Kind::Class,
        Attribute::Id { .. } => kind != Kind::Id,
    })
}

/// A name without whitespace and comments: names are the same id when their tokens are.
fn without_trivia(name: &str) -> String {
    let tokens = name.parse::<TokenStream>();
    let mut text = tokens.map_or_else(|_| name.to_owned(), |tokens| tokens.to_string());
    text.retain(|c| !c.is_whitespace());
    text
}

/// Source text on one line, for a message.
fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}
