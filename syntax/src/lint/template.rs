//! The lints on templates and `js!`.

use std::ops::Range;

use syn::{BinOp, Expr, Lit, Stmt};

use super::{
    Finding,
    canonical::Place,
    expr::{
        binding_of, called, constant_id, constant_path, ident, is_macro, loop_index, outcomes,
        string_literal, strip, text as text_binding,
    },
    range_of, range_of_parens,
    scope::{Binding, Scope},
};
use crate::{
    ast::{
        Attribute, AttributeType, Block, ControlFlowKind, Element, ElementBody, ElementId,
        HtmlName, HtmlNameFragment, HtmlNameOrMarkup, HtmlNamePunct, IdName, IdRefItem, IdRefValue,
        IfExpr, IfOrBlock, Markup, Markups, NoElement, Template, Tok,
    },
    check::{CheckOptions, RAW_TEXT_TAGS, check, event_handler_help, lexes_bare},
    datastar::{self, DATASTAR},
    diagnostic::Fix,
    js::{
        JsBlock, JsBraced, JsCallArgs, JsData, JsElse, JsExpr, JsFilter, JsFilterValue, JsIf,
        JsStmt,
    },
    names::{self, NameKind, RawTextElement, TextContext, ValueRule},
    parse_str, url,
};

/// Lints a template from [`parse_str`] that parsed without errors. `source` is the text it
/// was parsed from, `scope` what is known about the names around it.
pub fn lint(
    source: &str,
    template: &Template,
    options: &CheckOptions,
    scope: &Scope,
) -> Vec<Finding> {
    let mut linter = Linter::new(source, options, scope);
    linter.markups(&template.markups);
    linter.findings
}

/// Lints a `js!` body outside a template; see [`lint`].
pub fn lint_js(source: &str, block: &JsBlock, scope: &Scope) -> Vec<Finding> {
    let mut linter = Linter::new(source, &CheckOptions { datastar: true }, scope);
    linter.js_block(block);
    linter.findings
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    Class,
    Id,
}

impl Kind {
    /// The word, which is also the module of the constants.
    pub(super) fn word(self) -> &'static str {
        match self {
            Self::Class => "class",
            Self::Id => "id",
        }
    }

    pub(super) fn sigil(self) -> &'static str {
        match self {
            Self::Class => ".",
            Self::Id => "#",
        }
    }
}

pub(super) struct Linter<'s> {
    source: &'s str,
    options: CheckOptions,
    scope: Scope,
    context: TextContext,
    /// The `script` and `style` elements around it.
    raw_ancestors: Vec<RawTextElement>,
    /// Whether the innermost of them is a `script` that holds HTML.
    html_script: bool,
    anchors: Vec<usize>,
    findings: Vec<Finding>,
}

impl<'s> Linter<'s> {
    fn new(source: &'s str, options: &CheckOptions, scope: &Scope) -> Self {
        Self {
            source,
            options: *options,
            scope: scope.clone(),
            context: TextContext::default(),
            raw_ancestors: Vec::new(),
            html_script: false,
            anchors: Vec::new(),
            findings: Vec::new(),
        }
    }

    /// A comment covers the finding before what it is about and before what is around that.
    pub(super) fn report(&mut self, finding: Finding) {
        let mut anchors = self.anchors.clone();
        anchors.push(finding.range.start);
        self.findings.push(finding.anchors(anchors));
    }

