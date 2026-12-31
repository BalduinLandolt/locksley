//! What a template of Maud's renders differently as Locksley's although it compiles in both.
//!
//! The book lists these forms: "Same code, other HTML" in `reference/coming-from-maud.md`.

use std::ops::Range;

use locksley_fmt::FileError;
use locksley_syntax::{
    ast::{
        Attribute, AttributeType, Block, ControlFlowKind, Element, ElementBody, ElementId, HtmlLit,
        HtmlNameOrMarkup, IdName, IdRefValue, IfExpr, IfOrBlock, Markup, Markups, NoElement,
        Template,
    },
    find::{self, Kind},
    names::{self, RawTextElement, TextContext, ValueRule},
    url,
};
use syn::{Expr, Lit, spanned::Spanned as _};

use super::order::{Head, Moved, heads, moved};
use crate::{
    analyze::Found,
    calls::Call,
    elements::{self, attribute_start},
};

/// A difference that depends on a value, which the syntax does not show.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum OfValue {
    Url,
    Display,
    Newline,
    Srcdoc,
}

impl OfValue {
    pub(crate) fn text(self) -> &'static str {
        match self {
            Self::Url => {
                "a computed URL with another scheme or with whitespace first gives \
                 `about:invalid#locksley`"
            }
            Self::Display => {
                "a type with `ToHtml` and `Display` gives its `Display` text in an attribute"
            }
            Self::Newline => {
                "a value that starts with a newline keeps it at the start of a `pre` or `textarea`"
            }
            Self::Srcdoc => {
                "text with `<` or `&` in a template in `srcdoc` is text, which Maud makes HTML"
            }
        }
    }
}

/// What there is to say about a converted template. Offsets are those of the file.
#[derive(Default)]
pub(crate) struct Differences {
    pub(crate) warnings: Vec<Found>,
    pub(crate) of_values: Vec<(OfValue, usize)>,
    pub(crate) quoted: Vec<(String, usize)>,
    pub(crate) moved: Vec<Moved>,
    /// The macros that get a converted call as an argument.
    pub(crate) macros: Vec<(String, usize)>,
}

/// The differences of those of the `calls` in `text` that were `converted`; `before` are the
/// [`heads`] of the first one as it was. Call it
/// [`on_large_stack`](crate::analyze::on_large_stack).
pub(crate) fn differences(
    text: &str,
    calls: &[Call],
    converted: &[bool],
    before: &[Head],
) -> Result<Differences, FileError> {
    let mut all = Differences {
        moved: moved(before, &heads(text, calls))?,
        ..Differences::default()
    };
    for (call, _) in calls
        .iter()
        .zip(converted)
        .filter(|(_, converted)| **converted)
    {
        for name in call.invocation.argument_of() {
            all.macros.push((name.clone(), call.start()));
        }
        let Ok(parsed) = call.parse(text) else {
            continue;
        };
        let base = call.open() + 1;
        let nested = find::nested(&parsed.template, &call.invocation);
        let mut finder = Finder {
            base,
            templates: nested
                .iter()
                .filter(|call| call.kind == Kind::Template)
                .map(|call| call.start..call.close + 1)
                .collect(),
            found: &mut all,
        };
        elements::walk(
            &parsed.template.markups,
            TextContext::default(),
            &mut |element, context| finder.element(element, context),
        );
        let quoted = quoted_names(&parsed.template).into_iter();
        all.quoted
            .extend(quoted.map(|(name, at)| (name, base + at)));
    }
    Ok(all)
}

struct Finder<'f> {
    /// The offset of the template's body in the file.
    base: usize,
    /// The calls nested in the template, with offsets in its body.
    templates: Vec<Range<usize>>,
    found: &'f mut Differences,
}

