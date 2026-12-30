//! The semantic pass: Locksley's rules for classes, ids, id-reference attributes and,
//! with [`CheckOptions::datastar`], Datastar attributes.
//!
//! It is separate from the parser so the formatter can parse (and format) templates that
//! would not compile. The macros call [`check`] after
//! [`parse_tokens`](crate::parse_tokens) and emit its diagnostics like parse errors. The
//! rules are described in
//! <https://balduinlandolt.github.io/locksley/reference/classes-and-ids.html> and
//! <https://balduinlandolt.github.io/locksley/reference/datastar.html>; the Datastar
//! rules are in the `table` submodule, the naming rule in [`names`], the `js!` rules in
//! [`js::check`].
//!
//! The parser accepts classes and ids in any order (so the formatter keeps the author's),
//! and codegen writes the classes, the id, then the named attributes whatever the source
//! order, so the expansion stays complete when this pass reports misplaced items.

use proc_macro2::Span;
use quote::ToTokens;
use syn::{Expr, ExprPath, Lit, LitStr, MacroDelimiter};

mod table;

use crate::{
    ast::{
        Attribute, AttributeType, Block, ControlFlow, ControlFlowKind, Element, ElementBody,
        ElementId, HtmlLit, HtmlName, HtmlNameFragment, HtmlNameOrMarkup, IdFragment, IdHole,
        IdName, IdRefItem, IdRefValue, IfExpr, IfOrBlock, Markup, Markups, NoElement, Rust,
        Template,
    },
    datastar::{self, DATASTAR, ValueKind},
    diagnostic::Diagnostic,
    js::{self, JsMode},
    names::{self, FamilyProblem, NameKind, RawTextElement, TextContext, ValueRule},
    url,
    walk::{Walk, span_range},
};

pub(crate) use table::lexes_bare;

/// Which optional rule sets the check applies. The default has all of them off.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CheckOptions {
    /// Check `data-*` attributes against Datastar 1.0.5 ([`DATASTAR`]). The macros set it
    /// from the `datastar` feature; tools choose it themselves.
    pub datastar: bool,
}

/// Checks a parsed template and returns the errors found.
pub fn check(template: &Template, options: &CheckOptions) -> Vec<Diagnostic> {
    let mut checker = Checker {
        diagnostics: Vec::new(),
        options: *options,
        context: TextContext::default(),
        animated: None,
    };
    checker.markups(&template.markups);
    checker.diagnostics
}

/// Class or id position.
#[derive(Clone, Copy)]
enum Kind {
    Class,
    Id,
}

impl Kind {
    fn word(self) -> &'static str {
        match self {
            Self::Class => "class",
            Self::Id => "id",
        }
    }

    fn sigil(self) -> &'static str {
        match self {
            Self::Class => ".",
            Self::Id => "#",
        }
    }
}

struct Checker {
    diagnostics: Vec<Diagnostic>,
    options: CheckOptions,
    /// Where the markup being checked is.
    context: TextContext,
    /// The restricted target of the animation element whose attributes are being checked.
    animated: Option<AnimationTarget>,
}

/// What a literal directly inside `script` or `style` must not contain: the text, whether
/// only `script` forbids it, and an escape of it in JavaScript (for the end tags also CSS).
// KEEP IN SYNC with `write_code` in `locksley/src/raw_text.rs`, which rewrites these in
// `Trusted`, except `<!--`: without a `<script` it hides nothing.
pub(crate) const RAW_TEXT_TAGS: &[(&str, bool, &str)] = &[
    ("</script", false, r"<\/script"),
    ("</style", false, r"<\/style"),
    ("</noscript", false, r"<\/noscript"),
    ("<!--", true, r"<\u0021--"),
    ("<script", true, r"<\u0073cript"),
];

/// The first and last span of `node` (which is cloned, the walk needs `&mut`).
fn range<T: Walk + Clone>(node: &T) -> Option<(Span, Span)> {
    span_range(&mut node.clone())
}

/// A diagnostic covering `range`.
fn on_range(range: Option<(Span, Span)>, message: impl Into<String>) -> Option<Diagnostic> {
    range.map(|(start, end)| Diagnostic::spanning(start, end, message))
}

/// A diagnostic covering all tokens of `node`.
fn on<T: Walk + Clone>(node: &T, message: impl Into<String>) -> Option<Diagnostic> {
    on_range(range(node), message)
}

/// The id-reference attributes, both groups, for messages.
fn id_ref_groups() -> String {
    format!(
        "one id: {}; one or more ids: {}",
        names::SINGLE_ID_REF_ATTRIBUTES.join(", "),
        names::ID_LIST_ATTRIBUTES.join(", ")
    )
}

/// The source text of a Rust fragment (its tokens in macro mode).
fn rust_text(expr: &Rust<Expr>) -> String {
    expr.text
        .clone()
        .unwrap_or_else(|| expr.node.to_token_stream().to_string())
}

/// An id name as it would be written after `#`: `#name`, `# "name"` or `#name-(expr)`.
fn id_name_text(name: &IdName) -> String {
    match name.plain() {
        Some(plain) => match names::classify(&plain) {
            NameKind::Quoted => names::quoted("#", &plain.to_string()),
            _ => format!("#{name}"),
        },
        None => format!("#{name}"),
    }
}

/// An id-reference item as it would be written: `#name`, `# "name"` or `#(expr)`.
fn item_text(item: &IdRefItem) -> String {
    match &item.value {
        IdRefValue::Name(name) => id_name_text(name),
        IdRefValue::Splice { expr, .. } => format!("#({})", rust_text(expr)),
    }
}

/// `` `a` ``, `` `a` and `b` ``, `` `a`, `b` and `c` ``.
fn code_list(items: &[String]) -> String {
    let quoted: Vec<String> = items.iter().map(|item| format!("`{item}`")).collect();
    and_list(&quoted)
}

/// `a`, `a and b`, `a, b and c`.
fn and_list(items: &[String]) -> String {
    match items {
        [] => String::new(),
        [one] => one.clone(),
        [init @ .., last] => format!("{} and {last}", init.join(", ")),
    }
}

/// The longest Rust expression or string value printed in an ordering help; longer ones
/// (and expressions with spaces) print as `..`. The help is about the order, not the
/// values.
const SHORT: usize = 24;

/// A Rust expression for an ordering help: as written if short, else `..`.
fn short_rust(expr: &Rust<Expr>) -> String {
    short_text(rust_text(expr))
}

/// Text for a help: as written if short and without spaces, else `..`.
fn short_text(text: String) -> String {
    if text.chars().count() > SHORT || text.contains(char::is_whitespace) {
        "..".to_owned()
    } else {
        text
    }
}

/// A name as written, quoted fragments quoted (`data-x`, `"data-theme"`).
fn name_text(name: &HtmlName) -> String {
    let mut text = String::new();
    for pair in name.name.pairs() {
        match pair.value() {
            HtmlNameFragment::LitStr(lit) => {
                text.push_str(&lit.token.to_token_stream().to_string());
            }
            fragment => text.push_str(&fragment.to_string()),
        }
        if let Some(punct) = pair.punct() {
            text.push_str(&punct.to_string());
        }
    }
    text
}

/// A class or id name after its sigil: `.name`, `."x"`, `# "x"`, `.(x)`.
fn sigil_name_text(sigil: &str, name: &HtmlNameOrMarkup) -> String {
    match name {
        HtmlNameOrMarkup::HtmlName(name) => match names::classify(name) {
            NameKind::Quoted => names::quoted(sigil, &name.to_string()),
            _ => format!("{sigil}{}", name_text(name)),
        },
        HtmlNameOrMarkup::Markup(markup) => format!("{sigil}{}", markup_text(markup)),
    }
}

/// An element's id after its `#`, for an ordering help: `#name`, `#(x)`, `#{ .. }`.
fn element_id_text(id: &ElementId) -> String {
    match id {
        ElementId::Value(IdRefValue::Name(name)) => id_name_text(name),
        ElementId::Value(IdRefValue::Splice { expr, .. }) => {
            format!("#({})", short_rust(expr))
        }
        ElementId::Markup(markup) => format!("#{}", markup_text(markup)),
    }
}

/// A value in attribute position, for an ordering help.
fn markup_text(markup: &Markup<NoElement>) -> String {
    match markup {
        Markup::Block(_) => "{ .. }".to_owned(),
        Markup::Lit(HtmlLit { lit }) => match &lit.node {
            Lit::Str(string) if string.value().chars().count() > SHORT => "\"..\"".to_owned(),
            token => token.to_token_stream().to_string(),
        },
        Markup::Splice { expr, .. } => format!("({})", short_rust(expr)),
        Markup::ControlFlow(_) => "@..".to_owned(),
        Markup::Element(element) => match *element {},
        Markup::Semi(_) | Markup::Error(_) | Markup::StrayKeyword { .. } => "..".to_owned(),
    }
}