    pub(super) fn slice(&self, range: Range<usize>) -> &'s str {
        self.source.get(range).unwrap_or_default()
    }

    pub(super) fn fix(&self, range: Range<usize>, replacement: impl Into<String>) -> Option<Fix> {
        Fix::new(self.source, range, replacement.into())
    }

    fn anchored(&mut self, anchor: usize, inner: impl FnOnce(&mut Self)) {
        self.anchors.push(anchor);
        inner(self);
        self.anchors.pop();
    }

    fn scoped(&mut self, inner: impl FnOnce(&mut Self)) {
        let mark = self.scope.enter();
        inner(self);
        self.scope.leave(mark);
    }

    fn markups(&mut self, markups: &Markups<Element>) {
        self.scoped(|linter| {
            if let Some(element) = linter.context.raw_text {
                linter.split_tags(element, &markups.markups);
            }
            for (index, markup) in markups.markups.iter().enumerate() {
                linter.raw_splice(&markups.markups, index);
                linter.markup(markup);
            }
        });
    }

    fn block(&mut self, block: &Block<Element>) {
        self.markups(&block.markups);
    }

    fn markup(&mut self, markup: &Markup<Element>) {
        match markup {
            Markup::Block(block) => self.block(block),
            Markup::Element(element) => self.element(element),
            Markup::ControlFlow(control_flow) => match &control_flow.kind {
                ControlFlowKind::Let(local) => self.scope.bind_local(&local.node),
                ControlFlowKind::If(if_expr) => self.if_expr(if_expr),
                ControlFlowKind::For(for_expr) => self.scoped(|linter| {
                    linter
                        .scope
                        .bind_loop(&for_expr.pat.node, &for_expr.expr.node);
                    linter.block(&for_expr.body);
                }),
                ControlFlowKind::While(while_expr) => self.scoped(|linter| {
                    linter.scope.bind_condition(&while_expr.cond.node);
                    linter.block(&while_expr.body);
                }),
                ControlFlowKind::Match(match_expr) => {
                    for arm in &match_expr.arms {
                        self.scoped(|linter| {
                            linter.scope.bind(&arm.pat.node);
                            linter.raw_splice(std::slice::from_ref(&arm.body), 0);
                            linter.markup(&arm.body);
                        });
                    }
                }
            },
            Markup::StrayKeyword { markup, .. } => self.markup(markup),
            Markup::Lit(_) | Markup::Splice { .. } | Markup::Semi(_) | Markup::Error(_) => {}
        }
    }

    fn if_expr(&mut self, if_expr: &IfExpr<Element>) {
        self.scoped(|linter| {
            linter.scope.bind_condition(&if_expr.cond.node);
            linter.block(&if_expr.then_branch);
        });
        if let Some((_, _, branch)) = &if_expr.else_branch {
            match &**branch {
                IfOrBlock::If(if_expr) => self.if_expr(if_expr),
                IfOrBlock::Block(block) => self.block(block),
            }
        }
    }

    fn element(&mut self, element: &Element) {
        let start = match (&element.name, element.attrs.first()) {
            (Some(name), _) => range_of(name).start,
            (None, Some(attr)) => range_of(attr).start,
            (None, None) => return,
        };
        self.anchored(start, |linter| {
            let mut after_named = false;
            for attr in &element.attrs {
                let named = matches!(attr, Attribute::Named { .. });
                after_named |= named;
                linter.anchored(range_of(attr).start, |linter| {
                    let before = linter.findings.len();
                    linter.attr(element, attr);
                    // The fix for the order goes first: directly after a `data-` name a bare
                    // class would continue that name (`data-bind:form.c`).
                    if after_named && !named {
                        for finding in &mut linter.findings[before..] {
                            finding.fix = None;
                        }
                    }
                    linter.quoted_datastar_name(element, start, attr);
                });
            }
            linter.client_routing(element);
            linter.data_show(element);
            linter.signal_patch_filter(element);
            linter.nested_raw_text(element);
        });
        if let ElementBody::Block(block) = &element.body {
            let name = element.name.as_ref().map(HtmlName::to_string);
            let inside = self.context.inside(name.as_deref().unwrap_or("div"));
            let outer = std::mem::replace(&mut self.context, inside);
            let outer_html = self.html_script;
            if let Some(raw_text) = inside.raw_text {
                self.raw_ancestors.push(raw_text);
                self.html_script = raw_text == RawTextElement::Script && holds_html(element);
            }
            self.block(block);
            if inside.raw_text.is_some() {
                self.raw_ancestors.pop();
            }
            self.html_script = outer_html;
            self.context = outer;
        }
    }

    fn attr(&mut self, element: &Element, attr: &Attribute) {
        match attr {
            Attribute::Class { dot, name, .. } => match name {
                HtmlNameOrMarkup::HtmlName(name) => {
                    self.quoted_name(name, Kind::Class, range_of(name));
                }
                HtmlNameOrMarkup::Markup(markup) => {
                    if let Markup::Splice { expr, .. } = markup {
                        self.splice(Kind::Class, range_of(markup), &expr.node);
                        let range = range_of(dot).start..range_of(markup).end;
                        self.splice_of_literal(Place::Class, range, &expr.node);
                    }
                }
            },
            Attribute::Id { pound, id } => {
                let range = range_of(attr);
                match id {
                    ElementId::Value(IdRefValue::Name(name)) => {
                        self.quoted_id(name, range_of(pound).end);
                        let index = name
                            .holes()
                            .filter_map(|hole| hole.expr.as_ref())
                            .find_map(|expr| loop_index(&expr.node, &self.scope));
                        if let Some(index) = index {
                            self.report_loop_index(range, &index);
                        }
                    }
                    ElementId::Value(IdRefValue::Splice { expr, .. }) => {
                        self.splice(Kind::Id, range.clone(), &expr.node);
                        self.splice_of_literal(Place::Id, range.clone(), &expr.node);
                        self.element_id(range, &expr.node);
                    }
                    ElementId::Markup(markup) => {
                        if self.renders_string(markup) {
                            self.id_from_string(range.clone());
                        }
                        self.loop_index_in_markup(range, markup);
                    }
                }
            }
            Attribute::Named {
                name, attr_type, ..
            } => self.named(element, attr, name, attr_type),
        }
    }

    fn named(
        &mut self,
        element: &Element,
        attr: &Attribute,
        name: &HtmlName,
        attr_type: &AttributeType,
    ) {
        if let AttributeType::Js { js, .. } = attr_type {
            self.js_block(&js.block);
            self.polling(attr, name, &js.block);
        }
        if !self.options.datastar {
            self.spaced_dot(name);
        }
        if names::is_unchecked_attribute(name) {
            return;
        }
        let text = name.to_string();
        match attr_type {
            AttributeType::IdRef { item, .. } => {
                self.id_ref_item(item);
                if names::is_id_ref_attribute(&text) {
                    self.single_id_reference(&text, item);
                }
            }
            AttributeType::IdRefList { paren, items, .. } => {
                items.iter().for_each(|item| self.id_ref_item(item));
                if names::is_id_ref_attribute(&text) {
                    self.id_list(&text, range_of_parens(paren), items);
                }
            }
            AttributeType::Normal { value, .. } => match names::value_rule(&text) {
                ValueRule::EventHandler => {
                    if url::literal_text(value).is_some() {
                        self.report(
                            Finding::new(
                                "inline_handler",
                                range_of(attr),
                                format!("`{text}` is JavaScript in a string, which nothing checks"),
                            )
                            .help(event_handler_help(&text)),
                        );
                    }
                }
                ValueRule::Url => self.url_from_string(range_of(attr), &text, value),
                ValueRule::IdRef | ValueRule::IdList => {
                    if let Markup::Splice { expr, .. } = value {
                        self.constant_id_new(range_of(value), &expr.node);
                        self.splice_of_literal(
                            Place::Reference(&text),
                            range_of(value),
                            &expr.node,
                        );
                    }
                }
                ValueRule::Plain | ValueRule::Srcdoc => {
                    let Markup::Splice { expr, .. } = value else {
                        return;
                    };
                    if text.eq_ignore_ascii_case("class") {
                        self.splice(Kind::Class, range_of(attr), &expr.node);
                        self.splice_of_literal(
                            Place::Named(Kind::Class, element),
                            range_of(attr),
                            &expr.node,
                        );
                    } else if text.eq_ignore_ascii_case("id") {
                        self.splice(Kind::Id, range_of(attr), &expr.node);
                        self.splice_of_literal(
                            Place::Named(Kind::Id, element),
                            range_of(attr),
                            &expr.node,
                        );
                        self.element_id(range_of(attr), &expr.node);
                    }
                }
            },
            _ => {}
        }
    }

    /// A quoted class (also the quoted id of [`quoted_id`](Self::quoted_id)); a fix
    /// replaces `range`.
    fn quoted_name(&mut self, name: &HtmlName, kind: Kind, range: Range<usize>) {
        if names::classify(name) != NameKind::Quoted {
            return;
        }
        let (word, sigil) = (kind.word(), kind.sigil());
        let text = name.to_string();
        if kind == Kind::Id && text.contains(|c: char| c.is_ascii_whitespace()) {
            if text.split_ascii_whitespace().count() < 2 {
                self.report(
                    Finding::new(
                        "quoted_id_with_space",
                        range_of(name),
                        format!("{text:?} is not an id: it has a space in it"),
                    )
                    .help("leave out the space"),
                );
                return;
            }
            let ids: Vec<String> = text
                .split_ascii_whitespace()
                .map(|id| literal(Kind::Id, id))
                .collect();
            self.report(
                Finding::new(
                    "quoted_id_with_space",
                    range_of(name),
                    format!("{text:?} is not one id: a space separates ids"),
                )
                .help(format!(
                    "an element has one id; an attribute that takes several is written \
                     `aria-labelledby=({})`",
                    ids.join(" ")
                )),
            );
            return;
        }
        let Some(constant) = names::const_name(&text).filter(|_| is_bare(kind, &text)) else {
            return;
        };
        let fix = self.fix(range, text.clone());
        self.report(
            Finding::new(
                "quoted_checkable_name",
                range_of(name),
                format!(
                    "`{}` skips the {word} check, and `{text}` is a valid name",
                    names::quoted(sigil, &text)
                ),
            )
            .help(format!(
                "write `{sigil}{text}`, which needs `{word}::{constant}`"
            ))
            .fix(fix),
        );
    }

    /// A quoted id; `after_pound` is where its `#` ends.
    fn quoted_id(&mut self, name: &IdName, after_pound: usize) {
        if let Some(plain) = name.plain() {
            let end = range_of(&plain).end;
            self.quoted_name(&plain, Kind::Id, after_pound..end);
        }
    }

    fn id_ref_item(&mut self, item: &IdRefItem) {
        self.anchored(range_of(item).start, |linter| match &item.value {
            IdRefValue::Name(name) => linter.quoted_id(name, range_of(&item.pound).end),
            IdRefValue::Splice { expr, .. } => linter.constant_id_new(range_of(item), &expr.node),
        });
    }

    /// A class or an element id that is a splice.
    fn splice(&mut self, kind: Kind, range: Range<usize>, expr: &Expr) {
        let word = kind.word();
        if let Some(name) = ident(expr) {
            if let Some(Binding::Constant(path)) = self.scope.get(&name) {
                let finding = Finding::new(
                    "class_alias",
                    range,
                    format!("`{name}` is only another name for constants such as `{path}`"),
                );
                self.report(finding.help(match kind {
                    Kind::Class => {
                        "write the literal class, toggled where it depends on a condition: \
                         `.open[open]`"
                    }
                    Kind::Id => "write the literal id: `#name`",
                }));
            }
            return;
        }
        if !matches!(strip(expr), Expr::If(_) | Expr::Match(_)) {
            return;
        }
        let constants: Option<Vec<(String, String)>> = outcomes(expr, &self.scope)
            .into_iter()
            .map(|(outcome, _)| constant_path(strip(outcome), word))
            .collect();
        let Some(constants) = constants.filter(|constants| constants.len() > 1) else {
            return;
        };
        let help = match (kind, strip(expr), constants.as_slice()) {
            (Kind::Class, Expr::If(if_expr), [then, otherwise])
                if !has_let(&if_expr.cond) && chooses_directly(if_expr) =>
            {
                let condition = self.slice(range_of_expr(&if_expr.cond));
                let negated = if is_atomic(&if_expr.cond) {
                    format!("!{condition}")
                } else {
                    format!("!({condition})")
                };
                let class = |(path, name): &(String, String)| {
                    if is_bare(kind, name) {
                        literal(kind, name)
                    } else {
                        format!(".({path})")
                    }
                };
                format!(
                    "toggle the literal classes: `{}[{condition}]{}[{negated}]`",
                    class(then),
                    class(otherwise)
                )
            }
            (Kind::Class, ..) => {
                "toggle the literal classes: `.open[state == Open].closed[state == Closed]`"
                    .to_owned()
            }
            (Kind::Id, ..) => {
                "write one element per id, each with its literal id, in `@if` or `@match`"
                    .to_owned()
            }
        };
        self.report(
            Finding::new(
                "constant_in_class_splice",
                range,
                format!("a splice that only chooses between {word} constants"),
            )
            .help(help),
        );
    }

    fn element_id(&mut self, range: Range<usize>, expr: &Expr) {
        self.constant_id_new(range.clone(), expr);
        if binding_of(expr, &self.scope).is_text() {
            self.id_from_string(range.clone());
        }
        self.id_from_loop_index(range, expr);
    }

    fn constant_id_new(&mut self, range: Range<usize>, expr: &Expr) {
        let Some(id) = constant_id(expr) else {
            return;
        };
        let help = if is_bare(Kind::Id, &id) {
            format!("declare `{id}` in `locksley::ids!` and write `#{id}`")
        } else {
            format!("write `{}` (unchecked)", names::quoted("#", &id))
        };
        self.report(
            Finding::new(
                "constant_id_new",
                range,
                format!("`Id::new({id:?})` is a fixed id that nothing checks"),
            )
            .help(help),
        );
    }

    fn id_from_string(&mut self, range: Range<usize>) {
        self.report(
            Finding::new(
                "id_from_string",
                range,
                "a string as an id: nothing checks that a reference to it matches",
            )
            .help(
                "declare a family in `locksley::ids!` (`book-(i64)`) and write `#book-(id)`, or \
                 pass an `Id` value",
            ),
        );
    }

    fn id_from_loop_index(&mut self, range: Range<usize>, expr: &Expr) {
        if let Some(index) = loop_index(expr, &self.scope) {
            self.report_loop_index(range, &index);
        }
    }

    fn report_loop_index(&mut self, range: Range<usize>, index: &str) {
        self.report(
            Finding::new(
                "id_from_loop_index",
                range,
                format!("the id is built from the loop index `{index}`"),
            )
            .help(
                "the element gets another id when the list changes, so a patch can hit the wrong \
                 one: build the id from the item's key",
            ),
        );
    }

    fn loop_index_in_markup(&mut self, range: Range<usize>, markup: &Markup<NoElement>) {
        let index = match markup {
            Markup::Splice { expr, .. } => loop_index(&expr.node, &self.scope),
            Markup::Block(block) => block
                .markups
                .markups
                .iter()
                .find_map(|markup| match markup {
                    Markup::Splice { expr, .. } => loop_index(&expr.node, &self.scope),
                    _ => None,
                }),
            _ => None,
        };
        if let Some(index) = index {
            self.report_loop_index(range, &index);
        }
    }

    /// Whether markup in an attribute position certainly renders a string.
    fn renders_string(&self, markup: &Markup<NoElement>) -> bool {
        match markup {
            Markup::Lit(lit) => !lit.value().is_empty(),
            Markup::Splice { expr, .. } => binding_of(&expr.node, &self.scope).is_text(),
            Markup::Block(block) => block
                .markups
                .markups
                .iter()
                .any(|markup| self.renders_string(markup)),
            _ => false,
        }
    }

    fn url_from_string(&mut self, range: Range<usize>, name: &str, value: &Markup<NoElement>) {
        // `{ (BookPage { id }) "#reviews" }` starts with a route.
        let first = match value {
            Markup::Block(block) => block.markups.markups.first(),
            value => Some(value),
        };
        let start = match first {
            Some(Markup::Lit(lit)) => text_binding(&lit.value()),
            Some(Markup::Splice { expr, .. }) => binding_of(&expr.node, &self.scope),
            _ => Binding::Other,
        };
        if url::literal_text(value).is_some() || start != Binding::Str {
            return;
        }
        let literal = match value {
            Markup::Splice { expr, .. } => string_literal(&expr.node),
            _ => None,
        };
        let help = match literal {
            Some(text) => format!(
                "write the literal itself, which is checked when compiling: `{name}={text:?}`"
            ),
            None if name == "src" => {
                format!("pass a type of your own that renders the URL: `{name}=(Cover {{ id }})`")
            }
            None => format!("pass a typed route: `{name}=(BookPage {{ id }})`"),
        };
        self.report(
            Finding::new(
                "url_from_string",
                range,
                format!("`{name}` is built from a string: nothing checks that the URL exists"),
            )
            .help(help),
        );
    }

    /// A quoted Datastar name that could stand unquoted: with the same value, the element
    /// has no new error then (where it has one, the quotes are the way out).
    fn quoted_datastar_name(&mut self, element: &Element, element_start: usize, attr: &Attribute) {
        let Attribute::Named {
            name, attr_type, ..
        } = attr
        else {
            return;
        };
        if !self.options.datastar || names::classify(name) != NameKind::Quoted {
            return;
        }
        let written = name.to_string();
        let lower = written.to_ascii_lowercase();
        if datastar::lookup(&DATASTAR, &lower).is_none_or(|lookup| lookup.spec.is_none())
            || !datastar::split_name(&DATASTAR, &lower)
                .is_some_and(|parts| lexes_bare(&lower, &parts))
        {
            return;
        }
        let range = range_of(name);
        let end = element
            .attrs
            .last()
            .map_or(range.end, |attr| range_of(attr).end);
        let quoted = self.slice(element_start..end);
        let unquoted = format!(
            "{}{lower}{}",
            self.slice(element_start..range.start),
            self.slice(range.end..end)
        );
        let (Some((before, _)), Some((after, names))) =
            (head_errors(quoted), head_errors(&unquoted))
        else {
            return;
        };
        if names.len() != element.attrs.len()
            || !names.contains(&lower)
            || after.iter().any(|message| !before.contains(message))
        {
            return;
        }
        let certain = matches!(
            attr_type,
            AttributeType::Js { .. } | AttributeType::Signal { .. } | AttributeType::Empty(_)
        );
        let fix = if certain && written == lower {
            self.fix(range.clone(), lower.clone())
        } else {
            None
        };
        let help = if written == lower {
            format!("write `{lower}` without quotes")
        } else {
            format!("write `{lower}`: attribute names are lowercase in the browser")
        };
        self.report(
            Finding::new(
                "quoted_datastar_name",
                range,
                format!("`{written:?}` skips the checks of the Datastar attribute `{lower}`"),
            )
            .help(help)
            .fix(fix),
        );
    }

    fn spaced_dot(&mut self, name: &HtmlName) {
        let text = name.to_string();
        if !text.to_ascii_lowercase().starts_with("data-") {
            return;
        }
        let pairs: Vec<_> = name.name.pairs().collect();
        for (index, pair) in pairs.iter().enumerate() {
            let Some(HtmlNamePunct::Dot(dot)) = pair.punct() else {
                continue;
            };
            if dot.trivia.is_empty() {
                continue;
            }
            // The text as a class: up to the next `.`.
            let mut class = String::new();
            for pair in &pairs[index + 1..] {
                class.push_str(&pair.value().to_string());
                match pair.punct() {
                    Some(HtmlNamePunct::Hyphen(_)) => class.push('-'),
                    _ => break,
                }
            }
            let class_literal = literal(Kind::Class, &class);
            let dot = range_of(dot);
            let before = self.slice(range_of(name).start..dot.start).trim_end();
            self.report(
                Finding::new(
                    "spaced_dot_in_name",
                    dot,
                    format!("`.{class}` is part of the attribute name `{text}`, not a class"),
                )
                .help(format!(
                    "if it is a class, write it before the attributes: `{class_literal} {before}`"
                ))
                .help(format!(
                    "if it is part of the name, write it without the space: `{before}.{class}`"
                )),
            );
        }
    }

    fn polling(&mut self, attr: &Attribute, name: &HtmlName, block: &JsBlock) {
        let text = name.to_string().to_ascii_lowercase();
        let is_interval = datastar::split_name(&DATASTAR, &text)
            .is_some_and(|parts| parts.plugin.text == "on-interval");
        if is_interval && reads(block) {
            self.report(
                Finding::new(
                    "polling",
                    range_of(attr),
                    "polling: every open page sends this request again and again",
                )
                .help(
                    "let the server send changes over one open request: \
                     `data-init=js!{ @get(Stream, signals = none) }`",
                )
                .help("where that is not possible, say why: `// locksley: allow(polling) reason`"),
            );
        }
    }

    fn client_routing(&mut self, element: &Element) {
        let named = |wanted: &dyn Fn(&HtmlName, &AttributeType) -> bool| {
            element.attrs.iter().find(|attr| {
                matches!(attr, Attribute::Named { name, attr_type, .. } if wanted(name, attr_type))
            })
        };
        let href = named(&|name, attr_type| {
            !names::is_unchecked_attribute(name)
                && name.to_string().eq_ignore_ascii_case("href")
                && matches!(attr_type, AttributeType::Normal { value, .. }
                    if url::literal_text(value).as_deref() == Some("#"))
        });
        let click = named(&|name, _| {
            let text = name.to_string().to_ascii_lowercase();
            text.split("__").next() == Some("data-on:click")
        });
        if let (Some(href), Some(_)) = (href, click) {
            self.report(
                Finding::new(
                    "client_routing",
                    range_of(href),
                    "a link that goes nowhere: `href=\"#\"` with a click handler",
                )
                .help("for an action write a `button`; for a page, link to its route"),
            );
        }
    }

    fn data_show(&mut self, element: &Element) {
        let mut show = None;
        for attr in &element.attrs {
            if let Attribute::Named { name, .. } = attr {
                let text = name.to_string().to_ascii_lowercase();
                if text == "style" {
                    return;
                }
                if text.split("__").next() == Some("data-show") {
                    show = Some(attr);
                }
            }
        }
        if let Some(attr) = show {
            self.report(
                Finding::new(
                    "data_show_without_hidden",
                    range_of(attr),
                    "the element is visible until Datastar runs",
                )
                .help("start it hidden: `style=\"display: none\"`"),
            );
        }
    }

    fn signal_patch_filter(&mut self, element: &Element) {
        let find = |plugin: &str| {
            element.attrs.iter().find(|attr| {
                matches!(attr, Attribute::Named { name, .. }
                    if datastar::split_name(&DATASTAR, &name.to_string().to_ascii_lowercase())
                        .is_some_and(|parts| parts.plugin.text == plugin))
            })
        };
        if let Some(attr) = find("on-signal-patch-filter")
            && find("on-signal-patch").is_none()
        {
            self.report(
                Finding::new(
                    "signal_patch_filter_alone",
                    range_of(attr),
                    "this filter does nothing: the element has no `data-on-signal-patch`",
                )
                .help("write it on the element with the `data-on-signal-patch` that it filters")
                .help(
                    "if that is added in another way, say how: \
                     `// locksley: allow(signal_patch_filter_alone) reason`",
                ),
            );
        }
    }
}