impl Finder<'_> {
    /// Returns the context of the element's children.
    fn element(&mut self, element: &Element, context: TextContext) -> TextContext {
        let name = element
            .name
            .as_ref()
            .map_or_else(|| "div".to_owned(), ToString::to_string);
        self.classes(element);
        for attribute in &element.attrs {
            self.attribute(attribute);
        }
        let inside = context.inside(&name);
        if let ElementBody::Block(block) = &element.body {
            if let Some(raw_text) = inside.raw_text.filter(|_| !inside.foreign) {
                self.raw_text(raw_text, block);
            }
            if context.drops_leading_newline(&name) {
                self.newline(&name, block);
            }
        }
        inside
    }

    fn warn(&mut self, at: usize, message: String, help: &str) {
        let at = self.base + at;
        self.found.warnings.push(Found {
            range: at..at,
            lint: None,
            message: format!("renders differently: {message}"),
            help: vec![help.to_owned()],
            fix: None,
        });
    }

    fn of_value(&mut self, kind: OfValue, at: usize) {
        self.found.of_values.push((kind, self.base + at));
    }

    /// `li.active[on].item`: Maud writes the space before a class only if the first class has
    /// no condition.
    fn classes(&mut self, element: &Element) {
        let mut classes = element
            .attrs
            .iter()
            .filter_map(|attribute| match attribute {
                Attribute::Class { toggler, .. } => Some((attribute, toggler.is_some())),
                _ => None,
            });
        let Some((first, true)) = classes.next() else {
            return;
        };
        if classes.any(|(_, toggled)| !toggled) {
            self.warn(
                attribute_start(first),
                "the first class has a condition and a later one has none: Maud writes them \
                 without a space between them (`class=\" itemactive\"`), Locksley with one"
                    .to_owned(),
                "check the element's style: its classes work here",
            );
        }
    }

    fn attribute(&mut self, attribute: &Attribute) {
        let at = attribute_start(attribute);
        match attribute {
            Attribute::Class { name, .. } => {
                if let HtmlNameOrMarkup::Markup(markup) = name
                    && has_splice(markup)
                    && !is_class_constant(markup)
                {
                    self.of_value(OfValue::Display, at);
                }
            }
            Attribute::Id { id, .. } => {
                let computed = match id {
                    ElementId::Value(IdRefValue::Splice { .. }) => true,
                    ElementId::Value(IdRefValue::Name(_)) => false,
                    ElementId::Markup(markup) => has_splice(markup),
                };
                if computed {
                    self.of_value(OfValue::Display, at);
                }
            }
            Attribute::Named {
                name, attr_type, ..
            } => {
                let (computed, literal) = match attr_type {
                    AttributeType::Normal { value, .. } => {
                        (has_splice(value), url::literal_text(value))
                    }
                    AttributeType::Optional { .. } => (true, None),
                    _ => return,
                };
                let rule = if names::is_unchecked_attribute(name) {
                    ValueRule::Plain
                } else {
                    names::value_rule(&name.to_string())
                };
                match rule {
                    ValueRule::Srcdoc => {
                        let template = matches!(attr_type,
                            AttributeType::Normal { value: Markup::Splice { expr, .. }, .. }
                                if self.templates.contains(&expr.node.span().byte_range()));
                        if template {
                            self.of_value(OfValue::Srcdoc, at);
                        } else if literal.is_none_or(|text| text.contains(['&', '<'])) {
                            self.warn(
                                at,
                                "Maud escapes the value of `srcdoc` once, so the browser shows \
                                 it as HTML; Locksley escapes it for the document too, so it is \
                                 shown as text"
                                    .to_owned(),
                                "for HTML, write a template, `srcdoc=(html! { .. })`, or for a \
                                 string with HTML `srcdoc=(Html::from_already_escaped(string))`",
                            );
                        }
                    }
                    ValueRule::Url | ValueRule::Plain => {
                        // A literal in control flow is computed too: only its scheme is checked
                        // when it runs.
                        if matches!(rule, ValueRule::Url) && (computed || literal.is_none()) {
                            self.of_value(OfValue::Url, at);
                        }
                        if computed {
                            self.of_value(OfValue::Display, at);
                        }
                    }
                    _ => {}
                }
            }
        }
    }

    /// Maud escapes the strings in `script` and `style`, which the browser does not undo.
    fn raw_text(&mut self, element: RawTextElement, block: &Block<Element>) {
        let name = match element {
            RawTextElement::Script => "script",
            RawTextElement::Style => "style",
        };
        let mut escaped = Vec::new();
        for markup in &block.markups.markups {
            leaves(markup, &mut |leaf| {
                if let Leaf::Text(lit) = leaf
                    && lit.value().contains(['&', '<', '>', '"'])
                {
                    escaped.push(offset(lit));
                }
            });
        }
        for at in escaped {
            self.warn(
                at,
                format!("Maud escapes text in `{name}` (`&lt;`), Locksley does not"),
                &format!("check that the {name} is what you want"),
            );
        }
    }

    /// The HTML parser drops a newline at the start of the element; Locksley writes it twice.
    fn newline(&mut self, name: &str, block: &Block<Element>) {
        let mut found = Vec::new();
        first(&block.markups, &mut found);
        for leaf in found {
            match leaf {
                Leaf::Text(lit) if lit.value().starts_with(['\n', '\r']) => self.warn(
                    offset(lit),
                    format!(
                        "the browser drops a newline at the start of `{name}`; Locksley keeps it"
                    ),
                    "remove the newline if it is there to make up for that",
                ),
                Leaf::Text(_) => {}
                Leaf::Splice(at) => self.of_value(OfValue::Newline, at),
            }
        }
    }
}