/// An attribute as written, values elided where long: `.lead`, `.open[..]`, `#(id)`,
/// `title="x"`, `aria-labelledby=(#a #b)`.
fn attr_text(attr: &Attribute) -> String {
    match attr {
        Attribute::Class { name, toggler, .. } => {
            let mut text = sigil_name_text(".", name);
            if let Some(toggler) = toggler {
                text.push_str(&format!("[{}]", short_rust(&toggler.cond)));
            }
            text
        }
        Attribute::Id { id, .. } => element_id_text(id),
        Attribute::Named {
            name,
            question,
            attr_type,
        } => {
            let mut text = name_text(name);
            if question.is_some() {
                text.push('?');
            }
            match attr_type {
                AttributeType::Normal { value, .. } => {
                    text.push('=');
                    text.push_str(&markup_text(value));
                }
                AttributeType::Optional { toggler, .. } => {
                    text.push_str(&format!("=[{}]", short_rust(&toggler.cond)));
                }
                AttributeType::Empty(toggler) => {
                    if let Some(toggler) = toggler {
                        text.push_str(&format!("[{}]", short_rust(&toggler.cond)));
                    }
                }
                AttributeType::IdRef { item, .. } => {
                    text.push('=');
                    match &item.value {
                        // `attr=#(x)` is an error; its accepted form is `attr=(x)`.
                        IdRefValue::Splice { expr, .. } => {
                            text.push_str(&format!("({})", short_rust(expr)));
                        }
                        IdRefValue::Name(_) => text.push_str(&item_text(item)),
                    }
                }
                AttributeType::IdRefList { items, .. } => {
                    let items: Vec<String> = items.iter().map(item_text).collect();
                    text.push_str(&format!("=({})", items.join(" ")));
                }
                AttributeType::Js { .. } => text.push_str("=js!{ .. }"),
                AttributeType::Signal { name, .. } => {
                    text.push_str(&format!("=${}", name.token));
                }
            }
            text
        }
    }
}

/// The element's head in the decided order (name, ids and classes, named attributes,
/// each group in source order) and its body abbreviated: `p #intro .lead title="x" {}`,
/// `input .wide type="text";`, `p .a title="x" { .. }`.
fn reordered_text(element: &Element) -> String {
    let named = |attr: &&Attribute| matches!(attr, Attribute::Named { .. });
    let mut parts: Vec<String> = element.name.iter().map(name_text).collect();
    parts.extend(
        element
            .attrs
            .iter()
            .filter(|attr| !named(attr))
            .map(attr_text),
    );
    parts.extend(element.attrs.iter().filter(named).map(attr_text));
    let mut text = parts.join(" ");
    match &element.body {
        ElementBody::Void(_) | ElementBody::VoidSlash(_) => text.push(';'),
        ElementBody::Block(block) if block.markups.markups.is_empty() => text.push_str(" {}"),
        ElementBody::Block(_) => text.push_str(" { .. }"),
    }
    text
}

/// A probably forgotten id-list bracket (`aria-labelledby=#a #b`).
struct ForgottenList<'a> {
    /// The attribute name as written.
    attr: String,
    /// The attribute's single id.
    item: &'a IdRefItem,
    /// The ids directly after it (never empty).
    run: Vec<&'a Attribute>,
}

/// If `first` (the first misplaced item of `attrs`) is an id directly after a
/// list-valued id-reference attribute (unquoted name) whose value is one id, that
/// attribute and the run of ids after it (literal, quoted or spliced; anything else ends
/// the run). `None` when the list would repeat a name (`aria-labelledby=#a #a`): its help
/// would be another error.
fn forgotten_list<'a>(attrs: &'a [Attribute], first: &Attribute) -> Option<ForgottenList<'a>> {
    let index = attrs.iter().position(|attr| std::ptr::eq(attr, first))?;
    let Attribute::Named {
        name,
        attr_type: AttributeType::IdRef { item, .. },
        ..
    } = &attrs[index.checked_sub(1)?]
    else {
        return None;
    };
    let text = name.to_string();
    if names::has_quoted_fragment(name) || !names::is_id_list_attribute(&text) {
        return None;
    }
    let run: Vec<&Attribute> = attrs[index..]
        .iter()
        .take_while(|attr| {
            matches!(
                attr,
                Attribute::Id {
                    id: ElementId::Value(_),
                    ..
                }
            )
        })
        .collect();
    if run.is_empty() {
        return None;
    }
    // Literal names in the list it would make, each once.
    let mut seen: Vec<String> = Vec::new();
    let item_name = match &item.value {
        IdRefValue::Name(name) => Some(name),
        IdRefValue::Splice { .. } => None,
    };
    let run_names = run.iter().filter_map(|attr| match attr {
        Attribute::Id {
            id: ElementId::Value(IdRefValue::Name(name)),
            ..
        } => Some(name),
        _ => None,
    });
    for name in item_name.into_iter().chain(run_names) {
        let key = name.to_string();
        if seen.contains(&key) {
            return None;
        }
        seen.push(key);
    }
    Some(ForgottenList {
        attr: text,
        item,
        run,
    })
}

/// An id as written in a list of ids: like [`attr_text`], but a splice is not elided
/// (the list help is a fix to copy).
fn list_id_text(attr: &Attribute) -> String {
    match attr {
        Attribute::Id {
            id: ElementId::Value(IdRefValue::Splice { expr, .. }),
            ..
        } => format!("#({})", rust_text(expr)),
        attr => attr_text(attr),
    }
}

/// The form of a value that is not a single literal: `(..)`, `[..]` or `{ .. }`. `None` for
/// a literal, no value and the typed values.
fn value_form(attr_type: &AttributeType) -> Option<&'static str> {
    match attr_type {
        AttributeType::Normal { value, .. } => match value {
            Markup::Lit(_) => None,
            Markup::Splice { .. } => Some("(..)"),
            _ => Some("{ .. }"),
        },
        AttributeType::Optional { .. } => Some("[..]"),
        _ => None,
    }
}

/// The value's compile-time text: a literal, or a block of only literals.
fn literal_value(attr_type: &AttributeType) -> Option<String> {
    match attr_type {
        AttributeType::Normal { value, .. } => url::literal_text(value),
        _ => None,
    }
}

/// What to write instead of a computed value of the event handler attribute `text`.
pub(crate) fn event_handler_help(text: &str) -> String {
    let event = names::handler_event(text).unwrap_or_default();
    format!(
        "write `data-on:{event}=js!{{ .. }}`; code that does not fit `js!` goes in a JS action \
         file"
    )
}