/// The errors of an element's head (written without its body) and the names of its
/// attributes; `None` when it does not parse.
fn head_errors(head: &str) -> Option<(Vec<String>, Vec<String>)> {
    // On a line of its own, because the head can end in a comment.
    let parsed = parse_str(&format!("{head}\n{{}}")).ok()?;
    let [Markup::Element(element)] = parsed.template.markups.markups.as_slice() else {
        return None;
    };
    if !parsed.diagnostics.is_empty() {
        return None;
    }
    let errors = check(&parsed.template, &CheckOptions { datastar: true })
        .into_iter()
        .map(|diagnostic| diagnostic.message)
        .collect();
    let names = element
        .attrs
        .iter()
        .map(|attr| match attr {
            Attribute::Named { name, .. } => name.to_string(),
            _ => String::new(),
        })
        .collect();
    Some((errors, names))
}

/// Whether `text` can stand unquoted as a class or id: it meets the naming rule and Rust
/// lexes it as this name.
pub(super) fn is_bare(kind: Kind, text: &str) -> bool {
    if !names::is_bare(text) {
        return false;
    }
    let Ok(parsed) = parse_str(&format!("p {}{text} {{}}", kind.sigil())) else {
        return false;
    };
    let [Markup::Element(element)] = parsed.template.markups.markups.as_slice() else {
        return false;
    };
    let name = match element.attrs.as_slice() {
        [
            Attribute::Class {
                name: HtmlNameOrMarkup::HtmlName(name),
                ..
            },
        ] => Some(name.clone()),
        [
            Attribute::Id {
                id: ElementId::Value(IdRefValue::Name(name)),
                ..
            },
        ] => name.plain(),
        _ => None,
    };
    parsed.diagnostics.is_empty()
        && name.is_some_and(|name| {
            names::classify(&name) == NameKind::Checked(text.to_owned())
                && name
                    .name
                    .iter()
                    .all(|fragment| !matches!(fragment, HtmlNameFragment::LitStr(_)))
        })
}