/// Text in a template, outside of elements in it.
enum Leaf<'l> {
    Text(&'l HtmlLit),
    /// The offset of a `(..)`.
    Splice(usize),
}

fn offset(lit: &HtmlLit) -> usize {
    lit.lit.node.span().byte_range().start
}

/// Visits the text under `markup`, through blocks and control flow but not into elements.
fn leaves<'l, E>(markup: &'l Markup<E>, visit: &mut impl FnMut(Leaf<'l>)) {
    match markup {
        Markup::Lit(lit) => visit(Leaf::Text(lit)),
        Markup::Splice { paren, .. } => {
            visit(Leaf::Splice(paren.token.span.open().byte_range().start));
        }
        _ => {
            for markup in elements::branches(markup) {
                leaves(markup, visit);
            }
        }
    }
}

fn has_splice(markup: &Markup<NoElement>) -> bool {
    let mut found = false;
    leaves(markup, &mut |leaf| found |= matches!(leaf, Leaf::Splice(_)));
    found
}

/// `(class::CARD)`, a constant whose value is a string.
pub(super) fn is_class_constant(markup: &Markup<NoElement>) -> bool {
    let Markup::Splice { expr, .. } = markup else {
        return false;
    };
    let Expr::Path(path) = &expr.node else {
        return false;
    };
    let names = path.path.segments.iter().rev().take(2);
    let names: Vec<String> = names.map(|name| name.ident.to_string()).collect();
    matches!(names.as_slice(), [constant, module]
        if module == "class" && !constant.contains(char::is_lowercase))
}

/// Collects the text that can be the first that `markups` render; true if they can render
/// nothing, so what follows can be the first too.
fn first<'l>(markups: &'l Markups<Element>, found: &mut Vec<Leaf<'l>>) -> bool {
    markups.markups.iter().all(|markup| first_of(markup, found))
}