/// The attribute an animation element animates, where its values are restricted.
enum AnimationTarget {
    /// A URL attribute.
    Url(String),
    /// Not known at compile time, with the reason.
    Unknown(&'static str),
    /// Chosen in the browser by a `data-attr:attributename` key.
    ClientSet,
}

impl AnimationTarget {
    /// What to write instead of a computed value. `attribute` is the value attribute that
    /// takes the place of a `data-attr:` key.
    fn help(&self, attribute: Option<&str>) -> String {
        let literal = "write `attributeName` as a literal, such as `attributeName=\"opacity\"`; \
                       use `@match` to choose between elements";
        match self {
            Self::Url(url) => {
                let place = attribute.map_or_else(String::new, |name| format!(" in `{name}`"));
                format!(
                    "write the URL as a literal{place}, or set `{url}=(url)` on the animated \
                     element, where its scheme is checked (with `strict-values`, `{url}` takes \
                     only a literal or a typed route)"
                )
            }
            Self::Unknown(_) => literal.to_owned(),
            Self::ClientSet => format!("remove `data-attr:attributename` and {literal}"),
        }
    }
}

/// The help that names the unchecked form of an animation value attribute.
fn trusted_value_help(written: &str, form: &str) -> String {
    format!("a value you trust: quote the name, `\"{written}\"={form}` (unchecked)")
}

/// The restricted target that the value of `attributeName` names, if any. ASCII whitespace
/// around the name does not hide a URL attribute.
fn animation_target(attr_type: &AttributeType) -> Option<AnimationTarget> {
    match literal_value(attr_type) {
        Some(value) => {
            let name = value.trim_ascii();
            names::is_url_attribute(name).then(|| AnimationTarget::Url(name.to_owned()))
        }
        None => (value_form(attr_type).is_some()
            || matches!(
                attr_type,
                AttributeType::Js { .. } | AttributeType::Signal { .. }
            ))
        .then_some(AnimationTarget::Unknown("`attributeName` is not a literal")),
    }
}

/// Whether a value is an id reference: `=#x` or `=(#a #b)`.
fn is_id_ref_value(attr_type: &AttributeType) -> bool {
    matches!(
        attr_type,
        AttributeType::IdRef { .. } | AttributeType::IdRefList { .. }
    )
}

/// The help on a spliced id written as a single item (`attr=#(x)`, `attr=(#(x))`).
const SPLICE_ITEM_HELP: &str =
    "`#(expr)` is for splices inside a list of ids: `aria-labelledby=(#title #(extra))`";

/// If `expr` is a plain path ending in `module::NAME` (`class::X`, `crate::id::X`) whose
/// `NAME` is the constant of a checked name, returns the path as written and the name.
pub(crate) fn constant_path(expr: &Expr, module: &str) -> Option<(String, String)> {
    let Expr::Path(ExprPath {
        qself: None, path, ..
    }) = expr
    else {
        return None;
    };
    let segments: Vec<_> = path.segments.iter().collect();
    let [.., parent, last] = segments.as_slice() else {
        return None;
    };
    if parent.ident != module || !parent.arguments.is_none() || !last.arguments.is_none() {
        return None;
    }
    let name = names::name_of_const(&last.ident.to_string())?;
    let mut text = String::new();
    if path.leading_colon.is_some() {
        text.push_str("::");
    }
    let idents: Vec<String> = segments.iter().map(|s| s.ident.to_string()).collect();
    text.push_str(&idents.join("::"));
    Some((text, name))
}

/// An id spliced where its literal form exists: a constant of a declared id
/// (`id::PAGE_TITLE`) or a call of a family function (`id::task__(x)`, `id!{task-(x)}`).
struct IdLiteral {
    /// The name after `#`: `page-title`, `task-(x)`.
    name: String,
    /// The expression as written: `id::PAGE_TITLE`, `id::task__(x)`, `id!{task-(x)}`.
    written: String,
    /// A family, not a fixed id.
    family: bool,
}

/// The literal form of a spliced id expression, if it has one.
fn id_literal(expr: &Expr) -> Option<IdLiteral> {
    if let Some((path, name)) = constant_path(expr, "id") {
        return Some(IdLiteral {
            name,
            written: path,
            family: false,
        });
    }
    family_call(expr).or_else(|| family_macro(expr))
}

/// `id::task__(x)`: a call of the function of a family, with one argument per hole.
fn family_call(expr: &Expr) -> Option<IdLiteral> {
    let Expr::Call(call) = expr else {
        return None;
    };
    let Expr::Path(ExprPath {
        qself: None, path, ..
    }) = &*call.func
    else {
        return None;
    };
    let segments: Vec<_> = path.segments.iter().collect();
    let [.., parent, last] = segments.as_slice() else {
        return None;
    };
    if parent.ident != "id" || !parent.arguments.is_none() || !last.arguments.is_none() {
        return None;
    }
    let shape = names::segments_of_fn(&last.ident.to_string())?;
    if names::hole_count(&shape) != call.args.len() {
        return None;
    }
    let args: Vec<String> = call
        .args
        .iter()
        .map(|arg| short_text(arg.to_token_stream().to_string()))
        .collect();
    let mut written = String::new();
    if path.leading_colon.is_some() {
        written.push_str("::");
    }
    let idents: Vec<String> = segments.iter().map(|s| s.ident.to_string()).collect();
    written.push_str(&idents.join("::"));
    written.push_str(&format!("({})", args.join(", ")));
    Some(IdLiteral {
        name: names::family_shape(&shape, &args),
        written,
        family: true,
    })
}

/// `id!{task-(x)}`: the macro form of a family.
fn family_macro(expr: &Expr) -> Option<IdLiteral> {
    let Expr::Macro(mac) = expr else {
        return None;
    };
    let last = mac.mac.path.segments.last()?;
    if last.ident != "id" {
        return None;
    }
    let (name, diagnostics) = crate::parse_id_name(mac.mac.tokens.clone());
    let name = name?;
    if !diagnostics.is_empty() || !name.has_holes() {
        return None;
    }
    let text = family_text(&name, "()");
    // The delimiter the author used.
    let (open, close) = match mac.mac.delimiter {
        MacroDelimiter::Paren(_) => ('(', ')'),
        MacroDelimiter::Bracket(_) => ('[', ']'),
        MacroDelimiter::Brace(_) => ('{', '}'),
    };
    Some(IdLiteral {
        written: format!("id!{open}{text}{close}"),
        name: text,
        family: true,
    })
}

/// A hole for a help: its expression as written if short, else `(..)`; an empty hole is
/// `empty`.
fn hole_text(hole: &IdHole, empty: &str) -> String {
    match &hole.expr {
        Some(expr) => format!("({})", short_rust(expr)),
        None => empty.to_owned(),
    }
}

/// A family name as written, for a help: the holes shortened, an empty hole as `empty`.
fn family_text(name: &IdName, empty: &str) -> String {
    let mut text = String::new();
    for pair in name.name.pairs() {
        match pair.value() {
            IdFragment::Name(fragment) => text.push_str(&fragment.to_string()),
            IdFragment::Hole(hole) => text.push_str(&hole_text(hole, empty)),
        }
        if let Some(punct) = pair.punct() {
            text.push_str(&punct.to_string());
        }
    }
    text
}

/// The family name repaired as far as it goes: lower case, `_` and `:` as `-`, empty parts
/// dropped, quotes removed. `None` when that is no valid shape (so no fix is suggested).
fn family_repaired(name: &IdName) -> Option<String> {
    let mut parts: Vec<String> = Vec::new();
    for fragment in &name.name {
        match fragment {
            IdFragment::Hole(hole) => parts.push(hole_text(hole, "(id)")),
            IdFragment::Name(HtmlNameFragment::Empty) => {}
            IdFragment::Name(fragment) => parts.push(
                fragment
                    .to_string()
                    .to_ascii_lowercase()
                    .replace(['_', ':'], "-"),
            ),
        }
    }
    let literal_ok = |part: &String, first: bool| {
        part.starts_with('(')
            || part
                .split('-')
                .enumerate()
                .all(|(index, piece)| names::is_segment(piece, first && index == 0))
    };
    let valid = parts.first().is_some_and(|part| !part.starts_with('('))
        && parts
            .iter()
            .enumerate()
            .all(|(index, part)| literal_ok(part, index == 0))
        && parts.iter().any(|part| part.starts_with('('));
    valid.then(|| parts.join("-"))
}

/// The family name as a quoted id without holes would be written, a hole as `1`.
/// The text of a hole that holds an integer or string literal, else `1`.
fn hole_literal(hole: &IdHole) -> String {
    match hole.expr.as_ref().map(|expr| &expr.node) {
        Some(Expr::Lit(lit)) => match &lit.lit {
            Lit::Int(int) => int.base10_digits().to_owned(),
            Lit::Str(string) if !string.value().contains(char::is_whitespace) => string.value(),
            _ => "1".to_owned(),
        },
        _ => "1".to_owned(),
    }
}

fn family_quoted_example(name: &IdName) -> String {
    let parts: Vec<String> = name
        .name
        .iter()
        .filter_map(|fragment| match fragment {
            IdFragment::Name(HtmlNameFragment::Empty) => None,
            IdFragment::Name(fragment) => Some(fragment.to_string()),
            IdFragment::Hole(hole) => Some(hole_literal(hole)),
        })
        .collect();
    parts.join("-")
}

/// How an id family is written where it was found, for the help that shows a fix.
#[derive(Clone, Copy)]
pub(crate) enum Form<'a> {
    /// After a prefix: `#`, `for=#`.
    Prefix(&'a str),
    /// As `id!{..}`.
    Macro,
}

impl Form<'_> {
    /// The shape as written in this form.
    fn show(self, shape: &str) -> String {
        match self {
            Self::Prefix(prefix) => format!("{prefix}{shape}"),
            Self::Macro => format!("id!{{{shape}}}"),
        }
    }

    /// The prefix of a quoted id in this place.
    fn sigil<'p>(self) -> &'p str
    where
        Self: 'p,
    {
        match self {
            Self::Prefix(prefix) => prefix,
            Self::Macro => "#",
        }
    }
}

/// Checks the id family written in `id!{..}`: the rules of a family name in a template,
/// and a name without a hole is an error (a fixed id is the constant `id::NAME`).
pub fn check_id_macro(name: &IdName) -> Vec<Diagnostic> {
    let mut checker = Checker {
        diagnostics: Vec::new(),
        options: CheckOptions::default(),
        context: TextContext::default(),
        animated: None,
    };
    match name.plain() {
        Some(plain) => {
            let text = plain.to_string();
            let help = match names::const_name(&text) {
                Some(constant) => format!("write `id::{constant}` for the fixed id `{text}`"),
                None => "write a fixed id as its constant `id::NAME` (declared with \
                         `locksley::ids!`), or `Id::new(..)` for an id built from data"
                    .to_owned(),
            };
            let diagnostic = on(
                name,
                format!("`id!` takes an id family, but `{text}` has no hole"),
            )
            .map(|diagnostic| {
                diagnostic
                    .help(help)
                    .help("a family has a hole for each computed part: `id!{task-(id)}`")
            });
            checker.push(diagnostic);
        }
        None => checker.push(family_diagnostic(name, Form::Macro)),
    }
    checker.diagnostics
}

/// What the suffix of a string literal is when it was meant as a separate word, for the
/// help of [`string_suffix`]: only what compiles after a space.
#[derive(Clone, Copy)]
pub(crate) enum SuffixWord {
    /// An attribute.
    Attribute,
    /// The start of an attribute: `=`, `-` or what else continues it follows the literal, so
    /// removing the word would leave that behind.
    AttributeStart,
    /// An element.
    Element,
    /// Nothing: a word there is an error too.
    Nothing,
}

/// A string literal with a suffix as Rust source: `("\"a\"b", "\"a\"", "b")`. `None`
/// without a suffix.
fn split_suffix(lit: &LitStr) -> Option<(String, String, &str)> {
    let suffix = lit.suffix();
    if suffix.is_empty() {
        return None;
    }
    let literal = lit.to_token_stream().to_string();
    let quoted = literal.strip_suffix(suffix).unwrap_or(&literal).to_owned();
    Some((literal, quoted, suffix))
}