/// A class or id as it is written in a template, quoted where it has to be.
fn literal(kind: Kind, name: &str) -> String {
    if is_bare(kind, name) {
        format!("{}{name}", kind.sigil())
    } else {
        names::quoted(kind.sigil(), name)
    }
}

pub(super) fn range_of_expr(expr: &Expr) -> Range<usize> {
    let span = syn::spanned::Spanned::span(expr);
    span.byte_range()
}

/// Whether each branch of an `if` with `else` is one path.
fn chooses_directly(if_expr: &syn::ExprIf) -> bool {
    let is_path = |block: &syn::Block| {
        matches!(block.stmts.as_slice(), [Stmt::Expr(expr, None)]
            if matches!(strip(expr), Expr::Path(_)))
    };
    is_path(&if_expr.then_branch)
        && if_expr.else_branch.as_ref().is_some_and(
            |(_, branch)| matches!(&**branch, Expr::Block(block) if is_path(&block.block)),
        )
}

/// Whether the condition of an `if` binds names.
fn has_let(condition: &Expr) -> bool {
    match condition {
        Expr::Let(_) => true,
        Expr::Binary(binary) => has_let(&binary.left) || has_let(&binary.right),
        _ => false,
    }
}

/// Whether `!` in front of `expr` negates all of it.
fn is_atomic(expr: &Expr) -> bool {
    matches!(
        expr,
        Expr::Path(_)
            | Expr::Field(_)
            | Expr::MethodCall(_)
            | Expr::Call(_)
            | Expr::Paren(_)
            | Expr::Macro(_)
            | Expr::Index(_)
    )
}