fn first_of<'l>(markup: &'l Markup<Element>, found: &mut Vec<Leaf<'l>>) -> bool {
    match markup {
        Markup::Lit(lit) => {
            let empty = lit.value().is_empty();
            if !empty {
                found.push(Leaf::Text(lit));
            }
            empty
        }
        Markup::Splice { paren, .. } => {
            found.push(Leaf::Splice(paren.token.span.open().byte_range().start));
            true
        }
        Markup::Block(block) => first(&block.markups, found),
        Markup::Element(_) => false,
        Markup::ControlFlow(control_flow) => match &control_flow.kind {
            ControlFlowKind::Let(_) => true,
            ControlFlowKind::If(if_expr) => first_of_if(if_expr, found),
            ControlFlowKind::For(for_expr) => {
                first(&for_expr.body.markups, found);
                true
            }
            ControlFlowKind::While(while_expr) => {
                first(&while_expr.body.markups, found);
                true
            }
            ControlFlowKind::Match(match_expr) => {
                let mut nothing = false;
                for arm in &match_expr.arms {
                    nothing |= first_of(&arm.body, found);
                }
                nothing
            }
        },
        Markup::StrayKeyword { markup, .. } => first_of(markup, found),
        Markup::Semi(_) | Markup::Error(_) => true,
    }
}

fn first_of_if<'l>(if_expr: &'l IfExpr<Element>, found: &mut Vec<Leaf<'l>>) -> bool {
    let nothing = first(&if_expr.then_branch.markups, found);
    let otherwise = match if_expr.else_branch.as_ref().map(|(_, _, branch)| &**branch) {
        Some(IfOrBlock::If(if_expr)) => first_of_if(if_expr, found),
        Some(IfOrBlock::Block(block)) => first(&block.markups, found),
        None => true,
    };
    nothing || otherwise
}

/// The words glued to a string of an attribute value: `required` in `value="x"required`.
pub(crate) fn glued_words(template: &Template) -> Vec<String> {
    let mut words = Vec::new();
    let mut add = |leaf: Leaf<'_>| {
        if let Leaf::Text(lit) = leaf
            && let Lit::Str(lit) = &lit.lit.node
            && !lit.suffix().is_empty()
        {
            words.push(lit.suffix().to_owned());
        }
    };
    for markup in &template.markups.markups {
        leaves(markup, &mut add);
    }
    elements::walk(&template.markups, (), &mut |element, ()| {
        for attribute in &element.attrs {
            if let Attribute::Named {
                attr_type: AttributeType::Normal { value, .. },
                ..
            } = attribute
            {
                leaves(value, &mut add);
            }
        }
        if let ElementBody::Block(block) = &element.body {
            for markup in &block.markups.markups {
                leaves(markup, &mut add);
            }
        }
    });
    words
}

/// The quoted names of classes, ids and attributes, as they are written, with their offsets.
pub(crate) fn quoted_names(template: &Template) -> Vec<(String, usize)> {
    let mut found = Vec::new();
    elements::walk(&template.markups, (), &mut |element, ()| {
        for attribute in &element.attrs {
            let at = attribute_start(attribute);
            let mut id = |id: &IdRefValue| {
                if let IdRefValue::Name(name) = id
                    && let Some(text) = quoted_id(name)
                {
                    found.push((names::quoted("#", &text), at));
                }
            };
            match attribute {
                Attribute::Class {
                    name: HtmlNameOrMarkup::HtmlName(name),
                    ..
                } if names::has_quoted_fragment(name) => {
                    found.push((names::quoted(".", &name.to_string()), at));
                }
                Attribute::Class { .. } => {}
                Attribute::Id { id: value, .. } => {
                    if let ElementId::Value(value) = value {
                        id(value);
                    }
                }
                Attribute::Named {
                    name, attr_type, ..
                } => {
                    match attr_type {
                        AttributeType::IdRef { item, .. } => id(&item.value),
                        AttributeType::IdRefList { items, .. } => {
                            items.iter().for_each(|item| id(&item.value));
                        }
                        _ => {}
                    }
                    if names::is_unchecked_attribute(name) {
                        found.push((format!("{:?}", name.to_string()), at));
                    }
                }
            }
        }
    });
    found
}

fn quoted_id(name: &IdName) -> Option<String> {
    let name = name.plain().filter(names::has_quoted_fragment)?;
    Some(name.to_string())
}