/// The error on a string literal with a suffix: Rust lexes `"a"b` as one literal, and `b`
/// would be lost.
pub(crate) fn string_suffix(lit: &LitStr, word: SuffixWord) -> Option<Diagnostic> {
    let (_, quoted, suffix) = split_suffix(lit)?;
    let quoted = if quoted.chars().count() > SHORT || quoted.contains('\n') {
        "\"..\"".to_owned()
    } else {
        quoted
    };
    let diagnostic = Diagnostic::new(
        lit.span(),
        format!(
            "a string literal takes no suffix: Rust reads `{quoted}{suffix}` as one string literal"
        ),
    );
    let space = |diagnostic: Diagnostic, word: &str| {
        diagnostic.help(format!(
            "if `{suffix}` is an {word} of its own, write a space before it: `{quoted} {suffix}`"
        ))
    };
    if let SuffixWord::AttributeStart = word {
        return Some(space(diagnostic, "attribute"));
    }
    let diagnostic = diagnostic.help(format!("remove `{suffix}`"));
    let word = match word {
        // `id`, `class` and the id references need a value.
        SuffixWord::Attribute
            if names::is_id_ref_attribute(suffix)
                || ["id", "class"]
                    .iter()
                    .any(|name| suffix.eq_ignore_ascii_case(name)) =>
        {
            return Some(diagnostic);
        }
        SuffixWord::Attribute => "attribute",
        // Rust keywords need an `@`, and `script;` and `style;` have no end tag.
        SuffixWord::Element
            if [
                "if", "else", "for", "while", "match", "let", "script", "style",
            ]
            .contains(&suffix) =>
        {
            return Some(diagnostic);
        }
        SuffixWord::Element => "element",
        SuffixWord::AttributeStart | SuffixWord::Nothing => return Some(diagnostic),
    };
    Some(space(diagnostic, word))
}

/// Checks a string literal in the input of a macro outside templates (the path of
/// `js_stubs!`): it takes no suffix.
pub fn check_string(lit: &LitStr) -> Option<Diagnostic> {
    string_suffix(lit, SuffixWord::Nothing)
}

/// [`string_suffix`] for the first quoted fragment of a name that has a suffix.
pub(crate) fn name_suffix(name: &HtmlName, word: SuffixWord) -> Option<Diagnostic> {
    name.name.iter().find_map(|fragment| match fragment {
        HtmlNameFragment::LitStr(lit) => string_suffix(&lit.token, word),
        _ => None,
    })
}

/// What stands for an element in a [`Markup`]: an [`Element`], or [`NoElement`] in
/// attribute values.
trait CheckElement: Sized {
    fn check(&self, checker: &mut Checker);

    /// Whether `next` completes an element whose name stands directly before it:
    /// `{ .. }`, `;` or `.class { .. }`.
    fn completes_element(next: &Markup<Self>) -> bool;
}

impl CheckElement for Element {
    fn check(&self, checker: &mut Checker) {
        checker.element(self);
    }

    fn completes_element(next: &Markup<Self>) -> bool {
        match next {
            Markup::Block(_) | Markup::Semi(_) => true,
            Markup::Element(element) => element.name.is_none(),
            _ => false,
        }
    }
}

impl CheckElement for NoElement {
    fn check(&self, _: &mut Checker) {
        match *self {}
    }

    fn completes_element(_: &Markup<Self>) -> bool {
        false
    }
}

impl Checker {
    fn push(&mut self, diagnostic: Option<Diagnostic>) {
        self.diagnostics.extend(diagnostic);
    }

    fn markups<E: CheckElement>(&mut self, markups: &Markups<E>) {
        for (index, markup) in markups.markups.iter().enumerate() {
            let next = markups.markups.get(index + 1);
            let word = if next.is_some_and(E::completes_element) {
                SuffixWord::Element
            } else {
                SuffixWord::Nothing
            };
            self.markup(markup, word);
        }
    }

    fn block<E: CheckElement>(&mut self, block: &Block<E>) {
        self.markups(&block.markups);
    }

    /// `word`: what a suffix is when `markup` is a string.
    fn markup<E: CheckElement>(&mut self, markup: &Markup<E>, word: SuffixWord) {
        match markup {
            Markup::Block(block) => self.block(block),
            Markup::Element(element) => element.check(self),
            Markup::ControlFlow(control_flow) => self.control_flow(control_flow),
            Markup::StrayKeyword { markup, .. } => self.markup(markup, word),
            Markup::Lit(lit) => {
                if let Lit::Str(string) = &lit.lit.node {
                    self.push(string_suffix(string, word));
                }
                self.raw_text_literal(lit);
            }
            Markup::Splice { .. } | Markup::Semi(_) | Markup::Error(_) => {}
        }
    }

    /// The markup of an attribute: a value, `.{ .. }` or `#{ .. }`. It is HTML text also on
    /// an element in `script` or `style`.
    fn attribute_markup(&mut self, markup: &Markup<NoElement>) {
        let outer = std::mem::take(&mut self.context);
        self.markup(markup, SuffixWord::Attribute);
        self.context = outer;
    }

    /// A literal directly inside `script` or `style` is written as it is, so it must not end
    /// the element or hide its end tag. In foreign content it is escaped.
    fn raw_text_literal(&mut self, lit: &HtmlLit) {
        let Some(element) = self.context.raw_text else {
            return;
        };
        if self.context.foreign {
            return;
        }
        let text = lit.value().to_ascii_lowercase();
        let script = element == RawTextElement::Script;
        let Some((tag, only_script, escaped)) = RAW_TEXT_TAGS
            .iter()
            .find(|(tag, only_script, _)| (script || !only_script) && text.contains(tag))
        else {
            return;
        };
        let (message, languages) = if *only_script {
            (
                format!("`{tag}` in a `script` can hide its end tag"),
                "JavaScript or JSON",
            )
        } else {
            (
                format!("`{tag}` can end the element"),
                "JavaScript, JSON or CSS",
            )
        };
        self.diagnostics
            .push(Diagnostic::new(lit.lit.node.span(), message).help(format!(
                "in a {languages} string write `{escaped}` (`{}` in a plain Rust string)",
                escaped.replace('\\', r"\\")
            )));
    }

    fn control_flow<E: CheckElement>(&mut self, control_flow: &ControlFlow<E>) {
        match &control_flow.kind {
            ControlFlowKind::Let(_) => {}
            ControlFlowKind::If(if_expr) => self.if_expr(if_expr),
            ControlFlowKind::For(for_expr) => self.block(&for_expr.body),
            ControlFlowKind::While(while_expr) => self.block(&while_expr.body),
            ControlFlowKind::Match(match_expr) => {
                for arm in &match_expr.arms {
                    // An arm is one markup.
                    self.markup(&arm.body, SuffixWord::Nothing);
                }
            }
        }
    }

    fn if_expr<E: CheckElement>(&mut self, if_expr: &IfExpr<E>) {
        self.block(&if_expr.then_branch);
        if let Some((_, _, branch)) = &if_expr.else_branch {
            match &**branch {
                IfOrBlock::If(if_expr) => self.if_expr(if_expr),
                IfOrBlock::Block(block) => self.block(block),
            }
        }
    }

    fn element(&mut self, element: &Element) {
        // An attribute before a class or an id is an error.
        let last = element
            .attrs
            .iter()
            .rposition(|attr| !matches!(attr, Attribute::Named { .. }));
        let word = |index: Option<usize>| {
            if last > index {
                SuffixWord::Nothing
            } else {
                SuffixWord::Attribute
            }
        };
        if let Some(name) = &element.name {
            self.push(name_suffix(name, word(None)));
        }
        self.animated = self.restricted_animation(element);
        for (index, attr) in element.attrs.iter().enumerate() {
            self.attr(attr, word(Some(index)));
        }
        let target = self.animated.take();
        self.order(element);
        if self.options.datastar {
            self.table_nonce(&DATASTAR, element);
        }
        if let Some(target) = target {
            self.animation(element, &target);
        }
        self.unclosed_raw_text(element);
        if let ElementBody::Block(block) = &element.body {
            let name = element.name.as_ref().map(HtmlName::to_string);
            let outer = self.context;
            self.context = outer.inside(name.as_deref().unwrap_or("div"));
            self.block(block);
            self.context = outer;
        }
    }

    /// `script;` and `style;` write no end tag, so the rest of the page would be their text.
    fn unclosed_raw_text(&mut self, element: &Element) {
        let (Some(name), ElementBody::Void(_)) = (&element.name, &element.body) else {
            return;
        };
        let text = name.to_string();
        if names::TextContext::default()
            .inside(&text)
            .raw_text
            .is_none()
        {
            return;
        }
        let message =
            format!("`{text}` with `;` has no end tag: the rest of the page would be in it");
        self.push(on(name, message).map(|diagnostic| {
            diagnostic.help(format!(
                "end it with a block, also an empty one: `{text} {{}}`"
            ))
        }));
    }