/// Whether a `script` has a type whose content is HTML (`text/template`).
fn holds_html(element: &Element) -> bool {
    element.attrs.iter().any(|attr| {
        let Attribute::Named {
            name,
            attr_type: AttributeType::Normal { value, .. },
            ..
        } = attr
        else {
            return false;
        };
        name.to_string().eq_ignore_ascii_case("type")
            && url::literal_text(value).is_some_and(|text| {
                let text = text.to_ascii_lowercase();
                text.contains("template") || text == "text/html"
            })
    })
}

impl Linter<'_> {
    fn js_block(&mut self, block: &JsBlock) {
        for item in &block.stmts {
            let start = range_of(&item.stmt).start;
            match &item.stmt {
                JsStmt::If(js_if) => self.js_if(start, js_if),
                JsStmt::Assign { value, .. } => {
                    self.anchored(start, |linter| linter.js_expr(value));
                }
                JsStmt::Expr(expr) => self.anchored(start, |linter| linter.js_expr(expr)),
                JsStmt::Filter(filter) => {
                    self.anchored(start, |linter| linter.empty_signal_filter(filter));
                }
                JsStmt::Error(_) => {}
            }
        }
    }

    fn empty_signal_filter(&mut self, filter: &JsFilter) {
        for part in &filter.parts {
            let key = &part.key.token;
            let help = match &part.value {
                JsFilterValue::Signals(list) if key == "include" && list.signals.is_empty() => {
                    "without `include`, a filter starts from every signal"
                }
                JsFilterValue::Pattern(JsExpr::Lit(Tok {
                    token: Lit::Str(pattern),
                    ..
                })) if key == "exclude" && pattern.value().is_empty() => {
                    "an empty pattern matches every signal; without `exclude`, none is left out"
                }
                _ => continue,
            };
            self.report(
                Finding::new(
                    "empty_signal_filter",
                    range_of(part),
                    "this filter lets no signal through",
                )
                .help(help),
            );
        }
    }

    /// The statement that starts at `start` is anchored there without its blocks.
    fn js_if(&mut self, start: usize, js_if: &JsIf) {
        self.anchored(start, |linter| linter.js_expr(&js_if.cond));
        self.js_block(&js_if.then_branch.block);
        match js_if.else_branch.as_ref().map(|(_, branch)| &**branch) {
            Some(JsElse::If(js_if)) => self.js_if(start, js_if),
            Some(JsElse::Block(JsBraced { block, .. })) => self.js_block(block),
            None => {}
        }
    }

    fn js_expr(&mut self, expr: &JsExpr) {
        if let JsExpr::Id(item) = expr {
            self.js_id(item);
        }
        js_children(expr, &mut |child| self.js_expr(child));
    }

    fn js_id(&mut self, item: &IdRefItem) {
        self.id_ref_item(item);
        if let IdRefValue::Splice { expr, .. } = &item.value
            && binding_of(&expr.node, &self.scope).is_text()
        {
            self.id_from_string(range_of(item));
        }
    }
}