    /// An element's `#id` and `.class`es come before its named attributes.
    ///
    /// One error per element, on the first misplaced item, with the reordered element as
    /// the fix. When the first misplaced item is an id directly after a list-valued
    /// id-reference attribute with a single id (`aria-labelledby=#a #b`), the ids were
    /// probably meant as a list (a forgotten bracket): the error then covers the value
    /// and the ids, and the list form comes first in the help (not when the list would
    /// repeat a name). The reordered element is offered only where it is valid: not on
    /// an element with two or more ids, and in the list case only for a run of one id.
    fn order(&mut self, element: &Element) {
        let attrs = &element.attrs;
        let Some(first_named) = attrs
            .iter()
            .position(|attr| matches!(attr, Attribute::Named { .. }))
        else {
            return;
        };
        let misplaced: Vec<&Attribute> = attrs[first_named..]
            .iter()
            .filter(|attr| !matches!(attr, Attribute::Named { .. }))
            .collect();
        let Some(first_misplaced) = misplaced.first() else {
            return;
        };
        let Attribute::Named { name: anchor, .. } = &attrs[first_named] else {
            return;
        };

        let items: Vec<String> = misplaced.iter().map(|attr| attr_text(attr)).collect();
        let verb = if items.len() == 1 { "comes" } else { "come" };
        let message = format!(
            "{} {verb} after the attribute `{}`: an element's `#id` and `.class`es come \
             before its named attributes",
            code_list(&items),
            name_text(anchor)
        );
        let reordered = reordered_text(element);
        // With two or more ids the reordered element would be invalid too (the parser
        // reports the duplicate id).
        let ids = attrs
            .iter()
            .filter(|attr| matches!(attr, Attribute::Id { .. }))
            .count();

        let diagnostic = match forgotten_list(attrs, first_misplaced) {
            Some(list) => {
                let last = list.run.last().copied();
                let whole = range(list.item)
                    .zip(last.and_then(range))
                    .map(|((start, _), (_, end))| (start, end));
                let mut items = vec![item_text(list.item)];
                items.extend(list.run.iter().map(|attr| list_id_text(attr)));
                on_range(whole, message).map(|diagnostic| {
                    let diagnostic = diagnostic.help(format!(
                        "a list of ids is written in parentheses: `{}=({})`",
                        list.attr,
                        items.join(" ")
                    ));
                    match list.run.as_slice() {
                        [id] if ids == 1 => diagnostic.help(format!(
                            "if `{}` is the element's id, write it first: `{reordered}`",
                            attr_text(id)
                        )),
                        _ => diagnostic,
                    }
                })
            }
            None => on(*first_misplaced, message).map(|diagnostic| {
                if ids > 1 {
                    diagnostic
                } else {
                    diagnostic.help(format!("write `{reordered}`"))
                }
            }),
        };
        self.push(diagnostic);
    }

    /// `word`: what the suffix of a string that ends a class or an id is.
    fn attr(&mut self, attr: &Attribute, word: SuffixWord) {
        match attr {
            Attribute::Class { name, .. } => self.class_name(name, word),
            Attribute::Id { id, .. } => self.element_id(id, word),
            Attribute::Named {
                name, attr_type, ..
            } => self.named(attr, name, attr_type),
        }
    }

    fn class_name(&mut self, name: &HtmlNameOrMarkup, word: SuffixWord) {
        let kind = Kind::Class;
        match name {
            HtmlNameOrMarkup::HtmlName(name) => {
                self.literal_name(name, kind, kind.sigil(), word);
            }
            HtmlNameOrMarkup::Markup(markup) => {
                self.attribute_markup(markup);
                if let Markup::Splice { expr, .. } = markup
                    && let Some((path, name)) = constant_path(&expr.node, kind.word())
                {
                    let sigil = kind.sigil();
                    self.constant_splice(
                        range(markup),
                        &format!("{sigil}{name}"),
                        &format!("{sigil}({path})"),
                        false,
                    );
                }
            }
        }
    }

    /// An element's `#id`: a name or family is checked against its declaration's rules,
    /// a splice of a declared id is an error with the literal form as the fix, the block
    /// form `#{ .. }` is not checked (only its string literals for suffixes).
    fn element_id(&mut self, id: &ElementId, word: SuffixWord) {
        match id {
            ElementId::Value(IdRefValue::Name(name)) => {
                self.id_name(name, "#", word);
            }
            ElementId::Value(IdRefValue::Splice { paren, expr }) => {
                if let Some(literal) = id_literal(&expr.node) {
                    self.constant_splice(
                        Some((paren.token.span.open(), paren.token.span.close())),
                        &format!("#{}", literal.name),
                        &format!("#({})", literal.written),
                        literal.family,
                    );
                }
            }
            ElementId::Markup(markup) => self.attribute_markup(markup),
        }
    }

    /// An id name written literally: a fixed id against the naming rule, an id family
    /// against the rules of a shape. `prefix` is what precedes it (`#`, `for=#`),
    /// `word` what a suffix of it is.
    fn id_name(&mut self, name: &IdName, prefix: &str, word: SuffixWord) {
        match name.plain() {
            Some(plain) => self.literal_name(&plain, Kind::Id, prefix, word),
            // The first item of a list starts with `attr=(#`; a fix shows the item.
            None => self.push(family_diagnostic(
                name,
                Form::Prefix(if prefix.ends_with("(#") { "#" } else { prefix }),
            )),
        }
    }
}

/// The error of an id family written in a template, in `js!` or in `id!` (`form`), if it
/// breaks a rule of a shape.
pub(crate) fn family_diagnostic(name: &IdName, form: Form<'_>) -> Option<Diagnostic> {
    let text = family_text(name, "()");
    let example = family_text(name, "(id)");
    let repaired = family_repaired(name);
    match names::family_segments(name) {
        Ok(segments) => {
            let holes = names::hole_count(&segments);
            if holes <= names::MAX_HOLES {
                return None;
            }
            on(
                name,
                format!(
                    "an id family has at most {} holes, `{text}` has {holes}",
                    names::MAX_HOLES
                ),
            )
            .map(|diagnostic| {
                diagnostic.help("for an id with more parts build it with `Id::new(&format!(..))`")
            })
        }
        Err(FamilyProblem::EmptyHole) => {
            let range = name
                .holes()
                .find(|hole| hole.expr.is_none())
                .map(|hole| (hole.paren.token.span.open(), hole.paren.token.span.close()));
            on_range(
                range,
                "a hole holds a value: write an expression in the parentheses",
            )
            .map(|diagnostic| diagnostic.help(format!("write `{}`", form.show(&example))))
        }
        Err(FamilyProblem::Quoted) => {
            on(name, "a quoted id is unchecked and has no holes").map(|diagnostic| {
                let unquoted = match &repaired {
                    Some(fixed) => format!("`{}` ", form.show(fixed)),
                    None => String::new(),
                };
                diagnostic
                    .help(format!(
                        "write the family unquoted, like the id it renders: {unquoted}(declared \
                         with `locksley::ids!`)"
                    ))
                    .help(format!(
                        "or write a quoted id without holes (unchecked): `{}`",
                        names::quoted(form.sigil(), &family_quoted_example(name))
                    ))
            })
        }
        Err(FamilyProblem::Unchecked(_)) => {
            on(name, format!("id family name `{text}` cannot be checked")).map(|diagnostic| {
                let diagnostic = diagnostic.help(names::ID_RULE_HELP);
                match &repaired {
                    Some(fixed) => diagnostic.help(format!("write `{}`", form.show(fixed))),
                    None => diagnostic
                        .help("for an id built from data pass an `Id`: `Id::new(&format!(..))`"),
                }
            })
        }
        Err(FamilyProblem::EmptyPart) => on(
            name,
            format!("id family name `{text}` has an empty part next to `-`"),
        )
        .map(|diagnostic| match &repaired {
            Some(fixed) => diagnostic.help(format!(
                "separate the parts with a single `-`: `{}`",
                form.show(fixed)
            )),
            None => diagnostic.help("separate the parts with a single `-`"),
        }),
    }
}

impl Checker {
    /// A class or id name written literally (also the name of an `attr=#name` value).
    /// `prefix` is what precedes the name: `.`, `#` or `for=#`; `next` what a suffix is.
    fn literal_name(&mut self, name: &HtmlName, kind: Kind, prefix: &str, next: SuffixWord) {
        let word = kind.word();
        match names::classify(name) {
            NameKind::Checked(_) => {}
            NameKind::Quoted => self.push(name_suffix(name, next)),
            NameKind::Uncheckable(text) => {
                let diagnostic =
                    on(name, format!("{word} name `{text}` cannot be checked")).map(|diagnostic| {
                        diagnostic.help(names::RULE_HELP).help(format!(
                            "for a name outside that rule write `{}` (unchecked)",
                            names::quoted(prefix, &text)
                        ))
                    });
                self.push(diagnostic);
            }
            NameKind::Mixed(text) => {
                let diagnostic = on(
                    name,
                    format!("{word} name `{text}` mixes bare and quoted parts or contains `:`"),
                )
                .map(|diagnostic| {
                    diagnostic
                        .help(format!(
                            "quote the whole name: `{}` (unchecked)",
                            names::quoted(prefix, &text)
                        ))
                        .help(names::RULE_HELP)
                });
                self.push(diagnostic);
            }
        }
    }

    /// `.(class::X)`, `#(id::X)`, `for=(id::X)` and the like: the
    /// splice at `range` is written as `written`, its literal form is `literal`.
    fn constant_splice(
        &mut self,
        range: Option<(Span, Span)>,
        literal: &str,
        written: &str,
        family: bool,
    ) {
        let diagnostic = on_range(range, format!("write `{literal}` instead of `{written}`")).map(
            |diagnostic| {
                diagnostic.help(if family {
                    format!(
                        "`{literal}` is checked against the declared family at compile time; \
                         splices are for dynamic values"
                    )
                } else {
                    format!(
                        "`{literal}` is checked against the same constant at compile time; \
                         splices are for dynamic values"
                    )
                })
            },
        );
        self.push(diagnostic);
    }

    /// `attr=js!{ .. }` and `attr=$name`: only on Datastar attributes whose kind takes
    /// them (with the `datastar` option), and the body of a `js!` checked in the mode of
    /// the attribute (statements or one value).
    fn js_value(&mut self, attr: &Attribute, name: &HtmlName, attr_type: &AttributeType) {
        let text = name.to_string();
        let (what, form) = match attr_type {
            AttributeType::Js { .. } => ("`js!{ .. }`", "js!{ .. }".to_owned()),
            AttributeType::Signal { name, .. } => ("a signal", format!("${}", name.token)),
            _ => return,
        };
        let datastar = self.options.datastar && table::belongs_to(&DATASTAR, name);
        if datastar && names::is_unchecked_attribute(name) {
            // The table check reports the quoted part.
            return;
        }
        let kind = datastar
            .then(|| datastar::value_kind(&DATASTAR, &text))
            .flatten();
        let problem = if !self.options.datastar {
            Some((
                format!("{what} values need Locksley's `datastar` feature"),
                vec!["enable the feature `datastar` of `locksley`".to_owned()],
            ))
        } else if !datastar {
            // With its quotes: without them the name can be another error.
            let written = name_text(name);
            let help = if let Some(helps) = self.animated_value_helps(name) {
                helps
            } else if !names::is_unchecked_attribute(name)
                && names::value_rule(&text) == ValueRule::EventHandler
            {
                vec![event_handler_help(&text)]
            } else {
                vec![format!("build the value in Rust: `{written}=(value)`")]
            };
            Some((
                format!("{what} is a value of Datastar attributes, not of `{written}`"),
                help,
            ))
        } else {
            match (attr_type, kind) {
                // An unknown name is reported by the table check.
                (_, None) => None,
                // So is a key that no value makes right.
                _ if datastar::has_unsafe_key(&DATASTAR, &text) => None,
                (AttributeType::Js { .. }, Some(kind)) if !kind.takes_js() => {
                    // With the quotes of a quoted tag: without them the name is an error.
                    let written = name_text(name);
                    let placeholder = kind.placeholder();
                    Some((
                        format!("`{written}` takes `{placeholder}`, not `js!{{ .. }}`"),
                        vec![format!("write `{written}={placeholder}`")],
                    ))
                }
                (AttributeType::Signal { .. }, Some(kind)) if kind != ValueKind::SignalName => {
                    let help = if kind.takes_js() {
                        format!("write the signal in `js!`: `{text}=js!{{ {form} }}`")
                    } else {
                        format!("write `{text}={}`", kind.placeholder())
                    };
                    Some((
                        format!(
                            "`{text}={form}`: only `data-bind`, `data-indicator` and `data-ref` \
                             take a signal name"
                        ),
                        vec![help],
                    ))
                }
                _ => None,
            }
        };
        if let Some((message, helps)) = problem {
            let diagnostic = on(attr, message)
                .map(|diagnostic| helps.into_iter().fold(diagnostic, Diagnostic::help));
            self.push(diagnostic);
            return;
        }
        match attr_type {
            AttributeType::Js { js, .. } => {
                if js.block.stmts.is_empty() {
                    self.diagnostics.push(
                        Diagnostic::spanning(
                            js.brace.token.span.open(),
                            js.brace.token.span.close(),
                            "an empty `js!{}`",
                        )
                        .help(format!("write a value or statements, or drop `{text}`")),
                    );
                    return;
                }
                let mode = match kind {
                    Some(ValueKind::Statement) | None => JsMode::Statements,
                    Some(_) => JsMode::Value,
                };
                self.diagnostics.extend(js::check(&js.block, mode, &text));
            }
            AttributeType::Signal { name, .. } => {
                let signal = name.token.to_string();
                if signal.contains("__") {
                    self.diagnostics.push(
                        Diagnostic::new(
                            name.token.span(),
                            format!("signal names cannot contain `__`: `{signal}`"),
                        )
                        .help("Datastar reads `__` as the start of a modifier"),
                    );
                }
            }
            _ => {}
        }
    }

    fn named(&mut self, attr: &Attribute, name: &HtmlName, attr_type: &AttributeType) {
        // Such a key has to go, so only the animation rule reports it: a help about its
        // value would suggest one that the rule rejects.
        if self.animated.is_some() && self.client_set_value(name).is_some() {
            return;
        }
        if names::has_quoted_fragment(name)
            && let Some(reason) = names::invalid_attribute_name(&name.to_string())
        {
            let diagnostic = on(
                attr,
                format!("`{}` is not an attribute name: {reason}", name_text(name)),
            )
            .map(|diagnostic| {
                diagnostic.help(format!(
                    "{}; write one attribute per name",
                    names::ATTRIBUTE_NAME_RULE
                ))
            });
            self.push(diagnostic);
            return;
        }
        if let Some(tag) = names::quoted_tag(name)
            && !tag.suffix().is_empty()
        {
            self.quoted_tag_suffix(name, tag);
            return;
        }
        if let Some(diagnostic) = name_suffix(name, SuffixWord::Attribute) {
            self.diagnostics.push(diagnostic);
            return;
        }
        if let AttributeType::Normal { value, .. } = attr_type {
            self.attribute_markup(value);
        }
        if matches!(
            attr_type,
            AttributeType::Js { .. } | AttributeType::Signal { .. }
        ) {
            self.js_value(attr, name, attr_type);
            if self.options.datastar && table::belongs_to(&DATASTAR, name) {
                self.table_attribute(&DATASTAR, attr, name, attr_type);
            }
            return;
        }
        if self.options.datastar && table::belongs_to(&DATASTAR, name) {
            self.table_attribute(&DATASTAR, attr, name, attr_type);
        }
        if names::is_unchecked_attribute(name) {
            // A quoted attribute name is the unchecked escape hatch, but an id reference
            // still needs an (unquoted) id-reference attribute.
            if is_id_ref_value(attr_type) {
                self.id_ref_on_other_attribute(attr, &name.to_string(), true);
            }
            return;
        }
        let text = name.to_string();
        let rule = names::value_rule(&text);
        if matches!(rule, ValueRule::IdRef | ValueRule::IdList) {
            self.id_ref_attribute(attr, &text, attr_type);
            return;
        }
        if rule == ValueRule::EventHandler && self.event_handler_value(attr, &text, attr_type) {
            return;
        }
        if rule == ValueRule::Url && self.url_literal(attr, &text, attr_type) {
            return;
        }
        let kind = if text.eq_ignore_ascii_case("id") {
            Some(Kind::Id)
        } else if text.eq_ignore_ascii_case("class") {
            Some(Kind::Class)
        } else {
            None
        };
        if is_id_ref_value(attr_type) {
            if self.options.datastar && table::belongs_to(&DATASTAR, name) {
                let help = table::id_ref_help(&DATASTAR, name);
                self.id_ref_on_other_attribute_with(attr, vec![help]);
            } else if let Some(helps) = self.animated_value_helps(name) {
                self.id_ref_on_other_attribute_with(attr, helps);
            } else {
                self.id_ref_on_other_attribute(attr, &text, false);
            }
        } else if let Some(kind) = kind {
            self.id_or_class_attribute(attr, &text, kind, attr_type);
        }
    }

    /// Reports a quoted tag with a suffix: Rust lexes `"y"__event` as one literal, so a
    /// quoted tag has to end the name.
    fn quoted_tag_suffix(&mut self, name: &HtmlName, tag: &LitStr) {
        let Some((literal, quoted, suffix)) = split_suffix(tag) else {
            return;
        };
        let written = name_text(name);
        let help = match written.split_once(&literal) {
            Some((before, after)) if suffix.starts_with("__") && suffix.len() > 2 => {
                let (head, modifier) = before.split_at(before.rfind("__").unwrap_or(before.len()));
                format!("write the quoted tag last: `{head}{suffix}{after}{modifier}{quoted}`")
            }
            _ => format!("remove `{suffix}`"),
        };
        self.push(Some(
            Diagnostic::new(
                tag.span(),
                format!("a quoted tag ends the name: Rust reads `{literal}` as one string literal"),
            )
            .help(help),
        ));
    }