/// Calls `visit` with each value directly in `expr`.
fn js_children<'a>(expr: &'a JsExpr, visit: &mut dyn FnMut(&'a JsExpr)) {
    match expr {
        JsExpr::Ternary(ternary) => {
            visit(&ternary.cond);
            visit(&ternary.then);
            visit(&ternary.otherwise);
        }
        JsExpr::Binary(binary) => {
            visit(&binary.left);
            visit(&binary.right);
        }
        JsExpr::Not { expr, .. } => visit(expr),
        JsExpr::Member(member) => {
            visit(&member.receiver);
            member
                .args
                .iter()
                .flat_map(|args| &args.args)
                .for_each(visit);
        }
        JsExpr::Call(call) => match &call.args {
            JsCallArgs::Backend { options, .. } => options
                .iter()
                .filter_map(|option| option.value.as_ref())
                .filter_map(|(_, value)| value.as_data())
                .for_each(|data| js_data(data, visit)),
            JsCallArgs::Function(args) => args.iter().for_each(visit),
        },
        JsExpr::Signal(_)
        | JsExpr::Id(_)
        | JsExpr::Lit(_)
        | JsExpr::Null(_)
        | JsExpr::Object(_)
        | JsExpr::Splice { .. }
        | JsExpr::Rust(_) => {}
    }
}