    /// An event handler attribute takes a string literal or nothing. Reports a splice,
    /// an option or a block value and returns whether it did.
    fn event_handler_value(
        &mut self,
        attr: &Attribute,
        text: &str,
        attr_type: &AttributeType,
    ) -> bool {
        let Some(form) = value_form(attr_type) else {
            return false;
        };
        let diagnostic = on(
            attr,
            format!(
                "event handler attributes take only a literal: `{text}={form}` would run text \
                 as script"
            ),
        )
        .map(|diagnostic| {
            diagnostic.help(event_handler_help(text)).help(format!(
                "a value you trust: quote the name, `\"{text}\"=(..)` (unchecked)"
            ))
        });
        self.push(diagnostic);
        true
    }

    /// The target of an animation element whose value attributes are restricted.
    fn restricted_animation(&self, element: &Element) -> Option<AnimationTarget> {
        if !element
            .name
            .as_ref()
            .is_some_and(|name| names::is_animation_element(&name.to_string()))
        {
            return None;
        }
        let targets = element.attrs.iter().filter_map(|attr| {
            let Attribute::Named {
                name, attr_type, ..
            } = attr
            else {
                return None;
            };
            if name.to_string().eq_ignore_ascii_case("attributeName") {
                animation_target(attr_type)
            } else {
                self.client_set_attribute(name)
                    .filter(|key| key.eq_ignore_ascii_case("attributeName"))
                    .map(|_| AnimationTarget::ClientSet)
            }
        });
        // In any order: a `data-attr:` key has to go whatever `attributeName` holds, and a
        // literal URL name stays a URL without the key.
        targets.min_by_key(|target| match target {
            AnimationTarget::Url(_) => 0,
            AnimationTarget::ClientSet => 1,
            AnimationTarget::Unknown(_) => 2,
        })
    }

    /// The helps on a value attribute that the animation rule restricts to literals, in
    /// place of helps that suggest a splice.
    fn animated_value_helps(&self, name: &HtmlName) -> Option<Vec<String>> {
        let text = name.to_string();
        let target = self.animated.as_ref().filter(|_| {
            !names::is_unchecked_attribute(name) && names::is_animation_value_attribute(&text)
        })?;
        Some(vec![
            target.help(None),
            trusted_value_help(&text, "(value)"),
        ])
    }

    /// The animation value attribute that a `data-attr:` key sets.
    fn client_set_value(&self, name: &HtmlName) -> Option<String> {
        self.client_set_attribute(name)
            .filter(|key| names::is_animation_value_attribute(key))
    }

    /// An animation element writes its value attributes (the tables in [`names`]) into the
    /// attribute named by `attributeName`. Where that is a URL attribute, or is not known at
    /// compile time, they take only literals, and no `data-attr:` key sets them.
    fn animation(&mut self, element: &Element, target: &AnimationTarget) {
        for (attr, name, attr_type) in element.attrs.iter().filter_map(|attr| match attr {
            Attribute::Named {
                name, attr_type, ..
            } => Some((attr, name, attr_type)),
            _ => None,
        }) {
            let text = name.to_string();
            let key = self.client_set_value(name);
            let (written, limit, form) = if key.is_some() {
                let limit = "no client-side expression can set it";
                (text.clone(), limit.to_owned(), "(..)")
            } else if !names::is_unchecked_attribute(name)
                && names::is_animation_value_attribute(&text)
                && literal_value(attr_type).is_none()
                && let Some(form) = value_form(attr_type)
            {
                let limit = format!("`{text}` takes only a literal");
                (format!("{text}={form}"), limit, form)
            } else {
                continue;
            };
            let message = match target {
                AnimationTarget::Url(url) => format!(
                    "`{written}` would animate `{url}` to an unchecked URL: with \
                     `attributeName=\"{url}\"`, {limit}"
                ),
                AnimationTarget::Unknown(reason) => {
                    format!(
                        "`{written}` could animate a URL attribute to an unchecked URL: {reason}"
                    )
                }
                AnimationTarget::ClientSet => format!(
                    "`{written}` could animate a URL attribute to an unchecked URL: \
                     `data-attr:attributename` chooses the attribute in the browser"
                ),
            };
            let diagnostic = on(attr, message).map(|diagnostic| {
                diagnostic
                    .help(target.help(key.as_deref()))
                    .help(trusted_value_help(&text, form))
            });
            self.push(diagnostic);
        }
    }

    /// The attribute that a `data-attr:` key sets from a client-side expression. `None` for
    /// a name with quoted parts or upper case, which the table check reports.
    fn client_set_attribute(&self, name: &HtmlName) -> Option<String> {
        let text = name.to_string();
        if !self.options.datastar
            || names::is_unchecked_attribute(name)
            || text.bytes().any(|byte| byte.is_ascii_uppercase())
        {
            return None;
        }
        datastar::attr_key(&DATASTAR, &text).map(str::to_owned)
    }

    /// A URL attribute's string literal must pass the scheme rule. Reports a literal that
    /// does not and returns whether it did; other values are checked when rendered.
    fn url_literal(&mut self, attr: &Attribute, text: &str, attr_type: &AttributeType) -> bool {
        let Some(value) = literal_value(attr_type) else {
            return false;
        };
        if url::is_allowed_url(&value) {
            return false;
        }
        let diagnostic = on(
            attr,
            format!(
                "`{text}` takes a URL with the scheme {}, or a relative URL: {value:?} is not \
                 allowed",
                url::ALLOWED_SCHEMES
            ),
        )
        .map(|diagnostic| {
            diagnostic
                .help(
                    "for an action write `data-on:click=js!{ .. }` on a `button`; for a page, \
                     link to its route: `href=(BookPage { id })`",
                )
                .help(format!(
                    "a `data:` or other URL you trust: quote the name, `\"{text}\"=\"data:...\"` \
                     (unchecked)"
                ))
        });
        self.push(diagnostic);
        true
    }

    fn id_ref_attribute(&mut self, attr: &Attribute, text: &str, attr_type: &AttributeType) {
        let list = names::is_id_list_attribute(text);
        let takes = if list { "one or more ids" } else { "an id" };
        let message = match attr_type {
            AttributeType::IdRef { item, .. } => {
                self.id_ref_item(text, item);
                return;
            }
            AttributeType::IdRefList { paren, items, .. } => {
                let value = Some((paren.token.span.open(), paren.token.span.close()));
                self.id_ref_list(text, list, value, items);
                return;
            }
            AttributeType::Optional { .. } => return,
            AttributeType::Normal { value, .. } => match value {
                Markup::Splice { expr, .. } => {
                    if let Some(literal) = id_literal(&expr.node) {
                        self.constant_splice(
                            range(value),
                            &format!("{text}=#{}", literal.name),
                            &format!("{text}=({})", literal.written),
                            literal.family,
                        );
                    }
                    return;
                }
                // Reported by the parser.
                Markup::Error(_) => return,
                Markup::Lit(HtmlLit { lit }) if matches!(lit.node, Lit::Str(_)) => {
                    format!("`{text}` takes {takes}, not a string")
                }
                _ => format!("`{text}` takes {takes}"),
            },
            AttributeType::Empty(_) | AttributeType::Js { .. } | AttributeType::Signal { .. } => {
                format!("`{text}` takes {takes}")
            }
        };

        // The string's words, if they all meet the naming rule (exactly one word for a
        // single-id attribute).
        let words: Option<Vec<String>> = match attr_type {
            AttributeType::Normal {
                value: Markup::Lit(lit),
                ..
            } => {
                let value = lit.value();
                // Each word once: a repeated id would be an error in the suggested list.
                let mut words: Vec<String> = Vec::new();
                for word in value.split_ascii_whitespace() {
                    if !words.iter().any(|seen| seen == word) {
                        words.push(word.to_owned());
                    }
                }
                let fits = if list {
                    !words.is_empty()
                } else {
                    words.len() == 1 && words[0] == value
                };
                (fits && words.iter().all(|word| names::is_checkable(word))).then_some(words)
            }
            _ => None,
        };
        let first_help = match (words, list) {
            (Some(words), _) => {
                let literal: Vec<String> = words.iter().map(|word| format!("#{word}")).collect();
                let constants: Vec<String> = words
                    .iter()
                    .filter_map(|word| names::const_name(word))
                    .map(|constant| format!("`id::{constant}`"))
                    .collect();
                let noun = if constants.len() == 1 {
                    "the constant"
                } else {
                    "the constants"
                };
                let value = match literal.as_slice() {
                    [one] => one.clone(),
                    _ => format!("({})", literal.join(" ")),
                };
                format!(
                    "write `{text}={value}` ({noun} {}, declared with `locksley::ids!`)",
                    constants.join(", ")
                )
            }
            (None, false) => format!(
                "write `{text}=#name` for an id declared with `locksley::ids!` \
                 (`{text}=#new-title` -> `id::NEW_TITLE`)"
            ),
            (None, true) => format!(
                "write `{text}=#name`, or a list `{text}=(#first #second)`, for ids declared \
                 with `locksley::ids!` (`#new-title` -> `id::NEW_TITLE`)"
            ),
        };
        let second_help = if list {
            format!(
                "or pass ids: `{text}=(ids)` with an `Id`, `[Id; N]`, `&[Id]` or `Vec<Id>` \
                 (`locksley::Id::new(&s)` for a computed one), or `{text}=[option]` to omit it"
            )
        } else {
            format!(
                "or pass an `Id` value: `{text}=(id)` (`locksley::Id::new(&s)` for a computed \
                 one), or `{text}=[option]` to omit it"
            )
        };
        let diagnostic =
            on(attr, message).map(|diagnostic| diagnostic.help(first_help).help(second_help));
        self.push(diagnostic);
    }