/// Calls `visit` with each value in `data`, also in nested objects.
fn js_data<'a>(data: &'a JsData, visit: &mut dyn FnMut(&'a JsExpr)) {
    match data {
        JsData::Value(value) => visit(value),
        JsData::Object(object) => {
            for field in &object.fields {
                js_data(&field.value, visit);
            }
        }
    }
}

/// Whether a block calls a backend action that reads: `@get` or `@query`.
fn reads(block: &JsBlock) -> bool {
    fn in_if(js_if: &JsIf) -> bool {
        in_expr(&js_if.cond)
            || reads(&js_if.then_branch.block)
            || match js_if.else_branch.as_ref().map(|(_, branch)| &**branch) {
                Some(JsElse::If(js_if)) => in_if(js_if),
                Some(JsElse::Block(braced)) => reads(&braced.block),
                None => false,
            }
    }
    fn in_expr(expr: &JsExpr) -> bool {
        if matches!(expr, JsExpr::Call(call)
            if matches!(call.args, JsCallArgs::Backend { .. })
                && (call.name.token == "get" || call.name.token == "query"))
        {
            return true;
        }
        let mut found = false;
        js_children(expr, &mut |child| found |= in_expr(child));
        found
    }
    block.stmts.iter().any(|item| match &item.stmt {
        JsStmt::If(js_if) => in_if(js_if),
        JsStmt::Assign { value, .. } => in_expr(value),
        JsStmt::Expr(expr) => in_expr(expr),
        JsStmt::Filter(_) | JsStmt::Error(_) => false,
    })
}

// `script_style_splice`: the list in book/src/reference/syntax.md, "What the compiler does
// not catch".
impl Linter<'_> {
    fn raw_text_finding(&mut self, range: Range<usize>, message: impl Into<String>, help: &str) {
        self.report(Finding::new("script_style_splice", range, message).help(help));
    }

    /// A `script` in a `script`, or a `style` in a `style`.
    fn nested_raw_text(&mut self, element: &Element) {
        let Some(name) = &element.name else {
            return;
        };
        let text = name.to_string();
        let Some(raw_text) = TextContext::default().inside(&text).raw_text else {
            return;
        };
        if self.raw_ancestors.contains(&raw_text) && !self.context.foreign {
            self.raw_text_finding(
                range_of(name),
                format!("a `{text}` in a `{text}`: its end tag ends the outer element"),
                "write the elements one after the other",
            );
        }
    }

    /// A splice directly in a `script` or `style`, with its neighbours.
    fn raw_splice(&mut self, markups: &[Markup<Element>], index: usize) {
        let (Some(element), Some(markup @ Markup::Splice { expr, .. })) =
            (self.context.raw_text, markups.get(index))
        else {
            return;
        };
        let range = range_of(markup);
        let expr = strip(&expr.node);
        let call = match expr {
            Expr::Call(call) => called(call).map(|path| (call, path)),
            _ => None,
        };
        if let Expr::Macro(mac) = expr
            && !self.html_script
            && ["html", "html_lazy"]
                .iter()
                .any(|name| is_macro(&mac.mac, name))
        {
            let parsed = crate::parse_tokens(mac.mac.tokens.clone());
            let markups = &parsed.template.markups.markups;
            if !markups.is_empty() && !has_element(markups) {
                self.raw_text_finding(
                    range,
                    "HTML text as code: it runs, escaped or not",
                    "pass data with `json(&value)`, code of yours with `Trusted(code)`",
                );
            }
        } else if let Some((_, (parent, function))) = &call
            && parent.as_deref() == Some("Html")
            && function.starts_with("from_already_escaped")
            && !self.html_script
        {
            self.raw_text_finding(
                range,
                "`Html` as code: an end tag in it ends the element",
                "for code you vouch for write `Trusted(code)`",
            );
        } else if let Some((call, (_, function))) = &call
            && function == "Trusted"
            && let Some(argument) = call.args.first()
        {
            if self.html_script {
                self.raw_text_finding(
                    range,
                    "`Trusted` in a `script` that holds HTML: its escapes are JavaScript's",
                    "write the elements themselves, or `(html! { .. })`",
                );
            } else if is_data(argument) {
                self.raw_text_finding(
                    range,
                    "`Trusted` around a value that may not be yours: it runs as code",
                    "pass data with `json(&value)`; `Trusted` is for constants, literals \
                     and `include_str!`",
                );
            }
        } else if let Some((_, (_, function))) = &call
            && function == "json"
            && !self.html_script
        {
            self.quoted_json(markups, index, range);
        } else if element == RawTextElement::Script
            && !self.html_script
            && !matches!(expr, Expr::Lit(_))
            && binding_of(expr, &self.scope) == Binding::Float
        {
            self.raw_text_finding(
                range,
                "a float in a `script`: an infinite one is written `inf`",
                "write `json(&value)`, which writes `null` for it",
            );
        }
    }

    /// `(json(..))` directly between quotes, or in a regular expression literal.
    fn quoted_json(&mut self, markups: &[Markup<Element>], index: usize, range: Range<usize>) {
        let text = |index: Option<usize>| match index.and_then(|index| markups.get(index)) {
            Some(Markup::Lit(lit)) => lit.value(),
            _ => String::new(),
        };
        let (before, after) = (text(index.checked_sub(1)), text(Some(index + 1)));
        let quotes = ['"', '\'', '`'];
        if before.ends_with(quotes) || after.starts_with(quotes) {
            self.raw_text_finding(
                range,
                "quotes around `json(..)`: it brings its own, so the value can run as code",
                "leave out the quotes: `\"let x = \" (json(&value)) \";\"`",
            );
        } else if opens_regex(&before)
            && after.starts_with('/')
            && !after.starts_with("//")
            && !after.starts_with("/*")
        {
            self.raw_text_finding(
                range,
                "`json(..)` in a regular expression literal: a `[` in the value keeps it open",
                "write `\"new RegExp(\" (json(&pattern)) \")\"`",
            );
        }
    }

    /// A tag that ends the element, split over literals (or `Trusted` literals) that each
    /// pass the check.
    fn split_tags(&mut self, element: RawTextElement, markups: &[Markup<Element>]) {
        if self.context.foreign {
            return;
        }
        let tag_in = |text: &str| {
            let text = text.to_ascii_lowercase();
            RAW_TEXT_TAGS
                .iter()
                .filter(|(_, only_script, _)| element == RawTextElement::Script || !only_script)
                .map(|(tag, ..)| *tag)
                .find(|tag| text.contains(tag))
        };
        let mut run = String::new();
        for markup in markups {
            let Some(text) = fixed_text(markup) else {
                run.clear();
                continue;
            };
            let before = tag_in(&run).is_some() || tag_in(&text).is_some();
            run.push_str(&text);
            if !before && let Some(tag) = tag_in(&run) {
                self.raw_text_finding(
                    range_of(markup),
                    format!("`{tag}` split over two pieces is not escaped"),
                    "write it in one piece, so that it is checked",
                );
            }
        }
    }
}

/// Whether JavaScript ends in a `/` that starts a regular expression, not one that divides or
/// ends a comment.
fn opens_regex(code: &str) -> bool {
    code.strip_suffix('/').is_some_and(|before| {
        let before = before.trim_end();
        before.is_empty()
            || before.ends_with("return")
            || before.ends_with([
                '=', '(', ',', ':', '[', '!', '&', '|', '?', '{', '}', ';', '+',
            ])
    })
}

/// The text of a literal or of `(Trusted("literal"))`.
fn fixed_text(markup: &Markup<Element>) -> Option<String> {
    match markup {
        Markup::Lit(lit) => Some(lit.value()),
        Markup::Splice { expr, .. } => match strip(&expr.node) {
            Expr::Call(call) if called(call).is_some_and(|(_, name)| name == "Trusted") => {
                string_literal(call.args.first()?)
            }
            _ => None,
        },
        _ => None,
    }
}

/// Whether the argument of `Trusted` is put together from data, as far as its syntax says: a
/// field, `format!`, or something made of them.
fn is_data(expr: &Expr) -> bool {
    match strip(expr) {
        Expr::Field(_) => true,
        Expr::Macro(mac) => is_macro(&mac.mac, "format"),
        Expr::MethodCall(call) => is_data(&call.receiver),
        Expr::Unary(unary) => is_data(&unary.expr),
        Expr::Binary(binary) if matches!(binary.op, BinOp::Add(_)) => {
            is_data(&binary.left) || is_data(&binary.right)
        }
        _ => false,
    }
}

/// Whether markup holds an element, also in control flow.
fn has_element(markups: &[Markup<Element>]) -> bool {
    fn in_if(if_expr: &IfExpr<Element>) -> bool {
        has_element(&if_expr.then_branch.markups.markups)
            || match if_expr.else_branch.as_ref().map(|(_, _, branch)| &**branch) {
                Some(IfOrBlock::If(if_expr)) => in_if(if_expr),
                Some(IfOrBlock::Block(block)) => has_element(&block.markups.markups),
                None => false,
            }
    }
    markups.iter().any(|markup| match markup {
        Markup::Element(_) => true,
        Markup::Block(block) => has_element(&block.markups.markups),
        Markup::ControlFlow(control_flow) => match &control_flow.kind {
            ControlFlowKind::If(if_expr) => in_if(if_expr),
            ControlFlowKind::For(for_expr) => has_element(&for_expr.body.markups.markups),
            ControlFlowKind::While(while_expr) => has_element(&while_expr.body.markups.markups),
            ControlFlowKind::Match(match_expr) => match_expr
                .arms
                .iter()
                .any(|arm| has_element(std::slice::from_ref(&arm.body))),
            ControlFlowKind::Let(_) => false,
        },
        _ => false,
    })
}