    /// A single id-reference item (`attr=#a`, `attr=# "a"`, `attr=#(x)`) on the
    /// id-reference attribute `attr`.
    fn id_ref_item(&mut self, attr: &str, item: &IdRefItem) {
        match &item.value {
            IdRefValue::Name(name) => {
                self.id_name(name, &format!("{attr}=#"), SuffixWord::Attribute);
            }
            // `attr=#(x)`: one form per thing, `attr=(x)` is the splice.
            IdRefValue::Splice { expr, .. } => {
                if let Some(literal) = id_literal(&expr.node) {
                    self.constant_splice(
                        range(item),
                        &format!("{attr}=#{}", literal.name),
                        &format!("{attr}=#({})", literal.written),
                        literal.family,
                    );
                    return;
                }
                let diagnostic = on(
                    item,
                    format!(
                        "write `{attr}=({})` for a single spliced id",
                        rust_text(expr)
                    ),
                )
                .map(|diagnostic| diagnostic.help(SPLICE_ITEM_HELP));
                self.push(diagnostic);
            }
        }
    }

    /// A list of id-reference items in parentheses (`attr=(#a #b ..)`) on the
    /// id-reference attribute `attr`; `list` when it is list-valued, `value` the range of
    /// the parenthesised value.
    fn id_ref_list(
        &mut self,
        attr: &str,
        list: bool,
        value: Option<(Span, Span)>,
        items: &[IdRefItem],
    ) {
        // Each item on its own: the naming rule, and splices of constants.
        let mut constant = false;
        for (index, item) in items.iter().enumerate() {
            match &item.value {
                IdRefValue::Name(name) => {
                    let prefix = if index == 0 {
                        format!("{attr}=(#")
                    } else {
                        "#".to_owned()
                    };
                    self.id_name(name, &prefix, SuffixWord::Nothing);
                }
                IdRefValue::Splice { expr, .. } => {
                    if let Some(literal) = id_literal(&expr.node) {
                        constant = true;
                        if items.len() == 1 {
                            // The literal form of a list of one is the single id.
                            self.constant_splice(
                                value,
                                &format!("{attr}=#{}", literal.name),
                                &format!("{attr}=(#({}))", literal.written),
                                literal.family,
                            );
                        } else {
                            self.constant_splice(
                                range(item),
                                &format!("#{}", literal.name),
                                &format!("#({})", literal.written),
                                literal.family,
                            );
                        }
                    }
                }
            }
        }

        match items {
            // A list of one: the constant-splice error above takes precedence.
            [_] if constant => {}
            [
                item @ IdRefItem {
                    value: IdRefValue::Name(_),
                    ..
                },
            ] => {
                let single = format!("{attr}={}", item_text(item));
                let diagnostic = on_range(
                    value,
                    format!("a single id is written without parentheses: `{single}`"),
                )
                .map(|diagnostic| {
                    diagnostic.help(
                        "parentheses are for lists of two or more ids: \
                         `aria-labelledby=(#title #subtitle)`",
                    )
                });
                self.push(diagnostic);
            }
            [
                IdRefItem {
                    value: IdRefValue::Splice { expr, .. },
                    ..
                },
            ] => {
                let diagnostic = on_range(
                    value,
                    format!(
                        "write `{attr}=({})` for a single spliced id",
                        rust_text(expr)
                    ),
                )
                .map(|diagnostic| diagnostic.help(SPLICE_ITEM_HELP));
                self.push(diagnostic);
            }
            _ if !list => {
                let diagnostic = on_range(value, format!("`{attr}` takes one id, not a list")).map(
                    |diagnostic| {
                        diagnostic.help(format!(
                            "lists of ids are for {}",
                            names::ID_LIST_ATTRIBUTES.join(", ")
                        ))
                    },
                );
                self.push(diagnostic);
            }
            _ => {
                let mut seen: Vec<String> = Vec::new();
                for item in items {
                    let IdRefValue::Name(name) = &item.value else {
                        continue;
                    };
                    let key = name.to_string();
                    if seen.contains(&key) {
                        let diagnostic = on(
                            item,
                            format!("`{}` appears twice in `{attr}`", item_text(item)),
                        )
                        .map(|diagnostic| {
                            diagnostic.help("each id names one element; remove the repeated one")
                        });
                        self.push(diagnostic);
                    } else {
                        seen.push(key);
                    }
                }
            }
        }
    }

    /// `quoted`: the attribute name is quoted (`"for"=#x`).
    fn id_ref_on_other_attribute(&mut self, attr: &Attribute, text: &str, quoted: bool) {
        let help = if quoted && names::is_id_ref_attribute(text) {
            format!("write the attribute name unquoted: `{text}=#name`")
        } else if quoted {
            format!(
                "for `\"{text}\"` write a string `\"{text}\"=\"...\"` or a splice `\"{text}\"=(expr)`"
            )
        } else {
            format!("for `{text}` write a string `{text}=\"...\"` or a splice `{text}=(expr)`")
        };
        self.id_ref_on_other_attribute_with(attr, vec![help]);
    }

    /// The "id references are only for id-reference attributes" error with `helps`.
    fn id_ref_on_other_attribute_with(&mut self, attr: &Attribute, helps: Vec<String>) {
        let diagnostic = on(
            attr,
            format!(
                "id references (`#name`, `(#a #b)`) are only for id-reference attributes ({})",
                id_ref_groups()
            ),
        )
        .map(|diagnostic| helps.into_iter().fold(diagnostic, Diagnostic::help));
        self.push(diagnostic);
    }

    /// An `id` or `class` attribute (`text` as written, `kind` from its name). Only
    /// `(expr)` and `[option]` are allowed: anything else is a free string that bypasses
    /// the checks.
    fn id_or_class_attribute(
        &mut self,
        attr: &Attribute,
        text: &str,
        kind: Kind,
        attr_type: &AttributeType,
    ) {
        let value = match attr_type {
            AttributeType::Optional { .. }
            | AttributeType::IdRef { .. }
            | AttributeType::IdRefList { .. } => return,
            AttributeType::Normal { value, .. } => match value {
                Markup::Splice { .. } | Markup::Error(_) => return,
                Markup::Lit(HtmlLit { lit }) => match &lit.node {
                    Lit::Str(lit) => Some(lit.value()),
                    // Reported by the parser.
                    _ => return,
                },
                _ => None,
            },
            AttributeType::Empty(_) | AttributeType::Js { .. } | AttributeType::Signal { .. } => {
                None
            }
        };
        let (plural, words): (&str, Vec<&str>) = match (kind, &value) {
            (Kind::Id, Some(value)) => ("ids", vec![value.as_str()]),
            (Kind::Class, Some(value)) => ("classes", value.split_ascii_whitespace().collect()),
            (Kind::Id, None) => ("ids", Vec::new()),
            (Kind::Class, None) => ("classes", Vec::new()),
        };
        // An id cannot be empty or contain whitespace, so no quoted form is offered for it.
        let words: Vec<&str> = words
            .into_iter()
            .filter(|word| !word.is_empty() && !word.contains(|c: char| c.is_ascii_whitespace()))
            .collect();
        let sigil = kind.sigil();
        let checked = !words.is_empty() && words.iter().all(|word| names::is_checkable(word));
        let quoted: String = words
            .iter()
            .map(|word| names::quoted(sigil, word))
            .collect();
        let message = if value.is_some() {
            format!("write {plural} with `{sigil}name`, not `{text}=\"...\"`")
        } else {
            format!("write {plural} with `{sigil}name`; `{text}` takes only `(expr)` or `[option]`")
        };
        let mut diagnostic = match on(attr, message) {
            Some(diagnostic) => diagnostic,
            None => return,
        };
        if value.is_none() {
            diagnostic = diagnostic.help(format!(
                "write `{sigil}name` (checked against `{}::NAME`)",
                kind.word()
            ));
        }
        if checked {
            let literal: String = words.iter().map(|word| format!("{sigil}{word}")).collect();
            let constants: Vec<String> = words
                .iter()
                .filter_map(|word| names::const_name(word))
                .map(|constant| format!("`{}::{constant}`", kind.word()))
                .collect();
            diagnostic = diagnostic.help(format!(
                "write `{literal}` (checked against {})",
                constants.join(", ")
            ));
        }
        if !words.is_empty() {
            diagnostic = diagnostic.help(format!("or `{quoted}` (unchecked)"));
        }
        diagnostic = diagnostic.help(format!(
            "for a computed value write `{text}=(expr)` or `{text}=[option]`; a quoted \
             attribute name `\"{text}\"=\"...\"` is not checked"
        ));
        self.diagnostics.push(diagnostic);
    }
}
